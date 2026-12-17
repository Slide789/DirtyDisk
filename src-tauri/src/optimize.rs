//! The "Optimize" view: volumes, their analysis, and optimizing them with
//! Windows' own engine. Only one analysis or optimization runs at a time.

use crate::{strings, AppState, CmdError};
use dirtydisk_core::analyze;
use dirtydisk_core::model::{DriveReport, Health, Media};
use dirtydisk_core::optimize::{self, Action, Analysis, Phase, Policy, VolumeInfo, VolumeRun};
use dirtydisk_win::{normalize_letter, now_unix, BackendError};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// A volume as the window shows it.
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VolumeView {
    #[serde(flatten)]
    info: VolumeInfo,
    media: Media,
    health: Health,
    policy: Policy,
    /// Last analysis found in the history.
    last_analysis: Option<VolumeRun>,
    /// Last finished defrag or retrim.
    last_optimized: Option<VolumeRun>,
}

/// The running analysis or optimization.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub letter: String,
    /// `analyze` or an action key.
    pub kind: String,
    pub phase: Phase,
    pub percent: u8,
}

fn drives(state: &AppState) -> Vec<DriveReport> {
    state
        .last_raw
        .lock()
        .ok()
        .and_then(|r| r.clone())
        .map(|r| r.drives.iter().map(analyze).collect())
        .unwrap_or_default()
}

fn views(state: &AppState) -> Result<Vec<VolumeView>, CmdError> {
    let vols = state.backend().volumes()?;
    let drives = drives(state);
    let history = state.history.lock().ok();
    Ok(vols
        .into_iter()
        .map(|info| {
            let (media, health, policy) = optimize::volume_policy(&info, &drives);
            let runs = history
                .as_ref()
                .and_then(|h| h.as_ref())
                .and_then(|h| h.volume_runs(&info.serial, 50).ok())
                .unwrap_or_default();
            let last_analysis = runs
                .iter()
                .find(|r| r.kind == "analyze" && r.outcome == "ok")
                .cloned();
            let last_optimized = runs
                .iter()
                .find(|r| r.kind != "analyze" && r.outcome == "ok")
                .cloned();
            VolumeView {
                info,
                media,
                health,
                policy,
                last_analysis,
                last_optimized,
            }
        })
        .collect())
}

#[tauri::command]
pub async fn volumes(app: AppHandle) -> Result<Vec<VolumeView>, CmdError> {
    tauri::async_runtime::spawn_blocking(move || views(&app.state::<AppState>()))
        .await
        .map_err(|e| CmdError::new("internal", e))?
}

/// Whether Windows' own weekly optimization is on (`None`: unknown).
#[tauri::command]
pub async fn optimize_schedule(app: AppHandle) -> Option<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>()
            .backend()
            .windows_optimize_schedule()
    })
    .await
    .ok()
    .flatten()
}

/// The running job, so a reopened window can show it.
#[tauri::command]
pub fn volume_job(app: AppHandle) -> Option<Job> {
    app.state::<AppState>()
        .volume_job
        .lock()
        .ok()
        .and_then(|j| j.clone())
}

/// The last analysis of a volume in this session.
#[tauri::command]
pub fn volume_analysis(app: AppHandle, letter: String) -> Option<Analysis> {
    let letter = normalize_letter(&letter)?;
    app.state::<AppState>()
        .analyses
        .lock()
        .ok()
        .and_then(|a| a.get(&letter).cloned())
}

#[tauri::command]
pub fn volume_cancel(app: AppHandle) {
    app.state::<AppState>()
        .volume_cancel
        .store(true, Ordering::SeqCst);
}

/// Clears the job when it ends, however it ends.
struct JobGuard<'a>(&'a AppState);

impl Drop for JobGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut j) = self.0.volume_job.lock() {
            *j = None;
        }
    }
}

/// Claims the single job slot.
fn claim<'a>(state: &'a AppState, letter: &str, kind: &str) -> Result<JobGuard<'a>, CmdError> {
    if state.bench_running.load(Ordering::SeqCst) {
        return Err(CmdError::new("busy", "benchmark"));
    }
    let mut j = state
        .volume_job
        .lock()
        .map_err(|e| CmdError::new("internal", e))?;
    if j.is_some() {
        return Err(CmdError::new("busy", "volume"));
    }
    *j = Some(Job {
        letter: letter.into(),
        kind: kind.into(),
        phase: Phase::Analyze,
        percent: 0,
    });
    state.volume_cancel.store(false, Ordering::SeqCst);
    Ok(JobGuard(state))
}

fn report_progress(app: &AppHandle, state: &AppState, phase: Phase, percent: u8) {
    let job = state.volume_job.lock().ok().and_then(|mut j| {
        let job = j.as_mut()?;
        if job.phase == phase && job.percent == percent {
            return None;
        }
        job.phase = phase;
        job.percent = percent;
        Some(job.clone())
    });
    if let Some(job) = job {
        let _ = app.emit("volume-progress", job);
    }
}

fn record(state: &AppState, info: &VolumeInfo, run: &VolumeRun) {
    if let Ok(guard) = state.history.lock() {
        if let Some(h) = guard.as_ref() {
            let _ = h.add_volume_run(&info.serial, &info.letter, run);
        }
    }
}

