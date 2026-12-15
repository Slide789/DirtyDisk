//! Transport-independent collection logic.
//!
//! A transport only knows how to execute one command. What to ask, in which
//! order and how to validate the answers lives here, so it can be tested
//! with a fake transport on any platform.

use dirtydisk_core::ata::commands::AtaCommand;
use dirtydisk_core::ata::devstats::{supported_pages, LogPage};
use dirtydisk_core::ata::identify::parse_identify;
use dirtydisk_core::ata::sat::{cdb12, cdb16, parse_ata_sense};
use dirtydisk_core::ata::smart::smart_status_from_registers;
use dirtydisk_core::model::{AtaRaw, NvmeRaw};
use dirtydisk_core::nvme::commands::{NvmeAdmin, LOG_HEALTH, LOG_SELF_TEST};
use dirtydisk_core::nvme::identify::parse_identify_controller;

/// Device statistics pages DirtyDisk reads.
pub const DEVSTAT_PAGES: &[u8] = &[1, 3, 4, 5, 7];

/// How often SMART READ DATA is tried before the drive counts as silent.
pub const SMART_READ_ATTEMPTS: usize = 3;
/// Pause between two SMART READ DATA attempts.
#[cfg(not(test))]
const SMART_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(700);
#[cfg(test)]
const SMART_RETRY_DELAY: std::time::Duration = std::time::Duration::ZERO;

/// Result of an ATA command.
#[derive(Debug, Clone, Default)]
pub struct AtaResult {
    pub data: Vec<u8>,
    pub lba_mid: u8,
    pub lba_high: u8,
}

/// Something that can execute a single ATA command.
pub trait AtaTransport {
    fn name(&self) -> &'static str;
    /// Executes `cmd`. Implementations must call [`AtaCommand::check_allowed`].
    fn exec(&self, cmd: &AtaCommand) -> Result<AtaResult, String>;
}

/// Something that can execute a single NVMe admin command.
pub trait NvmeTransport {
    fn name(&self) -> &'static str;
    /// Executes `cmd`. Implementations must call [`NvmeAdmin::check_allowed`].
    fn admin(&self, cmd: &NvmeAdmin) -> Result<Vec<u8>, String>;
}

/// Reads IDENTIFY, SMART data, thresholds, status, device statistics and the
/// self-test log. Returns `None` if the device does not answer IDENTIFY.
pub fn collect_ata(t: &dyn AtaTransport, notes: &mut Vec<String>) -> Option<AtaRaw> {
    collect_ata_with(t, notes, false)
}

/// Like [`collect_ata`], but while a self-test runs: skips the log reads
/// (device statistics, self-test log). A WD5000AAKX, which refuses those
/// logs anyway, aborted its extended self-test at 10 % while DirtyDisk
/// polled with them; smartctl also polls with SMART READ DATA only.
pub fn collect_ata_quiet(t: &dyn AtaTransport, notes: &mut Vec<String>) -> Option<AtaRaw> {
    collect_ata_with(t, notes, true)
}

/// True if SMART READ DATA says a self-test is in progress.
pub fn self_test_in_progress(smart_data: &[u8]) -> bool {
    smart_data.len() > 363 && smart_data[363] >> 4 == 0x0f
}

