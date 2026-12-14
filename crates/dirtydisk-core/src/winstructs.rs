//! Parsers for the byte layouts that Windows storage IOCTLs return.
//! They live here, away from any Windows API, so they can be tested anywhere.
//! Layouts follow the public Windows SDK headers (winioctl.h).

use crate::bytes::{c_string, le_u16, le_u32};
use serde::{Deserialize, Serialize};

/// `STORAGE_BUS_TYPE` mapped to the values DirtyDisk cares about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Bus {
    Nvme,
    Sata,
    Ata,
    Usb,
    Scsi,
    Sas,
    Raid,
    Virtual,
    Spaces,
    Sd,
    Mmc,
    Other,
}

impl Bus {
    pub fn from_storage_bus_type(v: u32) -> Bus {
        match v {
            0x01 => Bus::Scsi,
            0x02 | 0x03 => Bus::Ata,
            0x07 => Bus::Usb,
            0x08 => Bus::Raid,
            0x0a => Bus::Sas,
            0x0b => Bus::Sata,
            0x0c => Bus::Sd,
            0x0d => Bus::Mmc,
            0x0e | 0x0f => Bus::Virtual,
            0x10 => Bus::Spaces,
            0x11 => Bus::Nvme,
            _ => Bus::Other,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Bus::Nvme => "nvme",
            Bus::Sata => "sata",
            Bus::Ata => "ata",
            Bus::Usb => "usb",
            Bus::Scsi => "scsi",
            Bus::Sas => "sas",
            Bus::Raid => "raid",
            Bus::Virtual => "virtual",
            Bus::Spaces => "spaces",
            Bus::Sd => "sd",
            Bus::Mmc => "mmc",
            Bus::Other => "other",
        }
    }
}

/// Decoded `STORAGE_DEVICE_DESCRIPTOR`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceDescriptor {
    pub vendor: String,
    pub product: String,
    pub revision: String,
    pub serial: String,
    pub bus_type: u32,
    pub removable: bool,
    pub command_queueing: bool,
}

pub const DESC_SERIAL_OFFSET_FIELD: usize = 24;

pub fn parse_device_descriptor(b: &[u8]) -> Option<DeviceDescriptor> {
    if b.len() < 36 {
        return None;
    }
    let field = |off: usize| {
        let o = le_u32(b, off) as usize;
        c_string(b, o)
    };
    Some(DeviceDescriptor {
        vendor: field(12),
        product: field(16),
        revision: field(20),
        serial: field(DESC_SERIAL_OFFSET_FIELD),
        bus_type: le_u32(b, 28),
        removable: b[10] != 0,
        command_queueing: b[11] != 0,
    })
}

/// Decoded `STORAGE_TEMPERATURE_DATA_DESCRIPTOR`: temperatures in °C.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemperatureDescriptor {
    pub critical: Option<i16>,
    pub warning: Option<i16>,
    pub sensors: Vec<i16>,
}

pub fn parse_temperature_descriptor(b: &[u8]) -> Option<TemperatureDescriptor> {
    if b.len() < 24 {
        return None;
    }
    let crit = le_u16(b, 8) as i16;
    let warn = le_u16(b, 10) as i16;
    let count = le_u16(b, 12) as usize;
    let mut sensors = Vec::new();
    for i in 0..count.min(16) {
        let off = 24 + i * 16;
        if off + 16 > b.len() {
            break;
        }
        let t = le_u16(b, off + 2) as i16;
        if t > -100 && t < 200 {
            sensors.push(t);
        }
    }
    let sane = |v: i16| if v > 0 && v < 200 { Some(v) } else { None };
    Some(TemperatureDescriptor {
        critical: sane(crit),
        warning: sane(warn),
        sensors,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_descriptor() {
        let b = crate::synth::device_descriptor(
            "",
            "Samsung SSD 980 PRO 1TB",
            "5B2QGXA7",
            "0025_3881_1234.",
            0x11,
            false,
        );
        let d = parse_device_descriptor(&b).unwrap();
        assert_eq!(d.vendor, "");
        assert_eq!(d.product, "Samsung SSD 980 PRO 1TB");
        assert_eq!(d.revision, "5B2QGXA7");
        assert_eq!(d.serial, "0025_3881_1234.");
        assert_eq!(Bus::from_storage_bus_type(d.bus_type), Bus::Nvme);
        assert!(parse_device_descriptor(&[0; 10]).is_none());
    }

    #[test]
    fn bus_mapping() {
        assert_eq!(Bus::from_storage_bus_type(0x0b), Bus::Sata);
        assert_eq!(Bus::from_storage_bus_type(0x07), Bus::Usb);
        assert_eq!(Bus::from_storage_bus_type(0x08), Bus::Raid);
        assert_eq!(Bus::from_storage_bus_type(0x0e), Bus::Virtual);
        assert_eq!(Bus::from_storage_bus_type(0x99), Bus::Other);
    }

    #[test]
    fn parses_temperature() {
        let mut b = vec![0u8; 24 + 32];
        b[8..10].copy_from_slice(&84i16.to_le_bytes());
        b[10..12].copy_from_slice(&77i16.to_le_bytes());
        b[12..14].copy_from_slice(&2u16.to_le_bytes());
        b[24 + 2..24 + 4].copy_from_slice(&39i16.to_le_bytes());
        b[40 + 2..40 + 4].copy_from_slice(&45i16.to_le_bytes());
        let t = parse_temperature_descriptor(&b).unwrap();
        assert_eq!(t.critical, Some(84));
        assert_eq!(t.warning, Some(77));
        assert_eq!(t.sensors, vec![39, 45]);
    }
}
