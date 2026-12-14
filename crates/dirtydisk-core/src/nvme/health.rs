//! Parser for the NVMe SMART / Health Information log page (02h),
//! NVM Express Base Specification 2.0, figure 207.

use crate::bytes::{le_u128, le_u16, le_u32};
use serde::{Deserialize, Serialize};

pub const CW_SPARE: u8 = 1 << 0;
pub const CW_TEMPERATURE: u8 = 1 << 1;
pub const CW_RELIABILITY: u8 = 1 << 2;
pub const CW_READ_ONLY: u8 = 1 << 3;
pub const CW_VOLATILE_BACKUP: u8 = 1 << 4;
pub const CW_PMR_READ_ONLY: u8 = 1 << 5;

/// One data unit is 1000 units of 512 bytes.
pub const DATA_UNIT_BYTES: u128 = 512_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvmeHealth {
    pub critical_warning: u8,
    /// Composite temperature in Kelvin (0 = not reported).
    pub temperature_k: u16,
    pub available_spare: u8,
    pub spare_threshold: u8,
    pub percentage_used: u8,
    pub data_units_read: u128,
    pub data_units_written: u128,
    pub host_reads: u128,
    pub host_writes: u128,
    pub controller_busy_minutes: u128,
    pub power_cycles: u128,
    pub power_on_hours: u128,
    pub unsafe_shutdowns: u128,
    pub media_errors: u128,
    pub error_log_entries: u128,
    pub warning_temp_minutes: u32,
    pub critical_temp_minutes: u32,
    /// Temperature sensors 1-8 in Kelvin; 0 means not implemented.
    pub sensors_k: [u16; 8],
}

impl NvmeHealth {
    pub fn temperature_c(&self) -> Option<i32> {
        kelvin_to_celsius(self.temperature_k)
    }

    pub fn bytes_written(&self) -> u128 {
        self.data_units_written.saturating_mul(DATA_UNIT_BYTES)
    }

    pub fn bytes_read(&self) -> u128 {
        self.data_units_read.saturating_mul(DATA_UNIT_BYTES)
    }

    /// Critical warning bits that indicate a failing drive. The temperature
    /// bit (1) is deliberately excluded.
    pub fn failure_bits(&self) -> u8 {
        self.critical_warning & !CW_TEMPERATURE & 0x3f
    }

    pub fn spare_below_threshold(&self) -> bool {
        self.spare_threshold > 0
            && self.spare_threshold <= 100
            && self.available_spare < self.spare_threshold
    }
}

pub fn kelvin_to_celsius(k: u16) -> Option<i32> {
    if k == 0 || k == 0xffff {
        None
    } else {
        Some(i32::from(k) - 273)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HealthError {
    #[error("health log too short ({0} bytes)")]
    TooShort(usize),
}

pub fn parse_health_log(b: &[u8]) -> Result<NvmeHealth, HealthError> {
    if b.len() < 512 {
        return Err(HealthError::TooShort(b.len()));
    }
    let mut sensors_k = [0u16; 8];
    for (i, s) in sensors_k.iter_mut().enumerate() {
        *s = le_u16(b, 200 + i * 2);
    }
    Ok(NvmeHealth {
        critical_warning: b[0],
        temperature_k: le_u16(b, 1),
        available_spare: b[3],
        spare_threshold: b[4],
        percentage_used: b[5],
        data_units_read: le_u128(b, 32),
        data_units_written: le_u128(b, 48),
        host_reads: le_u128(b, 64),
        host_writes: le_u128(b, 80),
        controller_busy_minutes: le_u128(b, 96),
        power_cycles: le_u128(b, 112),
        power_on_hours: le_u128(b, 128),
        unsafe_shutdowns: le_u128(b, 144),
        media_errors: le_u128(b, 160),
        error_log_entries: le_u128(b, 176),
        warning_temp_minutes: le_u32(b, 192),
        critical_temp_minutes: le_u32(b, 196),
        sensors_k,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::NvmeHealthBuilder;

    #[test]
    fn parses_health() {
        let b = NvmeHealthBuilder::new()
            .temperature_c(41)
            .spare(100, 10)
            .percentage_used(3)
            .data_units_written(42_000_000)
            .power_on_hours(5_120)
            .power_cycles(812)
            .unsafe_shutdowns(37)
            .media_errors(0)
            .build();
        let h = parse_health_log(&b).unwrap();
        assert_eq!(h.temperature_c(), Some(41));
        assert_eq!(h.available_spare, 100);
        assert_eq!(h.spare_threshold, 10);
        assert_eq!(h.percentage_used, 3);
        assert_eq!(h.bytes_written(), 42_000_000 * 512_000);
        assert_eq!(h.power_on_hours, 5_120);
        assert_eq!(h.power_cycles, 812);
        assert_eq!(h.unsafe_shutdowns, 37);
        assert_eq!(h.failure_bits(), 0);
        assert!(!h.spare_below_threshold());
    }

    #[test]
    fn temperature_bit_is_not_a_failure() {
        let b = NvmeHealthBuilder::new()
            .critical_warning(CW_TEMPERATURE)
            .build();
        let h = parse_health_log(&b).unwrap();
        assert_eq!(h.failure_bits(), 0);
        let b = NvmeHealthBuilder::new()
            .critical_warning(CW_TEMPERATURE | CW_RELIABILITY)
            .build();
        assert_eq!(parse_health_log(&b).unwrap().failure_bits(), CW_RELIABILITY);
    }

    #[test]
    fn spare_threshold() {
        let b = NvmeHealthBuilder::new().spare(5, 10).build();
        assert!(parse_health_log(&b).unwrap().spare_below_threshold());
        let b = NvmeHealthBuilder::new().spare(0, 0).build();
        assert!(!parse_health_log(&b).unwrap().spare_below_threshold());
    }

    #[test]
    fn kelvin() {
        assert_eq!(kelvin_to_celsius(0), None);
        assert_eq!(kelvin_to_celsius(273), Some(0));
        assert_eq!(kelvin_to_celsius(310), Some(37));
        assert!(parse_health_log(&[0; 10]).is_err());
    }
}
