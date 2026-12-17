//! `dirtydisk-cli optimize`: list volumes, analyse one, or let Windows
//! defragment (hard drives) or retrim (SSDs) it, with the same safety
//! rules as the app.

use crate::i18n::Tr;
use crate::pad;
use dirtydisk_core::analyze_scan;
use dirtydisk_core::model::{Health, Media};
use dirtydisk_core::optimize::{self, Action, Analysis, Phase, Policy, VolumeInfo};
use dirtydisk_win::{normalize_letter, BackendError, DiskBackend};
use serde_json::json;
use std::fmt::Write as _;
use std::io::Write as _;
use std::sync::atomic::AtomicBool;

/// Exit codes of `optimize`.
pub const EXIT_OK: u8 = 0;
pub const EXIT_ERROR: u8 = 3;
pub const EXIT_REFUSED: u8 = 4;
pub const EXIT_CANCELLED: u8 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    List,
    Analyze,
    Run(Action),
}

#[derive(Debug, PartialEq, Eq)]
pub struct OptArgs {
    pub letter: Option<String>,
    pub op: Op,
    pub yes: bool,
}

/// Parses what follows `optimize`. Unknown words are left for the caller.
pub fn parse(words: &[String]) -> Result<(OptArgs, Vec<String>), String> {
    let mut a = OptArgs {
        letter: None,
        op: Op::List,
        yes: false,
    };
    let (mut defrag, mut consolidate, mut retrim, mut analyze, mut list) =
        (false, false, false, false, false);
    let mut rest = Vec::new();
    for w in words {
        match w.as_str() {
            "--list" => list = true,
            "--analyze" | "--analyse" => analyze = true,
            "--defrag" => defrag = true,
            "--consolidate" => consolidate = true,
            "--retrim" => retrim = true,
            "--yes" | "-y" => a.yes = true,
            other => match normalize_letter(other) {
                Some(l) if a.letter.is_none() && !other.starts_with('-') => a.letter = Some(l),
                _ => rest.push(other.to_string()),
            },
        }
    }
    let ops = [defrag || consolidate, retrim, analyze, list]
        .iter()
        .filter(|b| **b)
        .count();
    if ops > 1 {
        return Err("choose one of --list, --analyze, --defrag, --retrim".into());
    }
    a.op = if defrag || consolidate {
        Op::Run(if consolidate {
            Action::DefragConsolidate
        } else {
            Action::Defrag
        })
    } else if retrim {
        Op::Run(Action::Retrim)
    } else if analyze {
        Op::Analyze
    } else {
        Op::List
    };
    if a.op != Op::List && a.letter.is_none() {
        return Err("name a volume, for example: optimize D: --analyze".into());
    }
    Ok((a, rest))
}

struct Vol {
    info: VolumeInfo,
    model: String,
    media: Media,
    health: Health,
    policy: Policy,
}

fn volumes(backend: &dyn DiskBackend, demo: bool) -> Result<Vec<Vol>, String> {
    let raw = backend.scan().map_err(|e| e.to_string())?;
    let report = analyze_scan(&raw, demo);
    let vols = backend.volumes().map_err(|e| e.to_string())?;
    Ok(vols
        .into_iter()
        .map(|info| {
            let (media, health, policy) = optimize::volume_policy(&info, &report.drives);
            let model = info
                .disk_numbers
                .iter()
                .filter_map(|n| report.drives.iter().find(|d| d.disk_number == *n))
                .map(|d| d.model.clone())
                .collect::<Vec<_>>()
                .join(" + ");
            Vol {
                info,
                model,
                media,
                health,
                policy,
            }
        })
        .collect())
}

/// What the safety rules make of a volume, in words.
fn advice(tr: &Tr, p: &Policy) -> String {
    let what = if p.defrag {
        tr.s("cli.opt.adviceDefrag")
    } else if p.retrim {
        tr.s("cli.opt.adviceRetrim")
    } else if p.analyze {
        tr.s("cli.opt.adviceAnalyze")
    } else {
        tr.s("cli.opt.adviceNone")
    };
    let why = p
        .blocked
        .as_deref()
        .or(p.needs_confirm.as_deref())
        .map(|k| format!(" ({})", tr.s(&format!("optimize.why.{k}"))))
        .unwrap_or_default();
    format!("{what}{why}")
}

fn media_key(m: Media) -> &'static str {
    match m {
        Media::Hdd => "HDD",
        Media::Ssd => "SSD",
        Media::Unknown => "–",
    }
}

fn render_list(tr: &Tr, vols: &[Vol]) -> String {
    let mut o = String::new();
    let head = [
        (tr.s("cli.opt.colVolume"), 7),
        (tr.s("cli.colModel"), 26),
        (tr.s("cli.opt.colMedia"), 5),
        (tr.s("cli.opt.colFs"), 6),
        (tr.s("cli.colCapacity"), 10),
        (tr.s("cli.opt.colFree"), 10),
    ];
    for (h, w) in &head {
        o.push_str(&pad(h, *w));
        o.push(' ');
    }
    o.push_str(&tr.s("cli.opt.colAdvice"));
    o.push('\n');
    for v in vols {
        let cols = [
            v.info.letter.clone(),
            v.model.clone(),
            media_key(v.media).to_string(),
            v.info.file_system.clone(),
            tr.bytes(v.info.size_bytes),
            tr.bytes(v.info.free_bytes),
        ];
        for (c, (_, w)) in cols.iter().zip(head.iter()) {
            o.push_str(&pad(c, *w));
            o.push(' ');
        }
        o.push_str(&advice(tr, &v.policy));
        o.push('\n');
    }
    o
}

