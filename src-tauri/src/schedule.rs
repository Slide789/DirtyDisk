//! Self-tests on a schedule the user sets. Off by default: nothing runs
//! until the user picks a day and time in the settings.
//!
//! Times are local wall-clock times, counted here as "local minutes":
//! minutes since 1970-01-01 00:00 local time. A plan is due when its most
//! recent planned time lies after the last run. A PC that was off at that
//! time catches up once at the next check, never more than once.

use crate::{strings, AppState};
use dirtydisk_core::units::days_from_civil;
use dirtydisk_win::{local_time, LocalTime, SelfTestKind};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Event the window listens to, so it can follow the tests it did not start.
pub const STARTED_EVENT: &str = "scheduled-selftest";

/// When one kind of self-test runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TestPlan {
    /// `off`, `daily`, `weekly` or `monthly`.
    pub every: String,
    /// For `weekly`: 0 = Monday to 6 = Sunday.
    pub weekday: u32,
    /// For `monthly`: day of the month, 1 to 28 (every month has those).
    pub day: u32,
    /// Hour of the day, local time.
    pub hour: u32,
    /// Minute of the hour, local time.
    pub minute: u32,
}

impl Default for TestPlan {
    fn default() -> Self {
        TestPlan {
            every: "off".into(),
            weekday: 6,
            day: 1,
            hour: 12,
            minute: 0,
        }
    }
}

impl TestPlan {
    pub fn sanitized(mut self) -> Self {
        if !matches!(self.every.as_str(), "off" | "daily" | "weekly" | "monthly") {
            self.every = "off".into();
        }
        self.weekday = self.weekday.min(6);
        self.day = self.day.clamp(1, 28);
        self.hour = self.hour.min(23);
        self.minute = self.minute.min(59);
        self
    }

    pub fn is_on(&self) -> bool {
        self.every != "off"
    }

    /// The most recent planned time at or before `now`, in local minutes.
    pub fn last_occurrence(&self, now: LocalTime) -> Option<i64> {
        let today = days_from_civil(i64::from(now.year), now.month, now.day);
        let now_min = stamp(now);
        let at = |days: i64| days * 1440 + i64::from(self.hour) * 60 + i64::from(self.minute);
        let occ = match self.every.as_str() {
            "daily" => {
                let t = at(today);
                if t > now_min {
                    t - 1440
                } else {
                    t
                }
            }
            "weekly" => {
                // 1970-01-01 was a Thursday (3 when Monday is 0).
                let weekday = (today + 3).rem_euclid(7);
                let back = (weekday - i64::from(self.weekday)).rem_euclid(7);
                let t = at(today - back);
                if t > now_min {
                    t - 7 * 1440
                } else {
                    t
                }
            }
            "monthly" => {
                let t = at(days_from_civil(i64::from(now.year), now.month, self.day));
                if t <= now_min {
                    t
                } else {
                    let (y, m) = if now.month == 1 {
                        (now.year - 1, 12)
                    } else {
                        (now.year, now.month - 1)
                    };
                    at(days_from_civil(i64::from(y), m, self.day))
                }
            }
            _ => return None,
        };
        Some(occ)
    }
}

/// Local minutes since 1970-01-01 00:00.
pub fn stamp(t: LocalTime) -> i64 {
    days_from_civil(i64::from(t.year), t.month, t.day) * 1440
        + i64::from(t.hour) * 60
        + i64::from(t.minute)
}

/// When each plan last ran (or was switched on), in local minutes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Runs {
    pub short: Option<i64>,
    pub extended: Option<i64>,
}

impl Runs {
    fn slot(&mut self, kind: SelfTestKind) -> &mut Option<i64> {
        match kind {
            SelfTestKind::Short => &mut self.short,
            SelfTestKind::Extended => &mut self.extended,
        }
    }
}

/// Which test is due now, if any. A plan seen for the first time only
/// starts counting from now, so switching one on never fires at once.
/// When both are due, the extended test runs: it covers the short one.
pub fn due(
    short: &TestPlan,
    extended: &TestPlan,
    runs: &mut Runs,
    now: LocalTime,
) -> Option<SelfTestKind> {
    let now_min = stamp(now);
    let mut found = None;
    for (kind, plan) in [
        (SelfTestKind::Extended, extended),
        (SelfTestKind::Short, short),
    ] {
        let slot = runs.slot(kind);
        if !plan.is_on() {
            *slot = None;
            continue;
        }
        let Some(last) = *slot else {
            *slot = Some(now_min);
            continue;
        };
        if plan.last_occurrence(now).is_some_and(|occ| occ > last) {
            *slot = Some(now_min);
            found.get_or_insert(kind);
        }
    }
    found
}

