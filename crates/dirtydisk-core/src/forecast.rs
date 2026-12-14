//! SSD lifetime forecast from the history.
//!
//! Two estimates, both linear:
//! - wear: least-squares line through the reported wear (percent used)
//!   over time, extended to 100 %;
//! - TBW: the write rate (least squares over bytes written) against the
//!   endurance the user entered for the drive.
//!
//! Wear is reported in whole percent, so over a few weeks the slope is
//! coarse. The range takes that into account (one percent step either
//! way) as well as the scatter around the line (two standard errors). When
//! the lower end of the slope is zero, the latest date stays open.

use crate::trend::Snapshot;
use serde::{Deserialize, Serialize};

/// Minimum span of history before any forecast is made.
pub const MIN_DAYS: f64 = 7.0;
const DAY: f64 = 86_400.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Expected date (Unix seconds).
    pub expected: i64,
    /// Earliest plausible date.
    pub earliest: i64,
    /// Latest plausible date, `None` if the data allow any later date.
    pub latest: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "state"
)]
pub enum Forecast {
    /// Less history than [`MIN_DAYS`].
    TooLittleData { days: f64 },
    Ready {
        days: f64,
        /// Wear in percentage points per 30 days.
        wear_per_month: Option<f64>,
        /// Bytes written per day.
        writes_per_day: Option<f64>,
        /// When the wear reaches 100 %.
        wear_end: Option<Estimate>,
        /// When the bytes written reach the entered TBW.
        tbw_end: Option<Estimate>,
        tbw_tb: Option<f64>,
    },
}

/// Slope and its standard error from a least-squares fit.
fn fit(points: &[(f64, f64)]) -> Option<(f64, f64)> {
    let n = points.len() as f64;
    if points.len() < 3 {
        return None;
    }
    let mx = points.iter().map(|p| p.0).sum::<f64>() / n;
    let my = points.iter().map(|p| p.1).sum::<f64>() / n;
    let sxx: f64 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let sxy: f64 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let rss: f64 = points
        .iter()
        .map(|p| (p.1 - (intercept + slope * p.0)).powi(2))
        .sum();
    let se = (rss / (n - 2.0) / sxx).sqrt();
    Some((slope, se))
}

/// Days until `remaining` is used up at `rate` per day.
fn date(now: i64, remaining: f64, rate: f64) -> Option<i64> {
    if rate <= 0.0 || !rate.is_finite() {
        return None;
    }
    let days = (remaining / rate).min(365.0 * 200.0);
    Some(now + (days * DAY) as i64)
}

fn estimate(now: i64, remaining: f64, rate: f64, rate_lo: f64, rate_hi: f64) -> Option<Estimate> {
    let expected = date(now, remaining, rate)?;
    Some(Estimate {
        expected,
        earliest: date(now, remaining, rate_hi).unwrap_or(expected),
        latest: date(now, remaining, rate_lo),
    })
}

