//! Invented volumes for the demo drives, with block maps that look like a
//! fragmented hard drive before and a tidy one after optimizing.

use dirtydisk_core::optimize::{self, Action, Analysis, FragFile, MapBuilder, Phase, VolumeInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const GB: u64 = 1_000_000_000;

/// C: on the NVMe SSD, D: and H: on the hard drive, E: on the bad SSD,
/// F: (exFAT) on the USB SSD, G: (FAT32) on the stick.
pub fn volumes() -> Vec<VolumeInfo> {
    let v = |letter: &str, label: &str, fs: &str, size: u64, free: u64, serial: &str, disk| {
        VolumeInfo {
            letter: letter.into(),
            label: label.into(),
            file_system: fs.into(),
            size_bytes: size,
            free_bytes: free,
            serial: serial.into(),
            disk_numbers: vec![disk],
        }
    };
    vec![
        v("C:", "System", "NTFS", 1_000 * GB, 380 * GB, "5A3C19E2", 0),
        v("D:", "Spiele", "NTFS", 2_200 * GB, 612 * GB, "7E01B4C8", 1),
        v(
            "H:",
            "Archiv",
            "NTFS",
            1_800 * GB,
            1_100 * GB,
            "9D2F6A10",
            1,
        ),
        v("E:", "Daten", "NTFS", 512 * GB, 102 * GB, "31C8D0F4", 2),
        v("F:", "Porta", "exFAT", 1_000 * GB, 730 * GB, "C0FFEE01", 3),
        v("G:", "STICK", "FAT32", 32 * GB, 20 * GB, "1A2B3C4D", 4),
    ]
}

/// A small, repeatable random number generator.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn worst(letter: &str) -> Vec<FragFile> {
    let f = |path: &str, gb: f64, fragments| FragFile {
        path: format!("{letter}\\{path}"),
        size_bytes: (gb * GB as f64) as u64,
        fragments,
    };
    if letter == "D:" {
        vec![
            f(
                "Games\\Steam\\steamapps\\common\\Skyhold\\data_07.pak",
                14.2,
                1204,
            ),
            f("Videos\\2026\\urlaub_4k.mp4", 8.1, 860),
            f(
                "Games\\Steam\\steamapps\\shadercache\\shaders.cache",
                2.4,
                611,
            ),
            f("Downloads\\ubuntu-26.04-desktop-amd64.iso", 6.3, 402),
            f("Games\\GOG\\Lantern Road\\world.dat", 3.9, 377),
            f("Musik\\Projekt\\mix_final.wav", 1.6, 215),
            f("Backup\\fotos_2025.zip", 22.0, 148),
            f("Dokumente\\Steuer\\2025.pdf", 0.01, 96),
        ]
    } else {
        vec![
            f("Archiv\\2019\\backup.vhdx", 60.0, 42),
            f("Archiv\\mails.pst", 4.2, 17),
        ]
    }
}

/// Demo analysis; `tidy` after optimizing. `None` for volumes that cannot
/// be analysed.
pub fn analysis(letter: &str, cells: usize, tidy: bool, ts: i64) -> Option<Analysis> {
    let vol = volumes().into_iter().find(|v| v.letter == letter)?;
    if vol.file_system != "NTFS" {
        return None;
    }
    let cluster = 4096u64;
    let total = vol.size_bytes / cluster;
    let free = vol.free_bytes / cluster;
    let used_share = 1.0 - free as f64 / total as f64;
    let frag_chance = match (letter, tidy) {
        (_, true) => 0.004,
        ("D:", _) => 0.2,
        ("H:", _) => 0.03,
        _ => 0.05,
    };
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ u64::from(letter.as_bytes()[0]));
    let mut m = MapBuilder::new(total, cells);
    let n = m.cells();
    let step = total / n as u64;
    for i in 0..n {
        let p = i as f64 / n as f64;
        let used_p = if tidy {
            if p < used_share {
                0.985
            } else {
                0.01
            }
        } else if p < used_share * 0.6 {
            0.93
        } else if p < used_share * 1.15 {
            0.5
        } else {
            0.12
        };
        let start = i as u64 * step;
        if rng.next() < used_p {
            m.add_used(start, step);
            if rng.next() < frag_chance {
                m.add_fragmented(start, step);
            }
        }
    }
    // The MFT sits near the start, a bit in.
    m.add_system(total / 60, total / 110);
    let (pct, files, frag_files, fragments) = match (letter, tidy) {
        ("D:", false) => (14.2, 48_210, 3_912, 48_207),
        ("H:", false) => (2.1, 9_840, 61, 702),
        (_, true) => (0.6, if letter == "D:" { 48_210 } else { 9_840 }, 12, 31),
        _ => (4.0, 120_000, 2_400, 9_100),
    };
    let used_bytes = vol.size_bytes - vol.free_bytes;
    Some(Analysis {
        ts,
        letter: letter.into(),
        cluster_bytes: cluster,
        total_clusters: total,
        free_clusters: free,
        files,
        fragmented_files: frag_files,
        fragments,
        fragmented_bytes: (used_bytes as f64 * pct / 100.0) as u64,
        fragmented_percent: pct,
        skipped: 12,
        map: m.finish(),
        worst: if tidy { vec![] } else { worst(letter) },
        seconds: 4.2,
    })
}

/// Pretends to run `defrag.exe`, faster than the real thing.
pub fn simulate(
    action: Action,
    sleep: bool,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(optimize::Progress),
) -> Result<(), crate::BackendError> {
    let phases: &[(Phase, u32)] = match action {
        Action::Defrag => &[(Phase::Analyze, 10), (Phase::Defrag, 60)],
        Action::DefragConsolidate => &[
            (Phase::Analyze, 10),
            (Phase::Defrag, 60),
            (Phase::Consolidate, 30),
        ],
        Action::Retrim => &[(Phase::Retrim, 25)],
    };
    for &(phase, steps) in phases {
        for s in 0..=steps {
            if cancel.load(Ordering::SeqCst) {
                return Err(crate::BackendError::Cancelled);
            }
            progress(optimize::Progress {
                phase,
                percent: (s * 100 / steps) as u8,
            });
            if sleep {
                std::thread::sleep(Duration::from_millis(250));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_maps_look_right() {
        let a = analysis("D:", 1200, false, 0).unwrap();
        assert_eq!(a.map.len(), 1200);
        assert!(a.map.contains(optimize::CELL_FRAGMENTED));
        assert!(a.map.contains(optimize::CELL_SYSTEM));
        let b = analysis("D:", 1200, true, 0).unwrap();
        let frag = |m: &str| {
            m.chars()
                .filter(|c| *c == optimize::CELL_FRAGMENTED)
                .count()
        };
        assert!(frag(&b.map) * 10 < frag(&a.map));
        assert!(analysis("F:", 100, false, 0).is_none());
        assert!(analysis("Z:", 100, false, 0).is_none());
    }

    #[test]
    fn simulation_cancels() {
        let cancel = AtomicBool::new(true);
        let r = simulate(Action::Retrim, false, &cancel, &mut |_| {});
        assert!(matches!(r, Err(crate::BackendError::Cancelled)));
        let cancel = AtomicBool::new(false);
        let mut last = None;
        simulate(Action::DefragConsolidate, false, &cancel, &mut |p| {
            last = Some(p)
        })
        .unwrap();
        assert_eq!(
            last,
            Some(optimize::Progress {
                phase: Phase::Consolidate,
                percent: 100
            })
        );
    }
}
