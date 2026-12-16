//! Read speed test.
//!
//! The test only ever reads. The platform side hands in a [`BlockReader`]
//! (on Windows a handle opened with read access only, so the OS itself
//! refuses any write), and [`run`] decides where to read and measures:
//!
//! - sequential reads in large blocks at five places spread over the disk
//!   (hard drives get slower towards the end, where the tracks are shorter),
//! - random 4 KiB reads one at a time, which shows the access time.
//!
//! The data read is thrown away. Results go to the history so a drive that
//! gets slower over the months shows up.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Reads raw bytes from a disk. `offset` and `buf.len()` are multiples of
/// the sector size and `buf` is aligned to [`ALIGN`].
pub trait BlockReader {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), String>;
}

/// Buffer alignment for unbuffered reads (one page).
pub const ALIGN: usize = 4096;

/// How long and how much to read.
#[derive(Debug, Clone, Copy)]
pub struct Plan {
    /// Places to read sequentially, in percent of the capacity.
    pub zones: &'static [u8],
    /// Block size of a sequential read.
    pub seq_block: usize,
    /// At most this much per zone ...
    pub seq_bytes_per_zone: u64,
    /// ... or for this long, whichever comes first.
    pub seq_time_per_zone: Duration,
    /// Block size of a random read.
    pub random_block: usize,
    /// Random reads run this long.
    pub random_time: Duration,
    /// At most this many random reads.
    pub random_max: u32,
}

pub const ZONES: &[u8] = &[0, 25, 50, 75, 100];

impl Plan {
    /// About 15 seconds on a hard drive, less on an SSD.
    pub const STANDARD: Plan = Plan {
        zones: ZONES,
        seq_block: 8 << 20,
        seq_bytes_per_zone: 512 << 20,
        seq_time_per_zone: Duration::from_millis(2000),
        random_block: 4096,
        random_time: Duration::from_millis(4000),
        random_max: 200_000,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneSpeed {
    /// Where on the disk, 0 = start, 100 = end.
    pub position: u8,
    /// MB/s (10^6 bytes per second).
    pub mbps: f64,
}

/// One finished read test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchResult {
    /// Unix seconds.
    pub ts: i64,
    /// Average over all zones, MB/s.
    pub seq_mbps: f64,
    /// Slowest zone, MB/s.
    pub seq_min_mbps: f64,
    pub zones: Vec<ZoneSpeed>,
    /// Random 4 KiB reads per second, one at a time.
    pub random_iops: f64,
    /// Average time of one random read, milliseconds.
    pub random_latency_ms: f64,
    /// Slowest random read, milliseconds.
    pub random_max_ms: f64,
}

/// Progress for the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    pub percent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Sequential,
    Random,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum BenchError {
    #[error("the drive is too small for the read test")]
    TooSmall,
    #[error("cancelled")]
    Cancelled,
    #[error("read at byte {offset} failed: {detail}")]
    Read { offset: u64, detail: String },
}

/// A zeroed buffer of `len` bytes aligned to [`ALIGN`].
pub struct AlignedBuf {
    raw: Vec<u8>,
    start: usize,
    len: usize,
}

impl AlignedBuf {
    pub fn new(len: usize) -> Self {
        let raw = vec![0u8; len + ALIGN];
        let start = raw.as_ptr().align_offset(ALIGN);
        AlignedBuf { raw, start, len }
    }

