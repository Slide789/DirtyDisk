//! Update check against the GitHub releases.
//!
//! Every release carries `latest.json` and an installer signed with the
//! private key that only the release workflow knows. The app holds the
//! matching public key (tauri.conf.json, `plugins.updater.pubkey`) and
//! installs nothing whose signature does not match it.

use crate::{strings, AppState, CmdError};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

const RELEASES_URL: &str = "https://github.com/Slide789/DirtyDisk/releases/latest";
/// First automatic check after the start, so it never slows the first scan.
const FIRST_CHECK: Duration = Duration::from_secs(20);
const INTERVAL: Duration = Duration::from_secs(24 * 3600);

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    current: String,
    notes: Option<String>,
    /// A portable copy has no installer to update; the window offers the
    /// download page instead.
    portable: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    total: Option<u64>,
}

/// The installer puts `uninstall.exe` next to the program. A copy started
/// from anywhere else is the portable exe.
fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| !d.join("uninstall.exe").exists()))
        .unwrap_or(true)
}

/// Builds without a public key (local builds, forks) never look for updates.
fn configured(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

fn err(e: impl ToString) -> CmdError {
    CmdError::new("update", e)
}

/// Asks GitHub for the newest release. `None` means up to date.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, CmdError> {
    let state = app.state::<AppState>();
    if state.demo {
        return Ok(None);
    }
    if !configured(app) {
        return Err(CmdError::new("updateNotConfigured", ""));
    }
    let update = app.updater().map_err(err)?.check().await.map_err(err)?;
    let info = update.as_ref().map(|u| UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        portable: is_portable(),
    });
    if let Ok(mut p) = state.pending_update.lock() {
        *p = update;
    }
    Ok(info)
}

/// Downloads the signed installer, checks the signature and runs it. The
/// installer closes DirtyDisk and starts the new version.
pub async fn install(app: &AppHandle) -> Result<(), CmdError> {
    if is_portable() {
        return Err(CmdError::new("updatePortable", ""));
    }
    let pending = app
        .state::<AppState>()
        .pending_update
        .lock()
        .ok()
        .and_then(|p| p.clone());
    let update = match pending {
        Some(u) => u,
        None => {
            check(app).await?;
            app.state::<AppState>()
                .pending_update
                .lock()
                .ok()
                .and_then(|p| p.clone())
                .ok_or_else(|| CmdError::new("updateNone", ""))?
        }
    };
    let mut downloaded: u64 = 0;
    let app2 = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = app2.emit("update-progress", Progress { downloaded, total });
            },
            || {},
        )
        .await
        .map_err(err)
}

pub fn open_release_page() -> Result<(), CmdError> {
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("explorer.exe");
    #[cfg(not(windows))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(RELEASES_URL)
        .spawn()
        .map(|_| ())
        .map_err(|e| CmdError::new("io", e))
}

/// Checks once after the start and then daily, while the setting is on.
/// Tells the window and, once per version, shows a notification.
pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        let mut last: Option<Instant> = None;
        let mut announced: Option<String> = None;
        loop {
            let state = app.state::<AppState>();
            let (enabled, notify) = state
                .settings
                .lock()
                .map(|s| (s.update_check, s.notifications))
                .unwrap_or((false, false));
            let due = last.is_none_or(|t| t.elapsed() >= INTERVAL);
            if enabled && due && !state.demo && configured(&app) {
                last = Some(Instant::now());
                if let Ok(Some(info)) = tauri::async_runtime::block_on(check(&app)) {
                    let _ = app.emit("update", info.clone());
                    if notify && announced.as_deref() != Some(info.version.as_str()) {
                        let title = strings::format(
                            &strings::get(&app, "notify.update.title"),
                            &[("version", info.version.clone())],
                        );
                        let body = strings::get(&app, "notify.update.body");
                        let _ = app.notification().builder().title(title).body(body).show();
                    }
                    announced = Some(info.version);
                }
            }
            std::thread::sleep(Duration::from_secs(3600));
        }
    });
}
