//! Little helpers for reading fixed-layout binary buffers and for
//! (de)serialising raw byte buffers as hex strings.

/// Reads a little-endian `u16` at `off`. Returns 0 when out of range.
pub fn le_u16(b: &[u8], off: usize) -> u16 {
    b.get(off..off + 2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .unwrap_or(0)
}

/// Reads a little-endian `u32` at `off`. Returns 0 when out of range.
pub fn le_u32(b: &[u8], off: usize) -> u32 {
    b.get(off..off + 4)
        .map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
        .unwrap_or(0)
}

/// Reads a little-endian `u64` at `off`. Returns 0 when out of range.
pub fn le_u64(b: &[u8], off: usize) -> u64 {
    b.get(off..off + 8)
        .map(|s| {
            let mut a = [0u8; 8];
            a.copy_from_slice(s);
            u64::from_le_bytes(a)
        })
        .unwrap_or(0)
}

/// Reads a little-endian `u128` at `off`. Returns 0 when out of range.
pub fn le_u128(b: &[u8], off: usize) -> u128 {
    b.get(off..off + 16)
        .map(|s| {
            let mut a = [0u8; 16];
            a.copy_from_slice(s);
            u128::from_le_bytes(a)
        })
        .unwrap_or(0)
}

/// Reads `n` bytes as a little-endian unsigned integer (n <= 8).
pub fn le_uint(b: &[u8], off: usize, n: usize) -> u64 {
    let mut v = 0u64;
    for i in (0..n.min(8)).rev() {
        v = (v << 8) | u64::from(*b.get(off + i).unwrap_or(&0));
    }
    v
}

/// Decodes an ATA string: words are stored with the two bytes swapped.
/// Trailing and leading spaces and NULs are trimmed.
pub fn ata_string(b: &[u8], word_start: usize, word_count: usize) -> String {
    let mut out = Vec::with_capacity(word_count * 2);
    for w in word_start..word_start + word_count {
        let off = w * 2;
        let (lo, hi) = (*b.get(off).unwrap_or(&0), *b.get(off + 1).unwrap_or(&0));
        out.push(hi);
        out.push(lo);
    }
    clean_ascii(&out)
}

/// Decodes a plain ASCII field (NVMe identify strings, Windows descriptors).
pub fn ascii_field(b: &[u8], off: usize, len: usize) -> String {
    let end = (off + len).min(b.len());
    if off >= end {
        return String::new();
    }
    clean_ascii(&b[off..end])
}

/// Reads a NUL-terminated ASCII string starting at `off`.
pub fn c_string(b: &[u8], off: usize) -> String {
    if off == 0 || off >= b.len() {
        return String::new();
    }
    let end = b[off..]
        .iter()
        .position(|&c| c == 0)
        .map(|p| off + p)
        .unwrap_or(b.len());
    clean_ascii(&b[off..end])
}

fn clean_ascii(raw: &[u8]) -> String {
    let s: String = raw
        .iter()
        .map(|&c| {
            if (0x20..0x7f).contains(&c) {
                c as char
            } else {
                ' '
            }
        })
        .collect();
    s.trim().to_string()
}

/// Encodes bytes as lowercase hex.
pub fn to_hex(b: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for &x in b {
        s.push(HEX[(x >> 4) as usize] as char);
        s.push(HEX[(x & 0xf) as usize] as char);
    }
    s
}

/// Decodes hex (whitespace is ignored).
pub fn from_hex(s: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if clean.len() % 2 != 0 {
        return Err("odd number of hex digits".into());
    }
    let nib = |c: u8| -> Result<u8, String> {
        match c {
            b'0'..=b'9' => Ok(c - b'0'),
            b'a'..=b'f' => Ok(c - b'a' + 10),
            b'A'..=b'F' => Ok(c - b'A' + 10),
            _ => Err(format!("invalid hex digit {:?}", c as char)),
        }
    };
    clean
        .chunks(2)
        .map(|p| Ok((nib(p[0])? << 4) | nib(p[1])?))
        .collect()
}

/// serde helper: `Vec<u8>` as a hex string.
pub mod hex {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&super::to_hex(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        super::from_hex(&s).map_err(serde::de::Error::custom)
    }
}

/// serde helper: `Option<Vec<u8>>` as an optional hex string.
pub mod hex_opt {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(b) => s.serialize_some(&super::to_hex(b)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        let s = Option::<String>::deserialize(d)?;
        s.map(|s| super::from_hex(&s).map_err(serde::de::Error::custom))
            .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_roundtrip() {
        let data = [0u8, 1, 0xab, 0xff];
        assert_eq!(to_hex(&data), "0001abff");
        assert_eq!(from_hex("00 01 AB ff").unwrap(), data);
        assert!(from_hex("abc").is_err());
        assert!(from_hex("zz").is_err());
    }

    #[test]
    fn ata_string_swaps_bytes() {
        // "AB" "CD" stored swapped as "BA" "DC", plus padding.
        let b = *b"BADC  ";
        assert_eq!(ata_string(&b, 0, 3), "ABCD");
    }

    #[test]
    fn integer_readers_are_bounds_safe() {
        let b = [1u8, 2, 3];
        assert_eq!(le_u16(&b, 0), 0x0201);
        assert_eq!(le_u32(&b, 0), 0);
        assert_eq!(le_uint(&b, 0, 3), 0x030201);
        assert_eq!(c_string(b"\0abc\0", 1), "abc");
    }
}
