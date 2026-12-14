//! Drive history in SQLite (feature `history`).

use crate::model::{Health, ScanReport};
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
PRAGMA user_version = 1;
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
}
