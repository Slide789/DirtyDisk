//! Scanning, shared by the window and the background monitor, plus the
//! notifications and tray updates that follow each scan.

use crate::{strings, tray, AppState, CmdError};
use dirtydisk_core::forecast::forecast;
use dirtydisk_core::model::{Health, Media, ScanReport};
use dirtydisk_core::notify::{self, Event};
use dirtydisk_core::{analyze_scan, trend::trends};
use dirtydisk_win::now_unix;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Event the window listens to for scans it did not start itself.
pub const REPORT_EVENT: &str = "report";

/// Reads all drives, records the history and runs the follow-ups. Blocking:
/// call it from a worker thread.
pub fn run_scan(app: &AppHandle, day_start: Option<i64>) -> Result<ScanReport, CmdError> {
    let state = app.state::<AppState>();
    // One scan at a time: the window and the monitor may ask together.
    let _guard = state
        .scan_lock
        .lock()
        .map_err(|e| CmdError::new("internal", e))?;
    let backend = state.backend();
    let raw = backend.scan()?;
    let mut report = analyze_scan(&raw, state.demo);
    if let Some(ds) = day_start {
        state.day_start.store(ds, Ordering::Relaxed);
    }
    let day = local_day_start(&state, report.created);
    apply_history(&state, &mut report, day);
    if let Ok(mut last) = state.last_raw.lock() {
        *last = Some(raw);
    }
    state.last_scan.store(report.created, Ordering::Relaxed);
    after_scan(app, &report);
    Ok(report)
}

/// Midnight of the current local day, derived from the last value the
/// window sent (the Rust side does not know the time zone).
fn local_day_start(state: &AppState, now: i64) -> Option<i64> {
    let mut ds = state.day_start.load(Ordering::Relaxed);
    if ds == 0 {
        return None;
    }
    while now - ds >= 86_400 {
        ds += 86_400;
    }
    Some(ds)
}

/// Fills the demo history with 30 invented days the first time.
fn seed_demo(h: &mut dirtydisk_core::history::HistoryStore, report: &ScanReport, now: i64) {
    for d in report.drives.iter().filter(|d| !d.smart_unavailable()) {
        if h.last_snapshot(&d.identity).ok().flatten().is_some() {
            continue;
        }
        let _ = h.ensure_drive(&d.identity, &d.model, now);
        let _ = h.set_tbw(&d.identity, dirtydisk_win::demo_history::demo_tbw(d));
        let series = dirtydisk_win::demo_history::demo_series(d, now);
        for s in series.iter().take(series.len().saturating_sub(1)) {
            let _ = h.insert(&d.identity, s);
        }
    }
}

/// Records the scan in the history and adds trends and today's maximum
/// temperature to the report.
fn apply_history(state: &AppState, report: &mut ScanReport, day_start: Option<i64>) {
    let Ok(mut guard) = state.history.lock() else {
        return;
    };
    let Some(h) = guard.as_mut() else {
        return;
    };
    let now = report.created;
    if state.demo {
        seed_demo(h, report, now);
    }
    let _ = h.record_scan(report, now);
    for d in &mut report.drives {
        if let Ok(series) = h.series(&d.identity, now - 50 * 3600) {
            d.trends = trends(&series);
        }
        let since = day_start.unwrap_or(now - 86_400);
        d.summary.temperature_max_today_c = h.max_temperature(&d.identity, since).ok().flatten();
        if d.media == Media::Ssd && !d.smart_unavailable() {
            if let Ok(all) = h.series(&d.identity, 0) {
                let tbw = h.tbw(&d.identity).ok().flatten();
                d.forecast = Some(forecast(&all, now, tbw));
            }
        }
    }
}

fn after_scan(app: &AppHandle, report: &ScanReport) {
    tray::update(app, notify::worst(&report.drives));
    let state = app.state::<AppState>();
    let enabled = state
        .settings
        .lock()
        .map(|s| s.notifications)
        .unwrap_or(false);
    let events: Vec<Event> = {
        let Ok(mut watches) = state.watches.lock() else {
            return;
        };
        report
            .drives
            .iter()
            .flat_map(|d| {
                notify::check(
                    watches.entry(d.identity.clone()).or_default(),
                    d,
                    report.created,
                )
            })
            .collect()
    };
    if !enabled {
        return;
    }
    for e in events {
        send(app, &e);
    }
}

fn param(app: &AppHandle, k: &str, v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) if k == "status" => strings::get(app, &format!("status.{s}")),
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn send(app: &AppHandle, e: &Event) {
    let params: Vec<(&str, String)> = e
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), param(app, k, v)))
        .collect();
    let title = strings::format(
        &strings::get(app, &format!("notify.{}.title", e.key)),
        &params,
    );
    let body = strings::format(
        &strings::get(app, &format!("notify.{}.body", e.key)),
        &params,
    );
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Asks the monitor thread for an immediate scan (tray menu "Rescan").
pub fn trigger(app: &AppHandle) {
    if let Ok(tx) = app.state::<AppState>().monitor_tx.lock() {
        let _ = tx.send(());
    }
}

/// Background loop: starts planned self-tests when due, scans every
/// `monitor_minutes` unless something else scanned recently, and right
/// away when triggered.
pub fn spawn(app: AppHandle, rx: Receiver<()>) {
    std::thread::Builder::new()
        .name("monitor".into())
        .spawn(move || loop {
            let triggered = match rx.recv_timeout(Duration::from_secs(20)) {
                Ok(()) => true,
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            crate::schedule::tick(&app);
            let state = app.state::<AppState>();
            let minutes = state
                .settings
                .lock()
                .map(|s| s.monitor_minutes)
                .unwrap_or(0);
            let last = state.last_scan.load(Ordering::Relaxed);
            let due = minutes > 0 && now_unix() - last >= i64::from(minutes) * 60;
            if !(triggered || due) {
                continue;
            }
            match run_scan(&app, None) {
                Ok(report) => {
                    let _ = app.emit(REPORT_EVENT, &report);
                }
                Err(_) => tray::update(&app, Health::Unknown),
            }
        })
        .expect("failed to start the monitor thread");
}
