//! Parsers for the SMART self-test log (06h) and page 0 of the extended
//! self-test log (07h).

use crate::bytes::{le_u16, le_u32, le_uint};
use serde::{Deserialize, Serialize};

/// One entry of the self-test log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AtaSelfTestEntry {
    /// Test kind: "short", "extended", "conveyance", "selective", "offline", "other".
    pub kind: String,
    /// Captive (foreground) mode.
    pub captive: bool,
    /// Status code (high nibble of the execution status).
    pub status: u8,
    /// Remaining percent at the time the entry was written.
    pub remaining_percent: u8,
    pub power_on_hours: u16,
    /// LBA of the first failure, if the status reports one.
    pub failing_lba: Option<u32>,
}

/// Status keys for self-test results; the frontend translates `selftest.status.<key>`.
pub fn status_key(code: u8) -> &'static str {
    match code {
        0 => "ok",
        1 => "aborted_host",
        2 => "interrupted",
        3 => "fatal",
        4 => "unknown_failure",
        5 => "electrical",
        6 => "servo",
        7 => "read",
        8 => "handling",
        15 => "in_progress",
        _ => "other",
    }
}

fn kind(sub: u8) -> (&'static str, bool) {
    match sub {
        0x00 => ("offline", false),
        0x01 => ("short", false),
        0x02 => ("extended", false),
        0x03 => ("conveyance", false),
        0x04 => ("selective", false),
        0x81 => ("short", true),
        0x82 => ("extended", true),
        0x83 => ("conveyance", true),
        0x84 => ("selective", true),
        _ => ("other", sub & 0x80 != 0),
    }
}

/// Parses the log, newest entry first.
pub fn parse_self_test_log(b: &[u8]) -> Vec<AtaSelfTestEntry> {
    if b.len() < 512 {
        return Vec::new();
    }
    let index = b[508] as usize;
    if index == 0 || index > 21 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for n in 0..21 {
        // Walk backwards from the most recent descriptor (1-based index).
        let slot = (index + 21 - 1 - n) % 21;
        let off = 2 + slot * 24;
        let d = &b[off..off + 24];
        if d.iter().all(|&x| x == 0) {
            continue;
        }
        let (k, captive) = kind(d[0]);
        let status = d[1] >> 4;
        let lba = le_u32(d, 5);
        out.push(AtaSelfTestEntry {
            kind: k.to_string(),
            captive,
            status,
            remaining_percent: ((d[1] & 0xf) * 10).min(100),
            power_on_hours: le_u16(d, 2),
            failing_lba: if (3..=8).contains(&status) && lba != 0xffff_ffff {
                Some(lba)
            } else {
                None
            },
        });
    }
    out
}

/// Parses page 0 of the extended self-test log (READ LOG EXT 07h), newest
/// entry first. Its 19 descriptors are 26 bytes each, from byte 4; bytes
/// 2-3 hold the index of the most recent one. An index beyond page 0 (more
/// than 19 tests ever) is not followed: only page 0 is read.
pub fn parse_ext_self_test_log(b: &[u8]) -> Vec<AtaSelfTestEntry> {
    const N: usize = 19;
    if b.len() < 512 {
        return Vec::new();
    }
    let index = le_u16(b, 2) as usize;
    if index == 0 || index > N {
        return Vec::new();
    }
    let mut out = Vec::new();
    for n in 0..N {
        let slot = (index + N - 1 - n) % N;
        let off = 4 + slot * 26;
        let d = &b[off..off + 26];
        if d.iter().all(|&x| x == 0) {
            continue;
        }
        let (k, captive) = kind(d[0]);
        let status = d[1] >> 4;
        let lba = le_uint(d, 5, 6);
        out.push(AtaSelfTestEntry {
            kind: k.to_string(),
            captive,
            status,
            remaining_percent: ((d[1] & 0xf) * 10).min(100),
            power_on_hours: le_u16(d, 2),
            failing_lba: if (3..=8).contains(&status) && lba != 0xffff_ffff_ffff {
                u32::try_from(lba).ok()
            } else {
                None
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(entries: &[(u8, u8, u16, u32)]) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        b[0] = 1;
        for (i, &(sub, st, hours, lba)) in entries.iter().enumerate() {
            let off = 2 + i * 24;
            b[off] = sub;
            b[off + 1] = st;
            b[off + 2..off + 4].copy_from_slice(&hours.to_le_bytes());
            b[off + 5..off + 9].copy_from_slice(&lba.to_le_bytes());
        }
        b[508] = entries.len() as u8;
        b
    }

    #[test]
    fn parses_extended_log_page_0() {
        let mut b = vec![0u8; 512];
        b[0] = 1;
        for (i, (sub, st, hours)) in [(0x01u8, 0x00u8, 21000u16), (0x02, 0x19, 21278)]
            .iter()
            .enumerate()
        {
            let off = 4 + i * 26;
            b[off] = *sub;
            b[off + 1] = *st;
            b[off + 2..off + 4].copy_from_slice(&hours.to_le_bytes());
        }
        b[2] = 2;
        let e = parse_ext_self_test_log(&b);
        assert_eq!(e.len(), 2);
        assert_eq!(
            (e[0].kind.as_str(), e[0].status, e[0].power_on_hours),
            ("extended", 1, 21278)
        );
        assert_eq!(e[0].remaining_percent, 90);
        assert_eq!((e[1].kind.as_str(), e[1].status), ("short", 0));
        b[2] = 0;
        assert!(parse_ext_self_test_log(&b).is_empty());
    }

    #[test]
    fn newest_first() {
        let b = log(&[
            (1, 0x00, 100, 0),
            (2, 0x70, 200, 123_456),
            (1, 0x00, 300, 0),
        ]);
        let e = parse_self_test_log(&b);
        assert_eq!(e.len(), 3);
        assert_eq!(e[0].power_on_hours, 300);
        assert_eq!(e[1].kind, "extended");
        assert_eq!(e[1].status, 7);
        assert_eq!(e[1].failing_lba, Some(123_456));
        assert_eq!(status_key(e[1].status), "read");
        assert_eq!(e[2].failing_lba, None);
    }

    #[test]
    fn empty_log() {
        assert!(parse_self_test_log(&[0u8; 512]).is_empty());
        assert!(parse_self_test_log(&[0u8; 10]).is_empty());
    }
}
