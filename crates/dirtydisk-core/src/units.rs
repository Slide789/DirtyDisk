//! Unit conversion and formatting shared by the CLI and text reports.

/// °C to °F, rounded.
pub fn c_to_f(c: i32) -> i32 {
    ((c as f64) * 9.0 / 5.0 + 32.0).round() as i32
}

/// Decimal byte formatting (1 TB = 10^12 bytes), as drive vendors use.
pub fn format_bytes(b: u64) -> String {
    const UNITS: [&str; 7] = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
    let mut v = b as f64;
    let mut i = 0;
    while v >= 1000.0 && i < UNITS.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{b} B")
    } else if v >= 100.0 {
        format!("{v:.0} {}", UNITS[i])
    } else if v >= 10.0 {
        format!("{v:.1} {}", UNITS[i])
    } else {
        format!("{v:.2} {}", UNITS[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1_000_204_886_016), "1.00 TB");
        assert_eq!(format_bytes(21_504_000_000_000), "21.5 TB");
        assert_eq!(format_bytes(256_060_514_304), "256 GB");
        assert_eq!(c_to_f(0), 32);
        assert_eq!(c_to_f(40), 104);
        assert_eq!(c_to_f(-40), -40);
    }
}

/// Civil date and time (UTC) from Unix seconds: (year, month, day, hour, minute).
pub fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Howard Hinnant's days-to-civil algorithm.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d, (rem / 3600) as u32, ((rem % 3600) / 60) as u32)
}

/// Days since 1970-01-01 for a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    // Howard Hinnant's civil-to-days algorithm.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(m);
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `YYYYMMDD-HHMM` (UTC) for file names.
pub fn file_stamp(secs: i64) -> String {
    let (y, m, d, h, mi) = civil_from_unix(secs);
    format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}")
}

/// ISO 8601 (UTC), e.g. `2026-12-14T10:54:00Z`.
pub fn iso_utc(secs: i64) -> String {
    let (y, m, d, h, mi) = civil_from_unix(secs);
    let s = secs.rem_euclid(60);
    format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

#[cfg(test)]
mod date_tests {
    use super::*;

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0));
        assert_eq!(civil_from_unix(1_765_709_692), (2025, 12, 14, 10, 54));
        assert_eq!(file_stamp(951_782_400), "20000229-0000");
        assert_eq!(iso_utc(1_765_709_692), "2025-12-14T10:54:52Z");
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2000, 2, 29), 951_782_400 / 86_400);
        for secs in [0_i64, 951_782_400, 1_765_709_692, -86_400 * 400] {
            let (y, m, d, _, _) = civil_from_unix(secs);
            assert_eq!(days_from_civil(y, m, d), secs.div_euclid(86_400));
        }
    }
}
