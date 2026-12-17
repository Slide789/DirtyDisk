//! Windows implementation of [`DiskBackend`].

mod ata;
mod enumerate;
mod handle;
mod scsi;
mod storage;
mod volume;

use crate::collect::{
    bridge_for, collect_ata, collect_ata_quiet, collect_nvme, self_test_in_progress, AtaTransport,
    BridgeNvme, Sat,
};
use crate::{bench_error, now_unix, BackendError, BackendOptions, DiskBackend, SelfTestKind};
use ata::{AtaPassThrough, SmartIoctl};
use dirtydisk_core::ata::commands::{
    AtaCommand, SELF_TEST_ABORT, SELF_TEST_EXTENDED, SELF_TEST_SHORT,
};
use dirtydisk_core::benchmark::{self, BenchResult, BlockReader, Plan, Progress};
use dirtydisk_core::model::{AtaRaw, RawDrive, RawScan, RAW_FORMAT};
use dirtydisk_core::nvme::commands as nvmecmd;
use dirtydisk_core::optimize::{self, Action, Analysis, VolumeInfo};
use dirtydisk_core::winstructs::{parse_device_descriptor, Bus};
use enumerate::{disk_interfaces, letters_by_disk, pcie_link, usb_ids};
use handle::{err_note, Handle};
use scsi::ScsiPassThrough;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use storage::StorageQueryNvme;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub struct WindowsBackend {
    options: BackendOptions,
    /// Serialises device access: one scan or command at a time.
    lock: Mutex<()>,
    /// ATA disks with a self-test DirtyDisk started, polled quietly until
    /// SMART data says the test is over.
    testing: Mutex<HashMap<u32, Instant>>,
}

/// Longest time a disk is polled quietly after a test start.
const QUIET_MAX: Duration = Duration::from_secs(24 * 3600);

impl WindowsBackend {
    pub fn new(options: BackendOptions) -> Self {
        WindowsBackend {
            options,
            lock: Mutex::new(()),
            testing: Mutex::new(HashMap::new()),
        }
    }

    fn find(&self, disk_number: u32) -> Result<(String, u32), BackendError> {
        for d in disk_interfaces() {
            if let Ok(h) = Handle::open_device(&d.path) {
                if storage::device_number(&h) == Some(disk_number) {
                    return Ok((d.path, d.devinst));
                }
            }
        }
        Err(BackendError::NotFound(disk_number))
    }

    fn quiet(&self, disk_number: u32) -> bool {
        let Ok(mut t) = self.testing.lock() else {
            return false;
        };
        t.retain(|_, at| at.elapsed() < QUIET_MAX);
        t.contains_key(&disk_number)
    }

    fn set_testing(&self, disk_number: u32, on: bool) {
        if let Ok(mut t) = self.testing.lock() {
            if on {
                t.insert(disk_number, Instant::now());
            } else {
                t.remove(&disk_number);
            }
        }
    }

