//! # dirtydisk-core
//!
//! Platform-independent part of DirtyDisk: parsers for ATA and NVMe data
//! structures, the SMART attribute table, the health assessment and the
//! data model shared by the app and the CLI. Nothing in here talks to a
//! device; the Windows backend hands raw buffers to [`analyze::analyze`].

pub mod analyze;
pub mod assess;
pub mod ata;
pub mod attrdb;
pub mod benchmark;
pub mod bytes;
pub mod forecast;
#[cfg(feature = "history")]
pub mod history;
pub mod mask;
pub mod model;
pub mod notify;
pub mod nvme;
pub mod optimize;
pub mod synth;
pub mod trend;
pub mod units;
pub mod vendor;
pub mod winstructs;

pub use analyze::{analyze, analyze_scan};
pub use model::*;
