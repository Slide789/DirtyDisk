//! Builders for synthetic device buffers that follow the public specs.
//!
//! They are used by the unit tests, by the fixtures and by the demo backend,
//! so the demo drives go through exactly the same parsers as real ones.

use crate::ata::devstats::LogPage;

fn put_u16(b: &mut [u8], off: usize, v: u16) {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_ata_string(b: &mut [u8], word: usize, words: usize, s: &str) {
    let mut bytes = s.as_bytes().to_vec();
    bytes.resize(words * 2, b' ');
    for i in 0..words {
        b[(word + i) * 2] = bytes[i * 2 + 1];
        b[(word + i) * 2 + 1] = bytes[i * 2];
    }
}

fn put_ascii(b: &mut [u8], off: usize, len: usize, s: &str) {
    let mut bytes = s.as_bytes().to_vec();
    bytes.resize(len, b' ');
    b[off..off + len].copy_from_slice(&bytes[..len]);
}

/// Writes the 0xA5 signature and checksum into word 255 of a 512-byte block.
pub fn seal_identify(b: &mut [u8]) {
    b[510] = 0xa5;
    let sum = b[..511].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[511] = 0u8.wrapping_sub(sum);
}

/// Fixes byte 511 so that the 512 bytes sum to zero (SMART data checksum).
pub fn seal_smart(b: &mut [u8]) {
    let sum = b[..511].iter().fold(0u8, |a, &x| a.wrapping_add(x));
    b[511] = 0u8.wrapping_sub(sum);
}

/// IDENTIFY DEVICE builder.
pub struct AtaIdentifyBuilder {
    model: String,
    serial: String,
    firmware: String,
    sectors: u64,
    rotation: u16,
    trim: bool,
    physical_4k: bool,
    lba48: bool,
    sata_gen_current: u16,
}

impl AtaIdentifyBuilder {
    pub fn new(model: &str, serial: &str, firmware: &str) -> Self {
        AtaIdentifyBuilder {
            model: model.into(),
            serial: serial.into(),
            firmware: firmware.into(),
            sectors: 976_773_168,
            rotation: 0,
            trim: false,
            physical_4k: false,
            lba48: true,
            sata_gen_current: 3,
        }
    }
    pub fn sectors(mut self, n: u64) -> Self {
        self.sectors = n;
        self
    }
    pub fn ssd(mut self) -> Self {
        self.rotation = 1;
        self
    }
    pub fn hdd(mut self, rpm: u16) -> Self {
        self.rotation = rpm;
        self
    }
    pub fn trim(mut self) -> Self {
        self.trim = true;
        self
    }
    pub fn physical_4k(mut self) -> Self {
        self.physical_4k = true;
        self
    }
    pub fn no_lba48(mut self) -> Self {
        self.lba48 = false;
        self
    }
    pub fn link_gen(mut self, gen: u16) -> Self {
        self.sata_gen_current = gen;
        self
    }

    pub fn build(&self) -> Vec<u8> {
        let mut b = vec![0u8; 512];
        let w = |b: &mut Vec<u8>, word: usize, v: u16| put_u16(b, word * 2, v);
        w(&mut b, 0, 0x0040);
        put_ata_string(&mut b, 10, 10, &self.serial);
        put_ata_string(&mut b, 23, 4, &self.firmware);
        put_ata_string(&mut b, 27, 20, &self.model);
        w(&mut b, 49, 0x2f00);
        let lba28 = self.sectors.min(0x0fff_ffff) as u32;
        b[120..124].copy_from_slice(&lba28.to_le_bytes());
        w(&mut b, 75, 31);
        w(&mut b, 76, 0x010e);
        w(&mut b, 77, self.sata_gen_current << 1);
        w(&mut b, 78, 0x0148);
        w(&mut b, 80, 0x0ff0);
        w(&mut b, 82, 0x746b);
        let mut w83 = 0x4000 | (1 << 3);
        if self.lba48 {
            w83 |= 1 << 10;
        }
        w(&mut b, 83, w83);
        w(&mut b, 84, 0x4000 | 0x0023);
        w(&mut b, 85, 0x7469);
        w(&mut b, 86, 0xb401 | if self.lba48 { 1 << 10 } else { 0 });
        w(&mut b, 87, 0x4163);
        if self.lba48 {
            b[200..208].copy_from_slice(&self.sectors.to_le_bytes());
        }
        w(&mut b, 106, if self.physical_4k { 0x6003 } else { 0x4000 });
        w(&mut b, 168, if self.rotation == 1 { 3 } else { 2 });
        w(&mut b, 169, u16::from(self.trim));
        w(&mut b, 217, self.rotation);
        w(&mut b, 222, 0x11ff);
        seal_identify(&mut b);
        b
    }
}

/// SMART READ DATA / READ THRESHOLDS builder.
#[derive(Default)]
pub struct SmartBuilder {
    attrs: Vec<(u8, u16, u8, u8, u8, u64)>,
    self_test_status: u8,
}

impl SmartBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds an attribute: id, flags, current, worst, threshold, raw (48-bit).
    pub fn attr(mut self, id: u8, flags: u16, current: u8, worst: u8, thr: u8, raw: u64) -> Self {
        self.attrs.push((id, flags, current, worst, thr, raw));
        self
    }

    pub fn self_test_status(mut self, s: u8) -> Self {
        self.self_test_status = s;
        self
    }

    /// Returns (data, thresholds), both 512 bytes with valid checksums.
    pub fn build(&self) -> (Vec<u8>, Vec<u8>) {
        let mut d = vec![0u8; 512];
        let mut t = vec![0u8; 512];
        put_u16(&mut d, 0, 0x0010);
        put_u16(&mut t, 0, 0x0010);
        for (i, &(id, flags, cur, worst, thr, raw)) in self.attrs.iter().take(30).enumerate() {
            let off = 2 + i * 12;
            d[off] = id;
            put_u16(&mut d, off + 1, flags);
            d[off + 3] = cur;
            d[off + 4] = worst;
            d[off + 5..off + 11].copy_from_slice(&raw.to_le_bytes()[..6]);
            t[off] = id;
            t[off + 1] = thr;
        }
        d[362] = 0x82;
        d[363] = self.self_test_status;
        put_u16(&mut d, 364, 0);
        d[367] = 0x5b;
        put_u16(&mut d, 368, 0x0003);
        d[370] = 0x01;
        d[372] = 2;
        d[373] = 85;
        seal_smart(&mut d);
        seal_smart(&mut t);
        (d, t)
    }
}