    fn read_one(&self, path: &str, devinst: u32, letters: &[String]) -> Option<RawDrive> {
        let h = match Handle::open_device(path) {
            Ok(h) => h,
            Err(_) => return None,
        };
        let disk_number = storage::device_number(&h)?;
        let mut d = RawDrive {
            disk_number,
            device_path: Some(path.to_string()),
            letters: letters.to_vec(),
            ..Default::default()
        };
        if !h.read_write {
            d.notes.push("open:access_denied".into());
        }
        match storage::device_descriptor(&h) {
            Ok(b) => d.descriptor = Some(b),
            Err(e) => d.notes.push(format!("descriptor:{}", err_note(e))),
        }
        d.seek_penalty = storage::seek_penalty(&h);
        d.size_bytes = storage::disk_size(&h);
        d.temperature = storage::temperature(&h);

        let bus = d
            .descriptor
            .as_deref()
            .and_then(parse_device_descriptor)
            .map(|x| Bus::from_storage_bus_type(x.bus_type))
            .unwrap_or(Bus::Other);

        match bus {
            Bus::Virtual | Bus::Spaces | Bus::Sd | Bus::Mmc => {}
            Bus::Nvme => {
                d.pcie = pcie_link(devinst);
                d.nvme = collect_nvme(&StorageQueryNvme { handle: &h }, &mut d.notes);
            }
            Bus::Usb => {
                d.usb = usb_ids(devinst);
                self.read_usb(&h, &mut d);
            }
            _ => {
                // RAID controllers sometimes expose NVMe disks unchanged.
                if bus == Bus::Raid || bus == Bus::Scsi {
                    d.nvme = collect_nvme(&StorageQueryNvme { handle: &h }, &mut d.notes);
                }
                if d.nvme.is_none() {
                    let quiet = self.quiet(disk_number);
                    let collect: fn(&dyn AtaTransport, &mut Vec<String>) -> Option<AtaRaw> =
                        if quiet {
                            collect_ata_quiet
                        } else {
                            collect_ata
                        };
                    let ioctl = SmartIoctl {
                        handle: &h,
                        drive: (disk_number & 0xff) as u8,
                    };
                    d.ata = collect(&AtaPassThrough { handle: &h }, &mut d.notes);
                    match &d.ata {
                        None => d.ata = collect(&ioctl, &mut d.notes),
                        // Pass-through reached the drive but SMART data was
                        // refused: the driver's own SMART path may still get
                        // it (CrystalDiskInfo read a WD5000AAKX that way).
                        Some(a) if a.smart_data.is_none() => {
                            if let Some(b) =
                                collect(&ioctl, &mut d.notes).filter(|b| b.smart_data.is_some())
                            {
                                d.ata = Some(b);
                            }
                        }
                        Some(_) => {}
                    }
                    if quiet {
                        let done = d
                            .ata
                            .as_ref()
                            .and_then(|a| a.smart_data.as_deref())
                            .is_some_and(|s| !self_test_in_progress(s));
                        if done {
                            self.set_testing(disk_number, false);
                        }
                    }
                }
            }
        }
        Some(d)
    }

    fn read_usb(&self, h: &Handle, d: &mut RawDrive) {
        let scsi = ScsiPassThrough { handle: h };
        if let Some(b) = d
            .usb
            .and_then(|u| bridge_for(u.vid, u.pid))
            .filter(|_| self.options.usb_nvme_bridges)
        {
            d.nvme = collect_nvme(
                &BridgeNvme {
                    scsi: &scsi,
                    bridge: b,
                },
                &mut d.notes,
            );
            if d.nvme.is_some() {
                return;
            }
        }
        d.ata = collect_ata(
            &Sat {
                scsi: &scsi,
                use_16: true,
            },
            &mut d.notes,
        )
        .or_else(|| {
            collect_ata(
                &Sat {
                    scsi: &scsi,
                    use_16: false,
                },
                &mut d.notes,
            )
        });
    }

    fn with_drive<T>(
        &self,
        disk_number: u32,
        f: impl FnOnce(&Handle, &RawDrive) -> Result<T, BackendError>,
    ) -> Result<T, BackendError> {
        if !self.is_elevated() {
            return Err(BackendError::NotElevated);
        }
        let _g = self
            .lock
            .lock()
            .map_err(|_| BackendError::Other("lock".into()))?;
        let (path, devinst) = self.find(disk_number)?;
        let d = self
            .read_one(&path, devinst, &[])
            .ok_or(BackendError::NotFound(disk_number))?;
        let h = Handle::open_device(&path).map_err(|c| BackendError::Os {
            context: "open".into(),
            code: c,
        })?;
        f(&h, &d)
    }

