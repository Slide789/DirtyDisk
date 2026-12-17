//! Finding disks (SetupAPI), their drive letters and their parent devices.

use super::handle::Handle;
use dirtydisk_core::bytes::le_u32;
use dirtydisk_core::model::{PcieLink, UsbIds};
use std::collections::BTreeMap;
use std::mem::size_of;
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_Get_DevNode_PropertyW, CM_Get_Device_IDW, CM_Get_Parent, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    CR_SUCCESS, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA,
    SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA,
};
use windows_sys::Win32::Foundation::DEVPROPKEY;
use windows_sys::Win32::Storage::FileSystem::{
    GetLogicalDrives, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
};
use windows_sys::Win32::System::Ioctl::GUID_DEVINTERFACE_DISK;

/// One disk interface found by SetupAPI.
pub struct DiskInterface {
    pub path: String,
    pub devinst: u32,
}

/// Lists present disk interfaces (`GUID_DEVINTERFACE_DISK`).
pub fn disk_interfaces() -> Vec<DiskInterface> {
    let mut out = Vec::new();
    // SAFETY: plain SetupAPI usage; every buffer is sized as the API asks.
    unsafe {
        let set = SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_DISK,
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if set == -1 {
            return out;
        }
        for index in 0..256u32 {
            let mut iface = SP_DEVICE_INTERFACE_DATA {
                cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiEnumDeviceInterfaces(
                set,
                std::ptr::null(),
                &GUID_DEVINTERFACE_DISK,
                index,
                &mut iface,
            ) == 0
            {
                break;
            }
            let mut needed = 0u32;
            SetupDiGetDeviceInterfaceDetailW(
                set,
                &iface,
                std::ptr::null_mut(),
                0,
                &mut needed,
                std::ptr::null_mut(),
            );
            if needed == 0 || needed > 32 * 1024 {
                continue;
            }
            // Allocate as u64 for alignment of the detail struct.
            let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut devinfo = SP_DEVINFO_DATA {
                cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };
            if SetupDiGetDeviceInterfaceDetailW(
                set,
                &iface,
                detail,
                needed,
                std::ptr::null_mut(),
                &mut devinfo,
            ) == 0
            {
                continue;
            }
            let path_ptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let max = (needed as usize - 4) / 2;
            let mut len = 0;
            while len < max && *path_ptr.add(len) != 0 {
                len += 1;
            }
            let path = String::from_utf16_lossy(std::slice::from_raw_parts(path_ptr, len));
            out.push(DiskInterface {
                path,
                devinst: devinfo.DevInst,
            });
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

/// Disk numbers a volume (`D`) lives on; empty when it cannot be opened.
pub fn disks_of_volume(letter: char) -> Vec<u32> {
    let Ok(h) = Handle::open_query(&format!(r"\\.\{letter}:")) else {
        return Vec::new();
    };
    // VOLUME_DISK_EXTENTS: NumberOfDiskExtents, then DISK_EXTENT[] at
    // offset 8, each { DiskNumber u32, pad, StartingOffset, ExtentLength }.
    let mut out = vec![0u8; 8 + 24 * 32];
    let Ok(n) = h.ioctl(IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut out) else {
        return Vec::new();
    };
    let count = le_u32(&out, 0) as usize;
    let mut disks = Vec::new();
    for e in 0..count.min(32) {
        let off = 8 + e * 24;
        if off + 4 > n {
            break;
        }
        let disk = le_u32(&out, off);
        if !disks.contains(&disk) {
            disks.push(disk);
        }
    }
    disks
}

/// Drive letters in use, `A` to `Z`.
pub fn logical_letters() -> Vec<char> {
    // SAFETY: no arguments.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| char::from(b'A' + i as u8))
        .collect()
}

/// Maps disk numbers to the drive letters of volumes that live on them.
pub fn letters_by_disk() -> BTreeMap<u32, Vec<String>> {
    let mut map: BTreeMap<u32, Vec<String>> = BTreeMap::new();
    for letter in logical_letters() {
        for disk in disks_of_volume(letter) {
            let entry = map.entry(disk).or_default();
            let l = format!("{letter}:");
            if !entry.contains(&l) {
                entry.push(l);
            }
        }
    }
    map
}

const PCI_FMTID: GUID = GUID::from_u128(0x3ab22e31_8264_4b4e_9af5_a8d2d8e33e62);

fn pci_key(pid: u32) -> DEVPROPKEY {
    DEVPROPKEY {
        fmtid: PCI_FMTID,
        pid,
    }
}

fn devnode_u32(devinst: u32, key: &DEVPROPKEY) -> Option<u32> {
    let mut ty = 0u32;
    let mut val = 0u32;
    let mut size = 4u32;
    // SAFETY: buffer of 4 bytes for a UINT32 property.
    let r = unsafe {
        CM_Get_DevNode_PropertyW(
            devinst,
            key,
            &mut ty,
            (&mut val as *mut u32).cast(),
            &mut size,
            0,
        )
    };
    if r == CR_SUCCESS && size == 4 {
        Some(val)
    } else {
        None
    }
}

fn parent(devinst: u32) -> Option<u32> {
    let mut p = 0u32;
    // SAFETY: out parameter.
    let r = unsafe { CM_Get_Parent(&mut p, devinst, 0) };
    if r == CR_SUCCESS {
        Some(p)
    } else {
        None
    }
}

fn device_id(devinst: u32) -> Option<String> {
    let mut buf = [0u16; 512];
    // SAFETY: buffer length passed in characters.
    let r = unsafe { CM_Get_Device_IDW(devinst, buf.as_mut_ptr(), buf.len() as u32, 0) };
    if r != CR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]))
}

/// PCIe link of the controller above a disk (NVMe), from the PCI device properties.
pub fn pcie_link(devinst: u32) -> Option<PcieLink> {
    let mut node = devinst;
    for _ in 0..4 {
        node = parent(node)?;
        // DEVPKEY_PciDevice_CurrentLinkSpeed (9) / CurrentLinkWidth (10) /
        // MaxLinkSpeed (7) / MaxLinkWidth (8).
        if let (Some(speed), Some(width)) = (
            devnode_u32(node, &pci_key(9)),
            devnode_u32(node, &pci_key(10)),
        ) {
            if (1..=6).contains(&speed) && width > 0 && width <= 32 {
                return Some(PcieLink {
                    gen: speed as u8,
                    width: width as u8,
                    max_gen: devnode_u32(node, &pci_key(7)).map(|v| v as u8),
                    max_width: devnode_u32(node, &pci_key(8)).map(|v| v as u8),
                });
            }
        }
    }
    None
}

/// USB vendor/product ID of the device a disk hangs off.
pub fn usb_ids(devinst: u32) -> Option<UsbIds> {
    let mut node = devinst;
    for _ in 0..4 {
        node = parent(node)?;
        if let Some(id) = device_id(node) {
            if let Some(ids) = parse_usb_id(&id) {
                return Some(ids);
            }
        }
    }
    None
}

fn parse_usb_id(id: &str) -> Option<UsbIds> {
    let up = id.to_ascii_uppercase();
    if !up.starts_with("USB\\") {
        return None;
    }
    let hex = |tag: &str| -> Option<u16> {
        let i = up.find(tag)? + tag.len();
        u16::from_str_radix(up.get(i..i + 4)?, 16).ok()
    };
    Some(UsbIds {
        vid: hex("VID_")?,
        pid: hex("PID_")?,
    })
}
