//! Serial number masking for exports, reports and screenshots.

use crate::model::{DriveReport, RawScan};
use crate::synth::seal_identify;
use crate::winstructs::DESC_SERIAL_OFFSET_FIELD;

/// Replaces every character of a serial with `X`, keeping its length.
pub fn mask_serial(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_whitespace() { c } else { 'X' })
        .collect()
}

fn mask_bytes(b: &mut [u8]) {
    for c in b.iter_mut() {
        if *c != b' ' && *c != 0 {
            *c = b'X';
        }
    }
}

/// Masks serial numbers inside all raw buffers of a scan.
pub fn mask_raw_scan(scan: &mut RawScan) {
    scan.masked = true;
    for d in &mut scan.drives {
        // Device paths of USB disks often embed the serial number.
        d.device_path = None;
        if let Some(desc) = d.descriptor.as_mut() {
            let off = crate::bytes::le_u32(desc, DESC_SERIAL_OFFSET_FIELD) as usize;
            if off > 0 && off < desc.len() {
                let end = desc[off..]
                    .iter()
                    .position(|&c| c == 0)
                    .map(|p| off + p)
                    .unwrap_or(desc.len());
                mask_bytes(&mut desc[off..end]);
            }
        }
        if let Some(ata) = d.ata.as_mut() {
            if let Some(id) = ata.identify.as_mut().filter(|b| b.len() >= 512) {
                mask_bytes(&mut id[20..40]);
                if id[510] == 0xa5 {
                    seal_identify(id);
                }
            }
        }
        if let Some(nvme) = d.nvme.as_mut() {
            if let Some(id) = nvme.identify.as_mut().filter(|b| b.len() >= 24) {
                mask_bytes(&mut id[4..24]);
            }
        }
    }
}

/// Masks the serial of an analysed report (identity is replaced as well).
pub fn mask_report(d: &mut DriveReport) {
    d.serial = mask_serial(&d.serial);
    d.identity = crate::analyze::identity_key(&d.model, &d.serial, d.capacity_bytes);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::analyze;
    use crate::ata::identify::parse_identify;
    use crate::model::{AtaRaw, NvmeRaw, RawDrive, RAW_FORMAT};
    use crate::synth::*;
    use crate::winstructs::parse_device_descriptor;

    #[test]
    fn masks_everywhere() {
        let mut scan = RawScan {
            format: RAW_FORMAT.into(),
            app_version: "0".into(),
            created: 0,
            elevated: true,
            masked: false,
            drives: vec![
                RawDrive {
                    disk_number: 0,
                    device_path: Some("\\\\?\\usbstor#disk&ven_x#SER123".into()),
                    descriptor: Some(device_descriptor(
                        "ATA", "Model", "1", "SER123", 0x0b, false,
                    )),
                    ata: Some(AtaRaw {
                        transport: "ata_pass_through".into(),
                        identify: Some(AtaIdentifyBuilder::new("Model", "SER123", "1").build()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                RawDrive {
                    disk_number: 1,
                    nvme: Some(NvmeRaw {
                        transport: "storage_query".into(),
                        identify: Some(NvmeIdentifyBuilder::new("N", "NVSER9", "F").build()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
        };
        mask_raw_scan(&mut scan);
        assert!(scan.masked);
        let d0 = &scan.drives[0];
        assert!(d0.device_path.is_none());
        let desc = parse_device_descriptor(d0.descriptor.as_ref().unwrap()).unwrap();
        assert_eq!(desc.serial, "XXXXXX");
        let id = parse_identify(d0.ata.as_ref().unwrap().identify.as_ref().unwrap()).unwrap();
        assert_eq!(id.serial, "XXXXXX");
        assert!(id.checksum_valid, "checksum re-sealed");
        let r1 = analyze(&scan.drives[1]);
        assert_eq!(r1.serial, "XXXXXX");
        let json = serde_json::to_string(&scan).unwrap();
        assert!(!json.contains(&crate::bytes::to_hex(b"SER123")));
    }

    #[test]
    fn mask_keeps_length() {
        assert_eq!(mask_serial("AB 12"), "XX XX");
    }
}