    fn ata_self_test(&self, h: &Handle, d: &RawDrive, sub: u8) -> Result<(), BackendError> {
        let cmd =
            AtaCommand::smart_self_test(sub).map_err(|e| BackendError::Other(e.to_string()))?;
        let ata = d
            .ata
            .as_ref()
            .ok_or_else(|| BackendError::Unsupported("ata".into()))?;
        let res = match ata.transport.as_str() {
            "ata_pass_through" => {
                crate::collect::AtaTransport::exec(&AtaPassThrough { handle: h }, &cmd)
            }
            "smart_ioctl" => crate::collect::AtaTransport::exec(
                &SmartIoctl {
                    handle: h,
                    drive: (d.disk_number & 0xff) as u8,
                },
                &cmd,
            ),
            "sat16" | "sat12" => {
                let scsi = ScsiPassThrough { handle: h };
                crate::collect::AtaTransport::exec(
                    &Sat {
                        scsi: &scsi,
                        use_16: ata.transport == "sat16",
                    },
                    &cmd,
                )
            }
            other => return Err(BackendError::Unsupported(other.into())),
        };
        res.map(|_| ()).map_err(BackendError::Unsupported)
    }
}

impl DiskBackend for WindowsBackend {
    fn name(&self) -> &'static str {
        "windows"
    }

    fn is_elevated(&self) -> bool {
        is_elevated()
    }

    fn scan(&self) -> Result<RawScan, BackendError> {
        let _g = self
            .lock
            .lock()
            .map_err(|_| BackendError::Other("lock".into()))?;
        let elevated = is_elevated();
        let letters = letters_by_disk();
        let mut drives: Vec<RawDrive> = Vec::new();
        for iface in disk_interfaces() {
            let empty = Vec::new();
            // The disk number is only known after opening; letters are
            // filled in afterwards.
            if let Some(mut d) = self.read_one(&iface.path, iface.devinst, &empty) {
                d.letters = letters.get(&d.disk_number).cloned().unwrap_or_default();
                if !drives.iter().any(|x| x.disk_number == d.disk_number) {
                    drives.push(d);
                }
            }
        }
        drives.sort_by_key(|d| d.disk_number);
        Ok(RawScan {
            format: RAW_FORMAT.into(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            created: now_unix(),
            elevated,
            masked: false,
            drives,
        })
    }

    fn read_drive(&self, disk_number: u32) -> Result<RawDrive, BackendError> {
        let _g = self
            .lock
            .lock()
            .map_err(|_| BackendError::Other("lock".into()))?;
        let (path, devinst) = self.find(disk_number)?;
        let mut d = self
            .read_one(&path, devinst, &[])
            .ok_or(BackendError::NotFound(disk_number))?;
        d.letters = letters_by_disk().remove(&disk_number).unwrap_or_default();
        Ok(d)
    }

    fn start_self_test(&self, disk_number: u32, kind: SelfTestKind) -> Result<(), BackendError> {
        self.with_drive(disk_number, |h, d| {
            if let Some(n) = &d.nvme {
                if n.transport != "storage_query" {
                    return Err(BackendError::Unsupported("bridge".into()));
                }
                let code = match kind {
                    SelfTestKind::Short => nvmecmd::SELF_TEST_SHORT,
                    SelfTestKind::Extended => nvmecmd::SELF_TEST_EXTENDED,
                };
                let cmd = nvmecmd::NvmeAdmin::device_self_test(code)
                    .map_err(|e| BackendError::Other(e.to_string()))?;
                return storage::nvme_protocol_command(h, &cmd).map_err(BackendError::Unsupported);
            }
            let sub = match kind {
                SelfTestKind::Short => SELF_TEST_SHORT,
                SelfTestKind::Extended => SELF_TEST_EXTENDED,
            };
            self.ata_self_test(h, d, sub)?;
            self.set_testing(disk_number, true);
            Ok(())
        })
    }

    fn abort_self_test(&self, disk_number: u32) -> Result<(), BackendError> {
        self.with_drive(disk_number, |h, d| {
            if d.nvme.is_some() {
                let cmd = nvmecmd::NvmeAdmin::device_self_test(nvmecmd::SELF_TEST_ABORT)
                    .map_err(|e| BackendError::Other(e.to_string()))?;
                return storage::nvme_protocol_command(h, &cmd).map_err(BackendError::Unsupported);
            }
            self.ata_self_test(h, d, SELF_TEST_ABORT)?;
            self.set_testing(disk_number, false);
            Ok(())
        })
    }

    fn read_benchmark(
        &self,
        disk_number: u32,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(Progress),
    ) -> Result<BenchResult, BackendError> {
        if !self.is_elevated() {
            return Err(BackendError::NotElevated);
        }
        // A self-test DirtyDisk started is still running: reading now would
        // slow it down and give wrong numbers.
        if self.quiet(disk_number) {
            return Err(BackendError::Busy("self_test".into()));
        }
        // No device lock: scans may run meanwhile, they only send a few
        // small queries. GENERIC_READ only, never write access.
        let path = format!(r"\\.\PhysicalDrive{disk_number}");
        let h = Handle::open_read_only_unbuffered(&path).map_err(|c| match c {
            2 | 3 => BackendError::NotFound(disk_number),
            c => BackendError::Os {
                context: "open".into(),
                code: c,
            },
        })?;
        let (size, sector) = storage::size_and_sector(&h)
            .filter(|(s, _)| *s > 0)
            .ok_or_else(|| BackendError::Unsupported("size".into()))?;
        let sector = if sector.is_power_of_two() && sector >= 512 {
            sector
        } else {
            512
        };
        benchmark::run(
            &mut DiskReader { handle: &h },
            size,
            sector,
            &Plan::STANDARD,
            now_unix(),
            cancel,
            progress,
        )
        .map_err(bench_error)
    }

    fn volumes(&self) -> Result<Vec<VolumeInfo>, BackendError> {
        Ok(volume::volumes())
    }

    fn analyze_volume(
        &self,
        letter: &str,
        cells: usize,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(u8),
    ) -> Result<Analysis, BackendError> {
        if !self.is_elevated() {
            return Err(BackendError::NotElevated);
        }
        volume::analyze(letter, cells, cancel, progress)
    }

    fn optimize_volume(
        &self,
        letter: &str,
        action: Action,
        cancel: &AtomicBool,
        progress: &mut dyn FnMut(optimize::Progress),
    ) -> Result<(), BackendError> {
        if !self.is_elevated() {
            return Err(BackendError::NotElevated);
        }
        // A self-test DirtyDisk started is still running on that disk.
        let disk = letter.chars().next().map(enumerate::disks_of_volume);
        if disk.unwrap_or_default().iter().any(|d| self.quiet(*d)) {
            return Err(BackendError::Busy("self_test".into()));
        }
        volume::optimize(letter, action, cancel, progress)
    }

    fn windows_optimize_schedule(&self) -> Option<bool> {
        volume::schedule_enabled()
    }
}

/// Reads raw sectors through a read-only handle.
struct DiskReader<'a> {
    handle: &'a Handle,
}

impl BlockReader for DiskReader<'_> {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), String> {
        match self.handle.read_at(offset, buf) {
            Ok(n) if n == buf.len() => Ok(()),
            Ok(n) => Err(format!("short read ({n} of {} bytes)", buf.len())),
            Err(c) => Err(err_note(c)),
        }
    }
}

/// True if the current process token is elevated.
pub fn is_elevated() -> bool {
    // SAFETY: standard token query with correctly sized output.
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = 0u32;
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut u32).cast(),
            4,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation != 0
    }
}

// Layout checks against the SDK sizes on x64.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(
        std::mem::size_of::<windows_sys::Win32::Storage::IscsiDisc::ATA_PASS_THROUGH_EX>() == 48
    );
    assert!(
        std::mem::size_of::<windows_sys::Win32::Storage::IscsiDisc::SCSI_PASS_THROUGH_DIRECT>()
            == 56
    );
    assert!(
        std::mem::size_of::<windows_sys::Win32::System::Ioctl::STORAGE_PROTOCOL_COMMAND>() == 84
    );
};
