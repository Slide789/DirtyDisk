//! dirtydisk-cli: the drive health check for scripts and terminals.
//!
//! Exit codes: 0 all good, 1 caution, 2 bad, 3 error (including missing
//! administrator rights). Unknown drives (no SMART data) count as good.

mod i18n;
mod optimize;

use dirtydisk_core::mask::mask_serial;
use dirtydisk_core::model::{DriveReport, Health, Interface, ScanReport, SmartState, Value};
use dirtydisk_core::{analyze_scan, units};
use dirtydisk_win::{create_backend, BackendOptions, DiskBackend};
use i18n::Tr;
use serde_json::json;
use std::fmt::Write as _;
use std::process::ExitCode;

const EXIT_ERROR: u8 = 3;

#[derive(Debug, PartialEq)]
enum Command {
    List,
    Info(u32),
    Health,
    Optimize(optimize::OptArgs),
    Help,
    Version,
}

#[derive(Debug, PartialEq)]
struct Args {
    cmd: Command,
    json: bool,
    demo: bool,
    show_serial: bool,
    lang: Option<String>,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let mut a = Args {
        cmd: Command::Help,
        json: false,
        demo: false,
        show_serial: false,
        lang: None,
    };
    let mut cmd: Option<Command> = None;
    // `optimize` takes its own words; what it leaves are global options.
    let mut globals: Vec<String> = args.to_vec();
    if let Some(i) = args.iter().position(|w| w == "optimize") {
        let (oa, rest) = optimize::parse(&args[i + 1..])?;
        cmd = Some(Command::Optimize(oa));
        globals = args[..i].iter().cloned().chain(rest).collect();
    }
    let mut it = globals.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => a.json = true,
            "--demo" => a.demo = true,
            "--serial" => a.show_serial = true,
            "--lang" => a.lang = Some(it.next().ok_or("--lang needs de or en")?.clone()),
            "-h" | "--help" | "help" => cmd = Some(Command::Help),
            "-V" | "--version" => cmd = Some(Command::Version),
            "list" if cmd.is_none() => cmd = Some(Command::List),
            "health" if cmd.is_none() => cmd = Some(Command::Health),
            "info" if cmd.is_none() => {
                let n = it.next().ok_or("info needs a disk number (see list)")?;
                let n = n
                    .trim_start_matches("disk")
                    .parse()
                    .map_err(|_| format!("not a disk number: {n}"))?;
                cmd = Some(Command::Info(n));
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    a.cmd = cmd.unwrap_or(Command::Help);
    Ok(a)
}

fn usage(tr: &Tr) -> String {
    tr.s("cli.usage")
}

fn worst(drives: &[DriveReport]) -> Health {
    drives
        .iter()
        .map(|d| d.assessment.health)
        .max()
        .unwrap_or(Health::Unknown)
}

fn status(tr: &Tr, d: &DriveReport) -> String {
    let s = tr.s(&format!("status.{}", d.assessment.health.key()));
    match d.assessment.percent {
        Some(p) => format!("{s} {p}%"),
        None => s,
    }
}

fn serial(a: &Args, d: &DriveReport) -> String {
    if a.show_serial {
        d.serial.clone()
    } else {
        mask_serial(&d.serial)
    }
}

fn letters(tr: &Tr, d: &DriveReport) -> String {
    if d.letters.is_empty() {
        tr.s("drive.noLetter")
    } else {
        d.letters.join(" ")
    }
}

fn temp(d: &DriveReport) -> String {
    d.summary
        .temperature_c
        .map(|t| format!("{t} °C"))
        .unwrap_or_else(|| "–".into())
}

fn reason_text(tr: &Tr, d: &DriveReport, r: &dirtydisk_core::model::Reason) -> String {
    if r.key == "no_smart" {
        if let SmartState::Unavailable { reason } = &d.smart {
            return tr.s(&format!("noSmart.{reason}"));
        }
    }
    let mut params: Vec<(&str, String)> = Vec::new();
    for (k, v) in &r.params {
        let s = match (k.as_str(), v) {
            ("attr", serde_json::Value::String(a)) => tr.attr_name(a),
            ("since", serde_json::Value::String(s)) if s == "day" => tr.s("trend.sinceDay"),
            ("since", serde_json::Value::String(_)) => tr.t(
                "trend.sinceHours",
                &[(
                    "hours",
                    r.params
                        .get("hours")
                        .map(|h| h.to_string())
                        .unwrap_or_default(),
                )],
            ),
            ("count" | "delta", serde_json::Value::Number(n)) => tr.num(n.as_u64().unwrap_or(0)),
            (_, serde_json::Value::String(s)) => s.clone(),
            (_, other) => other.to_string(),
        };
        params.push((k.as_str(), s));
    }
    tr.t(&format!("reason.{}", r.key), &params)
}

fn value(tr: &Tr, v: &Option<Value>) -> String {
    match v {
        None => "–".into(),
        Some(Value::Count(n)) | Some(Value::Raw(n)) => tr.num(*n),
        Some(Value::Hours(n)) => tr.t("units.hours", &[("n", tr.num(*n))]),
        Some(Value::Minutes(n)) => tr.t("units.minutes", &[("n", tr.num(*n))]),
        Some(Value::Celsius(c)) => format!("{c} °C"),
        Some(Value::Percent(p)) => tr.t("units.percent", &[("n", p.to_string())]),
        Some(Value::Bytes(b)) => tr.bytes(*b),
        Some(Value::Flags(f)) => tr.t("units.flags", &[("hex", format!("{f:02X}"))]),
    }
}

fn interface(tr: &Tr, d: &DriveReport) -> String {
    let bus = tr.s(&format!(
        "bus.{}",
        serde_json::to_value(d.bus)
            .ok()
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default()
    ));
    match &d.interface {
        Some(Interface::Pcie { gen, width }) => format!(
            "{bus} · {}",
            tr.t(
                "info.pcie",
                &[("gen", gen.to_string()), ("width", width.to_string())]
            )
        ),
        Some(Interface::Sata {
            current_gbps: Some(c),
            max_gbps,
        }) => format!(
            "{bus} · {}",
            tr.t(
                "info.sataSpeed",
                &[
                    ("cur", format!("{c:.1}")),
                    ("max", format!("{:.1}", max_gbps.unwrap_or(*c)))
                ]
            )
        ),
        _ => bus,
    }
}

fn pad(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n >= w {
        s.chars().take(w).collect()
    } else {
        format!("{s}{}", " ".repeat(w - n))
    }
}

fn render_list(tr: &Tr, r: &ScanReport) -> String {
    let mut out = String::new();
    let head = [
        (tr.s("cli.colDisk"), 5),
        (tr.s("cli.colLetters"), 8),
        (tr.s("cli.colModel"), 26),
        (tr.s("cli.colBus"), 6),
        (tr.s("cli.colCapacity"), 10),
        (tr.s("cli.colTemp"), 7),
    ];
    for (h, w) in &head {
        out.push_str(&pad(h, *w));
        out.push(' ');
    }
    out.push_str(&tr.s("cli.colStatus"));
    out.push('\n');
    for d in &r.drives {
        let bus = serde_json::to_value(d.bus)
            .ok()
            .and_then(|v| v.as_str().map(|b| tr.s(&format!("bus.{b}"))))
            .unwrap_or_default();
        let cols = [
            d.disk_number.to_string(),
            letters(tr, d),
            d.model.clone(),
            bus,
            d.capacity_bytes
                .map(|b| tr.bytes(b))
                .unwrap_or_else(|| "–".into()),
            temp(d),
        ];
        for (c, (_, w)) in cols.iter().zip(head.iter()) {
            out.push_str(&pad(c, *w));
            out.push(' ');
        }
        out.push_str(&status(tr, d));
        out.push('\n');
    }
    out
}

fn render_info(tr: &Tr, a: &Args, d: &DriveReport) -> String {
    let mut o = String::new();
    let s = &d.summary;
    let _ = writeln!(o, "{}", d.model.to_uppercase());
    let line = |o: &mut String, k: &str, v: String| {
        let _ = writeln!(o, "  {} {v}", pad(&tr.s(k).to_uppercase(), 22));
    };
    line(&mut o, "cli.colDisk", d.disk_number.to_string());
    line(&mut o, "cli.colLetters", letters(tr, d));
    line(&mut o, "info.interface", interface(tr, d));
    line(&mut o, "drive.firmware", d.firmware.clone());
    line(&mut o, "drive.serial", serial(a, d));
    line(
        &mut o,
        "drive.capacity",
        d.capacity_bytes
            .map(|b| tr.bytes(b))
            .unwrap_or_else(|| "–".into()),
    );
    line(&mut o, "tiles.temperature", temp(d));
    if let Some(h) = s.power_on_hours {
        line(&mut o, "tiles.powerOnHours", tr.num(h));
    }
    if let Some(c) = s.power_cycles {
        line(&mut o, "tiles.powerCycles", tr.num(c));
    }
    if let Some(b) = s.bytes_written {
        line(&mut o, "tiles.written", tr.bytes(b));
    }
    line(&mut o, "health.title", status(tr, d));
    o.push('\n');
    for r in d.assessment.reasons.iter().chain(d.trends.iter()) {
        let _ = writeln!(o, "  - {}", reason_text(tr, d, r));
    }
    if let SmartState::Available { rows, .. } = &d.smart {
        o.push('\n');
        let _ = writeln!(o, "  {}", tr.s("table.title"));
        for r in rows {
            let id =
                r.id.filter(|_| r.key.starts_with("ata."))
                    .map(|i| format!("{i:02X} "))
                    .unwrap_or_default();
            let name = if r.key == "nvme.tempSensor" {
                tr.t("table.sensor", &[("n", r.id.unwrap_or(0).to_string())])
            } else {
                tr.attr_name(&r.key)
            };
            let st = tr.s(&format!(
                "rowStatus.{}",
                serde_json::to_value(r.status)
                    .ok()
                    .and_then(|v| v.as_str().map(String::from))
                    .unwrap_or_default()
            ));
            let _ = writeln!(
                o,
                "  {id}{} {:>16}  {st}",
                pad(&name, 34),
                value(tr, &r.value)
            );
        }
    }
    o
}

fn render_health(tr: &Tr, r: &ScanReport) -> String {
    let mut o = String::new();
    for d in &r.drives {
        let first = d
            .assessment
            .reasons
            .first()
            .map(|re| reason_text(tr, d, re))
            .unwrap_or_default();
        let _ = writeln!(
            o,
            "{} {} {}  {first}",
            pad(&letters(tr, d), 6),
            pad(&d.model, 26),
            pad(&status(tr, d), 16)
        );
    }
    o
}

fn json_health(r: &ScanReport) -> serde_json::Value {
    let drives: Vec<_> = r
        .drives
        .iter()
        .map(|d| {
            json!({
                "disk": d.disk_number,
                "letters": d.letters,
                "model": d.model,
                "health": d.assessment.health.key(),
                "percent": d.assessment.percent,
                "temperatureC": d.summary.temperature_c,
                "reasons": d.assessment.reasons,
            })
        })
        .collect();
    json!({ "created": units::iso_utc(r.created), "worst": worst(&r.drives).key(), "drives": drives })
}

fn masked(a: &Args, mut d: DriveReport) -> DriveReport {
    if !a.show_serial {
        d.serial = mask_serial(&d.serial);
        if let Some((model, rest)) = d.identity.split_once('|') {
            d.identity = format!("{model}|{}", mask_serial(rest));
        }
    }
    d
}

fn run(a: &Args, tr: &Tr, backend: &dyn DiskBackend) -> Result<(String, Health), String> {
    if !backend.is_elevated() {
        return Err(tr.s("cli.notElevated"));
    }
    let raw = backend.scan().map_err(|e| e.to_string())?;
    let mut report = analyze_scan(&raw, a.demo);
    report.drives = report.drives.into_iter().map(|d| masked(a, d)).collect();
    match a.cmd {
        Command::List => {
            let out = if a.json {
                serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
            } else {
                render_list(tr, &report)
            };
            Ok((out, worst(&report.drives)))
        }
        Command::Health => {
            let out = if a.json {
                serde_json::to_string_pretty(&json_health(&report)).map_err(|e| e.to_string())?
            } else {
                render_health(tr, &report)
            };
            Ok((out, worst(&report.drives)))
        }
        Command::Info(n) => {
            let d = report
                .drives
                .iter()
                .find(|d| d.disk_number == n)
                .ok_or_else(|| tr.t("cli.noSuchDisk", &[("n", n.to_string())]))?;
            let out = if a.json {
                serde_json::to_string_pretty(d).map_err(|e| e.to_string())?
            } else {
                render_info(tr, a, d)
            };
            Ok((out, d.assessment.health))
        }
        Command::Optimize(_) | Command::Help | Command::Version => unreachable!(),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = match parse(&args) {
        Ok(a) => a,
        Err(e) => {
            let tr = Tr::new(i18n::system_lang());
            eprintln!("dirtydisk-cli: {e}\n\n{}", usage(&tr));
            return ExitCode::from(EXIT_ERROR);
        }
    };
    let tr = Tr::new(a.lang.as_deref().unwrap_or_else(|| i18n::system_lang()));
    match a.cmd {
        Command::Help => {
            println!("{}", usage(&tr));
            return ExitCode::SUCCESS;
        }
        Command::Version => {
            println!("dirtydisk-cli {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let backend = create_backend(a.demo, BackendOptions::default());
    if let Command::Optimize(oa) = &a.cmd {
        let (out, code) = optimize::run(&tr, oa, a.json, a.demo, backend.as_ref());
        if code == optimize::EXIT_OK {
            print!("{out}");
            if !out.ends_with('\n') {
                println!();
            }
        } else {
            eprintln!("dirtydisk-cli: {out}");
        }
        return ExitCode::from(code);
    }
    match run(&a, &tr, backend.as_ref()) {
        Ok((out, health)) => {
            print!("{out}");
            if !out.ends_with('\n') {
                println!();
            }
            ExitCode::from(health.exit_code() as u8)
        }
        Err(e) => {
            eprintln!("dirtydisk-cli: {e}");
            ExitCode::from(EXIT_ERROR)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dirtydisk_win::demo::DemoBackend;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_commands() {
        assert_eq!(parse(&args("list --json")).unwrap().cmd, Command::List);
        assert!(parse(&args("list --json")).unwrap().json);
        assert_eq!(parse(&args("info 2")).unwrap().cmd, Command::Info(2));
        assert_eq!(parse(&args("info disk3")).unwrap().cmd, Command::Info(3));
        assert_eq!(parse(&args("")).unwrap().cmd, Command::Help);
        assert!(parse(&args("info")).is_err());
        assert!(parse(&args("frobnicate")).is_err());
        let a = parse(&args("--lang de optimize D: --analyze --json")).unwrap();
        assert!(a.json);
        assert_eq!(a.lang.as_deref(), Some("de"));
        assert!(matches!(a.cmd, Command::Optimize(ref o) if o.letter.as_deref() == Some("D:")));
        assert!(parse(&args("optimize D: --bogus")).is_err());
        assert_eq!(
            parse(&args("--lang de health")).unwrap().lang.as_deref(),
            Some("de")
        );
    }

    #[test]
    fn health_exit_code_is_worst_drive() {
        let a = parse(&args("health --demo")).unwrap();
        let tr = Tr::new("en");
        let (out, h) = run(&a, &tr, &DemoBackend::new()).unwrap();
        assert_eq!(h, Health::Bad, "the demo has a bad SSD");
        assert_eq!(h.exit_code(), 2);
        assert!(out.contains("SWIFTLINE"));
        assert!(!out.contains("SWL3P0512A77310"), "serials stay masked");
    }

    #[test]
    fn info_and_json() {
        let tr = Tr::new("de");
        let a = parse(&args("info 1 --demo")).unwrap();
        let (out, h) = run(&a, &tr, &DemoBackend::new()).unwrap();
        assert_eq!(h, Health::Caution);
        assert!(out.contains("TERRAFORM HD4000 4TB"));
        assert!(out.contains("VORSICHT"));
        let a = parse(&args("list --json --demo")).unwrap();
        let (out, _) = run(&a, &tr, &DemoBackend::new()).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["drives"].as_array().unwrap().len(), 5);
        let a = parse(&args("info 9 --demo")).unwrap();
        assert!(run(&a, &tr, &DemoBackend::new()).is_err());
    }

    #[test]
    fn list_has_all_drives() {
        let tr = Tr::new("en");
        let a = parse(&args("list --demo")).unwrap();
        let (out, _) = run(&a, &tr, &DemoBackend::new()).unwrap();
        assert_eq!(out.lines().count(), 6, "header plus five drives");
    }
}
