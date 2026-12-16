//! Storage property queries: descriptor, seek penalty, temperature,
//! geometry, device number and the NVMe protocol-specific queries.

use super::handle::{err_note, Handle};
use crate::collect::NvmeTransport;
use dirtydisk_core::bytes::{le_u32, le_u64};
use dirtydisk_core::nvme::commands::{NvmeAdmin, OPC_GET_LOG_PAGE, OPC_IDENTIFY};
use windows_sys::Win32::System::Ioctl::{
    NVMeDataTypeIdentify, NVMeDataTypeLogPage, PropertyStandardQuery, ProtocolTypeNvme,
    StorageAdapterProtocolSpecificProperty, StorageDeviceProperty,
    StorageDeviceProtocolSpecificProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTemperatureProperty, IOCTL_DISK_GET_DRIVE_GEOMETRY_EX,
    IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_PROTOCOL_COMMAND, IOCTL_STORAGE_QUERY_PROPERTY,
    STORAGE_PROTOCOL_COMMAND_FLAG_ADAPTER_REQUEST, STORAGE_PROTOCOL_COMMAND_LENGTH_NVME,
    STORAGE_PROTOCOL_SPECIFIC_NVME_ADMIN_COMMAND, STORAGE_PROTOCOL_STATUS_SUCCESS,
    STORAGE_PROTOCOL_STRUCTURE_VERSION,
};

/// `STORAGE_DEVICE_NUMBER.DeviceNumber`.
pub fn device_number(h: &Handle) -> Option<u32> {
    let mut out = [0u8; 12];
    h.ioctl(IOCTL_STORAGE_GET_DEVICE_NUMBER, &[], &mut out)
        .ok()?;
    Some(le_u32(&out, 4))
}

fn property_query(id: i32) -> [u8; 12] {
    let mut q = [0u8; 12];
    q[0..4].copy_from_slice(&id.to_le_bytes());
    q[4..8].copy_from_slice(&PropertyStandardQuery.to_le_bytes());
    q
}

/// Runs `IOCTL_STORAGE_QUERY_PROPERTY` for a descriptor-style property,
/// first asking for the header to learn the size.
pub fn query_property(h: &Handle, id: i32) -> Result<Vec<u8>, u32> {
    let q = property_query(id);
    let mut header = [0u8; 8];
    h.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut header)?;
    let size = (le_u32(&header, 4) as usize).clamp(8, 64 * 1024);
    let mut out = vec![0u8; size];
    let n = h.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut out)?;
    out.truncate(n.max(8));
    Ok(out)
}

pub fn device_descriptor(h: &Handle) -> Result<Vec<u8>, u32> {
    query_property(h, StorageDeviceProperty)
}

pub fn seek_penalty(h: &Handle) -> Option<bool> {
    let q = property_query(StorageDeviceSeekPenaltyProperty);
    let mut out = [0u8; 12];
    h.ioctl(IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut out).ok()?;
    Some(out[8] != 0)
}

pub fn temperature(h: &Handle) -> Option<Vec<u8>> {
    query_property(h, StorageDeviceTemperatureProperty).ok()
}

/// `DISK_GEOMETRY_EX.DiskSize`.
pub fn disk_size(h: &Handle) -> Option<u64> {
    let mut out = [0u8; 256];
    let n = h
        .ioctl(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], &mut out)
        .ok()?;
    if n < 32 {
        return None;
    }
    Some(le_u64(&out, 24))
}

/// `DISK_GEOMETRY_EX`: disk size and logical sector size.
pub fn size_and_sector(h: &Handle) -> Option<(u64, u32)> {
    let mut out = [0u8; 256];
    let n = h
        .ioctl(IOCTL_DISK_GET_DRIVE_GEOMETRY_EX, &[], &mut out)
        .ok()?;
    if n < 32 {
        return None;
    }
    Some((le_u64(&out, 24), le_u32(&out, 20)))
}

// --- NVMe via StorNVMe ------------------------------------------------------

/// Offset of `AdditionalParameters` in `STORAGE_PROPERTY_QUERY`.
const QUERY_HEADER: usize = 8;
/// `sizeof(STORAGE_PROTOCOL_SPECIFIC_DATA)`.
const PROTO_DATA: usize = 40;
/// `sizeof(STORAGE_PROTOCOL_DATA_DESCRIPTOR)`.
const PROTO_DESC: u32 = 48;

/// Reads NVMe data through the protocol-specific storage property
/// (Microsoft "Working with NVMe drives"). Windows only lets a fixed set of
/// read commands through this path.
pub struct StorageQueryNvme<'a> {
    pub handle: &'a Handle,
}