    pub fn slice(&mut self, len: usize) -> &mut [u8] {
        let len = len.min(self.len);
        &mut self.raw[self.start..self.start + len]
    }
}

/// Small xorshift generator: random enough to defeat read-ahead, and
/// reproducible in tests.
struct XorShift(u64);

impl XorShift {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

fn round_down(v: u64, to: u64) -> u64 {
    v / to * to
}

/// Where a zone's sequential reads start. The last zone ends at the end of
/// the disk.
pub fn zone_start(size: u64, position: u8, span: u64, sector: u64) -> u64 {
    let last = size.saturating_sub(span);
    let want = size / 100 * u64::from(position.min(100));
    round_down(want.min(last), sector)
}

fn mbps(bytes: u64, elapsed: Duration) -> f64 {
    let s = elapsed.as_secs_f64();
    if s <= 0.0 {
        0.0
    } else {
        bytes as f64 / s / 1e6
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Runs the read test. `size` is the capacity in bytes, `sector` the
/// logical sector size. Stops early, with [`BenchError::Cancelled`], once
/// `cancel` is set.
pub fn run(
    reader: &mut dyn BlockReader,
    size: u64,
    sector: u32,
    plan: &Plan,
    ts: i64,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<BenchResult, BenchError> {
    let sector = u64::from(sector.max(512));
    let seq_block = round_down(plan.seq_block as u64, sector).max(sector);
    let rnd_block = round_down((plan.random_block as u64).max(sector), sector);
    let span = plan.seq_bytes_per_zone.max(seq_block);
    if size < span.max(rnd_block * 16) {
        return Err(BenchError::TooSmall);
    }
    let mut buf = AlignedBuf::new(seq_block.max(rnd_block) as usize);
    let cancelled = || cancel.load(Ordering::Relaxed);

    // Sequential share of the progress bar: 70 %.
    let zones = plan.zones.len().max(1);
    let mut speeds = Vec::with_capacity(zones);
    for (i, &pos) in plan.zones.iter().enumerate() {
        let start = zone_start(size, pos, span, sector);
        let mut offset = start;
        let mut read = 0u64;
        let t0 = Instant::now();
        while read < span && t0.elapsed() < plan.seq_time_per_zone {
            if cancelled() {
                return Err(BenchError::Cancelled);
            }
            let n = seq_block.min(size - offset);
            if n == 0 {
                break;
            }
            reader
                .read_at(offset, buf.slice(n as usize))
                .map_err(|detail| BenchError::Read { offset, detail })?;
            offset += n;
            read += n;
        }
        speeds.push(ZoneSpeed {
            position: pos,
            mbps: round1(mbps(read, t0.elapsed())),
        });
        progress(Progress {
            phase: Phase::Sequential,
            percent: (70 * (i + 1) / zones) as u8,
        });
    }

    let blocks = size / rnd_block;
    let mut rng = XorShift(0x9E37_79B9_7F4A_7C15 ^ size ^ (ts as u64));
    let mut count = 0u32;
    let mut slowest = Duration::ZERO;
    let mut last_step = 0u8;
    let t0 = Instant::now();
    while count < plan.random_max && t0.elapsed() < plan.random_time {
        if cancelled() {
            return Err(BenchError::Cancelled);
        }
        let offset = (rng.next() % blocks) * rnd_block;
        let r0 = Instant::now();
        reader
            .read_at(offset, buf.slice(rnd_block as usize))
            .map_err(|detail| BenchError::Read { offset, detail })?;
        slowest = slowest.max(r0.elapsed());
        count += 1;
        let share = (t0.elapsed().as_secs_f64() / plan.random_time.as_secs_f64()).min(1.0);
        let step = 70 + (share * 30.0) as u8;
        if step != last_step {
            last_step = step;
            progress(Progress {
                phase: Phase::Random,
                percent: step.min(99),
            });
        }
    }
    let total = t0.elapsed().as_secs_f64();
    progress(Progress {
        phase: Phase::Random,
        percent: 100,
    });

    let avg = speeds.iter().map(|z| z.mbps).sum::<f64>() / speeds.len().max(1) as f64;
    let min = speeds.iter().map(|z| z.mbps).fold(f64::INFINITY, f64::min);
    Ok(BenchResult {
        ts,
        seq_mbps: round1(avg),
        seq_min_mbps: if min.is_finite() { min } else { 0.0 },
        zones: speeds,
        random_iops: if total > 0.0 {
            round1(f64::from(count) / total)
        } else {
            0.0
        },
        random_latency_ms: if count > 0 {
            round2(total * 1000.0 / f64::from(count))
        } else {
            0.0
        },
        random_max_ms: round2(slowest.as_secs_f64() * 1000.0),
    })
}

/// A reader that serves zeros at a given speed, for the demo and tests.
pub struct SimulatedReader {
    /// Sequential speed at the start and at the end of the disk, MB/s.
    pub mbps_start: f64,
    pub mbps_end: f64,
    /// Time for one random read.
    pub access: Duration,
    pub size: u64,
    /// Sleep for real (demo) or not (tests).
    pub sleep: bool,
    last_end: u64,
}

impl SimulatedReader {
    pub fn new(size: u64, mbps_start: f64, mbps_end: f64, access: Duration, sleep: bool) -> Self {
        SimulatedReader {
            mbps_start,
            mbps_end,
            access,
            size,
            sleep,
            last_end: u64::MAX,
        }
    }
}

impl BlockReader for SimulatedReader {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), String> {
        if offset + buf.len() as u64 > self.size {
            return Err("beyond the end".into());
        }
        let sequential = offset == self.last_end;
        self.last_end = offset + buf.len() as u64;
        let at = offset as f64 / self.size as f64;
        let speed = self.mbps_start + (self.mbps_end - self.mbps_start) * at;
        let mut wait = Duration::from_secs_f64(buf.len() as f64 / (speed * 1e6));
        if !sequential && buf.len() <= 64 * 1024 {
            wait += self.access;
        }
        if self.sleep {
            std::thread::sleep(wait);
        }
        buf.fill(0);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;

    fn quick() -> Plan {
        Plan {
            seq_bytes_per_zone: 64 << 20,
            seq_time_per_zone: Duration::from_secs(5),
            random_time: Duration::from_millis(30),
            random_max: 500,
            ..Plan::STANDARD
        }
    }

    /// Records every read so the tests can check where it went.
    struct Recorder {
        size: u64,
        reads: Vec<(u64, usize)>,
    }

    impl BlockReader for Recorder {
        fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> Result<(), String> {
            assert_eq!(buf.as_ptr() as usize % ALIGN, 0, "buffer not aligned");
            assert_eq!(offset % 512, 0, "offset not sector aligned");
            assert_eq!(buf.len() % 512, 0, "length not whole sectors");
            assert!(offset + buf.len() as u64 <= self.size, "read past the end");
            self.reads.push((offset, buf.len()));
            Ok(())
        }
    }

    #[test]
    fn reads_stay_inside_the_disk_and_aligned() {
        let size = 500 * GB + 4096 * 7; // not a multiple of the block size
        let mut r = Recorder {
            size,
            reads: vec![],
        };
        let mut steps = vec![];
        let res = run(
            &mut r,
            size,
            512,
            &quick(),
            1,
            &AtomicBool::new(false),
            &mut |p| steps.push(p.percent),
        )
        .unwrap();
        assert_eq!(res.zones.len(), 5);
        assert_eq!(
            res.zones.iter().map(|z| z.position).collect::<Vec<_>>(),
            ZONES
        );
        // Each zone read its 64 MiB in 8 MiB blocks.
        let seq: Vec<_> = r.reads.iter().filter(|x| x.1 == 8 << 20).collect();
        assert_eq!(seq.len(), 5 * 8);
        // The last zone ends right at the end of the disk.
        let last = seq.last().unwrap();
        assert!(last.0 + (8 << 20) as u64 <= size);
        assert!(size - (last.0 + (8 << 20) as u64) < 512);
        // Random reads are 4 KiB.
        assert!(r.reads.iter().any(|x| x.1 == 4096));
        assert_eq!(*steps.last().unwrap(), 100);
        assert!(steps.windows(2).all(|w| w[0] <= w[1]));
    }

    #[test]
    fn large_sectors_round_up_the_random_block() {
        let size = 10 * GB;
        let mut r = Recorder {
            size,
            reads: vec![],
        };
        run(
            &mut r,
            size,
            4096,
            &quick(),
            1,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert!(r.reads.iter().all(|(o, l)| o % 4096 == 0 && l % 4096 == 0));
    }

    #[test]
    fn measures_a_simulated_drive() {
        let size = 1000 * GB;
        let plan = Plan {
            seq_bytes_per_zone: 16 << 20,
            random_time: Duration::from_millis(120),
            ..quick()
        };
        let mut r = SimulatedReader::new(size, 200.0, 100.0, Duration::from_millis(4), true);
        let res = run(
            &mut r,
            size,
            512,
            &plan,
            42,
            &AtomicBool::new(false),
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(res.ts, 42);
        // Start faster than the end, as on a hard drive.
        assert!(res.zones[0].mbps > res.zones[4].mbps);
        assert!(res.seq_min_mbps <= res.seq_mbps);
        assert!(
            res.zones[0].mbps > 120.0 && res.zones[0].mbps <= 205.0,
            "{res:?}"
        );
        // About 4 ms per access: well under 250 IOPS.
        assert!(res.random_iops > 50.0 && res.random_iops < 260.0, "{res:?}");
        assert!(res.random_latency_ms >= 4.0);
    }

    #[test]
    fn cancel_stops_the_test() {
        let size = 100 * GB;
        let mut r = Recorder {
            size,
            reads: vec![],
        };
        let cancel = AtomicBool::new(true);
        let res = run(&mut r, size, 512, &quick(), 1, &cancel, &mut |_| {});
        assert_eq!(res, Err(BenchError::Cancelled));
        assert!(r.reads.is_empty());
    }

    #[test]
    fn tiny_drive_is_refused() {
        let mut r = Recorder {
            size: 1 << 20,
            reads: vec![],
        };
        let res = run(
            &mut r,
            1 << 20,
            512,
            &quick(),
            1,
            &AtomicBool::new(false),
            &mut |_| {},
        );
        assert_eq!(res, Err(BenchError::TooSmall));
    }

    #[test]
    fn read_errors_carry_the_offset() {
        struct Failing;
        impl BlockReader for Failing {
            fn read_at(&mut self, offset: u64, _: &mut [u8]) -> Result<(), String> {
                if offset > 0 {
                    Err("crc".into())
                } else {
                    Ok(())
                }
            }
        }
        let res = run(
            &mut Failing,
            10 * GB,
            512,
            &quick(),
            1,
            &AtomicBool::new(false),
            &mut |_| {},
        );
        assert!(matches!(res, Err(BenchError::Read { offset, .. }) if offset == 8 << 20));
    }
}
