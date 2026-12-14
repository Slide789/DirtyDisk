//! Parsers for SMART READ DATA, SMART READ THRESHOLDS and the
//! SMART RETURN STATUS result (ATA/ATAPI-8 and ACS, SMART feature set).

use crate::bytes::{le_u16, le_uint};
use serde::{Deserialize, Serialize};

/// One entry of the SMART attribute table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawAttribute {
    pub id: u8,
    pub flags: u16,
    pub current: u8,
    pub worst: u8,
    /// The six raw bytes, little-endian.
    pub raw: [u8; 6],
    /// Threshold from READ THRESHOLDS, if that data was available.
    pub threshold: Option<u8>,
}

impl RawAttribute {
    /// Pre-failure/advisory bit.
    pub fn prefailure(&self) -> bool {
        self.flags & 1 != 0
    }

    /// The full 48-bit raw value.
    pub fn raw48(&self) -> u64 {
        le_uint(&self.raw, 0, 6)
    }

    /// The lower 32 bits of the raw value. Counters such as reallocated or
    /// pending sectors live here; some vendors use the upper bytes for other data.
    pub fn raw32(&self) -> u64 {
        le_uint(&self.raw, 0, 4)
    }

    /// The lower 16 bits of the raw value.
    pub fn raw16(&self) -> u64 {
        le_uint(&self.raw, 0, 2)
    }

    /// Normalised values 1..=253 are meaningful. 0, 254 and 255 are reserved.
    pub fn current_valid(&self) -> bool {
        (1..=253).contains(&self.current)
    }

    /// True if the normalised value is at or below a non-zero threshold.
    pub fn failing_now(&self) -> bool {
        match self.threshold {
            Some(t) if t != 0 && (1..=253).contains(&t) => {
                self.current_valid() && self.current <= t
            }
            _ => false,
        }
    }

    /// True if the worst recorded value once fell to or below the threshold.
    pub fn failed_in_past(&self) -> bool {
        match self.threshold {
            Some(t) if t != 0 && (1..=253).contains(&t) => {
                (1..=253).contains(&self.worst) && self.worst <= t && !self.failing_now()
            }
            _ => false,
        }
    }
}

/// Parsed SMART READ DATA (plus thresholds when provided).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SmartData {
    pub revision: u16,
    pub attributes: Vec<RawAttribute>,
    pub offline_status: u8,
    /// Byte 363: self-test execution status.
    pub self_test_status: u8,
    pub offline_capability: u8,
    pub smart_capability: u16,
    pub error_logging: bool,
    /// Recommended polling times in minutes.
    pub short_test_minutes: Option<u16>,
    pub extended_test_minutes: Option<u16>,
    pub conveyance_test_minutes: Option<u16>,
    pub checksum_valid: bool,
}

impl SmartData {
    pub fn attribute(&self, id: u8) -> Option<&RawAttribute> {
        self.attributes.iter().find(|a| a.id == id)
    }

    /// Self-test supported according to the off-line capability byte (bit 4).
    pub fn self_test_supported(&self) -> bool {
        self.offline_capability & (1 << 4) != 0
    }

    /// Conveyance self-test supported (bit 5).
    pub fn conveyance_supported(&self) -> bool {
        self.offline_capability & (1 << 5) != 0
    }

    /// Abort/restart of off-line collection upon new command (bit 2) is not
    /// what we need; selective self-test is bit 6.
    pub fn selective_supported(&self) -> bool {
        self.offline_capability & (1 << 6) != 0
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SmartError {
    #[error("SMART buffer too short ({0} bytes)")]
    TooShort(usize),
    #[error("SMART buffer is empty")]
    Blank,
}

fn checksum_ok(b: &[u8]) -> bool {
    b[..512].iter().fold(0u8, |a, &x| a.wrapping_add(x)) == 0
}

/// Parses SMART READ DATA. Thresholds may be passed to merge them in.
/// A bad checksum is recorded but not fatal: several devices are known to
/// return a wrong checksum while the data is fine.
pub fn parse_smart_data(data: &[u8], thresholds: Option<&[u8]>) -> Result<SmartData, SmartError> {
    if data.len() < 512 {
        return Err(SmartError::TooShort(data.len()));
    }
    if data[..512].iter().all(|&x| x == 0) {
        return Err(SmartError::Blank);
    }
    let thr = thresholds
        .filter(|t| t.len() >= 512)
        .map(parse_thresholds)
        .unwrap_or_default();

    let mut attributes = Vec::new();
    for i in 0..30 {
        let off = 2 + i * 12;
        let id = data[off];
        if id == 0 {
            continue;
        }
        let mut raw = [0u8; 6];
        raw.copy_from_slice(&data[off + 5..off + 11]);
        let threshold = if thresholds.is_some() {
            Some(
                thr.iter()
                    .find(|(tid, _)| *tid == id)
                    .map(|(_, t)| *t)
                    .unwrap_or(0),
            )
        } else {
            None
        };
        attributes.push(RawAttribute {
            id,
            flags: le_u16(data, off + 1),
            current: data[off + 3],
            worst: data[off + 4],
            raw,
            threshold,
        });
    }

    let minutes = |v: u16| if v == 0 { None } else { Some(v) };
    let ext_byte = data[373];
    let extended = if ext_byte == 0xff {
        minutes(le_u16(data, 375))
    } else {
        minutes(u16::from(ext_byte))
    };

    Ok(SmartData {
        revision: le_u16(data, 0),
        attributes,
        offline_status: data[362],
        self_test_status: data[363],
        offline_capability: data[367],
        smart_capability: le_u16(data, 368),
        error_logging: data[370] & 1 != 0,
        short_test_minutes: minutes(u16::from(data[372])),
        extended_test_minutes: extended,
        conveyance_test_minutes: minutes(u16::from(data[374])),
        checksum_valid: checksum_ok(data),
    })
}

/// Parses SMART READ THRESHOLDS into (id, threshold) pairs.
pub fn parse_thresholds(b: &[u8]) -> Vec<(u8, u8)> {
    if b.len() < 512 {
        return Vec::new();
    }
    (0..30)
        .map(|i| {
            let off = 2 + i * 12;
            (b[off], b[off + 1])
        })
        .filter(|(id, _)| *id != 0)
        .collect()
}

/// Result of SMART RETURN STATUS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SmartStatus {
    Passed,
    Failing,
    Unknown,
}

/// Interprets the LBA Mid/High registers returned by SMART RETURN STATUS.
pub fn smart_status_from_registers(lba_mid: u8, lba_high: u8) -> SmartStatus {
    match (lba_mid, lba_high) {
        (0x4f, 0xc2) => SmartStatus::Passed,
        (0xf4, 0x2c) => SmartStatus::Failing,
        _ => SmartStatus::Unknown,
    }
}

/// Self-test execution status (byte 363, high nibble).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum AtaSelfTestExec {
    /// Last test finished without error (or never ran).
    Completed,
    AbortedByHost,
    Interrupted,
    Failed {
        code: u8,
    },
    InProgress {
        remaining_percent: u8,
    },
    Unknown {
        code: u8,
    },
}

