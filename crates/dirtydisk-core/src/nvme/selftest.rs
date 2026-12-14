//! Parser for the NVMe Device Self-test log page (06h),
//! NVM Express Base Specification 2.0, figures 258/259.

use crate::bytes::le_u64;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvmeSelfTestLog {
    /// 0 = none running, 1 = short, 2 = extended.
    pub current_operation: u8,
    pub current_completion: u8,
    pub results: Vec<NvmeSelfTestResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvmeSelfTestResult {
    pub kind: String,
    pub result: u8,
    pub segment: u8,
    pub power_on_hours: u64,
    pub failing_lba: Option<u64>,
}

/// Translation key for an NVMe self-test result code.
pub fn result_key(code: u8) -> &'static str {
    match code {
        0 => "ok",
        1 => "aborted_host",
        2 => "aborted_reset",
        3 => "aborted_namespace",
        4 => "aborted_format",
        5 => "fatal",
        6 => "unknown_segment",
        7 => "segment_failed",
        8 => "aborted_unknown",
        9 => "aborted_sanitize",
        _ => "other",
    }
}

pub fn parse_self_test_log(b: &[u8]) -> Option<NvmeSelfTestLog> {
    if b.len() < 564 {
        return None;
    }
    let mut results = Vec::new();
    for i in 0..20 {
        let d = &b[4 + i * 28..4 + (i + 1) * 28];
        let result = d[0] & 0xf;
        if result == 0xf {
            continue;
        }
        let kind = match d[0] >> 4 {
            1 => "short",
            2 => "extended",
            0xe => "vendor",
            _ => "other",
        };
        let lba_valid = d[2] & (1 << 1) != 0;
        results.push(NvmeSelfTestResult {
            kind: kind.into(),
            result,
            segment: d[1],
            power_on_hours: le_u64(d, 4),
            failing_lba: if lba_valid { Some(le_u64(d, 16)) } else { None },
        });
    }
    Some(NvmeSelfTestLog {
        current_operation: b[0] & 0xf,
        current_completion: b[1] & 0x7f,
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log() {
        let mut b = vec![0u8; 564];
        b[0] = 1;
        b[1] = 40;
        for i in 0..20 {
            b[4 + i * 28] = 0x0f;
        }
        b[4] = 0x20; // extended, no error
        b[4 + 4] = 100;
        b[32] = 0x17; // short, segment failed
        b[32 + 1] = 3;
        b[32 + 2] = 0x02;
        b[32 + 16] = 0x40;
        let log = parse_self_test_log(&b).unwrap();
        assert_eq!(log.current_operation, 1);
        assert_eq!(log.current_completion, 40);
        assert_eq!(log.results.len(), 2);
        assert_eq!(log.results[0].kind, "extended");
        assert_eq!(log.results[0].power_on_hours, 100);
        assert_eq!(log.results[1].result, 7);
        assert_eq!(log.results[1].failing_lba, Some(0x40));
        assert_eq!(result_key(7), "segment_failed");
        assert!(parse_self_test_log(&[0; 100]).is_none());
    }
}
