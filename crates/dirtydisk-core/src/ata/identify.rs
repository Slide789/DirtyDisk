//! Parser for the 512-byte ATA IDENTIFY DEVICE data (ACS-4, section 7.12.7).

use crate::bytes::{ata_string, le_u16, le_u32, le_u64};
use serde::{Deserialize, Serialize};

/// The parts of IDENTIFY DEVICE that DirtyDisk uses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtaIdentify {
    pub model: String,
    pub serial: String,
    pub firmware: String,
    /// User-addressable logical sectors (48-bit value if supported).
    pub sectors: u64,
    pub logical_sector_size: u32,
    pub physical_sector_size: u32,
    /// Word 217: `Some(0)` means non-rotating (SSD), `Some(rpm)` a spinning disk.
    pub rotation_rpm: Option<u16>,
    pub non_rotating: bool,
    pub smart_supported: bool,
    pub smart_enabled: bool,
    pub self_test_supported: bool,
    pub error_log_supported: bool,
    pub gpl_supported: bool,
    pub lba48: bool,
    pub ncq: bool,
    pub ncq_depth: Option<u8>,
    pub trim: bool,
    pub apm: bool,
    pub devslp: bool,
    pub security: bool,
    pub write_cache: bool,
    pub write_cache_enabled: bool,
    /// Supported SATA generation (1 = 1.5 Gb/s, 2 = 3 Gb/s, 3 = 6 Gb/s).
    pub sata_gen_max: Option<u8>,
    /// Currently negotiated SATA generation.
    pub sata_gen_current: Option<u8>,
    /// Highest ATA major version (e.g. "ACS-3").
    pub ata_version: Option<String>,
    /// Highest SATA revision reported in word 222 (e.g. "SATA 3.3").
    pub sata_version: Option<String>,
    pub form_factor: Option<String>,
    pub checksum_valid: bool,
}

/// Errors returned when an IDENTIFY buffer is unusable.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum IdentifyError {
    #[error("IDENTIFY buffer too short ({0} bytes)")]
    TooShort(usize),
    #[error("IDENTIFY buffer is empty or all ones")]
    Blank,
    #[error("IDENTIFY checksum mismatch")]
    Checksum,
}

fn word(b: &[u8], w: usize) -> u16 {
    le_u16(b, w * 2)
}

/// A word is "valid" when it is neither 0x0000 nor 0xFFFF.
fn valid(w: u16) -> bool {
    w != 0 && w != 0xffff
}

/// Words 83/84/86/87 carry a 01b signature in bits 15:14.
fn sig_ok(w: u16) -> bool {
    w & 0xc000 == 0x4000
}

/// Checks the integrity word (255). Returns `None` when no signature is present.
pub fn checksum_state(b: &[u8]) -> Option<bool> {
    if b.len() < 512 || b[510] != 0xa5 {
        return None;
    }
    let sum = b[..512].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    Some(sum == 0)
}