fn collect_ata_with(t: &dyn AtaTransport, notes: &mut Vec<String>, quiet: bool) -> Option<AtaRaw> {
    let name = t.name();
    let id = match t.exec(&AtaCommand::identify()) {
        Ok(r) => r.data,
        Err(e) => {
            notes.push(format!("{name}:identify:{e}"));
            return None;
        }
    };
    let parsed = match parse_identify(&id) {
        Ok(p) => p,
        Err(e) => {
            notes.push(format!("{name}:identify_invalid:{e}"));
            return None;
        }
    };
    let mut raw = AtaRaw {
        transport: name.into(),
        identify: Some(id),
        ..Default::default()
    };
    if !parsed.smart_supported {
        notes.push(format!("{name}:smart_not_supported"));
        return Some(raw);
    }

    let mut read = |cmd: AtaCommand, what: &str| match t.exec(&cmd) {
        Ok(r) => Some(r),
        Err(e) => {
            notes.push(format!("{name}:{what}:{e}"));
            None
        }
    };
    // Some drives refuse SMART READ DATA for a moment while an off-line
    // self-test runs (seen on a WD5000AAKX). Try again before giving up.
    for attempt in 0..SMART_READ_ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(SMART_RETRY_DELAY);
        }
        raw.smart_data = read(AtaCommand::smart_read_data(), "smart_data").map(|r| r.data);
        if raw.smart_data.is_some() {
            break;
        }
    }
    if raw.smart_data.is_none() {
        raw.smart_data =
            read(AtaCommand::smart_read_data_lba1(), "smart_data_lba1").map(|r| r.data);
    }
    if raw.smart_data.is_some() {
        raw.smart_thresholds =
            read(AtaCommand::smart_read_thresholds(), "smart_thresholds").map(|r| r.data);
    }
    raw.smart_status = read(AtaCommand::smart_return_status(), "smart_status")
        .map(|r| smart_status_from_registers(r.lba_mid, r.lba_high));

    if quiet {
        return Some(raw);
    }

    // Device statistics: GPL first, SMART READ LOG as fallback.
    let mut pages = Vec::new();
    if parsed.gpl_supported {
        if let Some(p0) = read(AtaCommand::read_log_ext(0x04, 0), "devstats_list") {
            let list = supported_pages(&p0.data);
            for &n in DEVSTAT_PAGES.iter().filter(|n| list.contains(n)) {
                if let Some(p) = read(AtaCommand::read_log_ext(0x04, n), "devstats_page") {
                    pages.push(LogPage {
                        page: n,
                        data: p.data,
                    });
                }
            }
            pages.insert(
                0,
                LogPage {
                    page: 0,
                    data: p0.data,
                },
            );
        }
    }
    if pages.is_empty() {
        if let Some(all) = read(AtaCommand::smart_read_log(0x04, 8), "devstats_smart") {
            let list = supported_pages(&all.data);
            for (n, chunk) in all.data.chunks(512).enumerate() {
                let n = n as u8;
                if chunk.len() == 512
                    && (n == 0 || list.contains(&n) && DEVSTAT_PAGES.contains(&n))
                    && chunk[2] == n
                {
                    pages.push(LogPage {
                        page: n,
                        data: chunk.to_vec(),
                    });
                }
            }
        }
    }
    // Only page 0 means the log is effectively absent.
    if pages.len() > 1 {
        raw.devstats = pages;
    }

    if parsed.self_test_supported {
        raw.selftest_log =
            read(AtaCommand::smart_read_log(0x06, 1), "selftest_log").map(|r| r.data);
        // Some drives refuse the SMART log (seen on a WD5000AAKX); the
        // extended log is the same history over GPL.
        if raw.selftest_log.is_none() && parsed.gpl_supported {
            raw.selftest_log_ext =
                read(AtaCommand::read_log_ext(0x07, 0), "selftest_log_ext").map(|r| r.data);
        }
    }
    Some(raw)
}

/// Reads Identify Controller, the health log and the self-test log.
pub fn collect_nvme(t: &dyn NvmeTransport, notes: &mut Vec<String>) -> Option<NvmeRaw> {
    let name = t.name();
    let id = match t.admin(&NvmeAdmin::identify_controller()) {
        Ok(d) => d,
        Err(e) => {
            notes.push(format!("{name}:identify:{e}"));
            return None;
        }
    };
    let parsed = match parse_identify_controller(&id) {
        Ok(p) => p,
        Err(e) => {
            notes.push(format!("{name}:identify_invalid:{e}"));
            return None;
        }
    };
    let mut raw = NvmeRaw {
        transport: name.into(),
        identify: Some(id),
        ..Default::default()
    };
    match t.admin(&NvmeAdmin::get_log_page(LOG_HEALTH, 512)) {
        Ok(d) => raw.health = Some(d),
        Err(e) => notes.push(format!("{name}:health:{e}")),
    }
    if parsed.self_test_supported {
        match t.admin(&NvmeAdmin::get_log_page(LOG_SELF_TEST, 564)) {
            Ok(d) => raw.selftest_log = Some(d),
            Err(e) => notes.push(format!("{name}:selftest_log:{e}")),
        }
    }
    Some(raw)
}

// ---------------------------------------------------------------------------
// SCSI based transports (USB)
// ---------------------------------------------------------------------------

