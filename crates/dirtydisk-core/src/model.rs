//! Data model: raw device answers (input, also the export format) and the
//! analysed drive report that the UI and the CLI show.

use crate::ata::devstats::LogPage;
use crate::ata::smart::SmartStatus;
use crate::winstructs::Bus;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Format tag of the raw export.
pub const RAW_FORMAT: &str = "dirtydisk-raw/1";

/// Everything one scan collected, unprocessed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawScan {
    pub format: String,
    pub app_version: String,
    /// Seconds since the Unix epoch.
    pub created: i64,
    pub elevated: bool,
    pub masked: bool,
    pub drives: Vec<RawDrive>,
}

/// Raw answers for one physical disk.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RawDrive {
    pub disk_number: u32,
    pub device_path: Option<String>,
    /// `STORAGE_DEVICE_DESCRIPTOR`.
    #[serde(with = "crate::bytes::hex_opt")]
    pub descriptor: Option<Vec<u8>>,
    /// From `StorageDeviceSeekPenaltyProperty`.
    pub seek_penalty: Option<bool>,
    /// From `IOCTL_DISK_GET_DRIVE_GEOMETRY_EX`.
    pub size_bytes: Option<u64>,
    /// `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`.
    #[serde(with = "crate::bytes::hex_opt")]
    pub temperature: Option<Vec<u8>>,
    pub letters: Vec<String>,
    pub pcie: Option<PcieLink>,
    pub usb: Option<UsbIds>,
    pub ata: Option<AtaRaw>,
    pub nvme: Option<NvmeRaw>,
    pub wmi: Option<WmiCounters>,
    /// Diagnostic notes from the backend, e.g. `ata_pt:error=5`.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PcieLink {
    pub gen: u8,
    pub width: u8,
    pub max_gen: Option<u8>,
    pub max_width: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbIds {
    pub vid: u16,
    pub pid: u16,
}

/// ATA answers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AtaRaw {
    /// `ata_pass_through`, `smart_ioctl`, `sat16` or `sat12`.
    pub transport: String,
    #[serde(with = "crate::bytes::hex_opt")]
    pub identify: Option<Vec<u8>>,
    #[serde(with = "crate::bytes::hex_opt")]
    pub smart_data: Option<Vec<u8>>,
    #[serde(with = "crate::bytes::hex_opt")]
    pub smart_thresholds: Option<Vec<u8>>,
    pub smart_status: Option<SmartStatus>,
    pub devstats: Vec<LogPage>,
    #[serde(with = "crate::bytes::hex_opt")]
    pub selftest_log: Option<Vec<u8>>,
    /// Page 0 of the extended self-test log (READ LOG EXT 07h), read only
    /// when the SMART self-test log (06h) is refused.
    #[serde(with = "crate::bytes::hex_opt")]
    pub selftest_log_ext: Option<Vec<u8>>,
}

/// NVMe answers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NvmeRaw {
    /// `storage_query`, `asmedia`, `realtek` or `jmicron`.
    pub transport: String,
    #[serde(with = "crate::bytes::hex_opt")]
    pub identify: Option<Vec<u8>>,
    #[serde(with = "crate::bytes::hex_opt")]
    pub health: Option<Vec<u8>>,
    #[serde(with = "crate::bytes::hex_opt")]
    pub selftest_log: Option<Vec<u8>>,
}

/// Values from `MSFT_StorageReliabilityCounter` (WMI fallback).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WmiCounters {
    pub temperature: Option<u32>,
    pub temperature_max: Option<u32>,
    pub wear: Option<u8>,
    pub power_on_hours: Option<u32>,
    pub read_errors_uncorrected: Option<u64>,
    pub read_errors_total: Option<u64>,
    pub write_errors_uncorrected: Option<u64>,
    pub start_stop_cycles: Option<u32>,
    pub load_unload_cycles: Option<u32>,
}