impl StorageQueryNvme<'_> {
    fn query(&self, property: i32, data_type: i32, value: u32, len: u32) -> Result<Vec<u8>, u32> {
        let total = QUERY_HEADER + PROTO_DATA + len as usize;
        let mut buf = vec![0u8; total];
        buf[0..4].copy_from_slice(&property.to_le_bytes());
        buf[4..8].copy_from_slice(&PropertyStandardQuery.to_le_bytes());
        let p = QUERY_HEADER;
        let put = |b: &mut Vec<u8>, off: usize, v: u32| {
            b[p + off..p + off + 4].copy_from_slice(&v.to_le_bytes())
        };
        put(&mut buf, 0, ProtocolTypeNvme as u32);
        put(&mut buf, 4, data_type as u32);
        put(&mut buf, 8, value);
        put(&mut buf, 12, 0);
        put(&mut buf, 16, PROTO_DATA as u32);
        put(&mut buf, 20, len);
        let ptr = buf.as_mut_ptr();
        // SAFETY: buf is `total` bytes long and laid out as
        // STORAGE_PROPERTY_QUERY + STORAGE_PROTOCOL_SPECIFIC_DATA + data.
        let n = unsafe {
            self.handle
                .ioctl_inout(IOCTL_STORAGE_QUERY_PROPERTY, ptr, total)?
        };
        // Output: STORAGE_PROTOCOL_DATA_DESCRIPTOR { Version, Size, ProtocolSpecificData }.
        if le_u32(&buf, 0) != PROTO_DESC || le_u32(&buf, 4) != PROTO_DESC {
            return Err(1);
        }
        let off = le_u32(&buf, 8 + 16) as usize;
        let got = le_u32(&buf, 8 + 20) as usize;
        let start = 8 + off;
        if off < PROTO_DATA || got < len as usize || start + len as usize > n.max(total) {
            return Err(1);
        }
        Ok(buf[start..start + len as usize].to_vec())
    }
}

impl NvmeTransport for StorageQueryNvme<'_> {
    fn name(&self) -> &'static str {
        "storage_query"
    }

    fn admin(&self, cmd: &NvmeAdmin) -> Result<Vec<u8>, String> {
        cmd.check_allowed().map_err(|e| e.to_string())?;
        let (data_type, value) = match cmd.opcode {
            OPC_IDENTIFY => (NVMeDataTypeIdentify, cmd.cdw10 & 0xff),
            OPC_GET_LOG_PAGE => (NVMeDataTypeLogPage, cmd.cdw10 & 0xff),
            _ => return Err("not_a_query".into()),
        };
        // The device property works on most systems; some drivers only
        // answer the adapter property.
        let first = if cmd.opcode == OPC_IDENTIFY {
            StorageAdapterProtocolSpecificProperty
        } else {
            StorageDeviceProtocolSpecificProperty
        };
        let second = if first == StorageAdapterProtocolSpecificProperty {
            StorageDeviceProtocolSpecificProperty
        } else {
            StorageAdapterProtocolSpecificProperty
        };
        self.query(first, data_type, value, cmd.data_len)
            .or_else(|_| self.query(second, data_type, value, cmd.data_len))
            .map_err(err_note)
    }
}

/// Sends an NVMe admin command through `IOCTL_STORAGE_PROTOCOL_COMMAND`.
/// Used only for Device Self-test; Windows refuses many commands here.
pub fn nvme_protocol_command(h: &Handle, cmd: &NvmeAdmin) -> Result<(), String> {
    cmd.check_allowed().map_err(|e| e.to_string())?;
    if cmd.data_len != 0 {
        return Err("data transfer not supported here".into());
    }
    // STORAGE_PROTOCOL_COMMAND header is 80 bytes before Command[].
    const HDR: usize = 80;
    const CMD_LEN: usize = STORAGE_PROTOCOL_COMMAND_LENGTH_NVME as usize;
    const ERR_LEN: usize = 64;
    let total = HDR + CMD_LEN + ERR_LEN;
    let mut buf = vec![0u8; total];
    let put =
        |b: &mut Vec<u8>, off: usize, v: u32| b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    put(&mut buf, 0, STORAGE_PROTOCOL_STRUCTURE_VERSION);
    put(&mut buf, 4, 84); // sizeof(STORAGE_PROTOCOL_COMMAND)
    put(&mut buf, 8, ProtocolTypeNvme as u32);
    put(&mut buf, 12, STORAGE_PROTOCOL_COMMAND_FLAG_ADAPTER_REQUEST);
    put(&mut buf, 24, CMD_LEN as u32);
    put(&mut buf, 28, ERR_LEN as u32);
    put(&mut buf, 40, 10); // TimeOutValue (seconds)
    put(&mut buf, 44, (HDR + CMD_LEN) as u32); // ErrorInfoOffset
    put(&mut buf, 56, STORAGE_PROTOCOL_SPECIFIC_NVME_ADMIN_COMMAND);
    buf[HDR..HDR + CMD_LEN].copy_from_slice(&cmd.to_sqe());
    let ptr = buf.as_mut_ptr();
    // SAFETY: buf holds a STORAGE_PROTOCOL_COMMAND with command and error area.
    unsafe { h.ioctl_inout(IOCTL_STORAGE_PROTOCOL_COMMAND, ptr, total) }.map_err(err_note)?;
    let status = le_u32(&buf, 16);
    if status != STORAGE_PROTOCOL_STATUS_SUCCESS {
        return Err(format!("protocol_status={status}"));
    }
    Ok(())
}