pub fn forecast(series: &[Snapshot], now: i64, tbw_tb: Option<f64>) -> Forecast {
    let first = series.iter().map(|s| s.ts).min();
    let last = series.iter().map(|s| s.ts).max();
    let days = match (first, last) {
        (Some(a), Some(b)) => (b - a) as f64 / DAY,
        _ => 0.0,
    };
    if days < MIN_DAYS {
        return Forecast::TooLittleData { days };
    }
    let t0 = first.unwrap_or(0);
    let x = |ts: i64| (ts - t0) as f64 / DAY;

    // Wear.
    let wear: Vec<(f64, f64)> = series
        .iter()
        .filter_map(|s| s.wear.map(|w| (x(s.ts), f64::from(w))))
        .collect();
    let mut wear_per_month = None;
    let mut wear_end = None;
    if let (Some((slope, se)), Some(first_w), Some(last_w)) =
        (fit(&wear), wear.first(), wear.last())
    {
        let span = (last_w.0 - first_w.0).max(1.0);
        let step = 1.0 / span;
        let lo = (slope - 2.0 * se).min(slope - step).max(0.0);
        let hi = (slope + 2.0 * se).max(slope + step);
        let current = last_w.1;
        wear_per_month = Some((slope * 30.0).max(0.0));
        if current < 100.0 {
            wear_end = estimate(now, 100.0 - current, slope, lo, hi);
        }
    }

    // Writes and TBW.
    let writes: Vec<(f64, f64)> = series
        .iter()
        .filter_map(|s| s.bytes_written.map(|b| (x(s.ts), b as f64)))
        .collect();
    let mut writes_per_day = None;
    let mut tbw_end = None;
    if let Some((slope, se)) = fit(&writes) {
        writes_per_day = Some(slope.max(0.0));
        if let (Some(tb), Some(last_b)) = (tbw_tb, writes.last()) {
            let remaining = tb * 1e12 - last_b.1;
            if remaining > 0.0 {
                tbw_end = estimate(
                    now,
                    remaining,
                    slope,
                    (slope - 2.0 * se).max(0.0),
                    slope + 2.0 * se,
                );
            }
        }
    }

    Forecast::Ready {
        days,
        wear_per_month,
        writes_per_day,
        wear_end,
        tbw_end,
        tbw_tb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Health;

    fn snap(day: f64, wear: Option<u32>, written: Option<u64>) -> Snapshot {
        Snapshot {
            ts: (day * DAY) as i64,
            health: Health::Good,
            percent: None,
            temperature: None,
            wear,
            reallocated: None,
            pending: None,
            uncorrectable: None,
            media_errors: None,
            bytes_written: written,
            power_on_hours: None,
        }
    }

    #[test]
    fn needs_a_week() {
        let s: Vec<_> = (0..6).map(|d| snap(d as f64, Some(1), None)).collect();
        assert!(matches!(
            forecast(&s, 0, None),
            Forecast::TooLittleData { .. }
        ));
    }

    #[test]
    fn wear_line_reaches_100() {
        // 1 % per 10 days, from 10 % on day 0 to 16 % on day 60.
        let s: Vec<_> = (0..=60)
            .map(|d| snap(d as f64, Some(10 + d / 10), None))
            .collect();
        let now = (60.0 * DAY) as i64;
        let Forecast::Ready {
            wear_end: Some(e),
            wear_per_month: Some(m),
            ..
        } = forecast(&s, now, None)
        else {
            panic!("expected a forecast");
        };
        assert!((m - 3.0).abs() < 0.5, "about 3 % a month, got {m}");
        let years = (e.expected - now) as f64 / DAY / 365.0;
        // 84 % left at about 0.1 %/day: roughly 2.3 years.
        assert!((1.8..3.0).contains(&years), "{years}");
        assert!(e.earliest < e.expected);
        assert!(e.latest.unwrap() > e.expected);
    }

    #[test]
    fn flat_wear_leaves_latest_open() {
        let s: Vec<_> = (0..=10).map(|d| snap(d as f64, Some(5), None)).collect();
        let Forecast::Ready { wear_end, .. } = forecast(&s, 0, None) else {
            panic!();
        };
        assert!(wear_end.is_none(), "no wear growth, no date");
    }

    #[test]
    fn tbw_from_write_rate() {
        // 50 GB a day, 10 TB written so far, 600 TBW rating.
        let s: Vec<_> = (0..=20)
            .map(|d| {
                snap(
                    d as f64,
                    None,
                    Some(10_000_000_000_000 + d * 50_000_000_000),
                )
            })
            .collect();
        let now = (20.0 * DAY) as i64;
        let Forecast::Ready {
            tbw_end: Some(e),
            writes_per_day: Some(w),
            ..
        } = forecast(&s, now, Some(600.0))
        else {
            panic!();
        };
        assert!((w - 50e9).abs() < 1e6);
        let days = (e.expected - now) as f64 / DAY;
        // (600 - 11) TB / 50 GB per day = 11780 days.
        assert!((days - 11_780.0).abs() < 5.0, "{days}");
    }
}
