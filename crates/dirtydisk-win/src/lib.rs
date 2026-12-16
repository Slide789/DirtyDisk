//! Disk access for DirtyDisk.
//!
//! [`DiskBackend`] is the only interface the app and the CLI use. The
//! Windows implementation talks to the devices with read-only IOCTLs; the
//! [`demo::DemoBackend`] returns synthetic drives that run through the same
//! parsers, so the UI can be shown and tested without real hardware.

pub mod collect;
pub mod demo;
pub mod demo_history;
#[cfg(windows)]
mod windows;

use dirtydisk_core::benchmark::{BenchResult, Progress};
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

/// Current Unix time in seconds.
pub fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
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