/// Parses IDENTIFY DEVICE data.
pub fn parse_identify(b: &[u8]) -> Result<AtaIdentify, IdentifyError> {
    if b.len() < 512 {
        return Err(IdentifyError::TooShort(b.len()));
    }
    if b[..512].iter().all(|&x| x == 0) || b[..512].iter().all(|&x| x == 0xff) {
        return Err(IdentifyError::Blank);
    }
    let checksum = checksum_state(b);
    if checksum == Some(false) {
        return Err(IdentifyError::Checksum);
    }

    let w82 = word(b, 82);
    let w83 = word(b, 83);
    let w84 = word(b, 84);
    let w85 = word(b, 85);
    let w76 = word(b, 76);
    let w77 = word(b, 77);
    let w78 = word(b, 78);

    let lba48 = sig_ok(w83) && w83 & (1 << 10) != 0;
    let lba28 = u64::from(le_u32(b, 60 * 2));
    let lba48_count = le_u64(b, 100 * 2) & 0x0000_ffff_ffff_ffff;
    let sectors = if lba48 && lba48_count > 0 {
        lba48_count
    } else {
        lba28
    };

    // Word 106: physical/logical sector size.
    let w106 = word(b, 106);
    let mut logical = 512u32;
    let mut physical = 512u32;
    if w106 & 0xc000 == 0x4000 {
        if w106 & (1 << 12) != 0 {
            let words = le_u32(b, 117 * 2);
            if words >= 256 {
                logical = words * 2;
            }
        }
        if w106 & (1 << 13) != 0 {
            physical = logical << (w106 & 0xf);
        } else {
            physical = logical;
        }
    }

    let w217 = word(b, 217);
    let (rotation_rpm, non_rotating) = match w217 {
        1 => (Some(0), true),
        0x0401..=0xfffe => (Some(w217), false),
        _ => (None, false),
    };

    let sata_valid = valid(w76);
    let sata_gen_max = if sata_valid {
        (1..=3u8).rev().find(|g| w76 & (1 << g) != 0)
    } else {
        None
    };
    let sata_gen_current = if sata_valid && valid(w77) {
        match (w77 >> 1) & 0x7 {
            g @ 1..=3 => Some(g as u8),
            _ => None,
        }
    } else {
        None
    };
    let ncq = sata_valid && w76 & (1 << 8) != 0;
    let ncq_depth = if ncq {
        Some((word(b, 75) & 0x1f) as u8 + 1)
    } else {
        None
    };

    let w80 = word(b, 80);
    let ata_version = if valid(w80) {
        (5..=12).rev().find(|bit| w80 & (1 << bit) != 0).map(|bit| {
            match bit {
                5 => "ATA/ATAPI-5",
                6 => "ATA/ATAPI-6",
                7 => "ATA/ATAPI-7",
                8 => "ATA8-ACS",
                9 => "ACS-2",
                10 => "ACS-3",
                11 => "ACS-4",
                _ => "ACS-5",
            }
            .to_string()
        })
    } else {
        None
    };

    let w222 = word(b, 222);
    let sata_version = if valid(w222) && (w222 >> 12) == 1 {
        let names = [
            "ATA8-AST",
            "SATA 1.0a",
            "SATA II Ext",
            "SATA 2.5",
            "SATA 2.6",
            "SATA 3.0",
            "SATA 3.1",
            "SATA 3.2",
            "SATA 3.3",
            "SATA 3.4",
            "SATA 3.5",
        ];
        (0..names.len())
            .rev()
            .find(|bit| w222 & (1 << bit) != 0)
            .map(|bit| names[bit].to_string())
    } else {
        None
    };

    let form_factor = match word(b, 168) & 0xf {
        1 => Some("5.25\""),
        2 => Some("3.5\""),
        3 => Some("2.5\""),
        4 => Some("1.8\""),
        5 => Some("<1.8\""),
        6 => Some("mSATA"),
        7 => Some("M.2"),
        8 => Some("MicroSSD"),
        9 => Some("CFast"),
        _ => None,
    }
    .map(str::to_string);

    let cmd_valid = valid(w82);
    Ok(AtaIdentify {
        model: ata_string(b, 27, 20),
        serial: ata_string(b, 10, 10),
        firmware: ata_string(b, 23, 4),
        sectors,
        logical_sector_size: logical,
        physical_sector_size: physical,
        rotation_rpm,
        non_rotating,
        smart_supported: cmd_valid && w82 & 1 != 0,
        smart_enabled: sig_ok(word(b, 87)) && w85 & 1 != 0,
        self_test_supported: sig_ok(w84) && w84 & (1 << 1) != 0,
        error_log_supported: sig_ok(w84) && w84 & 1 != 0,
        gpl_supported: sig_ok(w84) && w84 & (1 << 5) != 0,
        lba48,
        ncq,
        ncq_depth,
        trim: valid(word(b, 169)) && word(b, 169) & 1 != 0,
        apm: sig_ok(w83) && w83 & (1 << 3) != 0,
        devslp: valid(w78) && w78 & (1 << 8) != 0,
        security: cmd_valid && w82 & (1 << 1) != 0,
        write_cache: cmd_valid && w82 & (1 << 5) != 0,
        write_cache_enabled: sig_ok(word(b, 87)) && w85 & (1 << 5) != 0,
        sata_gen_max,
        sata_gen_current,
        ata_version,
        sata_version,
        form_factor,
        checksum_valid: checksum == Some(true),
    })
}

