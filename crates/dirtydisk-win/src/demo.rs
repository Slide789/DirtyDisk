//! Demo backend: five invented drives built from spec-conformant synthetic
//! buffers. Model names are made up on purpose.
//!
//! * C: NVMe SSD, good
//! * D: and H: SATA HDD, caution (pending sectors)
//! * E: SATA SSD, bad (attribute below threshold)
//! * F: USB SSD via SAT, good
//! * G: USB flash drive without SMART

use crate::{bench_error, demo_volumes, now_unix, BackendError, DiskBackend, SelfTestKind};
use dirtydisk_core::ata::smart::SmartStatus;
use dirtydisk_core::benchmark::{self, BenchResult, Plan, Progress, SimulatedReader};
use dirtydisk_core::model::{AtaRaw, NvmeRaw, PcieLink, RawDrive, RawScan, UsbIds, RAW_FORMAT};
use dirtydisk_core::optimize::{self, Action, Analysis, VolumeInfo};
use dirtydisk_core::synth::*;
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const BUS_ATA_SATA: u32 = 0x0b;
const BUS_NVME: u32 = 0x11;
const BUS_USB: u32 = 0x07;

struct RunningTest {
    disk: u32,
    kind: SelfTestKind,
    started: Instant,
}

pub struct DemoBackend {
    running: Mutex<Option<RunningTest>>,
    /// Completed tests: (disk, kind, ok).
    finished: Mutex<Vec<(u32, SelfTestKind, bool)>>,
    /// Volumes defragmented in this session.
    tidy: Mutex<HashSet<String>>,
}

impl Default for DemoBackend {
    fn default() -> Self {
        Self::new()
    }
}

/// Seconds a demo self-test takes (short, extended).
const DEMO_SHORT_SECS: f64 = 20.0;
const DEMO_EXTENDED_SECS: f64 = 90.0;

impl DemoBackend {
    pub fn new() -> Self {
        DemoBackend {
            running: Mutex::new(None),
            finished: Mutex::new(Vec::new()),
            tidy: Mutex::new(HashSet::new()),
        }
    }

    /// Progress of a running demo test in percent, finishing it if done.
    fn progress(&self, disk: u32) -> Option<(SelfTestKind, u8)> {
        let mut running = self.running.lock().ok()?;
        let r = running.as_ref()?;
        if r.disk != disk {
            return None;
        }
        let total = match r.kind {
            SelfTestKind::Short => DEMO_SHORT_SECS,
            SelfTestKind::Extended => DEMO_EXTENDED_SECS,
        };
        let pct = (r.started.elapsed().as_secs_f64() / total * 100.0) as u32;
        if pct >= 100 {
            let kind = r.kind;
            *running = None;
            if let Ok(mut f) = self.finished.lock() {
                // The bad demo SSD fails its tests, everything else passes.
                f.push((disk, kind, disk != 2));
            }
            None
        } else {
            Some((r.kind, pct as u8))
        }
    }

    fn drive(&self, n: u32) -> Option<RawDrive> {
        let mut d = match n {
            0 => nvme_good(),
            1 => hdd_caution(),
            2 => ssd_bad(),
            3 => usb_ssd(),
            4 => usb_stick(),
            _ => return None,
        };
        self.apply_self_test(&mut d);
        Some(d)
    }

    fn apply_self_test(&self, d: &mut RawDrive) {
        let progress = self.progress(d.disk_number);
        let finished: Vec<(SelfTestKind, bool)> = self
            .finished
            .lock()
            .map(|f| {
                f.iter()
                    .filter(|x| x.0 == d.disk_number)
                    .map(|x| (x.1, x.2))
                    .collect()
            })
            .unwrap_or_default();
        if let Some(nvme) = d.nvme.as_mut() {
            nvme.selftest_log = Some(nvme_self_test_log(progress, &finished));
        }
        if let Some(ata) = d.ata.as_mut() {
            ata.selftest_log = Some(ata_self_test_log(&finished));
            if let Some(data) = ata.smart_data.as_mut() {
                data[363] = match (progress, finished.last()) {
                    (Some((_, pct)), _) => 0xf0 | (((100 - u32::from(pct)) / 10) as u8).min(9),
                    (None, Some((_, false))) => 0x73,
                    _ => 0x00,
                };
                seal_smart(data);
            }
        }
    }
}

