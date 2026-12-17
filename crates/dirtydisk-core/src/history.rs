//! Drive history in SQLite (feature `history`).

use crate::benchmark::{BenchResult, ZoneSpeed};
use crate::model::{Health, ScanReport};
use crate::optimize::VolumeRun;
use crate::trend::{should_record, Snapshot};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct HistoryStore {
    conn: Connection,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS drives (
    identity   TEXT PRIMARY KEY,
    model      TEXT NOT NULL,
    first_seen INTEGER NOT NULL,
    last_seen  INTEGER NOT NULL,
    tbw_tb     REAL
);
CREATE TABLE IF NOT EXISTS snapshots (
    id            INTEGER PRIMARY KEY,
    identity      TEXT NOT NULL,
    ts            INTEGER NOT NULL,
    health        TEXT NOT NULL,
    percent       INTEGER,
    temperature   INTEGER,
    wear          INTEGER,
    reallocated   INTEGER,
    pending       INTEGER,
    uncorrectable INTEGER,
    media_errors  INTEGER,
    bytes_written INTEGER,
    power_on_hours INTEGER
);
CREATE INDEX IF NOT EXISTS snapshots_identity_ts ON snapshots(identity, ts);
CREATE TABLE IF NOT EXISTS temperatures (
    identity TEXT NOT NULL,
    ts       INTEGER NOT NULL,
    celsius  INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS temperatures_identity_ts ON temperatures(identity, ts);
CREATE TABLE IF NOT EXISTS benchmarks (
    identity           TEXT NOT NULL,
    ts                 INTEGER NOT NULL,
    seq_mbps           REAL NOT NULL,
    seq_min_mbps       REAL NOT NULL,
    zones              TEXT NOT NULL,
    random_iops        REAL NOT NULL,
    random_latency_ms  REAL NOT NULL,
    random_max_ms      REAL NOT NULL
);
CREATE INDEX IF NOT EXISTS benchmarks_identity_ts ON benchmarks(identity, ts);
CREATE TABLE IF NOT EXISTS volume_runs (
    serial             TEXT NOT NULL,
    letter             TEXT NOT NULL,
    ts                 INTEGER NOT NULL,
    kind               TEXT NOT NULL,
    fragmented_percent REAL,
    seconds            REAL NOT NULL,
    outcome            TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS volume_runs_serial_ts ON volume_runs(serial, ts);
PRAGMA user_version = 3;
";

/// Temperature samples are kept this long (for "max today").
const TEMP_RETENTION: i64 = 3 * 86_400;

fn health_from(s: &str) -> Health {
    match s {
        "good" => Health::Good,
        "caution" => Health::Caution,
        "bad" => Health::Bad,
        _ => Health::Unknown,
    }
}

fn to_i64(v: Option<u64>) -> Option<i64> {
    v.map(|x| i64::try_from(x).unwrap_or(i64::MAX))
}

impl HistoryStore {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        Self::init(Connection::open(path)?)
    }

    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> rusqlite::Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.execute_batch(SCHEMA)?;
        Ok(HistoryStore { conn })
    }

    pub fn last_snapshot(&self, identity: &str) -> rusqlite::Result<Option<Snapshot>> {
        self.conn
            .query_row(
                "SELECT ts, health, percent, temperature, wear, reallocated, pending, uncorrectable,
                        media_errors, bytes_written, power_on_hours
                 FROM snapshots WHERE identity = ?1 ORDER BY ts DESC LIMIT 1",
                params![identity],
                row_to_snapshot,
            )
            .optional()
    }

    /// Stores one snapshot per drive if the policy says so. Returns how many were written.
    pub fn record_scan(&mut self, report: &ScanReport, ts: i64) -> rusqlite::Result<usize> {
        let mut written = 0;
        let tx = self.conn.transaction()?;
        for d in &report.drives {
            tx.execute(
                "INSERT INTO drives(identity, model, first_seen, last_seen) VALUES (?1, ?2, ?3, ?3)
                 ON CONFLICT(identity) DO UPDATE SET last_seen = excluded.last_seen, model = excluded.model",
                params![d.identity, d.model, ts],
            )?;
            let snap = Snapshot::from_report(d, ts);
            if let Some(t) = snap.temperature {
                tx.execute(
                    "INSERT INTO temperatures(identity, ts, celsius) VALUES (?1, ?2, ?3)",
                    params![d.identity, ts, t],
                )?;
            }
            let last: Option<Snapshot> = tx
                .query_row(
                    "SELECT ts, health, percent, temperature, wear, reallocated, pending, uncorrectable,
                            media_errors, bytes_written, power_on_hours
                     FROM snapshots WHERE identity = ?1 ORDER BY ts DESC LIMIT 1",
                    params![d.identity],
                    row_to_snapshot,
                )
                .optional()?;
            if should_record(last.as_ref(), &snap) {
                insert_snapshot(&tx, &d.identity, &snap)?;
                written += 1;
            }
        }
        tx.execute(
            "DELETE FROM temperatures WHERE ts < ?1",
            params![ts - TEMP_RETENTION],
        )?;
        tx.commit()?;
        Ok(written)
    }

    pub fn insert(&self, identity: &str, snap: &Snapshot) -> rusqlite::Result<()> {
        insert_snapshot(&self.conn, identity, snap)
    }

    pub fn ensure_drive(&self, identity: &str, model: &str, ts: i64) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO drives(identity, model, first_seen, last_seen) VALUES (?1, ?2, ?3, ?3)",
            params![identity, model, ts],
        )?;
        Ok(())
    }

    /// Snapshots since `since` (Unix seconds), oldest first.
    pub fn series(&self, identity: &str, since: i64) -> rusqlite::Result<Vec<Snapshot>> {
        let mut st = self.conn.prepare(
            "SELECT ts, health, percent, temperature, wear, reallocated, pending, uncorrectable,
                    media_errors, bytes_written, power_on_hours
             FROM snapshots WHERE identity = ?1 AND ts >= ?2 ORDER BY ts",
        )?;
        let rows = st.query_map(params![identity, since], row_to_snapshot)?;
        rows.collect()
    }

    /// Highest temperature recorded since `since`.
    pub fn max_temperature(&self, identity: &str, since: i64) -> rusqlite::Result<Option<i32>> {
        self.conn.query_row(
            "SELECT MAX(celsius) FROM temperatures WHERE identity = ?1 AND ts >= ?2",
            params![identity, since],
            |r| r.get(0),
        )
    }

    pub fn set_tbw(&self, identity: &str, tbw_tb: Option<f64>) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE drives SET tbw_tb = ?2 WHERE identity = ?1",
            params![identity, tbw_tb],
        )?;
        Ok(())
    }

    pub fn tbw(&self, identity: &str) -> rusqlite::Result<Option<f64>> {
        self.conn
            .query_row(
                "SELECT tbw_tb FROM drives WHERE identity = ?1",
                params![identity],
                |r| r.get::<_, Option<f64>>(0),
            )
            .optional()
            .map(Option::flatten)
    }
}

