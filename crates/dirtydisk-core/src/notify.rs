//! Decides which desktop notifications a new scan deserves.
//!
//! The monitor keeps one [`Watch`] per drive and feeds it every scan. The
//! result is a list of [`Event`]s with translation keys; the app turns them
//! into text with strings the frontend provides.

use crate::model::{DriveReport, Health};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Minimum time between two temperature notifications for one drive.
pub const TEMP_COOLDOWN_SECS: i64 = 3 * 3600;

/// What the monitor remembers about a drive between scans.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Watch {
    pub health: Option<Health>,
    pub pending: Option<u64>,
    pub reallocated: Option<u64>,
    pub media_errors: Option<u64>,
    /// When the last temperature notification went out.
    pub last_temp_notice: Option<i64>,
    /// Whether the drive was above its limit at the last scan.
    pub was_hot: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    /// Translation key below `notify.` in the language files.
    pub key: String,
    pub params: BTreeMap<String, serde_json::Value>,
}

impl Event {
    fn new(key: &str, d: &DriveReport) -> Event {
        let mut params = BTreeMap::new();
        params.insert("model".into(), d.model.clone().into());
        let letters = if d.letters.is_empty() {
            format!("#{}", d.disk_number)
        } else {
            d.letters.join(" ")
        };
        params.insert("drive".into(), letters.into());
        Event {
            key: key.into(),
            params,
        }
    }

    fn with(mut self, k: &str, v: impl Into<serde_json::Value>) -> Event {
        self.params.insert(k.into(), v.into());
        self
    }
}

fn increase(old: Option<u64>, new: Option<u64>) -> Option<u64> {
    match (old, new) {
        (Some(o), Some(n)) if n > o => Some(n - o),
        _ => None,
    }
}

/// Compares a scan with what was seen before and updates `w`.
///
/// The first scan of a drive only sets the baseline: starting the app on a
/// drive that already has pending sectors should not pop up a notification
/// every time, the main window shows that.
pub fn check(w: &mut Watch, d: &DriveReport, now: i64) -> Vec<Event> {
    let mut out = Vec::new();
    let s = &d.summary;
    let first = w.health.is_none();
    let health = d.assessment.health;

    if !first {
        if let Some(old) = w.health {
            if health > old && health != Health::Unknown {
                out.push(Event::new("worse", d).with("status", health.key()));
            }
        }
        if let Some(n) = increase(w.pending, s.pending) {
            out.push(
                Event::new("pending", d)
                    .with("delta", n)
                    .with("total", s.pending),
            );
        }
        if let Some(n) = increase(w.reallocated, s.reallocated) {
            out.push(
                Event::new("reallocated", d)
                    .with("delta", n)
                    .with("total", s.reallocated),
            );
        }
        if let Some(n) = increase(w.media_errors, s.media_errors) {
            out.push(
                Event::new("mediaErrors", d)
                    .with("delta", n)
                    .with("total", s.media_errors),
            );
        }
    }

    // Temperature: notify when the drive crosses its limit, at most once per
    // cooldown, and also on the very first scan.
    let hot = d.assessment.temperature.is_some();
    if let Some(t) = &d.assessment.temperature {
        let cooled = w
            .last_temp_notice
            .is_none_or(|last| now - last >= TEMP_COOLDOWN_SECS);
        if !w.was_hot && cooled {
            out.push(
                Event::new("temperature", d)
                    .with("celsius", t.celsius)
                    .with("limit", t.limit),
            );
            w.last_temp_notice = Some(now);
        }
    }
    w.was_hot = hot;

    if health != Health::Unknown {
        w.health = Some(health);
    }
    w.pending = s.pending.or(w.pending);
    w.reallocated = s.reallocated.or(w.reallocated);
    w.media_errors = s.media_errors.or(w.media_errors);
    out
}

/// The worst status over all drives, for the tray icon.
pub fn worst(drives: &[DriveReport]) -> Health {
    drives
        .iter()
        .map(|d| d.assessment.health)
        .max()
        .unwrap_or(Health::Unknown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TempNotice;

    fn drive() -> DriveReport {
        let raw: crate::model::RawScan =
            serde_json::from_str(include_str!("../../../fixtures/synthetic-demo.json")).unwrap();
        crate::analyze(&raw.drives[0])
    }

    #[test]
    fn first_scan_is_baseline() {
        let mut w = Watch::default();
        let mut d = drive();
        d.summary.pending = Some(3);
        assert!(check(&mut w, &d, 0).is_empty());
        assert_eq!(w.pending, Some(3));
    }

    #[test]
    fn new_sectors_and_worse_status() {
        let mut w = Watch::default();
        let mut d = drive();
        d.assessment.health = Health::Good;
        d.summary.pending = Some(0);
        check(&mut w, &d, 0);
        d.assessment.health = Health::Caution;
        d.summary.pending = Some(2);
        let e = check(&mut w, &d, 60);
        let keys: Vec<_> = e.iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, ["worse", "pending"]);
        assert_eq!(e[1].params["delta"], 2);
        // Same values again: nothing new.
        assert!(check(&mut w, &d, 120).is_empty());
        // Getting better is not news.
        d.assessment.health = Health::Good;
        assert!(check(&mut w, &d, 180).is_empty());
    }

    #[test]
    fn temperature_cooldown() {
        let mut w = Watch::default();
        let mut d = drive();
        d.assessment.temperature = Some(TempNotice {
            celsius: 72,
            limit: 70,
        });
        assert_eq!(check(&mut w, &d, 0).len(), 1, "hot on first scan");
        assert!(check(&mut w, &d, 600).is_empty(), "still hot");
        d.assessment.temperature = None;
        assert!(check(&mut w, &d, 1200).is_empty());
        d.assessment.temperature = Some(TempNotice {
            celsius: 71,
            limit: 70,
        });
        assert!(check(&mut w, &d, 1800).is_empty(), "within cooldown");
        d.assessment.temperature = None;
        check(&mut w, &d, 2000);
        d.assessment.temperature = Some(TempNotice {
            celsius: 71,
            limit: 70,
        });
        assert_eq!(check(&mut w, &d, TEMP_COOLDOWN_SECS + 10).len(), 1);
    }

    #[test]
    fn worst_status() {
        let mut a = drive();
        let mut b = drive();
        a.assessment.health = Health::Good;
        b.assessment.health = Health::Bad;
        assert_eq!(worst(&[a, b]), Health::Bad);
        assert_eq!(worst(&[]), Health::Unknown);
    }
}
