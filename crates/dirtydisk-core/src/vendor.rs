//! Vendor detection from model strings and PCI vendor IDs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Vendor {
    Samsung,
    Crucial,
    Intel,
    Kingston,
    WesternDigital,
    SanDisk,
    Seagate,
    Toshiba,
    Hgst,
    SkHynix,
    Adata,
    Phison,
    Other,
}

impl Vendor {
    pub fn display(self) -> Option<&'static str> {
        Some(match self {
            Vendor::Samsung => "Samsung",
            Vendor::Crucial => "Crucial/Micron",
            Vendor::Intel => "Intel",
            Vendor::Kingston => "Kingston",
            Vendor::WesternDigital => "Western Digital",
            Vendor::SanDisk => "SanDisk",
            Vendor::Seagate => "Seagate",
            Vendor::Toshiba => "Toshiba/Kioxia",
            Vendor::Hgst => "HGST",
            Vendor::SkHynix => "SK hynix",
            Vendor::Adata => "ADATA",
            Vendor::Phison => "Phison",
            Vendor::Other => return None,
        })
    }
}

/// Guesses the vendor from an ATA model string.
pub fn from_model(model: &str) -> Vendor {
    let m = model.to_ascii_uppercase();
    let starts = |p: &str| m.starts_with(p);
    if starts("SAMSUNG") || starts("MZ-") || starts("MZ7") {
        Vendor::Samsung
    } else if starts("CT") && m.contains("SSD") || starts("CRUCIAL") || starts("MICRON") {
        Vendor::Crucial
    } else if starts("INTEL") || starts("SSDSC") {
        Vendor::Intel
    } else if starts("KINGSTON") || starts("SA400") || starts("SUV") {
        Vendor::Kingston
    } else if starts("WDC") || starts("WD ") || starts("WDS") || starts("WD_") {
        Vendor::WesternDigital
    } else if starts("SANDISK") || starts("SDSSD") {
        Vendor::SanDisk
    } else if starts("ST") && m.len() > 3 && m.as_bytes()[2].is_ascii_digit() || starts("SEAGATE") {
        Vendor::Seagate
    } else if starts("TOSHIBA") || starts("KIOXIA") {
        Vendor::Toshiba
    } else if starts("HGST") || starts("HITACHI") {
        Vendor::Hgst
    } else if starts("SK HYNIX") || starts("HFS") {
        Vendor::SkHynix
    } else if starts("ADATA") {
        Vendor::Adata
    } else {
        Vendor::Other
    }
}

/// Maps a PCI vendor ID (NVMe Identify VID) to a vendor.
pub fn from_pci_vendor(vid: u16) -> Vendor {
    match vid {
        0x144d => Vendor::Samsung,
        0x1344 | 0xc0a9 => Vendor::Crucial,
        0x8086 => Vendor::Intel,
        0x2646 => Vendor::Kingston,
        0x15b7 => Vendor::SanDisk,
        0x1bb1 => Vendor::Seagate,
        0x1179 | 0x1e0f => Vendor::Toshiba,
        0x1c5c => Vendor::SkHynix,
        0x1cc1 => Vendor::Adata,
        0x1987 => Vendor::Phison,
        _ => Vendor::Other,
    }
}

/// Unit of the "Total Host Writes" attribute (241/242). Only known vendors
/// get a unit; for everybody else the raw value is shown as is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WriteUnit {
    /// Logical sectors.
    Lba,
    /// 32 MiB units.
    Mib32,
    /// 1 GiB units.
    Gib,
}

pub fn host_write_unit(vendor: Vendor, ssd: bool) -> Option<WriteUnit> {
    match vendor {
        Vendor::Samsung | Vendor::Crucial | Vendor::Seagate | Vendor::Hgst => Some(WriteUnit::Lba),
        Vendor::WesternDigital | Vendor::Toshiba if !ssd => Some(WriteUnit::Lba),
        Vendor::Intel => Some(WriteUnit::Mib32),
        Vendor::SanDisk => Some(WriteUnit::Gib),
        _ => None,
    }
}

pub fn unit_bytes(unit: WriteUnit, logical_sector: u32) -> u64 {
    match unit {
        WriteUnit::Lba => u64::from(logical_sector.max(512)),
        WriteUnit::Mib32 => 32 * 1024 * 1024,
        WriteUnit::Gib => 1024 * 1024 * 1024,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_detection() {
        assert_eq!(from_model("Samsung SSD 870 EVO 1TB"), Vendor::Samsung);
        assert_eq!(from_model("CT1000MX500SSD1"), Vendor::Crucial);
        assert_eq!(from_model("INTEL SSDSC2KW512G8"), Vendor::Intel);
        assert_eq!(from_model("KINGSTON SA400S37480G"), Vendor::Kingston);
        assert_eq!(from_model("WDC WD40EFZX-68AWUN0"), Vendor::WesternDigital);
        assert_eq!(from_model("ST4000DM004-2CV104"), Vendor::Seagate);
        assert_eq!(from_model("STORAGE DEVICE"), Vendor::Other);
        assert_eq!(from_model("TOSHIBA HDWD110"), Vendor::Toshiba);
        assert_eq!(from_model("SanDisk SDSSDH3 500G"), Vendor::SanDisk);
        assert_eq!(from_model("Generic"), Vendor::Other);
    }

    #[test]
    fn write_units() {
        assert_eq!(host_write_unit(Vendor::Samsung, true), Some(WriteUnit::Lba));
        assert_eq!(host_write_unit(Vendor::Kingston, true), None);
        assert_eq!(host_write_unit(Vendor::WesternDigital, true), None);
        assert_eq!(
            host_write_unit(Vendor::WesternDigital, false),
            Some(WriteUnit::Lba)
        );
        assert_eq!(unit_bytes(WriteUnit::Mib32, 512), 33_554_432);
        assert_eq!(from_pci_vendor(0x144d), Vendor::Samsung);
    }
}
