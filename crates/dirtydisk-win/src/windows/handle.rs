//! Device handles and a thin `DeviceIoControl` wrapper.

use std::ffi::c_void;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GENERIC_READ, GENERIC_WRITE, HANDLE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::DeviceIoControl;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// An owned Win32 handle.
pub struct Handle {
    raw: HANDLE,
    /// Opened with read/write access (needed for pass-through IOCTLs).
    pub read_write: bool,
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.raw);
        }
    }
}

// The handle is only used from one thread at a time behind a mutex.
unsafe impl Send for Handle {}

fn create(path: &[u16], access: u32) -> Result<HANDLE, u32> {
    let h = unsafe {
        CreateFileW(
            path.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    if h as isize == -1 || h.is_null() {
        Err(unsafe { GetLastError() })
    } else {
        Ok(h)
    }
}

impl Handle {
    /// Opens a device. Read/write *handle access* is requested first because
    /// the ATA and SCSI pass-through IOCTLs require it; it does not mean that
    /// anything is written. Falls back to query-only access.
    pub fn open_device(path: &str) -> Result<Handle, u32> {
        let w = wide(path);
        match create(&w, GENERIC_READ | GENERIC_WRITE) {
            Ok(raw) => Ok(Handle {
                raw,
                read_write: true,
            }),
            Err(first) => match create(&w, 0) {
                Ok(raw) => Ok(Handle {
                    raw,
                    read_write: false,
                }),
                Err(_) => Err(first),
            },
        }
    }

    /// Opens a device for queries only (volumes for disk extents).
    pub fn open_query(path: &str) -> Result<Handle, u32> {
        create(&wide(path), 0).map(|raw| Handle {
            raw,
            read_write: false,
        })
    }

    /// `DeviceIoControl` with separate input and output buffers.
    pub fn ioctl(&self, code: u32, input: &[u8], output: &mut [u8]) -> Result<usize, u32> {
        let mut returned = 0u32;
        let ok = unsafe {
            DeviceIoControl(
                self.raw,
                code,
                if input.is_empty() {
                    std::ptr::null()
                } else {
                    input.as_ptr() as *const c_void
                },
                input.len() as u32,
                if output.is_empty() {
                    std::ptr::null_mut()
                } else {
                    output.as_mut_ptr() as *mut c_void
                },
                output.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            Err(unsafe { GetLastError() })
        } else {
            Ok(returned as usize)
        }
    }

    /// `DeviceIoControl` where the same buffer is used for input and output.
    ///
    /// # Safety
    /// `buf` must point to `len` writable bytes laid out as the IOCTL expects.
    pub unsafe fn ioctl_inout(&self, code: u32, buf: *mut u8, len: usize) -> Result<usize, u32> {
        let mut returned = 0u32;
        let ok = DeviceIoControl(
            self.raw,
            code,
            buf as *const c_void,
            len as u32,
            buf as *mut c_void,
            len as u32,
            &mut returned,
            std::ptr::null_mut(),
        );
        if ok == 0 {
            Err(GetLastError())
        } else {
            Ok(returned as usize)
        }
    }
}

/// Short code for a Win32 error in diagnostic notes.
pub fn err_note(code: u32) -> String {
    match code {
        5 => "access_denied".into(),
        1 => "invalid_function".into(),
        50 => "not_supported".into(),
        87 => "invalid_parameter".into(),
        1117 => "io_device_error".into(),
        121 => "timeout".into(),
        c => format!("win32_{c}"),
    }
}