fn render_analysis(tr: &Tr, v: &Vol, a: &Analysis) -> String {
    let mut o = String::new();
    let line = |o: &mut String, k: &str, val: String| {
        let _ = writeln!(o, "  {} {val}", pad(&tr.s(k).to_uppercase(), 24));
    };
    let _ = writeln!(
        o,
        "{} {} · {} · {}",
        v.info.letter, v.info.label, v.info.file_system, v.model
    );
    line(
        &mut o,
        "optimize.fragmented",
        format!("{:.1} %", a.fragmented_percent)
            .replace('.', if tr.code == "de" { "," } else { "." }),
    );
    line(&mut o, "optimize.files", tr.num(a.files));
    line(
        &mut o,
        "optimize.fragmentedFiles",
        tr.num(a.fragmented_files),
    );
    line(&mut o, "optimize.fragments", tr.num(a.fragments));
    line(
        &mut o,
        "optimize.free",
        tr.bytes(a.free_clusters * a.cluster_bytes),
    );
    if a.skipped > 0 {
        line(&mut o, "optimize.skipped", tr.num(a.skipped));
    }
    line(
        &mut o,
        "optimize.advice",
        tr.s(&format!("optimize.recommend.{}", optimize::recommend(a))),
    );
    if !a.worst.is_empty() {
        let _ = writeln!(o, "\n  {}", tr.s("optimize.worstTitle"));
        for f in a.worst.iter().take(8) {
            let _ = writeln!(o, "  {:>7}  {}", tr.num(f.fragments), f.path);
        }
    }
    o
}

fn bar(p: optimize::Progress, tr: &Tr) -> String {
    let filled = usize::from(p.percent) * 30 / 100;
    let phase = match p.phase {
        Phase::Analyze => "analyze",
        Phase::Defrag => "defrag",
        Phase::Consolidate => "consolidate",
        Phase::Retrim => "retrim",
        Phase::Other => "other",
    };
    format!(
        "\r{} [{}{}] {:>3} %",
        pad(&tr.s(&format!("optimize.phase.{phase}")), 22),
        "#".repeat(filled),
        "-".repeat(30 - filled),
        p.percent
    )
}

/// Set by Ctrl+C: stops the running step instead of leaving Windows'
/// optimizer running on its own.
pub static CANCEL: AtomicBool = AtomicBool::new(false);

#[cfg(windows)]
fn catch_ctrl_c() {
    use windows_sys::core::BOOL;
    use windows_sys::Win32::System::Console::SetConsoleCtrlHandler;
    unsafe extern "system" fn handler(_ctrl: u32) -> BOOL {
        CANCEL.store(true, std::sync::atomic::Ordering::SeqCst);
        1
    }
    // SAFETY: the handler only sets an atomic flag.
    unsafe { SetConsoleCtrlHandler(Some(handler), 1) };
}

#[cfg(not(windows))]
fn catch_ctrl_c() {}