/// Device Statistics log builder.
#[derive(Default)]
pub struct DevStatsBuilder {
    general: Option<(u64, u64, u64, u64)>,
    rotating_realloc: Option<u64>,
    errors_uncorrectable: Option<u64>,
    temperature: Option<(i8, i8)>,
    solid_state: Option<u8>,
}

const STAT_OK: u64 = (1 << 63) | (1 << 62);

impl DevStatsBuilder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn general(mut self, resets: u64, hours: u64, written: u64, read: u64) -> Self {
        self.general = Some((resets, hours, written, read));
        self
    }
    pub fn rotating(mut self, reallocated: u64) -> Self {
        self.rotating_realloc = Some(reallocated);
        self
    }
    pub fn errors(mut self, uncorrectable: u64) -> Self {
        self.errors_uncorrectable = Some(uncorrectable);
        self
    }
    pub fn temperature(mut self, current: i8, highest: i8) -> Self {
        self.temperature = Some((current, highest));
        self
    }
    pub fn solid_state(mut self, percentage_used: u8) -> Self {
        self.solid_state = Some(percentage_used);
        self
    }

    fn page(n: u8, stats: &[(usize, u64)]) -> LogPage {
        let mut d = vec![0u8; 512];
        d[0] = 1;
        d[2] = n;
        for &(off, v) in stats {
            d[off..off + 8].copy_from_slice(&(v | STAT_OK).to_le_bytes());
        }
        LogPage { page: n, data: d }
    }

    pub fn build(&self) -> Vec<LogPage> {
        let mut pages = Vec::new();
        let mut list = vec![0u8];
        if let Some((r, h, w, rd)) = self.general {
            list.push(1);
            pages.push(Self::page(1, &[(8, r), (16, h), (24, w), (40, rd)]));
        }
        if let Some(r) = self.rotating_realloc {
            list.push(3);
            pages.push(Self::page(3, &[(32, r)]));
        }
        if let Some(u) = self.errors_uncorrectable {
            list.push(4);
            pages.push(Self::page(4, &[(8, u)]));
        }
        if let Some((c, h)) = self.temperature {
            list.push(5);
            pages.push(Self::page(
                5,
                &[(8, u64::from(c as u8)), (32, u64::from(h as u8))],
            ));
        }
        if let Some(p) = self.solid_state {
            list.push(7);
            pages.push(Self::page(7, &[(8, u64::from(p))]));
        }
        let mut p0 = vec![0u8; 512];
        p0[0] = 1;
        p0[8] = list.len() as u8;
        p0[9..9 + list.len()].copy_from_slice(&list);
        pages.insert(0, LogPage { page: 0, data: p0 });
        pages
    }
}

/// NVMe Identify Controller builder.
pub struct NvmeIdentifyBuilder {
    model: String,
    serial: String,
    firmware: String,
    vendor: u16,
    capacity: u128,
    self_test: bool,
}

