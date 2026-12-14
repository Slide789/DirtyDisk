//! Invented 30-day history for the demo drives.

use dirtydisk_core::model::{DriveReport, Health};
use dirtydisk_core::trend::Snapshot;

/// Small deterministic generator so the demo looks the same every time.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as f64) / ((1u64 << 31) as f64)
    }
}

const DAY: i64 = 86_400;
const HOUR: i64 = 3_600;

/// Snapshots for one demo drive, ending at `now` with the drive's current values.
pub fn demo_series(d: &DriveReport, now: i64) -> Vec<Snapshot> {
    let mut rng = Lcg(u64::from(d.disk_number) * 7919 + 17);
    let s = &d.summary;
    let start = now - 30 * DAY;
    let mut out = Vec::new();
    let base_temp = s.temperature_c.unwrap_or(35);
    let written_now = s.bytes_written.unwrap_or(0);
    let hours_now = s.power_on_hours.unwrap_or(0);
    let mut ts = start;
    while ts <= now {
        let age_days = (now - ts) as f64 / DAY as f64;
        // The USB drive is only plugged in now and then.
        if d.disk_number == 3 && !matches!(age_days as i64, 0 | 3 | 4 | 11 | 18 | 25) {
            ts += HOUR;
            continue;
        }
        let hour_of_day = ((ts / HOUR) % 24) as f64;
        let daily = ((hour_of_day - 8.0) / 24.0 * std::f64::consts::TAU).sin();
        let temp = base_temp as f64 + daily * 5.0 + rng.next() * 3.0 - 1.5
            + if d.disk_number == 0 && rng.next() > 0.97 {
                9.0
            } else {
                0.0
            };
        let mut snap = Snapshot {
            ts,
            health: d.assessment.health,
            percent: d.assessment.percent,
            temperature: Some(temp.round() as i32),
            wear: s.wear_used,
            reallocated: s.reallocated,
            pending: s.pending,
            uncorrectable: None,
            media_errors: s.media_errors,
            bytes_written: s.bytes_written.map(|_| {
                let per_day = match d.disk_number {
                    0 => 41e9,
                    1 => 18e9,
                    2 => 9e9,
                    _ => 30e9,
                };
                written_now.saturating_sub((age_days * per_day) as u64)
            }),
            power_on_hours: Some(hours_now.saturating_sub((age_days * 24.0) as u64)),
        };
        match d.disk_number {
            0 => {
                if age_days > 12.0 {
                    snap.wear = Some(2);
                    snap.percent = Some(98);
                }
            }
            1 => {
                // Pending sectors appeared yesterday evening.
                if (now - ts) > 20 * HOUR {
                    snap.pending = Some(0);
                    snap.health = Health::Good;
                }
            }
            2 => {
                let r = 1024.0 - age_days * 11.0;
                snap.reallocated = Some(r.max(0.0) as u64);
                let wear = 74.0 - age_days * 0.14;
                snap.wear = Some(wear.round() as u32);
                snap.percent = Some(100 - wear.round() as u8);
                if age_days > 6.0 {
                    snap.health = Health::Caution;
                }
            }
            _ => {}
        }
        out.push(snap);
        ts += HOUR;
    }
    if let Some(last) = out.last_mut() {
        // The newest point carries exactly the current values.
        last.ts = now;
        last.temperature = s.temperature_c;
    }
    out
}

/// Endurance rating entered for a demo drive (TB written), if any.
pub fn demo_tbw(d: &DriveReport) -> Option<f64> {
    (d.disk_number == 0).then_some(600.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::DemoBackend;
    use crate::DiskBackend;
    use dirtydisk_core::analyze_scan;
    use dirtydisk_core::trend::trends;

    #[test]
    fn demo_history_shows_trends() {
        let r = analyze_scan(&DemoBackend::new().scan().unwrap(), true);
        let hdd = demo_series(&r.drives[1], 10 * DAY * 10);
        let t = trends(&hdd);
        assert_eq!(t[0].key, "trend_pending");
        assert_eq!(t[0].params["delta"], 2);
        let ssd = demo_series(&r.drives[2], 10 * DAY * 10);
        assert!(trends(&ssd).iter().any(|x| x.key == "trend_reallocated"));
        assert!(trends(&demo_series(&r.drives[0], 10 * DAY * 10)).is_empty());
        assert!(demo_series(&r.drives[3], 10 * DAY * 10).len() < 200);
    }
}