/// Link speed in Gb/s for a SATA generation.
pub fn sata_gen_gbps(gen: u8) -> f32 {
    match gen {
        1 => 1.5,
        2 => 3.0,
        _ => 6.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::AtaIdentifyBuilder;

    #[test]
    fn parses_ssd_identify() {
        let buf = AtaIdentifyBuilder::new("Samsung SSD 870 EVO 1TB", "S6PTNZ0R123456A", "SVT02B6Q")
            .sectors(1_953_525_168)
            .ssd()
            .trim()
            .build();
        let id = parse_identify(&buf).unwrap();
        assert_eq!(id.model, "Samsung SSD 870 EVO 1TB");
        assert_eq!(id.serial, "S6PTNZ0R123456A");
        assert_eq!(id.firmware, "SVT02B6Q");
        assert_eq!(id.sectors, 1_953_525_168);
        assert!(id.non_rotating);
        assert_eq!(id.rotation_rpm, Some(0));
        assert!(id.trim && id.ncq && id.smart_supported && id.smart_enabled);
        assert!(id.self_test_supported && id.lba48);
        assert_eq!(id.sata_gen_max, Some(3));
        assert_eq!(id.sata_gen_current, Some(3));
        assert_eq!(id.ncq_depth, Some(32));
        assert_eq!(id.ata_version.as_deref(), Some("ACS-4"));
        assert_eq!(id.sata_version.as_deref(), Some("SATA 3.3"));
        assert!(id.checksum_valid);
    }

    #[test]
    fn parses_hdd_rotation_and_4k_sectors() {
        let buf = AtaIdentifyBuilder::new("WDC WD40EFZX-68AWUN0", "WD-WX12D3456789", "81.00B81")
            .sectors(7_814_037_168)
            .hdd(5400)
            .physical_4k()
            .build();
        let id = parse_identify(&buf).unwrap();
        assert_eq!(id.rotation_rpm, Some(5400));
        assert!(!id.non_rotating);
        assert_eq!(id.logical_sector_size, 512);
        assert_eq!(id.physical_sector_size, 4096);
        assert!(!id.trim);
    }

    #[test]
    fn rejects_bad_checksum_and_blank() {
        let mut buf = AtaIdentifyBuilder::new("X", "Y", "Z").build();
        buf[100] ^= 0x55;
        assert_eq!(parse_identify(&buf), Err(IdentifyError::Checksum));
        assert_eq!(parse_identify(&[0u8; 512]), Err(IdentifyError::Blank));
        assert_eq!(parse_identify(&[0u8; 10]), Err(IdentifyError::TooShort(10)));
    }

    #[test]
    fn accepts_missing_checksum_signature() {
        let mut buf = AtaIdentifyBuilder::new("X", "Y", "Z").build();
        buf[510] = 0;
        buf[511] = 0;
        let id = parse_identify(&buf).unwrap();
        assert!(!id.checksum_valid);
    }

    #[test]
    fn lba28_fallback() {
        let buf = AtaIdentifyBuilder::new("Old", "1", "1")
            .sectors(1_000_000)
            .no_lba48()
            .build();
        let id = parse_identify(&buf).unwrap();
        assert!(!id.lba48);
        assert_eq!(id.sectors, 1_000_000);
    }
}