/// Zones as `position:mbps` pairs, e.g. `0:180.5,25:171.2`.
fn zones_to_text(z: &[ZoneSpeed]) -> String {
    z.iter()
        .map(|z| format!("{}:{}", z.position, z.mbps))
        .collect::<Vec<_>>()
        .join(",")
}

fn zones_from_text(s: &str) -> Vec<ZoneSpeed> {
    s.split(',')
        .filter_map(|p| {
            let (a, b) = p.split_once(':')?;
            Some(ZoneSpeed {
                position: a.parse().ok()?,
                mbps: b.parse().ok()?,
            })
        })
        .collect()
}

impl HistoryStore {
    /// Stores a finished read test.
    pub fn add_benchmark(
        &self,
        identity: &str,
        model: &str,
        r: &BenchResult,
    ) -> rusqlite::Result<()> {
        self.ensure_drive(identity, model, r.ts)?;
        self.conn.execute(
            "INSERT INTO benchmarks(identity, ts, seq_mbps, seq_min_mbps, zones, random_iops,
                                    random_latency_ms, random_max_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                identity,
                r.ts,
                r.seq_mbps,
                r.seq_min_mbps,
                zones_to_text(&r.zones),
                r.random_iops,
                r.random_latency_ms,
                r.random_max_ms,
            ],
        )?;
        Ok(())
    }

    /// All read tests of a drive, oldest first.
    pub fn benchmarks(&self, identity: &str) -> rusqlite::Result<Vec<BenchResult>> {
        let mut st = self.conn.prepare(
            "SELECT ts, seq_mbps, seq_min_mbps, zones, random_iops, random_latency_ms, random_max_ms
             FROM benchmarks WHERE identity = ?1 ORDER BY ts",
        )?;
        let rows = st.query_map(params![identity], |r| {
            Ok(BenchResult {
                ts: r.get(0)?,
                seq_mbps: r.get(1)?,
                seq_min_mbps: r.get(2)?,
                zones: zones_from_text(&r.get::<_, String>(3)?),
                random_iops: r.get(4)?,
                random_latency_ms: r.get(5)?,
                random_max_ms: r.get(6)?,
            })
        })?;
        rows.collect()
    }
}

