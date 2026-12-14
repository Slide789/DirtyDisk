//! SCSI / ATA Translation (SAT-4): ATA PASS-THROUGH (12) and (16) CDBs
//! and decoding of the ATA status returned in sense data.

use super::commands::{AtaCommand, Protocol};

pub const OP_ATA_PT12: u8 = 0xa1;
pub const OP_ATA_PT16: u8 = 0x85;

fn proto_bits(c: &AtaCommand) -> u8 {
    match c.protocol {
        Protocol::PioIn => 4,
        Protocol::NonData => 3,
    }
}

/// Byte 2 of the CDB: CK_COND, T_DIR, BYTE_BLOCK and T_LENGTH.
fn flags_byte(c: &AtaCommand) -> u8 {
    let ck_cond = if c.wants_registers { 1 << 5 } else { 0 };
    match c.protocol {
        // T_DIR = from device, BYTE_BLOCK = 1, T_LENGTH = in COUNT field.
        Protocol::PioIn => ck_cond | (1 << 3) | (1 << 2) | 0x2,
        Protocol::NonData => ck_cond,
    }
}

/// ATA PASS-THROUGH (12). Not usable for 48-bit commands.
pub fn cdb12(c: &AtaCommand) -> Option<[u8; 12]> {
    if c.ext {
        return None;
    }
    Some([
        OP_ATA_PT12,
        proto_bits(c) << 1,
        flags_byte(c),
        c.features,
        c.count,
        c.lba_low,
        c.lba_mid,
        c.lba_high,
        c.device,
        c.command,
        0,
        0,
    ])
}

/// ATA PASS-THROUGH (16).
pub fn cdb16(c: &AtaCommand) -> [u8; 16] {
    let ext = u8::from(c.ext);
    [
        OP_ATA_PT16,
        (proto_bits(c) << 1) | ext,
        flags_byte(c),
        0,
        c.features,
        0,
        c.count,
        0,
        c.lba_low,
        0,
        c.lba_mid,
        0,
        c.lba_high,
        c.device,
        c.command,
        0,
    ]
}

/// ATA registers recovered from sense data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AtaReturn {
    pub error: u8,
    pub status: u8,
    pub count: u8,
    pub lba_low: u8,
    pub lba_mid: u8,
    pub lba_high: u8,
    pub device: u8,
}

/// Extracts the ATA return registers from descriptor (72h/73h) or fixed
/// (70h/71h) format sense data, as described in SAT-4 12.2.
pub fn parse_ata_sense(sense: &[u8]) -> Option<AtaReturn> {
    let code = *sense.first()? & 0x7f;
    match code {
        0x72 | 0x73 => {
            let add_len = *sense.get(7)? as usize;
            let end = (8 + add_len).min(sense.len());
            let mut off = 8;
            while off + 2 <= end {
                let ty = sense[off];
                let len = sense[off + 1] as usize;
                if ty == 0x09 && len >= 12 && off + 14 <= sense.len() {
                    let d = &sense[off..off + 14];
                    return Some(AtaReturn {
                        error: d[3],
                        count: d[5],
                        lba_low: d[7],
                        lba_mid: d[9],
                        lba_high: d[11],
                        device: d[12],
                        status: d[13],
                    });
                }
                off += 2 + len;
            }
            None
        }
        0x70 | 0x71 => {
            if sense.len() < 12 {
                return None;
            }
            Some(AtaReturn {
                error: sense[3],
                status: sense[4],
                device: sense[5],
                count: sense[6],
                lba_low: sense[9],
                lba_mid: sense[10],
                lba_high: sense[11],
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identify_cdbs() {
        let c = AtaCommand::identify();
        let a = cdb12(&c).unwrap();
        assert_eq!(a[0], 0xa1);
        assert_eq!(a[1], 4 << 1);
        assert_eq!(a[2], 0x0e);
        assert_eq!(a[4], 1);
        assert_eq!(a[9], 0xec);
        let b = cdb16(&c);
        assert_eq!(b[0], 0x85);
        assert_eq!(b[1], 8);
        assert_eq!(b[6], 1);
        assert_eq!(b[14], 0xec);
    }

    #[test]
    fn smart_status_sets_ck_cond() {
        let c = AtaCommand::smart_return_status();
        let b = cdb16(&c);
        assert_eq!(b[1], 3 << 1);
        assert_eq!(b[2], 0x20);
        assert_eq!(b[4], 0xda);
        assert_eq!(b[10], 0x4f);
        assert_eq!(b[12], 0xc2);
    }

    #[test]
    fn ext_commands_need_cdb16() {
        let c = AtaCommand::read_log_ext(4, 1);
        assert!(cdb12(&c).is_none());
        assert_eq!(cdb16(&c)[1] & 1, 1);
    }

    #[test]
    fn descriptor_sense() {
        let mut s = vec![0u8; 22];
        s[0] = 0x72;
        s[7] = 14;
        s[8] = 0x09;
        s[9] = 0x0c;
        s[8 + 9] = 0xf4;
        s[8 + 11] = 0x2c;
        s[8 + 13] = 0x50;
        let r = parse_ata_sense(&s).unwrap();
        assert_eq!((r.lba_mid, r.lba_high, r.status), (0xf4, 0x2c, 0x50));
    }

    #[test]
    fn fixed_sense() {
        let mut s = vec![0u8; 18];
        s[0] = 0x70;
        s[4] = 0x50;
        s[10] = 0x4f;
        s[11] = 0xc2;
        let r = parse_ata_sense(&s).unwrap();
        assert_eq!((r.lba_mid, r.lba_high), (0x4f, 0xc2));
        assert!(parse_ata_sense(&[0x00]).is_none());
    }
}
