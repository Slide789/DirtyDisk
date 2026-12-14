//! The DirtyDisk desktop app.

mod settings;

use dirtydisk_core::history::HistoryStore;
use dirtydisk_core::mask::mask_raw_scan;
use dirtydisk_core::model::{RawScan, ScanReport};
use dirtydisk_core::trend::{trends, Snapshot};
use dirtydisk_core::{analyze_scan, units};
use dirtydisk_win::{create_backend, BackendOptions, DiskBackend};
use serde::Serialize;
use settings::Settings;
use std::sync::{Arc, Mutex, RwLock};
use tauri::{Manager, State};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    demo: bool,
    backend: RwLock<Arc<dyn DiskBackend>>,
    settings: Mutex<Settings>,
    last_raw: Mutex<Option<RawScan>>,
    history: Mutex<Option<HistoryStore>>,
}

impl AppState {
    fn backend(&self) -> Arc<dyn DiskBackend> {
        self.backend
            .read()
            .map(|b| b.clone())
            .unwrap_or_else(|p| p.into_inner().clone())
    }
}

fn options(s: &Settings) -> BackendOptions {
    BackendOptions {
        usb_nvme_bridges: s.usb_nvme_bridges,
        wmi_fallback: false,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    version: &'static str,
    demo: bool,
    elevated: bool,
    backend: &'static str,
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> AppInfo {
    let b = state.backend();
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        demo: state.demo,
        elevated: b.is_elevated(),
        backend: b.name(),
    }
}

/// Error payload for the frontend: a code it can translate plus details.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CmdError {
    code: String,
    detail: String,
}

impl CmdError {
    fn new(code: &str, detail: impl ToString) -> Self {
        CmdError {
            code: code.into(),
            detail: detail.to_string(),
        }
    }
}

impl From<dirtydisk_win::BackendError> for CmdError {
    fn from(e: dirtydisk_win::BackendError) -> Self {
        let code = match e {
            dirtydisk_win::BackendError::NotElevated => "notElevated",
            dirtydisk_win::BackendError::NotFound(_) => "notFound",
            dirtydisk_win::BackendError::Unsupported(_) => "unsupported",
            _ => "backend",
        };
        CmdError::new(code, e)
    }
}

fn open_history(demo: bool) -> Option<HistoryStore> {
    if demo {
        return HistoryStore::in_memory().ok();
    }
    let path = settings::data_dir()?.join("history.db");
    HistoryStore::open(&path).ok()
}

/// Fills the demo history with 30 invented days the first time.
fn seed_demo(h: &mut HistoryStore, report: &ScanReport, now: i64) {
    for d in report.drives.iter().filter(|d| !d.smart_unavailable()) {
        if h.last_snapshot(&d.identity).ok().flatten().is_some() {
            continue;
        }
        let _ = h.ensure_drive(&d.identity, &d.model, now);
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
    }
}

/// Reads all drives on a worker thread so the UI never blocks.
/// `day_start` is local midnight in Unix seconds, for "max today".
#[tauri::command]
async fn scan(app: tauri::AppHandle, day_start: Option<i64>) -> Result<ScanReport, CmdError> {
    let state = app.state::<AppState>();
    let backend = state.backend();
    let demo = state.demo;
    let raw = tauri::async_runtime::spawn_blocking(move || backend.scan())
        .await
        .map_err(|e| CmdError::new("internal", e))??;
    let mut report = analyze_scan(&raw, demo);
    apply_history(&state, &mut report, day_start);
    if let Ok(mut last) = state.last_raw.lock() {
        *last = Some(raw);
    }
    Ok(report)
}

/// History of one drive since `since` (Unix seconds), oldest first.
#[tauri::command]
fn history(state: State<'_, AppState>, identity: String, since: i64) -> Vec<Snapshot> {
    state
        .history
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|h| h.series(&identity, since).ok()))
        .unwrap_or_default()
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().map(|s| s.clone()).unwrap_or_default()
}

#[tauri::command]
fn set_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, CmdError> {
    let s = settings.sanitized();
    let old = state.settings.lock().map(|o| o.clone()).unwrap_or_default();
    if !state.demo && options(&old) != options(&s) {
        if let Ok(mut b) = state.backend.write() {
            *b = Arc::from(create_backend(false, options(&s)));
        }
    }
    settings::save(&s).map_err(|e| CmdError::new("io", e))?;
    if let Ok(mut cur) = state.settings.lock() {
        *cur = s.clone();
    }
    Ok(s)
}

/// Lets the user save all raw device answers as JSON (for bug reports and
/// test fixtures). Returns the chosen path, or `None` if cancelled.
#[tauri::command]
async fn export_raw(app: tauri::AppHandle, mask: bool) -> Result<Option<String>, CmdError> {
    let state = app.state::<AppState>();
    let existing = state.last_raw.lock().ok().and_then(|l| l.clone());
    let backend = state.backend();
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut raw = match existing {
            Some(r) => r,
            None => backend.scan()?,
        };
        if mask {
            mask_raw_scan(&mut raw);
        }
        let json = serde_json::to_string_pretty(&raw).map_err(|e| CmdError::new("internal", e))?;
        let name = format!("dirtydisk-raw-{}.json", units::file_stamp(raw.created));
        let Some(path) = app2
            .dialog()
            .file()
            .set_file_name(&name)
            .add_filter("JSON", &["json"])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|e| CmdError::new("io", e))?;
        std::fs::write(&path, json).map_err(|e| CmdError::new("io", e))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
}

pub fn run() {
    let demo = std::env::args().any(|a| a == "--demo");
    let settings = settings::load();
    let backend: Arc<dyn DiskBackend> = Arc::from(create_backend(demo, options(&settings)));
    let state = AppState {
        demo,
        backend: RwLock::new(backend),
        settings: Mutex::new(settings),
        last_raw: Mutex::new(None),
        history: Mutex::new(open_history(demo)),
    };
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            app_info,
            scan,
            get_settings,
            set_settings,
            export_raw,
            history
        ])
        .run(tauri::generate_context!())
        .expect("error while running DirtyDisk");
}