impl HistoryStore {
    /// Stores an analysis or optimization of a volume.
    pub fn add_volume_run(
        &self,
        serial: &str,
        letter: &str,
        r: &VolumeRun,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO volume_runs(serial, letter, ts, kind, fragmented_percent, seconds, outcome)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                serial,
                letter,
                r.ts,
                r.kind,
                r.fragmented_percent,
                r.seconds,
                r.outcome
            ],
        )?;
        Ok(())
    }

    /// The last runs on a volume, newest first.
    pub fn volume_runs(&self, serial: &str, limit: u32) -> rusqlite::Result<Vec<VolumeRun>> {
        let mut st = self.conn.prepare(
            "SELECT ts, kind, fragmented_percent, seconds, outcome
             FROM volume_runs WHERE serial = ?1 ORDER BY ts DESC LIMIT ?2",
        )?;
        let rows = st.query_map(params![serial, limit], |r| {
            Ok(VolumeRun {
                ts: r.get(0)?,
                kind: r.get(1)?,
                fragmented_percent: r.get(2)?,
                seconds: r.get(3)?,
                outcome: r.get(4)?,
            })
        })?;
        rows.collect()
    }
}

fn insert_snapshot(conn: &Connection, identity: &str, s: &Snapshot) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO snapshots(identity, ts, health, percent, temperature, wear, reallocated, pending,
                               uncorrectable, media_errors, bytes_written, power_on_hours)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            identity,
            s.ts,
            s.health.key(),
            s.percent,
            s.temperature,
            s.wear,
            to_i64(s.reallocated),
            to_i64(s.pending),
            to_i64(s.uncorrectable),
            to_i64(s.media_errors),
            to_i64(s.bytes_written),
            to_i64(s.power_on_hours),
        ],
    )?;
    Ok(())
}