/// Result of a SCSI command.
#[derive(Debug, Clone, Default)]
pub struct ScsiResult {
    pub status: u8,
    pub data: Vec<u8>,
    pub sense: Vec<u8>,
}

/// Data direction of a SCSI command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScsiDir {
    In(usize),
    None,
}

/// Executes raw CDBs. Implemented by the Windows SCSI pass-through.
pub trait ScsiExec {
    fn exec(&self, cdb: &[u8], dir: ScsiDir) -> Result<ScsiResult, String>;
}

const SCSI_GOOD: u8 = 0x00;
const SCSI_CHECK_CONDITION: u8 = 0x02;

fn sense_summary(sense: &[u8]) -> String {
    let (key, asc, ascq) = match sense.first().map(|c| c & 0x7f) {
        Some(0x72 | 0x73) if sense.len() >= 4 => (sense[1] & 0xf, sense[2], sense[3]),
        Some(0x70 | 0x71) if sense.len() >= 14 => (sense[2] & 0xf, sense[12], sense[13]),
        _ => (0, 0, 0),
    };
    format!("sense={key:02x}/{asc:02x}/{ascq:02x}")
}

/// SAT ATA PASS-THROUGH over a SCSI transport.
pub struct Sat<'a> {
    pub scsi: &'a dyn ScsiExec,
    pub use_16: bool,
}

impl AtaTransport for Sat<'_> {
    fn name(&self) -> &'static str {
        if self.use_16 {
            "sat16"
        } else {
            "sat12"
        }
    }

    fn exec(&self, cmd: &AtaCommand) -> Result<AtaResult, String> {
        cmd.check_allowed().map_err(|e| e.to_string())?;
        let cdb: Vec<u8> = if self.use_16 {
            cdb16(cmd).to_vec()
        } else {
            cdb12(cmd).ok_or("needs 16-byte CDB")?.to_vec()
        };
        let dir = match cmd.data_len() {
            0 => ScsiDir::None,
            n => ScsiDir::In(n),
        };
        let r = self.scsi.exec(&cdb, dir)?;
        if cmd.wants_registers {
            // CK_COND makes the device return the registers as sense data.
            let regs = parse_ata_sense(&r.sense).ok_or_else(|| sense_summary(&r.sense))?;
            if regs.status & 0x01 != 0 {
                return Err(format!("ata_error={:02x}", regs.error));
            }
            return Ok(AtaResult {
                data: Vec::new(),
                lba_mid: regs.lba_mid,
                lba_high: regs.lba_high,
            });
        }
        match r.status {
            SCSI_GOOD => {}
            SCSI_CHECK_CONDITION => {
                // Some bridges report "ATA pass through information available"
                // (recovered error, 00/1D) on success; anything else is an error.
                let ok = parse_ata_sense(&r.sense).is_some_and(|a| a.status & 0x01 == 0)
                    && r.sense.get(2).map(|k| k & 0xf) != Some(5)
                    && r.sense.get(1).map(|k| k & 0xf) != Some(5);
                if !ok {
                    return Err(sense_summary(&r.sense));
                }
            }
            s => return Err(format!("scsi_status={s:02x}")),
        }
        if r.data.len() < cmd.data_len() {
            return Err("short_read".into());
        }
        Ok(AtaResult {
            data: r.data,
            lba_mid: 0,
            lba_high: 0,
        })
    }
}

/// Known NVMe-to-USB bridge families.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bridge {
    Asmedia,
    Realtek,
}

/// Recognises a bridge by its USB vendor/product ID. The list is short on
/// purpose: vendor commands are only sent to chips known to understand them.
pub fn bridge_for(vid: u16, pid: u16) -> Option<Bridge> {
    match (vid, pid) {
        (0x174c, 0x2362) | (0x174c, 0x2364) => Some(Bridge::Asmedia),
        (0x0bda, 0x9210) | (0x0bda, 0x9220) | (0x0bda, 0x9221) => Some(Bridge::Realtek),
        _ => None,
    }
}

/// NVMe admin commands tunnelled through a USB bridge's vendor CDB.
/// Only Identify and Get Log Page pass [`NvmeAdmin::check_allowed`] with a
/// data-in direction; the self-test is never sent over a bridge.
pub struct BridgeNvme<'a> {
    pub scsi: &'a dyn ScsiExec,
    pub bridge: Bridge,
}