impl NvmeIdentifyBuilder {
    pub fn new(model: &str, serial: &str, firmware: &str) -> Self {
        NvmeIdentifyBuilder {
            model: model.into(),
            serial: serial.into(),
            firmware: firmware.into(),
            vendor: 0x1234,
            capacity: 0,
            self_test: true,
        }
    }
    pub fn vendor(mut self, v: u16) -> Self {
        self.vendor = v;
        self
    }
    pub fn capacity(mut self, c: u128) -> Self {
        self.capacity = c;
        self
    }
    pub fn self_test(mut self, s: bool) -> Self {
        self.self_test = s;
        self
    }
    pub fn build(&self) -> Vec<u8> {
        let mut b = vec![0u8; 4096];
        put_u16(&mut b, 0, self.vendor);
        put_u16(&mut b, 2, self.vendor);
        put_ascii(&mut b, 4, 20, &self.serial);
        put_ascii(&mut b, 24, 40, &self.model);
        put_ascii(&mut b, 64, 8, &self.firmware);
        b[80..84].copy_from_slice(&0x0001_0300u32.to_le_bytes());
        let oacs: u16 = 0x0006 | if self.self_test { 1 << 4 } else { 0 };
        put_u16(&mut b, 256, oacs);
        b[265] = 1;
        put_u16(&mut b, 266, 355);
        put_u16(&mut b, 268, 358);
        b[280..296].copy_from_slice(&self.capacity.to_le_bytes());
        put_u16(&mut b, 316, if self.self_test { 70 } else { 0 });
        b[516..520].copy_from_slice(&1u32.to_le_bytes());
        put_u16(&mut b, 520, 0x0004 | 0x0010);
        b[525] = 1;
        b
    }
}

/// NVMe SMART / Health log builder.
pub struct NvmeHealthBuilder {
    b: Vec<u8>,
}

impl Default for NvmeHealthBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl NvmeHealthBuilder {
    pub fn new() -> Self {
        let mut b = vec![0u8; 512];
        put_u16(&mut b, 1, 273 + 35);
        b[3] = 100;
        b[4] = 10;
        NvmeHealthBuilder { b }
    }
    fn put128(mut self, off: usize, v: u128) -> Self {
        self.b[off..off + 16].copy_from_slice(&v.to_le_bytes());
        self
    }
    pub fn critical_warning(mut self, v: u8) -> Self {
        self.b[0] = v;
        self
    }
    pub fn temperature_c(mut self, c: i32) -> Self {
        put_u16(&mut self.b, 1, (c + 273) as u16);
        self
    }
    pub fn spare(mut self, available: u8, threshold: u8) -> Self {
        self.b[3] = available;
        self.b[4] = threshold;
        self
    }
    pub fn percentage_used(mut self, p: u8) -> Self {
        self.b[5] = p;
        self
    }
    pub fn data_units_read(self, v: u128) -> Self {
        self.put128(32, v)
    }
    pub fn data_units_written(self, v: u128) -> Self {
        self.put128(48, v)
    }
    pub fn host_reads(self, v: u128) -> Self {
        self.put128(64, v)
    }
    pub fn host_writes(self, v: u128) -> Self {
        self.put128(80, v)
    }
    pub fn busy_minutes(self, v: u128) -> Self {
        self.put128(96, v)
    }
    pub fn power_cycles(self, v: u128) -> Self {
        self.put128(112, v)
    }
    pub fn power_on_hours(self, v: u128) -> Self {
        self.put128(128, v)
    }
    pub fn unsafe_shutdowns(self, v: u128) -> Self {
        self.put128(144, v)
    }
    pub fn media_errors(self, v: u128) -> Self {
        self.put128(160, v)
    }
    pub fn error_log_entries(self, v: u128) -> Self {
        self.put128(176, v)
    }
    pub fn sensor_c(mut self, index: usize, c: i32) -> Self {
        put_u16(&mut self.b, 200 + index * 2, (c + 273) as u16);
        self
    }
    pub fn build(&self) -> Vec<u8> {
        self.b.clone()
    }
}

/// Builds a `STORAGE_DEVICE_DESCRIPTOR` buffer.
pub fn device_descriptor(
    vendor: &str,
    product: &str,
    revision: &str,
    serial: &str,
    bus: u32,
    removable: bool,
) -> Vec<u8> {
    let mut b = vec![0u8; 40];
    b[0..4].copy_from_slice(&1u32.to_le_bytes());
    b[10] = u8::from(removable);
    b[11] = 1;
    b[28..32].copy_from_slice(&bus.to_le_bytes());
    for (field, s) in [
        (12usize, vendor),
        (16, product),
        (20, revision),
        (24, serial),
    ] {
        if s.is_empty() {
            continue;
        }
        let off = b.len() as u32;
        b.extend_from_slice(s.as_bytes());
        b.push(0);
        b[field..field + 4].copy_from_slice(&off.to_le_bytes());
    }
    let len = b.len() as u32;
    b[4..8].copy_from_slice(&len.to_le_bytes());
    b
}

/// Builds a `STORAGE_TEMPERATURE_DATA_DESCRIPTOR` with one sensor.
pub fn temperature_descriptor(current: i16, warning: i16, critical: i16) -> Vec<u8> {
    let mut b = vec![0u8; 40];
    b[0..4].copy_from_slice(&1u32.to_le_bytes());
    b[4..8].copy_from_slice(&40u32.to_le_bytes());
    b[8..10].copy_from_slice(&critical.to_le_bytes());
    b[10..12].copy_from_slice(&warning.to_le_bytes());
    b[12..14].copy_from_slice(&1u16.to_le_bytes());
    b[26..28].copy_from_slice(&current.to_le_bytes());
    b
}