fn row_to_snapshot(r: &rusqlite::Row) -> rusqlite::Result<Snapshot> {
    let u = |i: usize| -> rusqlite::Result<Option<u64>> {
        Ok(r.get::<_, Option<i64>>(i)?.map(|v| v.max(0) as u64))
    };
    Ok(Snapshot {
        ts: r.get(0)?,
        health: health_from(&r.get::<_, String>(1)?),
        percent: r.get(2)?,
        temperature: r.get(3)?,
        wear: r.get(4)?,
        reallocated: u(5)?,
        pending: u(6)?,
        uncorrectable: u(7)?,
        media_errors: u(8)?,
        bytes_written: u(9)?,
        power_on_hours: u(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ScanReport;
    use crate::synth::*;

    fn report(pending: u64) -> ScanReport {
        let (d, t) = SmartBuilder::new()
            .attr(194, 0x22, 60, 60, 0, 40)
            .attr(197, 0x32, 100, 100, 0, pending)
            .build();
        let raw = crate::model::RawDrive {
            disk_number: 0,
            ata: Some(crate::model::AtaRaw {
                transport: "x".into(),
                identify: Some(AtaIdentifyBuilder::new("M", "S1", "F").hdd(7200).build()),
                smart_data: Some(d),
                smart_thresholds: Some(t),
                ..Default::default()
            }),
            ..Default::default()
        };
        ScanReport {
            created: 0,
            elevated: true,
            demo: false,
            drives: vec![crate::analyze(&raw)],
        }
    }

    #[test]
    fn records_with_policy_and_reads_back() {
        let mut h = HistoryStore::in_memory().unwrap();
        assert_eq!(h.record_scan(&report(0), 1000).unwrap(), 1);
        assert_eq!(h.record_scan(&report(0), 1060).unwrap(), 0);
        assert_eq!(h.record_scan(&report(2), 1120).unwrap(), 1);
        assert_eq!(h.record_scan(&report(2), 1120 + 3600).unwrap(), 1);
        let id = &report(0).drives[0].identity;
        let s = h.series(id, 0).unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(s[1].pending, Some(2));
        assert_eq!(s[1].health, Health::Caution);
        assert_eq!(h.max_temperature(id, 0).unwrap(), Some(40));
        assert_eq!(h.max_temperature(id, 99_999).unwrap(), None);
        h.set_tbw(id, Some(600.0)).unwrap();
        assert_eq!(h.tbw(id).unwrap(), Some(600.0));
        assert_eq!(h.tbw("nope").unwrap(), None);
    }

    #[test]
    fn stores_benchmarks() {
        let h = HistoryStore::in_memory().unwrap();
        let r = BenchResult {
            ts: 500,
            seq_mbps: 150.5,
            seq_min_mbps: 98.0,
            zones: vec![
                ZoneSpeed {
                    position: 0,
                    mbps: 190.0,
                },
                ZoneSpeed {
                    position: 100,
                    mbps: 98.0,
                },
            ],
            random_iops: 82.3,
            random_latency_ms: 12.15,
            random_max_ms: 40.0,
        };
        h.add_benchmark("id1", "WD", &r).unwrap();
        h.add_benchmark(
            "id1",
            "WD",
            &BenchResult {
                ts: 400,
                ..r.clone()
            },
        )
        .unwrap();
        h.add_benchmark("id2", "X", &r).unwrap();
        let got = h.benchmarks("id1").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].ts, 400);
        assert_eq!(got[1], r);
        assert!(h.benchmarks("none").unwrap().is_empty());
    }

    #[test]
    fn stores_volume_runs() {
        let h = HistoryStore::in_memory().unwrap();
        let run = |ts, kind: &str, pct| VolumeRun {
            ts,
            kind: kind.into(),
            fragmented_percent: pct,
            seconds: 12.5,
            outcome: "ok".into(),
        };
        h.add_volume_run("ABCD", "D:", &run(100, "analyze", Some(14.2)))
            .unwrap();
        h.add_volume_run("ABCD", "D:", &run(200, "defrag", Some(1.0)))
            .unwrap();
        h.add_volume_run("EF01", "C:", &run(300, "retrim", None))
            .unwrap();
        let got = h.volume_runs("ABCD", 10).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], run(200, "defrag", Some(1.0)));
        assert_eq!(h.volume_runs("ABCD", 1).unwrap().len(), 1);
        assert!(h.volume_runs("none", 10).unwrap().is_empty());
    }
}