/// Called when the user saved new plans: a changed plan starts counting
/// from now, so a time set to just before now does not fire at once.
pub fn rearm(
    old_short: &TestPlan,
    old_ext: &TestPlan,
    short: &TestPlan,
    ext: &TestPlan,
    runs: &mut Runs,
    now: LocalTime,
) {
    let now_min = stamp(now);
    if old_short != short {
        runs.short = short.is_on().then_some(now_min);
    }
    if old_ext != ext {
        runs.extended = ext.is_on().then_some(now_min);
    }
}

fn runs_path() -> Option<PathBuf> {
    crate::settings::data_dir().map(|d| d.join("schedule.json"))
}

pub fn load_runs(demo: bool) -> Runs {
    if demo {
        return Runs::default();
    }
    runs_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_runs(demo: bool, runs: &Runs) {
    if demo {
        return;
    }
    let Some(path) = runs_path() else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string(runs) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StartedDrive {
    disk_number: u32,
    identity: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct StartedEvent {
    kind: &'static str,
    drives: Vec<StartedDrive>,
}

/// Checks the plans and starts a due test on every drive that supports
/// it, is idle and was not left out. Blocking: runs on the monitor thread.
pub fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let Ok(settings) = state.settings.lock().map(|s| s.clone()) else {
        return;
    };
    if !settings.short_test.is_on() && !settings.extended_test.is_on() {
        if let Ok(mut runs) = state.schedule_runs.lock() {
            if *runs != Runs::default() {
                *runs = Runs::default();
                save_runs(state.demo, &runs);
            }
        }
        return;
    }
    let kind = {
        let Ok(mut runs) = state.schedule_runs.lock() else {
            return;
        };
        let before = runs.clone();
        let kind = due(
            &settings.short_test,
            &settings.extended_test,
            &mut runs,
            local_time(),
        );
        if *runs != before {
            // Saved before the test starts: a failure must not retry every 20 s.
            save_runs(state.demo, &runs);
        }
        kind
    };
    let Some(kind) = kind else { return };
    // A read test holds the disk; skip this round rather than disturb it.
    if state
        .bench_running
        .load(std::sync::atomic::Ordering::SeqCst)
    {
        return;
    }
    let Ok(report) = crate::monitor::run_scan(app, None) else {
        return;
    };
    let _ = app.emit(crate::monitor::REPORT_EVENT, &report);
    let backend = state.backend();
    let mut started = Vec::new();
    let mut models = Vec::new();
    for d in &report.drives {
        let st = &d.self_test;
        if !st.supported
            || st.running.is_some()
            || st.busy
            || settings.self_test_skip.contains(&d.identity)
        {
            continue;
        }
        if backend.start_self_test(d.disk_number, kind).is_ok() {
            started.push(StartedDrive {
                disk_number: d.disk_number,
                identity: d.identity.clone(),
            });
            models.push(d.model.clone());
        }
    }
    if started.is_empty() {
        return;
    }
    let kind_name = match kind {
        SelfTestKind::Short => "short",
        SelfTestKind::Extended => "extended",
    };
    let _ = app.emit(
        STARTED_EVENT,
        &StartedEvent {
            kind: kind_name,
            drives: started,
        },
    );
    if settings.notifications {
        let params = [("drives", models.join(", "))];
        let title = strings::get(app, &format!("notify.scheduled.{kind_name}.title"));
        let body = strings::format(
            &strings::get(app, &format!("notify.scheduled.{kind_name}.body")),
            &params,
        );
        let _ = app.notification().builder().title(title).body(body).show();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> LocalTime {
        LocalTime {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    fn plan(every: &str, weekday: u32, day: u32, hour: u32) -> TestPlan {
        TestPlan {
            every: every.into(),
            weekday,
            day,
            hour,
            minute: 0,
        }
    }

    #[test]
    fn weekly_occurrence() {
        // 2026-12-17 is a Thursday; Sunday 12:00 before it is 2026-12-13.
        let p = plan("weekly", 6, 1, 12);
        let occ = p.last_occurrence(at(2026, 12, 17, 9, 0)).unwrap();
        assert_eq!(occ, stamp(at(2026, 12, 13, 12, 0)));
        // On Sunday itself: before noon it is last week's, from noon on today's.
        assert_eq!(
            p.last_occurrence(at(2026, 12, 20, 11, 59)).unwrap(),
            stamp(at(2026, 12, 13, 12, 0))
        );
        assert_eq!(
            p.last_occurrence(at(2026, 12, 20, 12, 0)).unwrap(),
            stamp(at(2026, 12, 20, 12, 0))
        );
        // Thursday is 3.
        let thu = plan("weekly", 3, 1, 8);
        assert_eq!(
            thu.last_occurrence(at(2026, 12, 17, 9, 0)).unwrap(),
            stamp(at(2026, 12, 17, 8, 0))
        );
    }

    #[test]
    fn monthly_and_daily_occurrence() {
        let m = plan("monthly", 0, 1, 12);
        assert_eq!(
            m.last_occurrence(at(2026, 12, 17, 9, 0)).unwrap(),
            stamp(at(2026, 12, 1, 12, 0))
        );
        assert_eq!(
            m.last_occurrence(at(2027, 1, 1, 11, 0)).unwrap(),
            stamp(at(2026, 12, 1, 12, 0))
        );
        let d = plan("daily", 0, 1, 20);
        assert_eq!(
            d.last_occurrence(at(2026, 3, 1, 9, 0)).unwrap(),
            stamp(at(2026, 2, 28, 20, 0))
        );
        assert!(plan("off", 0, 1, 0)
            .last_occurrence(at(2026, 1, 1, 0, 0))
            .is_none());
    }

    #[test]
    fn off_by_default_and_never_fires_on_switch_on() {
        let off = TestPlan::default();
        assert!(!off.is_on());
        let mut runs = Runs::default();
        assert_eq!(due(&off, &off, &mut runs, at(2026, 12, 20, 13, 0)), None);
        assert_eq!(runs, Runs::default());
        // Switched on on a Sunday afternoon: counts from now, no instant run.
        let weekly = plan("weekly", 6, 1, 12);
        assert_eq!(due(&weekly, &off, &mut runs, at(2026, 12, 20, 13, 0)), None);
        assert_eq!(due(&weekly, &off, &mut runs, at(2026, 12, 21, 13, 0)), None);
        // Next Sunday at noon it fires, once.
        assert_eq!(
            due(&weekly, &off, &mut runs, at(2026, 12, 27, 12, 0)),
            Some(SelfTestKind::Short)
        );
        assert_eq!(due(&weekly, &off, &mut runs, at(2026, 12, 27, 12, 1)), None);
    }

    #[test]
    fn catches_up_once_after_the_pc_was_off() {
        let weekly = plan("weekly", 6, 1, 12);
        let off = TestPlan::default();
        let mut runs = Runs {
            short: Some(stamp(at(2026, 12, 13, 12, 0))),
            extended: None,
        };
        // PC off all Sunday the 20th, switched on Tuesday.
        assert_eq!(
            due(&weekly, &off, &mut runs, at(2026, 12, 22, 8, 0)),
            Some(SelfTestKind::Short)
        );
        assert_eq!(due(&weekly, &off, &mut runs, at(2026, 12, 23, 8, 0)), None);
    }

    #[test]
    fn extended_wins_when_both_are_due() {
        let short = plan("weekly", 6, 1, 12);
        let ext = plan("monthly", 0, 1, 12);
        let mut runs = Runs {
            short: Some(stamp(at(2026, 10, 30, 0, 0))),
            extended: Some(stamp(at(2026, 10, 30, 0, 0))),
        };
        // 2026-11-01 is a Sunday: both plans hit the same noon.
        assert_eq!(
            due(&short, &ext, &mut runs, at(2026, 11, 1, 12, 5)),
            Some(SelfTestKind::Extended)
        );
        assert_eq!(due(&short, &ext, &mut runs, at(2026, 11, 1, 12, 6)), None);
    }

    #[test]
    fn rearm_on_change_only() {
        let now = at(2026, 12, 17, 9, 0);
        let off = TestPlan::default();
        let weekly = plan("weekly", 6, 1, 12);
        let mut runs = Runs {
            short: Some(1),
            extended: None,
        };
        rearm(&weekly, &off, &weekly, &off, &mut runs, now);
        assert_eq!(runs.short, Some(1));
        let daily = plan("daily", 6, 1, 8);
        rearm(&weekly, &off, &daily, &off, &mut runs, now);
        assert_eq!(runs.short, Some(stamp(now)));
        rearm(&daily, &off, &off, &off, &mut runs, now);
        assert_eq!(runs.short, None);
    }

    #[test]
    fn sanitizes() {
        let p = plan("hourly", 9, 31, 25).sanitized();
        assert_eq!(p, plan("off", 6, 28, 23));
        let p = TestPlan {
            minute: 75,
            ..plan("daily", 0, 1, 9)
        }
        .sanitized();
        assert_eq!(p.minute, 59);
    }

    #[test]
    fn minutes_count() {
        // Daily at 15:15: at 15:10 the last run was yesterday, at 15:20 today.
        let p = TestPlan {
            minute: 15,
            ..plan("daily", 0, 1, 15)
        };
        let today = p.last_occurrence(at(2026, 12, 17, 15, 20)).unwrap();
        assert_eq!(today, stamp(at(2026, 12, 17, 15, 15)));
        let yesterday = p.last_occurrence(at(2026, 12, 17, 15, 10)).unwrap();
        assert_eq!(yesterday, stamp(at(2026, 12, 16, 15, 15)));
    }
}