// ---------------------------------------------------------------------------
// Analysed report
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Media {
    Hdd,
    Ssd,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Health {
    Unknown,
    Good,
    Caution,
    Bad,
}

impl Health {
    pub fn key(self) -> &'static str {
        match self {
            Health::Unknown => "unknown",
            Health::Good => "good",
            Health::Caution => "caution",
            Health::Bad => "bad",
        }
    }

    /// Exit code used by the CLI: 0 good, 1 caution, 2 bad.
    pub fn exit_code(self) -> i32 {
        match self {
            Health::Good | Health::Unknown => 0,
            Health::Caution => 1,
            Health::Bad => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum Interface {
    Sata {
        current_gbps: Option<f32>,
        max_gbps: Option<f32>,
    },
    Pcie {
        gen: u8,
        width: u8,
    },
    Usb,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RowStatus {
    Ok,
    Info,
    Caution,
    Bad,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "unit", content = "v")]
pub enum Value {
    Count(u64),
    Hours(u64),
    Minutes(u64),
    Celsius(i32),
    Percent(u32),
    Bytes(u64),
    Raw(u64),
    Flags(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtaDetail {
    pub current: u8,
    pub worst: u8,
    pub threshold: Option<u8>,
    pub raw: u64,
    pub raw_hex: String,
    pub flags: u16,
    pub prefailure: bool,
}

/// One line of the "SMART values" table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartRow {
    /// Translation key, e.g. `ata.197` or `nvme.mediaErrors`.
    pub key: String,
    pub id: Option<u8>,
    pub value: Option<Value>,
    pub status: RowStatus,
    pub ata: Option<AtaDetail>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum SmartState {
    Available {
        /// `ata`, `nvme` or `wmi`.
        source: String,
        rows: Vec<SmartRow>,
    },
    Unavailable {
        /// `raid`, `virtual`, `usbNoPassthrough`, `smartDisabled`, `busy`,
        /// `accessDenied`, `notSupported` or `noData`.
        reason: String,
    },
}

/// Key figures for the tiles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub temperature_c: Option<i32>,
    pub temperature_max_c: Option<i32>,
    /// Highest temperature today, filled in from the history by the app.
    #[serde(default)]
    pub temperature_max_today_c: Option<i32>,
    pub temperature_limit_c: i32,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub bytes_written: Option<u64>,
    pub bytes_read: Option<u64>,
    /// Raw host-writes counter when the unit is unknown.
    pub host_writes_raw: Option<u64>,
    /// Percent of rated endurance used.
    pub wear_used: Option<u32>,
    pub wear_source: Option<String>,
    pub reallocated: Option<u64>,
    pub pending: Option<u64>,
    pub media_errors: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reason {
    /// Translation key below `reason.` in the language files.
    pub key: String,
    pub severity: Health,
    pub params: BTreeMap<String, serde_json::Value>,
}

impl Reason {
    pub fn new(key: &str, severity: Health) -> Self {
        Reason {
            key: key.into(),
            severity,
            params: BTreeMap::new(),
        }
    }

    pub fn with(mut self, name: &str, v: impl Into<serde_json::Value>) -> Self {
        self.params.insert(name.into(), v.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TempNotice {
    pub celsius: i32,
    pub limit: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    pub health: Health,
    /// Remaining life in percent (SSDs only).
    pub percent: Option<u8>,
    pub reasons: Vec<Reason>,
    pub temperature: Option<TempNotice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestEntry {
    pub kind: String,
    /// Translation key below `selftest.status.`.
    pub status: String,
    pub failed: bool,
    pub power_on_hours: u64,
    pub failing_lba: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelfTestInfo {
    pub supported: bool,
    /// `ata` or `nvme`.
    pub protocol: Option<String>,
    pub short_minutes: Option<u32>,
    pub extended_minutes: Option<u32>,
    /// A running test and how far it got (percent done).
    pub running: Option<RunningTest>,
    pub last_status: Option<String>,
    pub log: Vec<SelfTestEntry>,
    /// Self-tests are supported but the drive refused its self-test log.
    #[serde(default)]
    pub log_unavailable: bool,
    /// The drive answers SMART RETURN STATUS but refuses to hand out SMART
    /// data, as some hard drives do while their self-test runs.
    #[serde(default)]
    pub busy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningTest {
    pub kind: Option<String>,
    pub progress_percent: u8,
}

/// The analysed view of one drive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveReport {
    /// Stable within one scan: `disk<N>`.
    pub id: String,
    pub disk_number: u32,
    /// Identifies the physical drive across scans (history key).
    pub identity: String,
    pub model: String,
    pub serial: String,
    pub firmware: String,
    pub vendor: Option<String>,
    pub capacity_bytes: Option<u64>,
    pub bus: Bus,
    pub media: Media,
    pub rpm: Option<u16>,
    pub form_factor: Option<String>,
    pub interface: Option<Interface>,
    pub letters: Vec<String>,
    pub features: Vec<String>,
    pub standards: Vec<String>,
    pub logical_sector_size: Option<u32>,
    pub physical_sector_size: Option<u32>,
    pub protocol: Option<String>,
    pub transport: Option<String>,
    pub smart: SmartState,
    pub summary: Summary,
    pub assessment: Assessment,
    /// Changes since about a day ago, filled in from the history by the app.
    #[serde(default)]
    pub trends: Vec<Reason>,
    /// SSD lifetime forecast, filled in from the history by the app.
    #[serde(default)]
    pub forecast: Option<crate::forecast::Forecast>,
    pub self_test: SelfTestInfo,
}

/// Result of one scan as sent to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub created: i64,
    pub elevated: bool,
    pub demo: bool,
    pub drives: Vec<DriveReport>,
}

impl DriveReport {
    /// True when the drive delivered no SMART data at all.
    pub fn smart_unavailable(&self) -> bool {
        matches!(self.smart, SmartState::Unavailable { .. })
    }
}
