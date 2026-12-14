//! `IOCTL_SCSI_PASS_THROUGH_DIRECT`, used for SAT and USB bridges.

use super::handle::{err_note, Handle};
use crate::collect::{ScsiDir, ScsiExec, ScsiResult};
use std::alloc::{alloc_zeroed, dealloc, Layout};
use std::mem::{offset_of, size_of};
use windows_sys::Win32::Storage::IscsiDisc::{
    IOCTL_SCSI_PASS_THROUGH_DIRECT, SCSI_PASS_THROUGH_DIRECT,
};

const SCSI_IOCTL_DATA_IN: u8 = 1;
const SCSI_IOCTL_DATA_UNSPECIFIED: u8 = 2;

#[repr(C)]
struct SptdWithSense {
    sptd: SCSI_PASS_THROUGH_DIRECT,
    filler: u32,
    sense: [u8; 32],
}

/// Page-aligned buffer, as many adapters need for direct transfers.
struct Aligned {
    ptr: *mut u8,
    layout: Layout,
}

impl Aligned {
    fn new(len: usize) -> Option<Aligned> {
        let layout = Layout::from_size_align(len.max(512), 4096).ok()?;
        // SAFETY: layout has non-zero size.
        let ptr = unsafe { alloc_zeroed(layout) };
        if ptr.is_null() {
            None
        } else {
            Some(Aligned { ptr, layout })
        }
    }
    fn slice(&self, len: usize) -> &[u8] {
        // SAFETY: ptr is valid for layout.size() bytes and len <= that.
        unsafe { std::slice::from_raw_parts(self.ptr, len.min(self.layout.size())) }
    }
}

impl Drop for Aligned {
    fn drop(&mut self) {
        // SAFETY: allocated with the same layout.
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

pub struct ScsiPassThrough<'a> {
    pub handle: &'a Handle,
}

impl ScsiExec for ScsiPassThrough<'_> {
    fn exec(&self, cdb: &[u8], dir: ScsiDir) -> Result<ScsiResult, String> {
        if cdb.len() > 16 {
            return Err("cdb too long".into());
        }
        let len = match dir {
            ScsiDir::In(n) => n,
            ScsiDir::None => 0,
        };
        let data = Aligned::new(len).ok_or("alloc")?;
        let mut s = Box::new(SptdWithSense {
            sptd: SCSI_PASS_THROUGH_DIRECT::default(),
            filler: 0,
            sense: [0; 32],
        });
        s.sptd.Length = size_of::<SCSI_PASS_THROUGH_DIRECT>() as u16;
        s.sptd.CdbLength = cdb.len() as u8;
        s.sptd.SenseInfoLength = 32;
        s.sptd.SenseInfoOffset = offset_of!(SptdWithSense, sense) as u32;
        s.sptd.DataIn = if len > 0 {
            SCSI_IOCTL_DATA_IN
        } else {
            SCSI_IOCTL_DATA_UNSPECIFIED
        };
        s.sptd.DataTransferLength = len as u32;
        s.sptd.DataBuffer = if len > 0 {
            data.ptr.cast()
        } else {
            std::ptr::null_mut()
        };
        s.sptd.TimeOutValue = 10;
        s.sptd.Cdb[..cdb.len()].copy_from_slice(cdb);
        let total = size_of::<SptdWithSense>();
        let ptr = (&mut *s as *mut SptdWithSense).cast::<u8>();
        // SAFETY: ptr points to a boxed SptdWithSense; DataBuffer stays alive.
        unsafe {
            self.handle
                .ioctl_inout(IOCTL_SCSI_PASS_THROUGH_DIRECT, ptr, total)
        }
        .map_err(err_note)?;
        let got = (s.sptd.DataTransferLength as usize).min(len);
        Ok(ScsiResult {
            status: s.sptd.ScsiStatus,
            data: data.slice(got).to_vec(),
            sense: s.sense[..usize::from(s.sptd.SenseInfoLength).min(32)].to_vec(),
        })
    }
}
