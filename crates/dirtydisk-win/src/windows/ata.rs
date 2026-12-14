//! ATA transports: `IOCTL_ATA_PASS_THROUGH` and the legacy SMART IOCTLs.

use super::handle::{err_note, Handle};
use crate::collect::{AtaResult, AtaTransport};
use dirtydisk_core::ata::commands::{AtaCommand, Protocol, CMD_IDENTIFY, CMD_SMART};
use std::mem::{offset_of, size_of};
use windows_sys::Win32::Storage::IscsiDisc::{ATA_PASS_THROUGH_EX, IOCTL_ATA_PASS_THROUGH};
use windows_sys::Win32::System::Ioctl::{SMART_RCV_DRIVE_DATA, SMART_SEND_DRIVE_COMMAND};

const ATA_FLAGS_DRDY_REQUIRED: u16 = 0x01;
const ATA_FLAGS_DATA_IN: u16 = 0x02;
const ATA_FLAGS_48BIT_COMMAND: u16 = 0x08;

const MAX_DATA: usize = 8 * 512;

#[repr(C)]
struct AtaPtBuffer {
    apt: ATA_PASS_THROUGH_EX,
    filler: u32,
    data: [u8; MAX_DATA],
}

/// `IOCTL_ATA_PASS_THROUGH` (buffered).
pub struct AtaPassThrough<'a> {
    pub handle: &'a Handle,
}

impl AtaTransport for AtaPassThrough<'_> {
    fn name(&self) -> &'static str {
        "ata_pass_through"
    }

    fn exec(&self, cmd: &AtaCommand) -> Result<AtaResult, String> {
        cmd.check_allowed().map_err(|e| e.to_string())?;
        let len = cmd.data_len();
        if len > MAX_DATA {
            return Err("transfer too large".into());
        }
        let mut b: Box<AtaPtBuffer> = Box::new(AtaPtBuffer {
            apt: ATA_PASS_THROUGH_EX::default(),
            filler: 0,
            data: [0; MAX_DATA],
        });
        let mut flags = ATA_FLAGS_DRDY_REQUIRED;
        if cmd.protocol == Protocol::PioIn {
            flags |= ATA_FLAGS_DATA_IN;
        }
        if cmd.ext {
            flags |= ATA_FLAGS_48BIT_COMMAND;
        }
        b.apt.Length = size_of::<ATA_PASS_THROUGH_EX>() as u16;
        b.apt.AtaFlags = flags;
        b.apt.DataTransferLength = len as u32;
        b.apt.TimeOutValue = 10;
        b.apt.DataBufferOffset = offset_of!(AtaPtBuffer, data);
        b.apt.CurrentTaskFile = [
            cmd.features,
            cmd.count,
            cmd.lba_low,
            cmd.lba_mid,
            cmd.lba_high,
            cmd.device,
            cmd.command,
            0,
        ];
        let total = size_of::<AtaPtBuffer>();
        let ptr = (&mut *b as *mut AtaPtBuffer).cast::<u8>();
        // SAFETY: ptr points to a boxed AtaPtBuffer of `total` bytes.
        unsafe { self.handle.ioctl_inout(IOCTL_ATA_PASS_THROUGH, ptr, total) }.map_err(err_note)?;
        let regs = b.apt.CurrentTaskFile;
        // Status register: bit 0 = ERR.
        if regs[6] & 0x01 != 0 {
            return Err(format!("ata_error={:02x}", regs[0]));
        }
        Ok(AtaResult {
            data: b.data[..len].to_vec(),
            lba_mid: regs[3],
            lba_high: regs[4],
        })
    }
}

/// `SMART_RCV_DRIVE_DATA` / `SMART_SEND_DRIVE_COMMAND`: the older SMART
/// IOCTLs, still answered by some drivers that block ATA pass-through.
pub struct SmartIoctl<'a> {
    pub handle: &'a Handle,
    pub drive: u8,
}

/// `sizeof(SENDCMDINPARAMS)` (packed, including bBuffer[1]).
const IN_SIZE: usize = 33;
/// Offset of bBuffer in `SENDCMDOUTPARAMS` (packed).
const OUT_DATA: usize = 16;

impl AtaTransport for SmartIoctl<'_> {
    fn name(&self) -> &'static str {
        "smart_ioctl"
    }

    fn exec(&self, cmd: &AtaCommand) -> Result<AtaResult, String> {
        cmd.check_allowed().map_err(|e| e.to_string())?;
        if cmd.ext || !(cmd.command == CMD_IDENTIFY || cmd.command == CMD_SMART) {
            return Err("not available via SMART IOCTL".into());
        }
        let len = cmd.data_len();
        let mut input = [0u8; IN_SIZE];
        input[0..4].copy_from_slice(&(len as u32).to_le_bytes());
        // IDEREGS
        input[4] = cmd.features;
        input[5] = cmd.count;
        input[6] = cmd.lba_low;
        input[7] = cmd.lba_mid;
        input[8] = cmd.lba_high;
        input[9] = 0xa0 | ((self.drive & 1) << 4);
        input[10] = cmd.command;
        input[12] = self.drive;
        let code = if cmd.wants_registers || cmd.is_self_test() {
            SMART_SEND_DRIVE_COMMAND
        } else {
            SMART_RCV_DRIVE_DATA
        };
        let out_len = OUT_DATA + len.max(8);
        let mut out = vec![0u8; out_len];
        self.handle
            .ioctl(code, &input, &mut out)
            .map_err(err_note)?;
        // DRIVERSTATUS.bDriverError
        if out[4] != 0 {
            return Err(format!("driver_error={:02x}", out[4]));
        }
        if cmd.wants_registers {
            // The returned IDEREGS follow DRIVERSTATUS.
            return Ok(AtaResult {
                data: Vec::new(),
                lba_mid: out[OUT_DATA + 3],
                lba_high: out[OUT_DATA + 4],
            });
        }
        Ok(AtaResult {
            data: out[OUT_DATA..OUT_DATA + len].to_vec(),
            lba_mid: 0,
            lba_high: 0,
        })
    }
}
