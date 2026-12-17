//! Volumes: listing them, analysing where their files lie, and letting
//! Windows optimize them.
//!
//! The analysis only reads: the volume is opened for reading, files only
//! with `FILE_READ_ATTRIBUTES`, and the only requests are the file
//! system's own `FSCTL_GET_*` queries. Moving data is left to Windows'
//! `defrag.exe`.

use super::enumerate::{disks_of_volume, logical_letters};
use super::handle::wide;
use crate::BackendError;
use dirtydisk_core::bytes::{le_u32, le_u64};
use dirtydisk_core::optimize::{
    self, parse_progress, percent, runs, split_lines, Action, Analysis, Extent, MapBuilder,
    VolumeInfo, Worst,
};
use std::ffi::c_void;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetVolumeInformationW,
};
use windows_sys::Win32::System::Ioctl::{
    FSCTL_GET_NTFS_VOLUME_DATA, FSCTL_GET_RETRIEVAL_POINTERS, FSCTL_GET_VOLUME_BITMAP,
};
use windows_sys::Win32::System::Power::{
    GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED,
    SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

const DRIVE_FIXED: u32 = 3;
const ERROR_MORE_DATA: u32 = 234;
const ERROR_HANDLE_EOF: u32 = 38;
const FILE_READ_ATTRIBUTES: u32 = 0x80;
const FILE_SHARE_ALL: u32 = 0x7;
const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn os(context: &str, code: u32) -> BackendError {
    match code {
        5 => BackendError::NotElevated,
        c => BackendError::Os {
            context: context.into(),
            code: c,
        },
    }
}

/// `DeviceIoControl` on any handle. Returns the bytes written and the
/// error, if any; with `ERROR_MORE_DATA` the output still holds data.
fn ioctl(h: *mut c_void, code: u32, input: &[u8], output: &mut [u8]) -> (usize, Option<u32>) {
    let mut returned = 0u32;
    // SAFETY: both buffers are valid for their lengths; the call is
    // synchronous.
    let ok = unsafe {
        DeviceIoControl(
            h,
            code,
            input.as_ptr() as *const c_void,
            input.len() as u32,
            output.as_mut_ptr() as *mut c_void,
            output.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        (returned as usize, Some(unsafe { GetLastError() }))
    } else {
        (returned as usize, None)
    }
}

fn wide_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Volumes with a letter on fixed disks.
pub fn volumes() -> Vec<VolumeInfo> {
    let mut out = Vec::new();
    for letter in logical_letters() {
        let root = wide(&format!("{letter}:\\"));
        // SAFETY: `root` is a valid, NUL-terminated path.
        if unsafe { GetDriveTypeW(root.as_ptr()) } != DRIVE_FIXED {
            continue;
        }
        let mut label = [0u16; 261];
        let mut fs = [0u16; 261];
        let mut serial = 0u32;
        // SAFETY: buffers are sized as passed; null for unused outputs.
        let ok = unsafe {
            GetVolumeInformationW(
                root.as_ptr(),
                label.as_mut_ptr(),
                label.len() as u32,
                &mut serial,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                fs.as_mut_ptr(),
                fs.len() as u32,
            )
        };
        if ok == 0 {
            continue;
        }
        let (mut free, mut total) = (0u64, 0u64);
        // SAFETY: plain out-parameters.
        unsafe { GetDiskFreeSpaceExW(root.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) };
        out.push(VolumeInfo {
            letter: format!("{letter}:"),
            label: wide_to_string(&label),
            file_system: wide_to_string(&fs),
            size_bytes: total,
            free_bytes: free,
            serial: format!("{serial:08X}"),
            disk_numbers: disks_of_volume(letter),
        });
    }
    out
}

/// What `FSCTL_GET_NTFS_VOLUME_DATA` tells about the layout.
struct NtfsData {
    total_clusters: u64,
    free_clusters: u64,
    cluster_bytes: u64,
    record_bytes: u64,
    mft_bytes: u64,
    mft_start: u64,
}

fn ntfs_data(vol: *mut c_void) -> Result<NtfsData, BackendError> {
    let mut out = [0u8; 128];
    let (n, err) = ioctl(vol, FSCTL_GET_NTFS_VOLUME_DATA, &[], &mut out);
    if let Some(e) = err {
        // Not NTFS answers with "invalid function" or "not supported".
        return Err(match e {
            1 | 50 => BackendError::Unsupported("file_system".into()),
            e => os("ntfs_data", e),
        });
    }
    if n < 72 {
        return Err(BackendError::Unsupported("ntfs_data".into()));
    }
    Ok(NtfsData {
        total_clusters: le_u64(&out, 16),
        free_clusters: le_u64(&out, 24),
        cluster_bytes: u64::from(le_u32(&out, 44)).max(512),
        record_bytes: u64::from(le_u32(&out, 48)).max(256),
        mft_bytes: le_u64(&out, 56),
        mft_start: le_u64(&out, 64),
    })
}

/// Feeds the whole volume bitmap into the map.
fn read_bitmap(
    vol: *mut c_void,
    total: u64,
    map: &mut MapBuilder,
    cancel: &AtomicBool,
) -> Result<(), BackendError> {
    let mut out = vec![0u8; 1 << 20];
    let mut lcn = 0u64;
    while lcn < total {
        if cancel.load(Ordering::SeqCst) {
            return Err(BackendError::Cancelled);
        }
        let input = (lcn as i64).to_le_bytes();
        let (n, err) = ioctl(vol, FSCTL_GET_VOLUME_BITMAP, &input, &mut out);
        match err {
            None | Some(ERROR_MORE_DATA) => {}
            Some(e) => return Err(os("bitmap", e)),
        }
        if n < 16 {
            break;
        }
        let start = le_u64(&out, 0);
        let size = le_u64(&out, 8);
        let bits = ((n - 16) as u64 * 8).min(size);
        if bits == 0 {
            break;
        }
        map.add_bitmap(start, &out[16..n], bits);
        lcn = start + bits;
        if err.is_none() {
            break;
        }
    }
    Ok(())
}

/// Where the parts of one open file lie on the disk.
fn file_extents(file: *mut c_void, buf: &mut [u8]) -> Result<(u64, Vec<Extent>), u32> {
    let mut extents = Vec::new();
    let mut start_vcn = None;
    let mut vcn = 0u64;
    loop {
        let input = (vcn as i64).to_le_bytes();
        let (n, err) = ioctl(file, FSCTL_GET_RETRIEVAL_POINTERS, &input, buf);
        match err {
            None | Some(ERROR_MORE_DATA) => {}
            // Small files live inside the MFT and have no extents.
            Some(ERROR_HANDLE_EOF) => break,
            Some(e) => return Err(e),
        }
        if n < 16 {
            break;
        }
        let count = le_u32(buf, 0) as usize;
        if start_vcn.is_none() {
            start_vcn = Some(le_u64(buf, 8));
        }
        for i in 0..count {
            let off = 16 + i * 16;
            if off + 16 > n {
                break;
            }
            let next_vcn = le_u64(buf, off);
            let lcn = le_u64(buf, off + 8) as i64;
            extents.push(Extent {
                next_vcn,
                lcn: (lcn >= 0).then_some(lcn as u64),
            });
            vcn = next_vcn;
        }
        if err.is_none() || count == 0 {
            break;
        }
    }
    Ok((start_vcn.unwrap_or(0), extents))
}

fn display_path(p: &Path) -> String {
    let s = p.display().to_string();
    s.strip_prefix(r"\\?\").map(str::to_string).unwrap_or(s)
}

/// Analyses one volume. Reads only.
pub fn analyze(
    letter: &str,
    cells: usize,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(u8),
) -> Result<Analysis, BackendError> {
    let started = Instant::now();
    let vol = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_ALL)
        .open(format!(r"\\.\{letter}"))
        .map_err(|e| os("open_volume", e.raw_os_error().unwrap_or(0) as u32))?;
    let vh = vol.as_raw_handle();
    let nt = ntfs_data(vh)?;
    let mut map = MapBuilder::new(nt.total_clusters, cells);
    progress(1);
    read_bitmap(vh, nt.total_clusters, &mut map, cancel)?;
    map.add_system(nt.mft_start, nt.mft_bytes.div_ceil(nt.cluster_bytes));
    progress(5);

    // Every MFT record is at most one file: enough for a rough percentage.
    let records = (nt.mft_bytes / nt.record_bytes).max(1);
    let mut buf = vec![0u8; 64 * 1024];
    let mut worst = Worst::new(15);
    let (mut files, mut frag_files, mut fragments, mut skipped) = (0u64, 0u64, 0u64, 0u64);
    let (mut file_bytes, mut frag_bytes) = (0u64, 0u64);
    let mut dirs: Vec<PathBuf> = vec![PathBuf::from(format!(r"\\?\{letter}\"))];
    let mut last_pct = 5u8;
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            // Junctions and links point elsewhere; their target is counted
            // where it lives.
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                dirs.push(entry.path());
                continue;
            }
            files += 1;
            if files % 64 == 0 {
                if cancel.load(Ordering::SeqCst) {
                    return Err(BackendError::Cancelled);
                }
                let pct = (5 + files * 94 / records).min(99) as u8;
                if pct != last_pct {
                    last_pct = pct;
                    progress(pct);
                }
            }
            let path = entry.path();
            let Ok(f) = std::fs::OpenOptions::new()
                .access_mode(FILE_READ_ATTRIBUTES)
                .share_mode(FILE_SHARE_ALL)
                .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
                .open(&path)
            else {
                skipped += 1;
                continue;
            };
            let Ok((start_vcn, extents)) = file_extents(f.as_raw_handle(), &mut buf) else {
                skipped += 1;
                continue;
            };
            let r = runs(start_vcn, &extents);
            let clusters: u64 = r.iter().map(|(_, l)| l).sum();
            let bytes = clusters * nt.cluster_bytes;
            file_bytes += bytes;
            if r.len() > 1 {
                frag_files += 1;
                fragments += r.len() as u64;
                frag_bytes += bytes;
                for (s, l) in &r {
                    map.add_fragmented(*s, *l);
                }
                let size = entry.metadata().map(|m| m.len()).unwrap_or(bytes);
                worst.offer(|| display_path(&path), size, r.len() as u64);
            }
        }
    }
    progress(100);
    Ok(Analysis {
        ts: crate::now_unix(),
        letter: letter.to_string(),
        cluster_bytes: nt.cluster_bytes,
        total_clusters: nt.total_clusters,
        free_clusters: nt.free_clusters,
        files,
        fragmented_files: frag_files,
        fragments,
        fragmented_bytes: frag_bytes,
        fragmented_percent: percent(frag_bytes, file_bytes),
        skipped,
        map: map.finish(),
        worst: worst.into_vec(),
        seconds: started.elapsed().as_secs_f64(),
    })
}

/// True when the PC runs on battery.
fn on_battery() -> bool {
    // SAFETY: the struct is plain data filled by the call.
    let mut st: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    unsafe { GetSystemPowerStatus(&mut st) != 0 && st.ACLineStatus == 0 }
}

/// Keeps the PC from going to sleep while it lives.
struct StayAwake;

impl StayAwake {
    fn new() -> Self {
        // SAFETY: only sets a flag for the calling thread.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
        StayAwake
    }
}

impl Drop for StayAwake {
    fn drop(&mut self) {
        // SAFETY: see `new`.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}

fn system_tool(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    PathBuf::from(root).join("System32").join(name)
}

/// Runs `defrag.exe` for each step of `action`, following its progress.
pub fn optimize(
    letter: &str,
    action: Action,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(optimize::Progress),
) -> Result<(), BackendError> {
    if on_battery() {
        return Err(BackendError::Busy("on_battery".into()));
    }
    let _awake = StayAwake::new();
    for args in action.runs() {
        run_defrag(letter, args, cancel, progress)?;
    }
    Ok(())
}

fn run_defrag(
    letter: &str,
    args: &[&str],
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(optimize::Progress),
) -> Result<(), BackendError> {
    let mut child = Command::new(system_tool("defrag.exe"))
        .arg(letter)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| BackendError::Other(format!("defrag.exe: {e}")))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| BackendError::Other("defrag.exe: no output".into()))?;
    let (tx, rx) = mpsc::channel::<String>();
    let reader = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut pending = String::new();
        while let Ok(n) = stdout.read(&mut buf) {
            if n == 0 {
                break;
            }
            // The console code page does not matter: only digits, `%` and
            // ASCII parts of the labels are looked at.
            pending.push_str(&String::from_utf8_lossy(&buf[..n]));
            if let Some(cut) = pending.rfind(['\r', '\n']) {
                for line in split_lines(&pending[..cut]) {
                    if tx.send(line.to_string()).is_err() {
                        return;
                    }
                }
                pending.drain(..=cut);
            }
        }
        for line in split_lines(&pending) {
            let _ = tx.send(line.to_string());
        }
    });
    let mut tail: Vec<String> = Vec::new();
    loop {
        if cancel.load(Ordering::SeqCst) {
            // Windows stops between two file moves; each move is finished
            // or not done at all, so no data is lost.
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            return Err(BackendError::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(line) => {
                if let Some(p) = parse_progress(&line) {
                    progress(p);
                }
                tail.push(line);
                if tail.len() > 6 {
                    tail.remove(0);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    let _ = reader.join();
    let status = child
        .wait()
        .map_err(|e| BackendError::Other(format!("defrag.exe: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(BackendError::Other(format!(
            "defrag.exe {}: {}",
            status.code().unwrap_or(-1),
            tail.join(" / ")
        )))
    }
}

/// Is Windows' own "ScheduledDefrag" task enabled? `None` if unknown.
pub fn schedule_enabled() -> Option<bool> {
    let out = Command::new(system_tool("schtasks.exe"))
        .args([
            "/Query",
            "/TN",
            r"\Microsoft\Windows\Defrag\ScheduledDefrag",
            "/XML",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    // The XML may come as UTF-16; dropping the zero bytes is enough here.
    let text: String = out
        .stdout
        .iter()
        .filter(|&&b| b != 0)
        .map(|&b| b as char)
        .collect();
    optimize::schedule_from_task_xml(&text)
}
