//! History snapshots and the trend notes derived from them.

use crate::model::{DriveReport, Health, Reason};
use serde::{Deserialize, Serialize};

/// One point in a drive's history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Unix seconds.
    pub ts: i64,
    pub health: Health,
    pub percent: Option<u8>,
    pub temperature: Option<i32>,
    pub wear: Option<u32>,
    pub reallocated: Option<u64>,
    pub pending: Option<u64>,
    pub uncorrectable: Option<u64>,
    pub media_errors: Option<u64>,
    pub bytes_written: Option<u64>,
    pub power_on_hours: Option<u64>,
}

impl Snapshot {
    pub fn from_report(d: &DriveReport, ts: i64) -> Snapshot {
        let uncorrectable = match &d.smart {
            crate::model::SmartState::Available { rows, .. } => rows
                .iter()
                .find(|r| r.id == Some(198) && r.key.starts_with("ata."))
                .and_then(|r| match r.value {
                    Some(crate::model::Value::Count(n)) => Some(n),
                    _ => None,
                }),
            _ => None,
        };
        Snapshot {
            ts,
            health: d.assessment.health,
            percent: d.assessment.percent,
            temperature: d.summary.temperature_c,
            wear: d.summary.wear_used,
            reallocated: d.summary.reallocated,
            pending: d.summary.pending,
            uncorrectable,
            media_errors: d.summary.media_errors,
            bytes_written: d.summary.bytes_written,
            power_on_hours: d.summary.power_on_hours,
        }
    }

    /// Values whose change forces a new snapshot. Temperature, written bytes
    /// and hours change all the time and are sampled at most hourly instead.
    pub fn change_key(&self) -> String {
        format!(
            "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
            self.health,
            self.percent,
            self.wear,
            self.reallocated,
            self.pending,
            self.uncorrectable,
            self.media_errors
        )
    }
}

/// Minimum gap between snapshots when nothing important changed.
pub const SNAPSHOT_INTERVAL: i64 = 3600;

/// Decides whether a new snapshot should be stored.
pub fn should_record(last: Option<&Snapshot>, new: &Snapshot) -> bool {
    match last {
        None => true,
        Some(l) => l.change_key() != new.change_key() || new.ts - l.ts >= SNAPSHOT_INTERVAL,
    }
}

/// Trend notes: what got worse since about a day ago.
///
/// The baseline is the newest snapshot that is at least 24 h older than the
/// latest one; if the history is shorter, the oldest snapshot at least one
/// hour old is used and the note says "in N hours" instead of "since yesterday".
pub fn trends(series: &[Snapshot]) -> Vec<Reason> {
    let Some(latest) = series.iter().max_by_key(|s| s.ts) else {
        return Vec::new();
    };
    let day_ago = series
        .iter()
        .filter(|s| latest.ts - s.ts >= 86_400)
        .max_by_key(|s| s.ts);
    let base = day_ago.or_else(|| {
        series
            .iter()
            .filter(|s| latest.ts - s.ts >= 3_600)
            .min_by_key(|s| s.ts)
    });
    let Some(base) = base else {
        return Vec::new();
    };
    let hours = (latest.ts - base.ts) / 3600;
    let mut out = Vec::new();
    let mut push = |key: &str, now: Option<u64>, then: Option<u64>, sev: Health| {
        if let (Some(n), Some(t)) = (now, then) {
            if n > t {
                let mut r = Reason::new(key, sev).with("delta", n - t);
                r = if day_ago.is_some() {
                    r.with("since", "day")
                } else {
                    r.with("since", "hours").with("hours", hours)
                };
                out.push(r);
            }
        }
    };
    push(
        "trend_pending",
        latest.pending,
        base.pending,
        Health::Caution,
    );
    push(
        "trend_reallocated",
        latest.reallocated,
        base.reallocated,
        Health::Caution,
    );
    push(
        "trend_uncorrectable",
        latest.uncorrectable,
        base.uncorrectable,
        Health::Caution,
    );
    push(
        "trend_media_errors",
        latest.media_errors,
        base.media_errors,
        Health::Caution,
    );
    push(
        "trend_wear",
        latest.wear.map(u64::from),
        base.wear.map(u64::from),
        Health::Good,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(ts: i64, pending: u64, wear: u32) -> Snapshot {
        Snapshot {
            ts,
            health: Health::Good,
            percent: None,
            temperature: Some(40),
            wear: Some(wear),
            reallocated: Some(0),
            pending: Some(pending),
            uncorrectable: None,
            media_errors: None,
            bytes_written: Some(ts as u64),
            power_on_hours: None,
        }
    }

    #[test]
    fn record_policy() {
        let a = snap(0, 0, 1);
        assert!(should_record(None, &a));
        assert!(
            !should_record(Some(&a), &snap(600, 0, 1)),
            "temperature/bytes only"
        );
        assert!(should_record(Some(&a), &snap(600, 1, 1)), "pending changed");
        assert!(should_record(Some(&a), &snap(3600, 0, 1)), "hourly");
    }

    #[test]
    fn trend_since_yesterday() {
        let s = vec![
            snap(0, 0, 1),
            snap(50_000, 1, 1),
            snap(90_000, 1, 1),
            snap(100_000, 4, 2),
        ];
        let t = trends(&s);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0].key, "trend_pending");
        assert_eq!(t[0].params["delta"], 4);
        assert_eq!(t[0].params["since"], "day");
        assert_eq!(t[1].key, "trend_wear");
    }

    #[test]
    fn trend_short_history() {
        let s = vec![snap(0, 0, 1), snap(7_200, 2, 1)];
        let t = trends(&s);
        assert_eq!(t[0].params["since"], "hours");
        assert_eq!(t[0].params["hours"], 2);
        assert!(trends(&[snap(0, 0, 1), snap(60, 5, 1)]).is_empty());
        assert!(trends(&[]).is_empty());
    }
}