impl BridgeNvme<'_> {
    fn cdb(&self, cmd: &NvmeAdmin) -> [u8; 16] {
        let mut c = [0u8; 16];
        match self.bridge {
            Bridge::Asmedia => {
                c[0] = 0xe6;
                c[1] = cmd.opcode;
                c[3] = (cmd.cdw10 & 0xff) as u8;
                c[7] = ((cmd.cdw10 >> 16) & 0xff) as u8;
            }
            Bridge::Realtek => {
                c[0] = 0xe4;
                c[1..3].copy_from_slice(&(cmd.data_len as u16).to_le_bytes());
                c[3] = cmd.opcode;
                c[4] = (cmd.cdw10 & 0xff) as u8;
            }
        }
        c
    }
}

impl NvmeTransport for BridgeNvme<'_> {
    fn name(&self) -> &'static str {
        match self.bridge {
            Bridge::Asmedia => "asmedia",
            Bridge::Realtek => "realtek",
        }
    }

    fn admin(&self, cmd: &NvmeAdmin) -> Result<Vec<u8>, String> {
        cmd.check_allowed().map_err(|e| e.to_string())?;
        if cmd.data_len == 0 {
            return Err("bridges are only used for reading".into());
        }
        let r = self
            .scsi
            .exec(&self.cdb(cmd), ScsiDir::In(cmd.data_len as usize))?;
        if r.status != SCSI_GOOD {
            return Err(sense_summary(&r.sense));
        }
        Ok(r.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dirtydisk_core::ata::commands::{CMD_IDENTIFY, CMD_READ_LOG_EXT, CMD_SMART};
    use dirtydisk_core::ata::commands::{SMART_READ_DATA, SMART_READ_LOG, SMART_READ_THRESHOLDS};
    use dirtydisk_core::ata::smart::SmartStatus;
    use dirtydisk_core::synth::*;
    use std::cell::RefCell;

    struct FakeAta {
        identify: Vec<u8>,
        data: Vec<u8>,
        thr: Vec<u8>,
        pages: Vec<LogPage>,
        gpl: bool,
        /// SMART READ DATA fails this many times before it answers.
        data_failures: RefCell<usize>,
        /// SMART READ LOG 06h is refused, like on a WD5000AAKX.
        refuse_selftest_log: bool,
        /// SMART READ DATA with LBA Low = 1 answers even while the plain one fails.
        lba1_works: bool,
        log: RefCell<Vec<AtaCommand>>,
    }

    impl AtaTransport for FakeAta {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn exec(&self, cmd: &AtaCommand) -> Result<AtaResult, String> {
            cmd.check_allowed().map_err(|e| e.to_string())?;
            self.log.borrow_mut().push(*cmd);
            let data = match (cmd.command, cmd.features) {
                (CMD_IDENTIFY, _) => self.identify.clone(),
                (CMD_SMART, SMART_READ_DATA) if cmd.lba_low == 1 && self.lba1_works => {
                    self.data.clone()
                }
                (CMD_SMART, SMART_READ_DATA) => {
                    let mut left = self.data_failures.borrow_mut();
                    if *left > 0 {
                        *left -= 1;
                        return Err("ata_error=04".into());
                    }
                    self.data.clone()
                }
                (CMD_SMART, SMART_READ_THRESHOLDS) => self.thr.clone(),
                (CMD_SMART, 0xda) => {
                    return Ok(AtaResult {
                        data: vec![],
                        lba_mid: 0xf4,
                        lba_high: 0x2c,
                    })
                }
                (CMD_READ_LOG_EXT, _) if self.gpl && cmd.lba_low == 0x07 => vec![1u8; 512],
                (CMD_READ_LOG_EXT, _) if self.gpl => self
                    .pages
                    .iter()
                    .find(|p| p.page == cmd.lba_mid)
                    .map(|p| p.data.clone())
                    .ok_or("no page")?,
                (CMD_SMART, SMART_READ_LOG) if cmd.lba_low == 0x04 => {
                    let mut all = vec![0u8; 4096];
                    for p in &self.pages {
                        let o = p.page as usize * 512;
                        all[o..o + 512].copy_from_slice(&p.data);
                    }
                    all
                }
                (CMD_SMART, SMART_READ_LOG) if self.refuse_selftest_log => {
                    return Err("ata_error=04".into())
                }
                (CMD_SMART, SMART_READ_LOG) => vec![0u8; 512],
                _ => return Err("unsupported".into()),
            };
            Ok(AtaResult {
                data,
                lba_mid: 0,
                lba_high: 0,
            })
        }
    }

    fn fake(gpl: bool) -> FakeAta {
        let (data, thr) = SmartBuilder::new().attr(5, 0x33, 100, 100, 10, 0).build();
        FakeAta {
            identify: AtaIdentifyBuilder::new("M", "S", "F").ssd().build(),
            data,
            thr,
            pages: DevStatsBuilder::new()
                .general(1, 2, 3, 4)
                .solid_state(7)
                .build(),
            gpl,
            data_failures: RefCell::new(0),
            refuse_selftest_log: false,
            lba1_works: false,
            log: RefCell::new(vec![]),
        }
    }

    #[test]
    fn collects_everything_over_gpl() {
        let f = fake(true);
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert!(raw.smart_data.is_some() && raw.smart_thresholds.is_some());
        assert_eq!(raw.smart_status, Some(SmartStatus::Failing));
        assert_eq!(
            raw.devstats.iter().map(|p| p.page).collect::<Vec<_>>(),
            [0, 1, 7]
        );
        assert!(raw.selftest_log.is_some());
        assert!(notes.is_empty(), "{notes:?}");
        // Every command that went out was on the allow list.
        for c in f.log.borrow().iter() {
            assert!(c.check_allowed().is_ok());
            assert!(!c.is_self_test());
        }
    }

    #[test]
    fn smart_data_is_retried_while_drive_is_busy() {
        let f = fake(true);
        *f.data_failures.borrow_mut() = SMART_READ_ATTEMPTS - 1;
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert!(raw.smart_data.is_some() && raw.smart_thresholds.is_some());
        assert_eq!(notes.len(), SMART_READ_ATTEMPTS - 1, "{notes:?}");
    }

    #[test]
    fn smart_data_gives_up_after_all_attempts() {
        let f = fake(true);
        *f.data_failures.borrow_mut() = SMART_READ_ATTEMPTS + 1;
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert!(raw.smart_data.is_none() && raw.smart_thresholds.is_none());
        let reads = f
            .log
            .borrow()
            .iter()
            .filter(|c| c.command == CMD_SMART && c.features == SMART_READ_DATA)
            .count();
        // Plain attempts plus one with LBA Low = 1.
        assert_eq!(reads, SMART_READ_ATTEMPTS + 1);
    }

    #[test]
    fn smart_data_falls_back_to_lba_low_1() {
        let mut f = fake(true);
        *f.data_failures.borrow_mut() = SMART_READ_ATTEMPTS;
        f.lba1_works = true;
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert!(raw.smart_data.is_some() && raw.smart_thresholds.is_some());
    }

    #[test]
    fn quiet_collection_reads_no_logs() {
        let f = fake(true);
        let mut notes = vec![];
        let raw = collect_ata_quiet(&f, &mut notes).unwrap();
        assert!(raw.smart_data.is_some() && raw.smart_status.is_some());
        assert!(raw.devstats.is_empty() && raw.selftest_log.is_none());
        for c in f.log.borrow().iter() {
            assert!(c.command != CMD_READ_LOG_EXT);
            assert!(!(c.command == CMD_SMART && c.features == SMART_READ_LOG));
        }
    }

    #[test]
    fn detects_running_self_test() {
        let mut d = vec![0u8; 512];
        d[363] = 0xf9;
        assert!(self_test_in_progress(&d));
        d[363] = 0x19;
        assert!(!self_test_in_progress(&d));
        assert!(!self_test_in_progress(&[]));
    }

    #[test]
    fn refused_selftest_log_falls_back_to_extended_log() {
        let mut f = fake(true);
        f.refuse_selftest_log = true;
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert!(raw.selftest_log.is_none());
        assert!(raw.selftest_log_ext.is_some());
        assert_eq!(notes, ["fake:selftest_log:ata_error=04"]);
    }

    #[test]
    fn devstats_fall_back_to_smart_log() {
        let f = fake(false);
        let mut notes = vec![];
        let raw = collect_ata(&f, &mut notes).unwrap();
        assert_eq!(
            raw.devstats.iter().map(|p| p.page).collect::<Vec<_>>(),
            [0, 1, 7]
        );
    }

    #[test]
    fn invalid_identify_is_rejected() {
        let mut f = fake(true);
        f.identify = vec![0u8; 512];
        let mut notes = vec![];
        assert!(collect_ata(&f, &mut notes).is_none());
        assert!(notes[0].contains("identify_invalid"));
    }

    struct FakeNvme;
    impl NvmeTransport for FakeNvme {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn admin(&self, cmd: &NvmeAdmin) -> Result<Vec<u8>, String> {
            cmd.check_allowed().map_err(|e| e.to_string())?;
            match (cmd.opcode, cmd.cdw10 & 0xff) {
                (0x06, _) => Ok(NvmeIdentifyBuilder::new("N", "S", "F").build()),
                (0x02, 0x02) => Ok(NvmeHealthBuilder::new().build()),
                (0x02, 0x06) => Err("not supported".into()),
                _ => Err("?".into()),
            }
        }
    }

    #[test]
    fn collects_nvme() {
        let mut notes = vec![];
        let raw = collect_nvme(&FakeNvme, &mut notes).unwrap();
        assert!(raw.identify.is_some() && raw.health.is_some());
        assert!(raw.selftest_log.is_none());
        assert_eq!(notes, ["fake:selftest_log:not supported"]);
    }

    struct FakeScsi {
        last: RefCell<Vec<u8>>,
    }
    impl ScsiExec for FakeScsi {
        fn exec(&self, cdb: &[u8], dir: ScsiDir) -> Result<ScsiResult, String> {
            *self.last.borrow_mut() = cdb.to_vec();
            if cdb[0] == 0x85 && cdb[2] & 0x20 != 0 {
                let mut s = vec![0u8; 22];
                s[0] = 0x72;
                s[7] = 14;
                s[8] = 0x09;
                s[9] = 0x0c;
                s[17] = 0x4f;
                s[19] = 0xc2;
                s[21] = 0x50;
                return Ok(ScsiResult {
                    status: 2,
                    data: vec![],
                    sense: s,
                });
            }
            let n = match dir {
                ScsiDir::In(n) => n,
                ScsiDir::None => 0,
            };
            Ok(ScsiResult {
                status: 0,
                data: vec![1; n],
                sense: vec![],
            })
        }
    }

    #[test]
    fn sat_status_and_data() {
        let s = FakeScsi {
            last: RefCell::new(vec![]),
        };
        let sat = Sat {
            scsi: &s,
            use_16: true,
        };
        let r = sat.exec(&AtaCommand::smart_return_status()).unwrap();
        assert_eq!((r.lba_mid, r.lba_high), (0x4f, 0xc2));
        let r = sat.exec(&AtaCommand::identify()).unwrap();
        assert_eq!(r.data.len(), 512);
        let sat12 = Sat {
            scsi: &s,
            use_16: false,
        };
        assert!(sat12.exec(&AtaCommand::read_log_ext(4, 0)).is_err());
        assert!(sat
            .exec(&AtaCommand {
                command: 0x35,
                ..AtaCommand::identify()
            })
            .is_err());
    }

    #[test]
    fn bridge_cdbs() {
        let s = FakeScsi {
            last: RefCell::new(vec![]),
        };
        let b = BridgeNvme {
            scsi: &s,
            bridge: Bridge::Asmedia,
        };
        b.admin(&NvmeAdmin::get_log_page(LOG_HEALTH, 512)).unwrap();
        assert_eq!(&s.last.borrow()[..8], &[0xe6, 0x02, 0, 0x02, 0, 0, 0, 0x7f]);
        let b = BridgeNvme {
            scsi: &s,
            bridge: Bridge::Realtek,
        };
        b.admin(&NvmeAdmin::identify_controller()).unwrap();
        assert_eq!(&s.last.borrow()[..5], &[0xe4, 0x00, 0x10, 0x06, 0x01]);
        assert!(b.admin(&NvmeAdmin::device_self_test(1).unwrap()).is_err());
        assert_eq!(bridge_for(0x174c, 0x2362), Some(Bridge::Asmedia));
        assert_eq!(bridge_for(0x152d, 0x0583), None);
    }
}
