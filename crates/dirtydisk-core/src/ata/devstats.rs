//! Parser for the ATA Device Statistics log (log address 04h, ACS-4 9.5).
//!
//! Each page is 512 bytes. The first qword is a header (revision, page
//! number). Every statistic is a qword whose top byte holds flags:
//! bit 63 = supported, bit 62 = valid value, bit 61 = normalized.

use crate::bytes::le_u64;
use serde::{Deserialize, Serialize};

pub const PAGE_LIST: u8 = 0x00;
pub const PAGE_GENERAL: u8 = 0x01;
pub const PAGE_ROTATING: u8 = 0x03;
pub const PAGE_ERRORS: u8 = 0x04;
pub const PAGE_TEMPERATURE: u8 = 0x05;
pub const PAGE_SOLID_STATE: u8 = 0x07;

/// One page of the Device Statistics log as read from the device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogPage {
    pub page: u8,
    #[serde(with = "crate::bytes::hex")]
    pub data: Vec<u8>,
}

/// The statistics DirtyDisk uses, all optional.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceStats {
    pub power_on_resets: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub logical_sectors_written: Option<u64>,
    pub logical_sectors_read: Option<u64>,
    pub reallocated_sectors: Option<u64>,
    pub reported_uncorrectable: Option<u64>,
    pub current_temperature: Option<i16>,
    pub highest_temperature: Option<i16>,
    /// Percentage Used Endurance Indicator (0..=255).
    pub percentage_used: Option<u8>,
}

/// Returns the list of supported pages from page 0.
pub fn supported_pages(page0: &[u8]) -> Vec<u8> {
    if page0.len() < 512 || page0[2] != PAGE_LIST {
        return Vec::new();
    }
    let n = page0[8] as usize;
    page0[9..(9 + n).min(512)].to_vec()
}

/// Reads one statistic. Returns the value only when supported and valid.
pub fn stat(page: &[u8], offset: usize) -> Option<u64> {
    if page.len() < offset + 8 {
        return None;
    }
    let q = le_u64(page, offset);
    let supported = q & (1 << 63) != 0;
    let valid = q & (1 << 62) != 0;
    if supported && valid {
        Some(q & 0x00ff_ffff_ffff_ffff)
    } else {
        None
    }
}

fn header_ok(page: &[u8], number: u8) -> bool {
    page.len() >= 512 && page[2] == number && (page[0] != 0 || page[1] != 0)
}

/// Builds a [`DeviceStats`] from whatever pages were read.
pub fn parse_device_stats(pages: &[LogPage]) -> DeviceStats {
    let mut s = DeviceStats::default();
    let get = |n: u8| {
        pages
            .iter()
            .find(|p| p.page == n)
            .map(|p| p.data.as_slice())
            .filter(|d| header_ok(d, n))
    };
    if let Some(p) = get(PAGE_GENERAL) {
        s.power_on_resets = stat(p, 8).map(|v| v & 0xffff_ffff);
        s.power_on_hours = stat(p, 16).map(|v| v & 0xffff_ffff);
        s.logical_sectors_written = stat(p, 24).map(|v| v & 0x0000_ffff_ffff_ffff);
        s.logical_sectors_read = stat(p, 40).map(|v| v & 0x0000_ffff_ffff_ffff);
    }
    if let Some(p) = get(PAGE_ROTATING) {
        s.reallocated_sectors = stat(p, 32).map(|v| v & 0xffff_ffff);
    }
    if let Some(p) = get(PAGE_ERRORS) {
        s.reported_uncorrectable = stat(p, 8).map(|v| v & 0xffff_ffff);
    }
    if let Some(p) = get(PAGE_TEMPERATURE) {
        // Temperatures are signed bytes; 0x80 means "not available".
        let temp = |v: u64| {
            let t = (v & 0xff) as u8 as i8;
            if t == i8::MIN {
                None
            } else {
                Some(i16::from(t))
            }
        };
        s.current_temperature = stat(p, 8).and_then(temp);
        s.highest_temperature = stat(p, 32).and_then(temp);
    }
    if let Some(p) = get(PAGE_SOLID_STATE) {
        s.percentage_used = stat(p, 8).map(|v| (v & 0xff) as u8);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth::DevStatsBuilder;

    #[test]
    fn reads_general_and_ssd_pages() {
        let pages = DevStatsBuilder::new()
            .general(1234, 20_000, 9_876_543_210, 1_234_567_890)
            .solid_state(12)
            .temperature(38, 51)
            .build();
        assert_eq!(supported_pages(&pages[0].data), vec![0, 1, 5, 7]);
        let s = parse_device_stats(&pages);
        assert_eq!(s.power_on_resets, Some(1234));
        assert_eq!(s.power_on_hours, Some(20_000));
        assert_eq!(s.logical_sectors_written, Some(9_876_543_210));
        assert_eq!(s.logical_sectors_read, Some(1_234_567_890));
        assert_eq!(s.percentage_used, Some(12));
        assert_eq!(s.current_temperature, Some(38));
        assert_eq!(s.highest_temperature, Some(51));
        assert_eq!(s.reallocated_sectors, None);
    }

    #[test]
    fn ignores_unsupported_or_invalid_stats() {
        let mut page = vec![0u8; 512];
        page[0] = 1;
        page[2] = PAGE_SOLID_STATE;
        // supported but not valid
        page[8] = 50;
        page[15] = 0x80;
        let s = parse_device_stats(&[LogPage {
            page: PAGE_SOLID_STATE,
            data: page,
        }]);
        assert_eq!(s.percentage_used, None);
    }

    #[test]
    fn wrong_page_number_is_ignored() {
        let mut pages = DevStatsBuilder::new().solid_state(5).build();
        for p in &mut pages {
            if p.page == PAGE_SOLID_STATE {
                p.data[2] = 0x09;
            }
        }
        assert_eq!(parse_device_stats(&pages).percentage_used, None);
    }

    #[test]
    fn negative_temperature() {
        let pages = DevStatsBuilder::new().temperature(-5, 40).build();
        assert_eq!(parse_device_stats(&pages).current_temperature, Some(-5));
    }
}