fn outcome<T>(r: &Result<T, BackendError>) -> &'static str {
    match r {
        Ok(_) => "ok",
        Err(BackendError::Cancelled) => "cancelled",
        Err(_) => "failed",
    }
}

fn find_volume(state: &AppState, letter: &str) -> Result<VolumeView, CmdError> {
    views(state)?
        .into_iter()
        .find(|v| v.info.letter == letter)
        .ok_or_else(|| CmdError::new("notFound", letter))
}

/// Number of cells in the block map.
const MAP_CELLS: usize = 1600;

/// Analyses a volume. Reads only.
#[tauri::command]
pub async fn volume_analyze(app: AppHandle, letter: String) -> Result<Analysis, CmdError> {
    let letter = normalize_letter(&letter).ok_or_else(|| CmdError::new("invalid", &letter))?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let vol = find_volume(&state, &letter)?;
        if !vol.policy.analyze {
            return Err(CmdError::new(
                "blocked",
                vol.policy.blocked.as_deref().unwrap_or("analyze"),
            ));
        }
        let _guard = claim(&state, &letter, "analyze")?;
        let cancel = state.volume_cancel.clone();
        let started = Instant::now();
        let result = state
            .backend()
            .analyze_volume(&letter, MAP_CELLS, &cancel, &mut |p| {
                report_progress(&app, &state, Phase::Analyze, p)
            });
        record(
            &state,
            &vol.info,
            &VolumeRun {
                ts: now_unix(),
                kind: "analyze".into(),
                fragmented_percent: result.as_ref().ok().map(|a| a.fragmented_percent),
                seconds: started.elapsed().as_secs_f64(),
                outcome: outcome(&result).into(),
            },
        );
        let a = result?;
        if let Ok(mut m) = state.analyses.lock() {
            m.insert(letter.clone(), a.clone());
        }
        Ok(a)
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
}

fn parse_action(s: &str) -> Result<Action, CmdError> {
    match s {
        "defrag" => Ok(Action::Defrag),
        "defragConsolidate" => Ok(Action::DefragConsolidate),
        "retrim" => Ok(Action::Retrim),
        _ => Err(CmdError::new("invalid", s)),
    }
}

/// Lets Windows defragment or retrim a volume, if the safety rules allow
/// it. Only ever after the user clicked for it. `confirmed`: the user
/// ticked that they have a backup (needed for drives in caution).
#[tauri::command]
pub async fn volume_optimize(
    app: AppHandle,
    letter: String,
    action: String,
    confirmed: bool,
) -> Result<(), CmdError> {
    let letter = normalize_letter(&letter).ok_or_else(|| CmdError::new("invalid", &letter))?;
    let action = parse_action(&action)?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let vol = find_volume(&state, &letter)?;
        if !action.allowed(&vol.policy) {
            return Err(CmdError::new(
                "blocked",
                vol.policy.blocked.as_deref().unwrap_or(action.key()),
            ));
        }
        if vol.policy.needs_confirm.is_some() && !confirmed {
            return Err(CmdError::new("needsConfirm", "backup"));
        }
        if drives(&state).iter().any(|d| {
            vol.info.disk_numbers.contains(&d.disk_number) && d.self_test.running.is_some()
        }) {
            return Err(CmdError::new("busy", "self_test"));
        }
        let _guard = claim(&state, &letter, action.key())?;
        let cancel = state.volume_cancel.clone();
        let started = Instant::now();
        let result = state
            .backend()
            .optimize_volume(&letter, action, &cancel, &mut |p| {
                report_progress(&app, &state, p.phase, p.percent)
            });
        record(
            &state,
            &vol.info,
            &VolumeRun {
                ts: now_unix(),
                kind: action.key().into(),
                fragmented_percent: None,
                seconds: started.elapsed().as_secs_f64(),
                outcome: outcome(&result).into(),
            },
        );
        notify(&app, &state, &vol.info, &result);
        result.map_err(CmdError::from)
    })
    .await
    .map_err(|e| CmdError::new("internal", e))?
}

/// A long run is often left in the background: say when it is over.
fn notify(app: &AppHandle, state: &AppState, info: &VolumeInfo, r: &Result<(), BackendError>) {
    let on = state
        .settings
        .lock()
        .map(|s| s.notifications)
        .unwrap_or(true);
    let key = match r {
        Ok(()) => "done",
        Err(BackendError::Cancelled) => return,
        Err(_) => "failed",
    };
    if !on {
        return;
    }
    let p = [("volume", info.letter.clone())];
    let title = strings::format(
        &strings::get(app, &format!("notify.optimize.{key}.title")),
        &p,
    );
    let body = strings::format(
        &strings::get(app, &format!("notify.optimize.{key}.body")),
        &p,
    );
    let _ = app.notification().builder().title(title).body(body).show();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_actions() {
        assert_eq!(parse_action("retrim").ok(), Some(Action::Retrim));
        assert!(parse_action("format").is_err());
        for a in [Action::Defrag, Action::DefragConsolidate, Action::Retrim] {
            assert_eq!(parse_action(a.key()).ok(), Some(a));
        }
    }
}
