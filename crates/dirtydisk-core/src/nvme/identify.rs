//! Parser for the NVMe Identify Controller data structure (CNS 01h),
//! NVM Express Base Specification 2.0, figure 275.

use crate::bytes::{ascii_field, le_u128, le_u16, le_u32};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvmeIdentify {
    pub pci_vendor_id: u16,
    pub subsystem_vendor_id: u16,
    pub serial: String,
    pub model: String,
    pub firmware: String,
    /// NVMe version as "major.minor[.tertiary]".
    pub version: Option<String>,
    pub self_test_supported: bool,
    pub firmware_update_supported: bool,
    pub apst: bool,
    /// Warning / critical composite temperature thresholds in Kelvin.
    pub warning_temp_k: Option<u16>,
    pub critical_temp_k: Option<u16>,
    /// Total NVM capacity in bytes (0 if not reported).
    pub total_capacity: u128,
    /// Extended device self-test time in minutes.
    pub extended_test_minutes: Option<u16>,
    pub namespaces: u32,
    pub dataset_management: bool,
    pub volatile_write_cache: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum NvmeIdentifyError {
    #[error("identify buffer too short ({0} bytes)")]
    TooShort(usize),
    #[error("identify buffer is blank")]
    Blank,
}

pub fn parse_identify_controller(b: &[u8]) -> Result<NvmeIdentify, NvmeIdentifyError> {
    if b.len() < 4096 {
        return Err(NvmeIdentifyError::TooShort(b.len()));
    }
    if b[..1024].iter().all(|&x| x == 0) {
        return Err(NvmeIdentifyError::Blank);
    }
    let ver = le_u32(b, 80);
    let version = if ver == 0 {
        None
    } else {
        let (maj, min, ter) = (ver >> 16, (ver >> 8) & 0xff, ver & 0xff);
        Some(if ter == 0 {
            format!("{maj}.{min}")
        } else {
            format!("{maj}.{min}.{ter}")
        })
    };
    let oacs = le_u16(b, 256);
    let nonzero = |v: u16| if v == 0 { None } else { Some(v) };
    Ok(NvmeIdentify {
        pci_vendor_id: le_u16(b, 0),
        subsystem_vendor_id: le_u16(b, 2),
        serial: ascii_field(b, 4, 20),
        model: ascii_field(b, 24, 40),
        firmware: ascii_field(b, 64, 8),
        version,
        self_test_supported: oacs & (1 << 4) != 0,
        firmware_update_supported: oacs & (1 << 2) != 0,
        apst: b[265] & 1 != 0,
        warning_temp_k: nonzero(le_u16(b, 266)),
        critical_temp_k: nonzero(le_u16(b, 268)),
        total_capacity: le_u128(b, 280),
        extended_test_minutes: nonzero(le_u16(b, 316)),
        namespaces: le_u32(b, 516),
        dataset_management: le_u16(b, 520) & (1 << 2) != 0,
        volatile_write_cache: b[525] & 1 != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::NvmeIdentifyBuilder;

    #[test]
    fn parses_identify() {
        let b = NvmeIdentifyBuilder::new("Samsung SSD 980 PRO 1TB", "S5GXNF0R123456", "5B2QGXA7")
            .vendor(0x144d)
            .capacity(1_000_204_886_016)
            .self_test(true)
            .build();
        let id = parse_identify_controller(&b).unwrap();
        assert_eq!(id.model, "Samsung SSD 980 PRO 1TB");
        assert_eq!(id.serial, "S5GXNF0R123456");
        assert_eq!(id.firmware, "5B2QGXA7");
        assert_eq!(id.pci_vendor_id, 0x144d);
        assert_eq!(id.version.as_deref(), Some("1.3"));
        assert_eq!(id.total_capacity, 1_000_204_886_016);
        assert!(id.self_test_supported && id.apst && id.dataset_management);
        assert_eq!(id.warning_temp_k, Some(355));
        assert_eq!(id.extended_test_minutes, Some(70));
    }

    #[test]
    fn rejects_short_and_blank() {
        assert_eq!(
            parse_identify_controller(&[0; 512]),
            Err(NvmeIdentifyError::TooShort(512))
        );
        assert_eq!(
            parse_identify_controller(&[0; 4096]),
            Err(NvmeIdentifyError::Blank)
        );
    }
}
