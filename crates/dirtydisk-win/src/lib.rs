//! Disk access for DirtyDisk.
//!
//! [`DiskBackend`] is the only interface the app and the CLI use. The
//! Windows implementation talks to the devices with read-only IOCTLs; the
//! [`demo::DemoBackend`] returns synthetic drives that run through the same
//! parsers, so the UI can be shown and tested without real hardware.

pub mod collect;
pub mod demo;
pub mod demo_history;
pub mod demo_volumes;
#[cfg(windows)]
mod windows;

use dirtydisk_core::benchmark::{BenchResult, Progress};
use dirtydisk_core::optimize::{self, Action, Analysis, VolumeInfo};
use dirtydisk_core::{RawDrive, RawScan};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
pub use windows::WindowsBackend;

/// Which self-test to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SelfTestKind {
    Short,
    Extended,
}

#[derive(Debug, thiserror::Error, Serialize)]
#[serde(rename_all = "camelCase", tag = "code", content = "detail")]
pub enum BackendError {
    /// The process lacks administrator rights.
    #[error("administrator rights are required")]
    NotElevated,
    #[error("drive {0} not found")]
    NotFound(u32),
    /// The device or driver does not support the request.
    #[error("not supported: {0}")]
    Unsupported(String),
    /// The drive is busy with something that must not be disturbed.
    #[error("busy: {0}")]
    Busy(String),
    #[error("cancelled")]
    Cancelled,
    #[error("{context} failed (Windows error {code})")]
    Os { context: String, code: u32 },
    #[error("{0}")]
    Other(String),
}

/// Access to the physical drives of the machine.
pub trait DiskBackend: Send + Sync {
    /// Short name for logs and the about dialog.
    fn name(&self) -> &'static str;

    /// True when the process runs with administrator rights.
    fn is_elevated(&self) -> bool;

    /// Reads all physical drives. Only read-only commands are sent.
    fn scan(&self) -> Result<RawScan, BackendError>;

    /// Re-reads one drive, e.g. to follow a running self-test.
    fn read_drive(&self, disk_number: u32) -> Result<RawDrive, BackendError>;

    /// Starts a device self-test. Only called after an explicit user action.
    fn start_self_test(&self, disk_number: u32, kind: SelfTestKind) -> Result<(), BackendError>;

    /// Aborts a running self-test.
    fn abort_self_test(&self, disk_number: u32) -> Result<(), BackendError>;

    /// Measures the read speed. Only reads: the disk is opened without
    /// write access, so Windows itself would refuse a write. Only called
    /// after an explicit user action.
    fn read_benchmark(
        &self,
        disk_number: u32,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<BenchResult, BackendError>;

    /// Volumes with a drive letter on fixed disks.
    fn volumes(&self) -> Result<Vec<VolumeInfo>, BackendError>;

    /// Reads where the files of a volume lie and builds a block map with
    /// `cells` cells. Reads only the file system's bookkeeping.
    fn analyze_volume(
        &self,
        letter: &str,
        cells: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<Analysis, BackendError>;

    /// Lets Windows optimize a volume (`defrag.exe`). The caller checks
    /// [`optimize::policy`] first. Only called after an explicit user
    /// action. Cancelling stops Windows between two file moves.
    fn optimize_volume(
        &self,
        letter: &str,
        action: Action,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(optimize::Progress),
    ) -> Result<(), BackendError>;

    /// Whether Windows' own weekly "Optimize drives" task is on.
    fn windows_optimize_schedule(&self) -> Option<bool> {
        None
    }
}

/// `D:`, `d` or `D:\` to `D:`; `None` for anything else.
pub fn normalize_letter(s: &str) -> Option<String> {
    let t = s.trim().trim_end_matches(['\\', '/']);
    let t = t.strip_suffix(':').unwrap_or(t);
    let mut chars = t.chars();
    let c = chars.next()?;
    if chars.next().is_some() || !c.is_ascii_alphabetic() {
        return None;
    }
    Some(format!("{}:", c.to_ascii_uppercase()))
}

/// Maps a read test error to a backend error.
pub fn bench_error(e: dirtydisk_core::benchmark::BenchError) -> BackendError {
    use dirtydisk_core::benchmark::BenchError;
    match e {
        BenchError::Cancelled => BackendError::Cancelled,
        BenchError::TooSmall => BackendError::Unsupported("too_small".into()),
        e @ BenchError::Read { .. } => BackendError::Other(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_letters() {
        assert_eq!(normalize_letter("d").as_deref(), Some("D:"));
        assert_eq!(normalize_letter("D:").as_deref(), Some("D:"));
        assert_eq!(normalize_letter(" c:\\ ").as_deref(), Some("C:"));
        assert_eq!(normalize_letter("DD:"), None);
        assert_eq!(normalize_letter("1:"), None);
        assert_eq!(normalize_letter(""), None);
    }
}

/// Current Unix time in seconds.
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Local wall-clock time, for schedules the user sets in local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    /// 1 to 12.
    pub month: u32,
    /// 1 to 31.
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// The current local time. Outside Windows (demo and tests) this is UTC.
pub fn local_time() -> LocalTime {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::SYSTEMTIME;
        use windows_sys::Win32::System::SystemInformation::GetLocalTime;
        // SAFETY: GetLocalTime only fills the struct it is given.
        let mut st: SYSTEMTIME = unsafe { std::mem::zeroed() };
        unsafe { GetLocalTime(&mut st) };
        LocalTime {
            year: i32::from(st.wYear),
            month: u32::from(st.wMonth),
            day: u32::from(st.wDay),
            hour: u32::from(st.wHour),
            minute: u32::from(st.wMinute),
        }
    }
    #[cfg(not(windows))]
    {
        let (year, month, day, hour, minute) = dirtydisk_core::units::civil_from_unix(now_unix());
        LocalTime {
            year: year as i32,
            month,
            day,
            hour,
            minute,
        }
    }
}

/// Picks the backend: the demo when asked for, otherwise the platform one.
pub fn create_backend(demo: bool, options: BackendOptions) -> Box<dyn DiskBackend> {
    if demo {
        return Box::new(demo::DemoBackend::new());
    }
    #[cfg(windows)]
    {
        Box::new(WindowsBackend::new(options))
    }
    #[cfg(not(windows))]
    {
        let _ = options;
        Box::new(demo::DemoBackend::new())
    }
}

/// Switches for the Windows backend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackendOptions {
    /// Query known NVMe-to-USB bridges with their vendor pass-through.
    pub usb_nvme_bridges: bool,
    /// Ask WMI when direct access fails.
    pub wmi_fallback: bool,
}