impl DiskBackend for DemoBackend {
    fn name(&self) -> &'static str {
        "demo"
    }

    fn is_elevated(&self) -> bool {
        true
    }

    fn scan(&self) -> Result<RawScan, BackendError> {
        Ok(RawScan {
            format: RAW_FORMAT.into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            created: now_unix(),
            elevated: true,
            masked: false,
            drives: (0..5).filter_map(|n| self.drive(n)).collect(),
        })
    }

    fn read_drive(&self, disk_number: u32) -> Result<RawDrive, BackendError> {
        self.drive(disk_number)
            .ok_or(BackendError::NotFound(disk_number))
    }

    fn start_self_test(&self, disk_number: u32, kind: SelfTestKind) -> Result<(), BackendError> {
        if !matches!(disk_number, 0..=3) {
            return Err(BackendError::Unsupported("self-test".into()));
        }
        let mut r = self
            .running
            .lock()
            .map_err(|_| BackendError::Other("lock".into()))?;
        *r = Some(RunningTest {
            disk: disk_number,
            kind,
            started: Instant::now(),
        });
        Ok(())
    }

    fn abort_self_test(&self, disk_number: u32) -> Result<(), BackendError> {
        let mut r = self
            .running
            .lock()
            .map_err(|_| BackendError::Other("lock".into()))?;
        if r.as_ref().map(|t| t.disk) == Some(disk_number) {
            *r = None;
        }
        Ok(())
    }

    fn read_benchmark(
        &self,
        disk_number: u32,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<BenchResult, BackendError> {
        if self.progress(disk_number).is_some() {
            return Err(BackendError::Busy("self_test".into()));
        }
        let d = self
            .drive(disk_number)
            .ok_or(BackendError::NotFound(disk_number))?;
        let size = d.size_bytes.unwrap_or(0);
        let mut reader = demo_reader(disk_number, size, true);
        benchmark::run(
            &mut reader,
            size,
            512,
            &Plan::STANDARD,
            now_unix(),
            cancel,
            progress,
        )
        .map_err(bench_error)
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, BackendError> {
        Ok(demo_volumes::volumes())
    }

    fn analyze_volume(
        &self,
        letter: &str,
        cells: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<Analysis, BackendError> {
        let tidy = self.tidy.lock().is_ok_and(|t| t.contains(letter));
        let a = demo_volumes::analysis(letter, cells, tidy, now_unix())
            .ok_or_else(|| BackendError::Unsupported("file_system".into()))?;
        for p in (0..=100).step_by(5) {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(BackendError::Cancelled);
            }
            progress(p as u8);
            std::thread::sleep(Duration::from_millis(60));
        }
        Ok(a)
    }

    fn optimize_volume(
        &self,
        letter: &str,
        action: Action,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(optimize::Progress),
    ) -> Result<(), BackendError> {
        demo_volumes::simulate(action, true, cancel, progress)?;
        if action != Action::Retrim {
            if let Ok(mut t) = self.tidy.lock() {
                t.insert(letter.to_string());
            }
        }
        Ok(())
    }

    fn windows_optimize_schedule(&self) -> Option<bool> {
        Some(true)
    }
}

/// Invented speeds: sequential at start and end in MB/s, access time.
pub fn demo_reader(disk: u32, size: u64, sleep: bool) -> SimulatedReader {
    let (a, b, us) = match disk {
        0 => (2900.0, 2900.0, 70),
        1 => (185.0, 92.0, 13_500),
        2 => (480.0, 470.0, 110),
        3 => (390.0, 390.0, 180),
        _ => (28.0, 28.0, 900),
    };
    SimulatedReader::new(size, a, b, Duration::from_micros(us), sleep)
}

fn nvme_self_test_log(
    progress: Option<(SelfTestKind, u8)>,
    finished: &[(SelfTestKind, bool)],
) -> Vec<u8> {
    let mut b = vec![0u8; 564];
    for i in 0..20 {
        b[4 + i * 28] = 0x0f;
    }
    if let Some((kind, pct)) = progress {
        b[0] = if kind == SelfTestKind::Short { 1 } else { 2 };
        b[1] = pct;
    }
    // Newest first, then one older extended test from the past.
    let mut entries: Vec<(u8, u8, u64)> = finished
        .iter()
        .rev()
        .map(|(k, ok)| {
            let code = if *k == SelfTestKind::Short { 1 } else { 2 };
            (code, if *ok { 0 } else { 7 }, 5_212)
        })
        .collect();
    entries.push((2, 0, 4_830));
    for (i, (code, result, hours)) in entries.iter().take(20).enumerate() {
        let off = 4 + i * 28;
        b[off] = (code << 4) | result;
        b[off + 4..off + 12].copy_from_slice(&hours.to_le_bytes());
    }
    b
}

fn ata_self_test_log(finished: &[(SelfTestKind, bool)]) -> Vec<u8> {
    let mut b = vec![0u8; 512];
    b[0] = 1;
    let mut entries: Vec<(u8, u8, u16)> = vec![(1, 0x00, 9_120)];
    for (k, ok) in finished {
        let sub = if *k == SelfTestKind::Short { 1 } else { 2 };
        entries.push((sub, if *ok { 0x00 } else { 0x70 }, 9_480));
    }
    for (i, (sub, st, h)) in entries.iter().take(21).enumerate() {
        let off = 2 + i * 24;
        b[off] = *sub;
        b[off + 1] = *st;
        b[off + 2..off + 4].copy_from_slice(&h.to_le_bytes());
        if *st != 0 {
            b[off + 5..off + 9].copy_from_slice(&48_213_667u32.to_le_bytes());
        }
    }
    b[508] = entries.len().min(21) as u8;
    seal_smart(&mut b);
    b
}

fn nvme_good() -> RawDrive {
    let identify = NvmeIdentifyBuilder::new("KESTREL NX900 1TB", "KNX9A2210004417", "3B2QGXA7")
        .vendor(0x1d79)
        .capacity(1_000_204_886_016)
        .build();
    let health = NvmeHealthBuilder::new()
        .temperature_c(41)
        .spare(100, 10)
        .percentage_used(3)
        .data_units_read(61_820_114)
        .data_units_written(42_003_557)
        .host_reads(812_442_019)
        .host_writes(655_103_884)
        .busy_minutes(1_904)
        .power_cycles(1_284)
        .power_on_hours(5_212)
        .unsafe_shutdowns(37)
        .error_log_entries(12)
        .sensor_c(0, 41)
        .sensor_c(1, 46)
        .build();
    RawDrive {
        disk_number: 0,
        device_path: Some(r"\\?\demo#nvme#0".into()),
        descriptor: Some(device_descriptor(
            "NVMe",
            "KESTREL NX900 1TB",
            "3B2QGXA7",
            "E823_8FA6_BF53_0001_001B_448B_4A1C_9F21.",
            BUS_NVME,
            false,
        )),
        seek_penalty: Some(false),
        size_bytes: Some(1_000_204_886_016),
        temperature: Some(temperature_descriptor(41, 82, 85)),
        letters: vec!["C:".into()],
        pcie: Some(PcieLink {
            gen: 4,
            width: 4,
            max_gen: Some(4),
            max_width: Some(4),
        }),
        nvme: Some(NvmeRaw {
            transport: "storage_query".into(),
            identify: Some(identify),
            health: Some(health),
            selftest_log: None,
        }),
        ..Default::default()
    }
}

fn hdd_caution() -> RawDrive {
    let identify = AtaIdentifyBuilder::new("TERRAFORM HD4000 4TB", "TF4K21Q0ZB55", "TF01A400")
        .sectors(7_814_037_168)
        .hdd(5400)
        .physical_4k()
        .build();
    let (data, thr) = SmartBuilder::new()
        .attr(1, 0x2f, 200, 200, 51, 14)
        .attr(3, 0x27, 178, 172, 21, 6_083)
        .attr(4, 0x32, 99, 99, 0, 1_391)
        .attr(5, 0x33, 200, 200, 140, 0)
        .attr(7, 0x2e, 200, 200, 0, 0)
        .attr(9, 0x32, 88, 88, 0, 9_480)
        .attr(10, 0x32, 100, 100, 0, 0)
        .attr(11, 0x32, 100, 100, 0, 0)
        .attr(12, 0x32, 99, 99, 0, 1_377)
        .attr(192, 0x32, 200, 200, 0, 61)
        .attr(193, 0x32, 196, 196, 0, 13_602)
        .attr(194, 0x22, 114, 101, 0, 38)
        .attr(196, 0x32, 200, 200, 0, 0)
        .attr(197, 0x32, 200, 200, 0, 2)
        .attr(198, 0x30, 100, 253, 0, 0)
        .attr(199, 0x32, 200, 200, 0, 0)
        .attr(200, 0x08, 100, 253, 0, 0)
        .build();
    let devstats = DevStatsBuilder::new()
        .general(1_377, 9_480, 61_239_448_576, 98_331_002_112)
        .temperature(38, 47)
        .build();
    RawDrive {
        disk_number: 1,
        device_path: Some(r"\\?\demo#hdd#1".into()),
        descriptor: Some(device_descriptor(
            "",
            "TERRAFORM HD4000 4TB",
            "TF01A400",
            "TF4K21Q0ZB55",
            BUS_ATA_SATA,
            false,
        )),
        seek_penalty: Some(true),
        size_bytes: Some(4_000_787_030_016),
        letters: vec!["D:".into(), "H:".into()],
        ata: Some(AtaRaw {
            transport: "ata_pass_through".into(),
            identify: Some(identify),
            smart_data: Some(data),
            smart_thresholds: Some(thr),
            smart_status: Some(SmartStatus::Passed),
            devstats,
            selftest_log: None,
            selftest_log_ext: None,
        }),
        ..Default::default()
    }
}

fn ssd_bad() -> RawDrive {
    let identify = AtaIdentifyBuilder::new("SWIFTLINE S3 512GB", "SWL3P0512A77310", "S3FW1.07")
        .sectors(1_000_215_216)
        .ssd()
        .trim()
        .build();
    let (data, thr) = SmartBuilder::new()
        .attr(5, 0x33, 8, 8, 10, 1_024)
        .attr(9, 0x32, 100, 100, 0, 22_731)
        .attr(12, 0x32, 100, 100, 0, 3_118)
        .attr(171, 0x32, 100, 100, 0, 3)
        .attr(172, 0x32, 100, 100, 0, 0)
        .attr(174, 0x32, 100, 100, 0, 142)
        .attr(187, 0x32, 100, 100, 0, 17)
        .attr(194, 0x22, 64, 52, 0, 36)
        .attr(196, 0x32, 100, 100, 0, 61)
        .attr(197, 0x32, 100, 100, 0, 0)
        .attr(198, 0x30, 100, 100, 0, 9)
        .attr(199, 0x32, 100, 100, 0, 0)
        .attr(231, 0x13, 26, 26, 0, 26)
        .attr(241, 0x32, 100, 100, 0, 3_382_101)
        .attr(242, 0x32, 100, 100, 0, 2_947_118)
        .build();
    RawDrive {
        disk_number: 2,
        device_path: Some(r"\\?\demo#ssd#2".into()),
        descriptor: Some(device_descriptor(
            "",
            "SWIFTLINE S3 512GB",
            "S3FW1.07",
            "SWL3P0512A77310",
            BUS_ATA_SATA,
            false,
        )),
        seek_penalty: Some(false),
        size_bytes: Some(512_110_190_592),
        letters: vec!["E:".into()],
        ata: Some(AtaRaw {
            transport: "ata_pass_through".into(),
            identify: Some(identify),
            smart_data: Some(data),
            smart_thresholds: Some(thr),
            smart_status: Some(SmartStatus::Failing),
            devstats: Vec::new(),
            selftest_log: None,
            selftest_log_ext: None,
        }),
        ..Default::default()
    }
}

fn usb_ssd() -> RawDrive {
    let identify = AtaIdentifyBuilder::new("PORTA X2 1TB", "PX2B1T0099812", "PX2.0310")
        .sectors(1_953_525_168)
        .ssd()
        .trim()
        .build();
    let (data, thr) = SmartBuilder::new()
        .attr(5, 0x33, 100, 100, 10, 0)
        .attr(9, 0x32, 99, 99, 0, 1_206)
        .attr(12, 0x32, 99, 99, 0, 688)
        .attr(174, 0x32, 100, 100, 0, 94)
        .attr(187, 0x32, 100, 100, 0, 0)
        .attr(194, 0x22, 67, 55, 0, 33)
        .attr(197, 0x32, 100, 100, 0, 0)
        .attr(199, 0x32, 100, 100, 0, 0)
        .attr(241, 0x32, 100, 100, 0, 18_220_331_904)
        .build();
    let devstats = DevStatsBuilder::new()
        .general(688, 1_206, 18_220_331_904, 25_031_772_160)
        .solid_state(8)
        .temperature(33, 49)
        .build();
    RawDrive {
        disk_number: 3,
        device_path: Some(r"\\?\demo#usb#3".into()),
        descriptor: Some(device_descriptor(
            "PORTA",
            "X2 1TB",
            "0310",
            "PX2B1T0099812",
            BUS_USB,
            true,
        )),
        seek_penalty: Some(false),
        size_bytes: Some(1_000_204_886_016),
        letters: vec!["F:".into()],
        usb: Some(UsbIds {
            vid: 0x0bc2,
            pid: 0xab9a,
        }),
        ata: Some(AtaRaw {
            transport: "sat16".into(),
            identify: Some(identify),
            smart_data: Some(data),
            smart_thresholds: Some(thr),
            smart_status: Some(SmartStatus::Passed),
            devstats,
            selftest_log: None,
            selftest_log_ext: None,
        }),
        ..Default::default()
    }
}

fn usb_stick() -> RawDrive {
    RawDrive {
        disk_number: 4,
        device_path: Some(r"\\?\demo#stick#4".into()),
        descriptor: Some(device_descriptor(
            "Generic",
            "Flash Disk",
            "8.07",
            "",
            BUS_USB,
            true,
        )),
        seek_penalty: None,
        size_bytes: Some(62_008_590_336),
        letters: vec!["G:".into()],
        usb: Some(UsbIds {
            vid: 0x058f,
            pid: 0x6387,
        }),
        notes: vec!["sat16:sense=05/20/00".into(), "sat12:sense=05/20/00".into()],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dirtydisk_core::analyze_scan;
    use dirtydisk_core::model::{Health, Media, SmartState};
    use dirtydisk_core::winstructs::Bus;

    #[test]
    fn demo_drives_have_expected_status() {
        let b = DemoBackend::new();
        let r = analyze_scan(&b.scan().unwrap(), true);
        assert_eq!(r.drives.len(), 5);
        let h: Vec<_> = r.drives.iter().map(|d| d.assessment.health).collect();
        assert_eq!(
            h,
            [
                Health::Good,
                Health::Caution,
                Health::Bad,
                Health::Good,
                Health::Unknown
            ]
        );
        let nvme = &r.drives[0];
        assert_eq!(nvme.bus, Bus::Nvme);
        assert_eq!(nvme.assessment.percent, Some(97));
        assert_eq!(nvme.summary.temperature_c, Some(41));
        let hdd = &r.drives[1];
        assert_eq!(hdd.media, Media::Hdd);
        assert_eq!(hdd.assessment.percent, None);
        assert_eq!(hdd.assessment.reasons[0].key, "pending");
        let ssd = &r.drives[2];
        assert_eq!(ssd.assessment.percent, Some(26));
        assert_eq!(ssd.assessment.reasons[0].severity, Health::Bad);
        let usb = &r.drives[3];
        assert_eq!(usb.bus, Bus::Usb);
        assert_eq!(usb.assessment.percent, Some(92));
        match &r.drives[4].smart {
            SmartState::Unavailable { reason } => assert_eq!(reason, "usbNoPassthrough"),
            s => panic!("unexpected {s:?}"),
        }
    }

    #[test]
    fn demo_self_test_runs() {
        let b = DemoBackend::new();
        b.start_self_test(0, SelfTestKind::Short).unwrap();
        let r = dirtydisk_core::analyze(&b.read_drive(0).unwrap());
        assert!(r.self_test.running.is_some());
        b.abort_self_test(0).unwrap();
        let r = dirtydisk_core::analyze(&b.read_drive(0).unwrap());
        assert!(r.self_test.running.is_none());
        assert!(b.start_self_test(4, SelfTestKind::Short).is_err());
    }
}