pub fn decode_self_test_exec(byte: u8) -> AtaSelfTestExec {
    let code = byte >> 4;
    let rem = (byte & 0xf) * 10;
    match code {
        0 => AtaSelfTestExec::Completed,
        1 => AtaSelfTestExec::AbortedByHost,
        2 => AtaSelfTestExec::Interrupted,
        3..=8 => AtaSelfTestExec::Failed { code },
        15 => AtaSelfTestExec::InProgress {
            remaining_percent: rem.min(100),
        },
        _ => AtaSelfTestExec::Unknown { code },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::SmartBuilder;

    #[test]
    fn parses_attributes_and_thresholds() {
        let (data, thr) = SmartBuilder::new()
            .attr(5, 0x33, 100, 100, 10, 0)
            .attr(9, 0x32, 95, 95, 0, 12_345)
            .attr(194, 0x22, 64, 50, 0, 0x0028_0012_0024)
            .attr(197, 0x12, 100, 100, 0, 2)
            .build();
        let s = parse_smart_data(&data, Some(&thr)).unwrap();
        assert!(s.checksum_valid);
        assert_eq!(s.attributes.len(), 4);
        let a5 = s.attribute(5).unwrap();
        assert!(a5.prefailure());
        assert_eq!(a5.threshold, Some(10));
        assert_eq!(s.attribute(9).unwrap().raw48(), 12_345);
        assert_eq!(s.attribute(194).unwrap().raw[0], 0x24);
        assert_eq!(s.attribute(197).unwrap().raw32(), 2);
        assert_eq!(s.short_test_minutes, Some(2));
        assert_eq!(s.extended_test_minutes, Some(85));
        assert!(s.self_test_supported());
    }

    #[test]
    fn threshold_logic() {
        let mk = |current, worst, threshold| RawAttribute {
            id: 5,
            flags: 0x33,
            current,
            worst,
            raw: [0; 6],
            threshold: Some(threshold),
        };
        assert!(mk(10, 10, 10).failing_now());
        assert!(mk(5, 5, 10).failing_now());
        assert!(!mk(11, 11, 10).failing_now());
        assert!(!mk(5, 5, 0).failing_now(), "threshold 0 never fails");
        assert!(!mk(0, 0, 10).failing_now(), "reserved value 0 is ignored");
        assert!(!mk(254, 254, 10).failing_now());
        assert!(mk(50, 9, 10).failed_in_past());
    }

    #[test]
    fn long_extended_polling_time() {
        let (mut data, _) = SmartBuilder::new().attr(1, 0, 100, 100, 0, 0).build();
        data[373] = 0xff;
        data[375] = 0x2c;
        data[376] = 0x01;
        let s = parse_smart_data(&data, None).unwrap();
        assert_eq!(s.extended_test_minutes, Some(300));
        assert_eq!(s.attribute(1).unwrap().threshold, None);
        assert!(!s.checksum_valid, "checksum no longer matches after edit");
    }

    #[test]
    fn status_registers() {
        assert_eq!(smart_status_from_registers(0x4f, 0xc2), SmartStatus::Passed);
        assert_eq!(
            smart_status_from_registers(0xf4, 0x2c),
            SmartStatus::Failing
        );
        assert_eq!(smart_status_from_registers(0, 0), SmartStatus::Unknown);
    }

    #[test]
    fn self_test_exec_decoding() {
        assert_eq!(decode_self_test_exec(0x00), AtaSelfTestExec::Completed);
        assert_eq!(
            decode_self_test_exec(0xf7),
            AtaSelfTestExec::InProgress {
                remaining_percent: 70
            }
        );
        assert_eq!(
            decode_self_test_exec(0x73),
            AtaSelfTestExec::Failed { code: 7 }
        );
        assert_eq!(decode_self_test_exec(0x10), AtaSelfTestExec::AbortedByHost);
    }

    #[test]
    fn rejects_short() {
        assert_eq!(
            parse_smart_data(&[1; 100], None),
            Err(SmartError::TooShort(100))
        );
        assert_eq!(parse_smart_data(&[0; 512], None), Err(SmartError::Blank));
    }
}