/// Runs `optimize`. Returns the output and the exit code.
pub fn run(
    tr: &Tr,
    a: &OptArgs,
    json: bool,
    demo: bool,
    backend: &dyn DiskBackend,
) -> (String, u8) {
    if !backend.is_elevated() {
        return (tr.s("cli.notElevated"), EXIT_ERROR);
    }
    let vols = match volumes(backend, demo) {
        Ok(v) => v,
        Err(e) => return (e, EXIT_ERROR),
    };
    if a.op == Op::List {
        let out = if json {
            let list: Vec<_> = vols
                .iter()
                .map(|v| {
                    json!({
                        "volume": v.info,
                        "model": v.model,
                        "media": v.media,
                        "health": v.health.key(),
                        "policy": v.policy,
                    })
                })
                .collect();
            serde_json::to_string_pretty(&list).unwrap_or_default()
        } else {
            render_list(tr, &vols)
        };
        return (out, EXIT_OK);
    }
    let letter = a.letter.clone().unwrap_or_default();
    let Some(v) = vols.iter().find(|v| v.info.letter == letter) else {
        return (tr.t("cli.opt.noSuchVolume", &[("v", letter)]), EXIT_ERROR);
    };
    catch_ctrl_c();
    let quiet = json;
    match a.op {
        Op::List => unreachable!(),
        Op::Analyze => {
            if !v.policy.analyze {
                return (advice(tr, &v.policy), EXIT_REFUSED);
            }
            let r = backend.analyze_volume(&letter, 1600, &CANCEL, &mut |p| {
                if !quiet {
                    eprint!(
                        "{}",
                        bar(
                            optimize::Progress {
                                phase: Phase::Analyze,
                                percent: p
                            },
                            tr
                        )
                    );
                    let _ = std::io::stderr().flush();
                }
            });
            if !quiet {
                eprintln!();
            }
            match r {
                Ok(an) if json => (
                    serde_json::to_string_pretty(&an).unwrap_or_default(),
                    EXIT_OK,
                ),
                Ok(an) => (render_analysis(tr, v, &an), EXIT_OK),
                Err(BackendError::Cancelled) => (tr.s("cli.opt.cancelled"), EXIT_CANCELLED),
                Err(e) => (e.to_string(), EXIT_ERROR),
            }
        }
        Op::Run(action) => {
            if !action.allowed(&v.policy) {
                let why = v
                    .policy
                    .blocked
                    .as_deref()
                    .map(|k| tr.s(&format!("optimize.why.{k}")))
                    .unwrap_or_else(|| advice(tr, &v.policy));
                return (tr.t("cli.opt.refused", &[("why", why)]), EXIT_REFUSED);
            }
            if v.policy.needs_confirm.is_some() && !a.yes {
                return (tr.s("cli.opt.needsYes"), EXIT_REFUSED);
            }
            let started = std::time::Instant::now();
            let r = backend.optimize_volume(&letter, action, &CANCEL, &mut |p| {
                if !quiet {
                    eprint!("{}", bar(p, tr));
                    let _ = std::io::stderr().flush();
                }
            });
            if !quiet {
                eprintln!();
            }
            let secs = started.elapsed().as_secs();
            let (key, code) = match &r {
                Ok(()) => ("ok", EXIT_OK),
                Err(BackendError::Cancelled) => ("cancelled", EXIT_CANCELLED),
                Err(BackendError::Busy(_)) => ("busy", EXIT_REFUSED),
                Err(_) => ("failed", EXIT_ERROR),
            };
            if json {
                let out = json!({
                    "volume": letter,
                    "action": action.key(),
                    "outcome": key,
                    "seconds": secs,
                    "error": r.as_ref().err().map(|e| e.to_string()),
                });
                return (serde_json::to_string_pretty(&out).unwrap_or_default(), code);
            }
            let msg = match r {
                Ok(()) => tr.t(
                    "cli.opt.done",
                    &[
                        ("v", letter.clone()),
                        ("min", (secs / 60).max(1).to_string()),
                    ],
                ),
                Err(BackendError::Cancelled) => tr.s("cli.opt.cancelled"),
                Err(BackendError::Busy(w)) => tr.s(&format!("optimize.busy.{w}")),
                Err(e) => e.to_string(),
            };
            (msg, code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dirtydisk_win::demo::DemoBackend;

    fn w(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses() {
        let (a, rest) = parse(&w("D: --defrag --yes --json")).unwrap();
        assert_eq!(a.letter.as_deref(), Some("D:"));
        assert_eq!(a.op, Op::Run(Action::Defrag));
        assert!(a.yes);
        assert_eq!(rest, ["--json"]);
        let (a, _) = parse(&w("d --defrag --consolidate")).unwrap();
        assert_eq!(a.op, Op::Run(Action::DefragConsolidate));
        let (a, _) = parse(&w("")).unwrap();
        assert_eq!(a.op, Op::List);
        assert!(parse(&w("--analyze")).is_err());
        assert!(parse(&w("C: --retrim --defrag")).is_err());
    }

    #[test]
    fn follows_the_rules() {
        let tr = Tr::new("en");
        let b = DemoBackend::new();
        let run = |s: &str| {
            let (a, _) = parse(&w(s)).unwrap();
            super::run(&tr, &a, true, true, &b)
        };
        let (out, code) = run("");
        assert_eq!(code, EXIT_OK);
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v.as_array().unwrap().len(), 6);
        // C: is an SSD: no defrag.
        assert_eq!(run("C: --defrag").1, EXIT_REFUSED);
        // D: is a hard drive in caution: only with --yes.
        assert_eq!(run("D: --defrag").1, EXIT_REFUSED);
        // E: is a bad SSD: never.
        assert_eq!(run("E: --retrim --yes").1, EXIT_REFUSED);
        // exFAT cannot be analysed.
        assert_eq!(run("F: --analyze").1, EXIT_REFUSED);
        assert_eq!(run("Q: --analyze").1, EXIT_ERROR);
        let (out, code) = run("D: --analyze");
        assert_eq!(code, EXIT_OK);
        let an: Analysis = serde_json::from_str(&out).unwrap();
        assert_eq!(an.letter, "D:");
    }

    #[test]
    fn renders_text() {
        let tr = Tr::new("de");
        let b = DemoBackend::new();
        let (a, _) = parse(&w("")).unwrap();
        let (out, _) = run(&tr, &a, false, true, &b);
        assert!(out.contains("TERRAFORM"));
        assert_eq!(out.lines().count(), 7, "header plus six volumes");
        assert!(!out.contains("cli.opt"), "all texts translated: {out}");
        assert!(!out.contains("optimize.why"), "all texts translated: {out}");
    }
}
