//! Names and interpretation of ATA SMART attributes.
//!
//! Rust only hands out keys such as `ata.197`; the frontend (and the CLI)
//! look up names and plain-language explanations in their translation files.

use crate::vendor::Vendor;

/// How the raw value of an attribute is displayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    /// Lower 32 bits as a counter.
    Count,
    /// Lower 32 bits as hours.
    Hours,
    /// Lowest byte as °C.
    Celsius,
    /// Host writes/reads in vendor units.
    HostIo,
    /// Normalised value is the remaining life in percent.
    LifePercent,
    /// Vendor specific, shown as raw number.
    Raw,
}

const KNOWN: &[u8] = &[
    1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 22, 160, 161, 163, 164, 165, 166, 167, 168, 169, 170,
    171, 172, 173, 174, 175, 176, 177, 178, 179, 180, 181, 182, 183, 184, 187, 188, 189, 190, 191,
    192, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210,
    211, 212, 220, 221, 222, 223, 224, 225, 226, 227, 228, 230, 231, 232, 233, 234, 235, 240, 241,
    242, 244, 245, 246, 247, 248, 249, 250, 251, 252, 254,
];

/// Translation key for an attribute name/description.
pub fn attr_key(id: u8, vendor: Vendor) -> String {
    match (id, vendor) {
        (202, Vendor::Crucial) => "ata.202.crucial".into(),
        (173, Vendor::Crucial) => "ata.173.crucial".into(),
        (225, Vendor::Intel) => "ata.225.intel".into(),
        (241, Vendor::Intel) | (242, Vendor::Intel) => format!("ata.{id}"),
        (233, Vendor::Intel) => "ata.233.intel".into(),
        _ if KNOWN.contains(&id) => format!("ata.{id}"),
        _ => "ata.unknown".into(),
    }
}

pub fn raw_kind(id: u8, vendor: Vendor) -> RawKind {
    match id {
        5 | 10 | 11 | 12 | 4 | 171 | 172 | 174 | 181 | 182 | 183 | 184 | 187 | 192 | 193 | 196
        | 197 | 198 | 199 => RawKind::Count,
        9 => RawKind::Hours,
        194 => RawKind::Celsius,
        190 => RawKind::Celsius,
        241 | 242 => RawKind::HostIo,
        177 if vendor == Vendor::Samsung => RawKind::LifePercent,
        202 if vendor == Vendor::Crucial => RawKind::LifePercent,
        233 if vendor == Vendor::Intel => RawKind::LifePercent,
        231 => RawKind::LifePercent,
        _ => RawKind::Raw,
    }
}

/// Attributes whose raw value > 0 puts the drive into "caution".
pub const CAUTION_COUNTERS: &[u8] = &[5, 187, 197, 198];

/// Lifetime attributes whose normalised value is "percent remaining".
/// Order matters: vendor-specific ones first, the generic 231 last.
pub fn lifetime_attribute(vendor: Vendor) -> &'static [u8] {
    match vendor {
        Vendor::Samsung => &[177, 231],
        Vendor::Crucial => &[202, 231],
        Vendor::Intel => &[233, 231],
        _ => &[231],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(attr_key(5, Vendor::Other), "ata.5");
        assert_eq!(attr_key(202, Vendor::Crucial), "ata.202.crucial");
        assert_eq!(attr_key(202, Vendor::Samsung), "ata.202");
        assert_eq!(attr_key(99, Vendor::Other), "ata.unknown");
        assert_eq!(raw_kind(194, Vendor::Other), RawKind::Celsius);
        assert_eq!(raw_kind(177, Vendor::Samsung), RawKind::LifePercent);
        assert_eq!(raw_kind(177, Vendor::Other), RawKind::Raw);
        assert_eq!(lifetime_attribute(Vendor::Kingston), &[231]);
    }
}
