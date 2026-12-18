//! The DirtyDisk desktop app.

mod autostart;
mod monitor;
mod optimize;
mod schedule;
mod settings;
mod strings;
mod tray;
mod update;

use dirtydisk_core::benchmark::BenchResult;
use dirtydisk_core::history::HistoryStore;
use dirtydisk_core::mask::mask_raw_scan;
use dirtydisk_core::model::{DriveReport, Health, RawScan, ScanReport};
use dirtydisk_core::notify::Watch;
use dirtydisk_core::trend::Snapshot;
use dirtydisk_core::{analyze, units};
use dirtydisk_win::{create_backend, BackendOptions, DiskBackend, SelfTestKind};
use serde::Serialize;
use settings::Settings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use tauri::{Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::DialogExt;

pub(crate) struct AppState {
    demo: bool,
    backend: RwLock<Arc<dyn DiskBackend>>,
    settings: Mutex<Settings>,
    last_raw: Mutex<Option<RawScan>>,
    history: Mutex<Option<HistoryStore>>,
    /// Serialises scans from the window and the monitor.
    scan_lock: Mutex<()>,
    /// Unix time of the last finished scan.
    last_scan: AtomicI64,
    /// Local midnight as last reported by the window.
    day_start: AtomicI64,
    /// Per drive identity: what the notifications compare against.
    watches: Mutex<HashMap<String, Watch>>,
    strings: RwLock<HashMap<String, String>>,
    tray_health: Mutex<Health>,
    monitor_tx: Mutex<mpsc::Sender<()>>,
    demo_autostart: AtomicBool,
    /// The release found by the last update check, ready to install.
    pending_update: Mutex<Option<tauri_plugin_updater::Update>>,
    /// A read test is running (only one at a time).
    bench_running: AtomicBool,
    /// Set to stop the running read test.
    bench_cancel: Arc<AtomicBool>,
    /// When the planned self-tests last ran.
    schedule_runs: Mutex<schedule::Runs>,
    /// The running volume analysis or optimization (one at a time).
    volume_job: Mutex<Option<optimize::Job>>,
    /// Set to stop it.
    volume_cancel: Arc<AtomicBool>,
    /// Last analysis per volume letter in this session.
    analyses: Mutex<HashMap<String, dirtydisk_core::optimize::Analysis>>,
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
pub(crate) struct CmdError {
    code: String,
    detail: String,
}

impl CmdError {
    pub(crate) fn new(code: &str, detail: impl ToString) -> Self {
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
            dirtydisk_win::BackendError::Busy(_) => "busy",
            dirtydisk_win::BackendError::Cancelled => "cancelled",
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

/// Reads all drives on a worker thread so the UI never blocks.
/// `day_start` is local midnight in Unix seconds, for "max today".
#[tauri::command]
async fn scan(app: tauri::AppHandle, day_start: Option<i64>) -> Result<ScanReport, CmdError> {
    tauri::async_runtime::spawn_blocking(move || monitor::run_scan(&app, day_start))
        .await
        .map_err(|e| CmdError::new("internal", e))?
}

/// Reads one drive again, for the self-test progress.
#[tauri::command]
async fn read_drive(app: tauri::AppHandle, disk_number: u32) -> Result<DriveReport, CmdError> {
    let backend = app.state::<AppState>().backend();
    let raw = tauri::async_runtime::spawn_blocking(move || backend.read_drive(disk_number))
        .await
        .map_err(|e| CmdError::new("internal", e))??;
    Ok(analyze(&raw))
}

fn test_kind(kind: &str) -> Result<SelfTestKind, CmdError> {
    match kind {
        "short" => Ok(SelfTestKind::Short),
        "extended" => Ok(SelfTestKind::Extended),
        _ => Err(CmdError::new("invalid", kind)),
    }
}

/// Starts a self-test. The only command that asks a drive to do something
/// other than report data, and only ever after the user clicked for it
/// (or set a plan for it in the settings, see `schedule`).
#[tauri::command]
async fn self_test_start(
    app: tauri::AppHandle,
    disk_number: u32,
    kind: String,
) -> Result<(), CmdError> {
    let kind = test_kind(&kind)?;
    let backend = app.state::<AppState>().backend();
    tauri::async_runtime::spawn_blocking(move || backend.start_self_test(disk_number, kind))
        .await
        .map_err(|e| CmdError::new("internal", e))?
        .map_err(CmdError::from)
}

#[tauri::command]
async fn self_test_abort(app: tauri::AppHandle, disk_number: u32) -> Result<(), CmdError> {
    let backend = app.state::<AppState>().backend();
    tauri::async_runtime::spawn_blocking(move || backend.abort_self_test(disk_number))
        .await
        .map_err(|e| CmdError::new("internal", e))?
        .map_err(CmdError::from)
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct BenchProgressEvent {
    disk_number: u32,
    #[serde(flatten)]
    progress: dirtydisk_core::benchmark::Progress,
}

/// Clears the running flag when the read test ends, however it ends.
struct BenchGuard<'a>(&'a AtomicBool);

impl Drop for BenchGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Runs the read speed test on one drive and stores the result in the
/// history. Reads only; only ever after the user clicked for it.
#[tauri::command]
async fn benchmark_run(
    app: tauri::AppHandle,
    disk_number: u32,
    identity: String,
    model: String,
) -> Result<BenchResult, CmdError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        if state.volume_job.lock().is_ok_and(|j| j.is_some()) {
            return Err(CmdError::new("busy", "volume"));
        }
        if state.bench_running.swap(true, Ordering::SeqCst) {
            return Err(CmdError::new("busy", "benchmark"));
        }
        let _guard = BenchGuard(&state.bench_running);
        state.bench_cancel.store(false, Ordering::SeqCst);
        let backend = state.backend();
        let cancel = state.bench_cancel.clone();
        let mut last = None;
        let result = backend.read_benchmark(disk_number, &cancel, &mut |p| {
            if last != Some(p) {
                last = Some(p);
                let _ = app.emit(
                    "benchmark-progress",
                    BenchProgressEvent {
                        disk_number,
                        progress: p,
                    },
                );
            }
        })?;
        if let Ok(guard) = state.history.lock() {
            if let Some(h) = guard.as_ref() {
                h.add_benchmark(&identity, &model, &result)
                    .map_err(|e| CmdError::new("io", e))?;
            }
        }
        Ok(result)
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
}

#[tauri::command]
fn benchmark_cancel(state: State<'_, AppState>) {
    state.bench_cancel.store(true, Ordering::SeqCst);
}

/// All read tests of a drive, oldest first.
#[tauri::command]
fn benchmarks(state: State<'_, AppState>, identity: String) -> Vec<BenchResult> {
    state
        .history
        .lock()
        .ok()
        .and_then(|g| g.as_ref().and_then(|h| h.benchmarks(&identity).ok()))
        .unwrap_or_default()
}

/// Translated texts for the tray and notifications, sent by the window.
#[tauri::command]
fn set_native_strings(app: tauri::AppHandle, strings: HashMap<String, String>) {
    if let Ok(mut s) = app.state::<AppState>().strings.write() {
        *s = strings;
    }
    tray::relabel(&app);
}

/// Endurance rating in TB written, entered by the user for one drive.
#[tauri::command]
fn set_tbw(
    state: State<'_, AppState>,
    identity: String,
    tbw_tb: Option<f64>,
) -> Result<(), CmdError> {
    let tbw = tbw_tb.filter(|t| t.is_finite() && *t > 0.0 && *t < 1e6);
    let guard = state
        .history
        .lock()
        .map_err(|e| CmdError::new("internal", e))?;
    let h = guard
        .as_ref()
        .ok_or_else(|| CmdError::new("noHistory", ""))?;
    h.set_tbw(&identity, tbw)
        .map_err(|e| CmdError::new("io", e))
}

/// Saves a report the window built (HTML, JSON or text) where the user
/// chooses. Returns the path, or `None` if cancelled.
#[tauri::command]
async fn save_report(
    app: tauri::AppHandle,
    file_name: String,
    content: String,
) -> Result<Option<String>, CmdError> {
    let ext = match file_name.rsplit('.').next() {
        Some("html") => ("HTML", "html"),
        Some("json") => ("JSON", "json"),
        _ => ("Text", "txt"),
    };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = app
            .dialog()
            .file()
            .set_file_name(&file_name)
            .add_filter(ext.0, &[ext.1])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = path.into_path().map_err(|e| CmdError::new("io", e))?;
        std::fs::write(&path, content).map_err(|e| CmdError::new("io", e))?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
}

#[tauri::command]
fn get_autostart(state: State<'_, AppState>) -> bool {
    if state.demo {
        return state.demo_autostart.load(Ordering::Relaxed);
    }
    autostart::is_enabled()
}

#[tauri::command]
async fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<bool, CmdError> {
    let state = app.state::<AppState>();
    if state.demo {
        state.demo_autostart.store(enabled, Ordering::Relaxed);
        return Ok(enabled);
    }
    tauri::async_runtime::spawn_blocking(move || {
        autostart::set(enabled).map_err(|e| CmdError::new("autostart", e))?;
        Ok(autostart::is_enabled())
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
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
    if let Ok(mut runs) = state.schedule_runs.lock() {
        let before = runs.clone();
        schedule::rearm(
            &old.short_test,
            &old.extended_test,
            &s.short_test,
            &s.extended_test,
            &mut runs,
            dirtydisk_win::local_time(),
        );
        if *runs != before {
            schedule::save_runs(state.demo, &runs);
        }
    }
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

/// Looks for a newer release. `None` means up to date.
#[tauri::command]
async fn check_update(app: tauri::AppHandle) -> Result<Option<update::UpdateInfo>, CmdError> {
    update::check(&app).await
}

/// Downloads, verifies and runs the installer of the release found last.
#[tauri::command]
async fn install_update(app: tauri::AppHandle) -> Result<(), CmdError> {
    update::install(&app).await
}

#[tauri::command]
fn open_release_page() -> Result<(), CmdError> {
    update::open_release_page()
}

pub fn run() {
    let demo = std::env::args().any(|a| a == "--demo");
    let minimized = std::env::args().any(|a| a == "--minimized");
    let settings = settings::load();
    let backend: Arc<dyn DiskBackend> = Arc::from(create_backend(demo, options(&settings)));
    let (tx, rx) = mpsc::channel();
    let state = AppState {
        demo,
        backend: RwLock::new(backend),
        settings: Mutex::new(settings),
        last_raw: Mutex::new(None),
        history: Mutex::new(open_history(demo)),
        scan_lock: Mutex::new(()),
        last_scan: AtomicI64::new(0),
        day_start: AtomicI64::new(0),
        watches: Mutex::new(HashMap::new()),
        strings: RwLock::new(HashMap::new()),
        tray_health: Mutex::new(Health::Unknown),
        monitor_tx: Mutex::new(tx),
        demo_autostart: AtomicBool::new(false),
        pending_update: Mutex::new(None),
        bench_running: AtomicBool::new(false),
        bench_cancel: Arc::new(AtomicBool::new(false)),
        schedule_runs: Mutex::new(schedule::load_runs(demo)),
        volume_job: Mutex::new(None),
        volume_cancel: Arc::new(AtomicBool::new(false)),
        analyses: Mutex::new(HashMap::new()),
    };
    tauri::Builder::default()
        // A second start (autostart plus a click on the shortcut) only
        // brings the running window to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(state)
        .setup(move |app| {
            tray::create(app.handle())?;
            monitor::spawn(app.handle().clone(), rx);
            update::spawn(app.handle().clone());
            if !minimized {
                tray::show_window(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let to_tray = state
                    .settings
                    .lock()
                    .map(|s| s.close_to_tray)
                    .unwrap_or(false);
                if to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            scan,
            get_settings,
            set_settings,
            export_raw,
            history,
            read_drive,
            self_test_start,
            self_test_abort,
            set_native_strings,
            get_autostart,
            set_autostart,
            set_tbw,
            save_report,
            check_update,
            install_update,
            open_release_page,
            benchmark_run,
            benchmark_cancel,
            benchmarks,
            optimize::volumes,
            optimize::optimize_schedule,
            optimize::volume_job,
            optimize::volume_analysis,
            optimize::volume_cancel,
            optimize::volume_analyze,
            optimize::volume_optimize
        ])
        .run(tauri::generate_context!())
        .expect("error while running DirtyDisk");
}
