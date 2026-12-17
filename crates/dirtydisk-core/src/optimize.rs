//! Optimizing volumes: defragmenting hard drives and retrimming SSDs.
//!
//! DirtyDisk never moves data itself. The analysis only reads the file
//! system's own bookkeeping (which clusters are in use, where each file
//! lies), and the optimizing is done by Windows (`defrag.exe`), the same
//! engine as in "Optimize drives". This module holds the parts that do not
//! touch a device: the safety rules, the block map, the fragment count and
//! the parser for the progress `defrag.exe` prints.

use crate::model::{DriveReport, Health, Media};
use serde::{Deserialize, Serialize};

/// A volume with a drive letter, as Windows reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    /// `D:`
    pub letter: String,
    pub label: String,
    /// `NTFS`, `ReFS`, `FAT32`, `exFAT` ...
    pub file_system: String,
    pub size_bytes: u64,
    pub free_bytes: u64,
    /// Volume serial number in hex. Stays the same when the letter changes.
    pub serial: String,
    /// Physical disks the volume lives on.
    pub disk_numbers: Vec<u32>,
}

/// What may be done with a volume, and why not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Policy {
    pub analyze: bool,
    pub defrag: bool,
    pub retrim: bool,
    /// Why something is not offered: `fileSystem`, `badHealth`,
    /// `unknownMedia`, `ssd`, `hdd`, `multiDisk`.
    pub blocked: Option<String>,
    /// Allowed, but only after the user confirmed a backup: `cautionHealth`.
    pub needs_confirm: Option<String>,
}

/// The safety rules, the same for the app and the CLI.
///
/// - Defrag only on hard drives, retrim only on SSDs.
/// - Nothing that writes on a drive in bad health; on caution only after
///   the user confirmed a backup.
/// - Analysis and defrag need NTFS; retrim also works on ReFS.
/// - Unknown media (no SMART data, RAID, virtual disks): analysis only.
pub fn policy(media: Media, health: Health, file_system: &str, disks: usize) -> Policy {
    let fs = file_system.to_ascii_uppercase();
    let ntfs = fs == "NTFS";
    let mut p = Policy {
        analyze: ntfs,
        defrag: false,
        retrim: false,
        blocked: None,
        needs_confirm: None,
    };
    if !ntfs && fs != "REFS" {
        p.blocked = Some("fileSystem".into());
        return p;
    }
    if disks != 1 {
        p.blocked = Some("multiDisk".into());
        return p;
    }
    match media {
        Media::Hdd => {
            p.defrag = ntfs;
            if !ntfs {
                p.blocked = Some("fileSystem".into());
            }
        }
        Media::Ssd => {
            p.retrim = true;
            p.analyze = false;
        }
        Media::Unknown => {
            p.blocked = Some("unknownMedia".into());
            return p;
        }
    }
    match health {
        Health::Bad => {
            p.defrag = false;
            p.retrim = false;
            p.blocked = Some("badHealth".into());
        }
        Health::Caution if p.defrag || p.retrim => {
            p.needs_confirm = Some("cautionHealth".into());
        }
        _ => {}
    }
    p
}

/// Media and worst health of the disks a volume lives on. A volume on
/// disks without a report, or on mixed media, counts as unknown.
pub fn media_health(v: &VolumeInfo, drives: &[DriveReport]) -> (Media, Health) {
    let ds: Vec<&DriveReport> = v
        .disk_numbers
        .iter()
        .filter_map(|n| drives.iter().find(|d| d.disk_number == *n))
        .collect();
    if ds.is_empty() || ds.len() != v.disk_numbers.len() {
        return (Media::Unknown, Health::Unknown);
    }
    let media = if ds.iter().all(|d| d.media == ds[0].media) {
        ds[0].media
    } else {
        Media::Unknown
    };
    let health = ds
        .iter()
        .map(|d| d.assessment.health)
        .max()
        .unwrap_or(Health::Unknown);
    (media, health)
}

/// [`policy`] for a volume, from the scanned drives.
pub fn volume_policy(v: &VolumeInfo, drives: &[DriveReport]) -> (Media, Health, Policy) {
    let (media, health) = media_health(v, drives);
    let p = policy(media, health, &v.file_system, v.disk_numbers.len());
    (media, health, p)
}

/// What the user asked Windows to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    /// Defragment files (hard drives).
    Defrag,
    /// Defragment, then push the free space together (hard drives).
    DefragConsolidate,
    /// Tell the SSD which blocks are free.
    Retrim,
}

impl Action {
    pub fn key(self) -> &'static str {
        match self {
            Action::Defrag => "defrag",
            Action::DefragConsolidate => "defragConsolidate",
            Action::Retrim => "retrim",
        }
    }

    /// Is this action allowed by `p`?
    pub fn allowed(self, p: &Policy) -> bool {
        match self {
            Action::Defrag | Action::DefragConsolidate => p.defrag,
            Action::Retrim => p.retrim,
        }
    }

    /// The `defrag.exe` runs, one argument list per run (after the letter).
    pub fn runs(self) -> &'static [&'static [&'static str]] {
        match self {
            Action::Defrag => &[&["/D", "/U", "/V"]],
            Action::DefragConsolidate => &[&["/D", "/U", "/V"], &["/X", "/U", "/V"]],
            Action::Retrim => &[&["/L", "/U", "/V"]],
        }
    }
}

/// Step of a running optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Analyze,
    Defrag,
    Consolidate,
    Retrim,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    /// 0 to 100, within the phase.
    pub percent: u8,
}

/// Reads one line of `defrag.exe /U` output, in any language Windows
/// speaks to us in (English and German tested). Progress lines look like
/// `Defragmentation: 42% complete...` or `Defragmentierung: 42 %
/// abgeschlossen...`; report lines (`Fragmented space = 14%`) have an `=`
/// and are ignored.
pub fn parse_progress(line: &str) -> Option<Progress> {
    if line.contains('=') {
        return None;
    }
    let colon = line.find(':')?;
    let pct = line[colon..].find('%')? + colon;
    let digits = line[colon + 1..pct].trim();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let percent: u32 = digits.parse().ok()?;
    let label = line[..colon].to_ascii_lowercase();
    let phase = if label.contains("retrim") {
        Phase::Retrim
    } else if label.contains("konsol") || label.contains("consolid") {
        Phase::Consolidate
    } else if label.contains("analy") {
        Phase::Analyze
    } else if label.contains("defrag") || label.contains("optimi") {
        Phase::Defrag
    } else {
        Phase::Other
    };
    Some(Progress {
        phase,
        percent: percent.min(100) as u8,
    })
}

/// Splits `defrag.exe` output into lines. It rewrites its progress line
/// with carriage returns, so both `\r` and `\n` end a line.
pub fn split_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\r', '\n'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
}

/// Cell states in [`Analysis::map`].
pub const CELL_FREE: char = '0';
pub const CELL_USED: char = '1';
pub const CELL_FRAGMENTED: char = '2';
pub const CELL_SYSTEM: char = '3';

/// Counts clusters per map cell and turns them into the block map.
#[derive(Debug, Clone)]
pub struct MapBuilder {
    total: u64,
    used: Vec<u64>,
    fragmented: Vec<u64>,
    system: Vec<u64>,
}

impl MapBuilder {
    pub fn new(total_clusters: u64, cells: usize) -> Self {
        let cells = cells.clamp(1, 10_000);
        MapBuilder {
            total: total_clusters.max(1),
            used: vec![0; cells],
            fragmented: vec![0; cells],
            system: vec![0; cells],
        }
    }

    pub fn cells(&self) -> usize {
        self.used.len()
    }

    /// First cluster of cell `i`.
    fn cell_start(&self, i: usize) -> u64 {
        ((i as u128 * self.total as u128) / self.used.len() as u128) as u64
    }

    fn cell_of(&self, lcn: u64) -> usize {
        (((lcn.min(self.total - 1)) as u128 * self.used.len() as u128) / self.total as u128)
            as usize
    }

    /// Calls `f(cell, clusters)` for each cell the run touches.
    fn each_cell(&self, start: u64, len: u64, mut f: impl FnMut(usize, u64)) {
        if len == 0 || start >= self.total {
            return;
        }
        let end = (start + len).min(self.total);
        let mut lcn = start;
        while lcn < end {
            let c = self.cell_of(lcn);
            let cell_end = if c + 1 < self.used.len() {
                self.cell_start(c + 1)
            } else {
                self.total
            };
            let take = cell_end.min(end) - lcn;
            f(c, take.max(1));
            lcn += take.max(1);
        }
    }

    /// A run of clusters in use (from the volume bitmap).
    pub fn add_used(&mut self, start: u64, len: u64) {
        let mut add = vec![];
        self.each_cell(start, len, |c, n| add.push((c, n)));
        for (c, n) in add {
            self.used[c] += n;
        }
    }

    /// Adds a part of the volume bitmap: bit `i` of `bits` is cluster
    /// `start + i`, set when in use. `count` bits are valid.
    pub fn add_bitmap(&mut self, start: u64, bits: &[u8], count: u64) {
        let count = count.min(bits.len() as u64 * 8);
        let mut i = 0u64;
        while i < count {
            // Whole zero or full bytes go fast.
            if i % 8 == 0 && i + 8 <= count {
                let b = bits[(i / 8) as usize];
                if b == 0 {
                    i += 8;
                    continue;
                }
                if b == 0xff {
                    let mut j = i + 8;
                    while j + 8 <= count && bits[(j / 8) as usize] == 0xff {
                        j += 8;
                    }
                    self.add_used(start + i, j - i);
                    i = j;
                    continue;
                }
            }
            if bits[(i / 8) as usize] & (1 << (i % 8)) != 0 {
                let mut j = i + 1;
                while j < count && bits[(j / 8) as usize] & (1 << (j % 8)) != 0 && j % 8 != 0 {
                    j += 1;
                }
                self.add_used(start + i, j - i);
                i = j;
            } else {
                i += 1;
            }
        }
    }

    /// A run that belongs to a fragmented file.
    pub fn add_fragmented(&mut self, start: u64, len: u64) {
        let mut add = vec![];
        self.each_cell(start, len, |c, n| add.push((c, n)));
        for (c, n) in add {
            self.fragmented[c] += n;
        }
    }

    /// A run Windows cannot move (the MFT).
    pub fn add_system(&mut self, start: u64, len: u64) {
        let mut add = vec![];
        self.each_cell(start, len, |c, n| add.push((c, n)));
        for (c, n) in add {
            self.system[c] += n;
        }
    }

    /// One character per cell: free, used, fragmented or system.
    pub fn finish(&self) -> String {
        (0..self.used.len())
            .map(|i| {
                let size = if i + 1 < self.used.len() {
                    self.cell_start(i + 1)
                } else {
                    self.total
                } - self.cell_start(i);
                let size = size.max(1);
                let used = self.used[i];
                if self.system[i] * 4 >= size {
                    CELL_SYSTEM
                } else if self.fragmented[i] > 0 && self.fragmented[i] * 10 >= used.max(1) {
                    CELL_FRAGMENTED
                } else if used * 2 >= size {
                    CELL_USED
                } else {
                    CELL_FREE
                }
            })
            .collect()
    }
}

/// One extent as `FSCTL_GET_RETRIEVAL_POINTERS` returns it: the virtual
/// cluster after the extent and the cluster on disk where it starts
/// (`None` for sparse or compressed parts that take no space).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    pub next_vcn: u64,
    pub lcn: Option<u64>,
}

/// Turns extents into runs on disk `(start, clusters)`, joining runs that
/// lie right after each other. A file with more than one run is fragmented.
pub fn runs(start_vcn: u64, extents: &[Extent]) -> Vec<(u64, u64)> {
    let mut out: Vec<(u64, u64)> = Vec::new();
    let mut vcn = start_vcn;
    for e in extents {
        let len = e.next_vcn.saturating_sub(vcn);
        vcn = e.next_vcn;
        let Some(lcn) = e.lcn else { continue };
        if len == 0 {
            continue;
        }
        match out.last_mut() {
            Some((s, l)) if *s + *l == lcn => *l += len,
            _ => out.push((lcn, len)),
        }
    }
    out
}

/// A badly fragmented file, for the list in the analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FragFile {
    pub path: String,
    pub size_bytes: u64,
    pub fragments: u64,
}

/// Keeps the `n` files with the most fragments.
#[derive(Debug, Clone, Default)]
pub struct Worst {
    n: usize,
    files: Vec<FragFile>,
}

impl Worst {
    pub fn new(n: usize) -> Self {
        Worst {
            n,
            files: Vec::new(),
        }
    }

    pub fn offer(&mut self, path: impl FnOnce() -> String, size_bytes: u64, fragments: u64) {
        if self.files.len() >= self.n && self.files.last().is_some_and(|w| w.fragments >= fragments)
        {
            return;
        }
        let f = FragFile {
            path: path(),
            size_bytes,
            fragments,
        };
        let at = self
            .files
            .iter()
            .position(|w| w.fragments < fragments)
            .unwrap_or(self.files.len());
        self.files.insert(at, f);
        self.files.truncate(self.n);
    }

    pub fn into_vec(self) -> Vec<FragFile> {
        self.files
    }
}

/// Result of analysing a volume. Reads only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub ts: i64,
    pub letter: String,
    pub cluster_bytes: u64,
    pub total_clusters: u64,
    pub free_clusters: u64,
    /// Files looked at.
    pub files: u64,
    /// Files with more than one piece.
    pub fragmented_files: u64,
    /// Pieces of all fragmented files together.
    pub fragments: u64,
    pub fragmented_bytes: u64,
    /// Fragmented bytes in percent of all file bytes looked at.
    pub fragmented_percent: f64,
    /// Files that could not be opened (in use by Windows, no access).
    pub skipped: u64,
    /// One character per cell: see the `CELL_` constants.
    pub map: String,
    /// The files with the most fragments.
    pub worst: Vec<FragFile>,
    pub seconds: f64,
}

/// One analysis or optimization of a volume, kept in the history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeRun {
    pub ts: i64,
    /// `analyze`, or an [`Action`] key.
    pub kind: String,
    /// Fragmented share found (analysis) or after the run.
    pub fragmented_percent: Option<f64>,
    pub seconds: f64,
    /// `ok`, `cancelled` or `failed`.
    pub outcome: String,
}

/// Fragmented share in percent, rounded to one decimal.
pub fn percent(fragmented_bytes: u64, file_bytes: u64) -> f64 {
    if file_bytes == 0 {
        return 0.0;
    }
    ((fragmented_bytes as f64 / file_bytes as f64) * 1000.0).round() / 10.0
}

/// Recommendation shown next to the analysis, like Windows does it.
pub fn recommend(a: &Analysis) -> &'static str {
    if a.fragmented_percent >= 10.0 {
        "defrag"
    } else if a.fragmented_percent >= 3.0 {
        "optional"
    } else {
        "fine"
    }
}

/// Reads the XML of Windows' "ScheduledDefrag" task: is the task itself
/// enabled? Triggers have their own `<Enabled>`, so only `<Settings>`
/// counts. `None` when it is not task XML.
pub fn schedule_from_task_xml(xml: &str) -> Option<bool> {
    let settings = xml.find("<Settings>")?;
    let rest = &xml[settings..];
    let end = rest.find("</Settings>").unwrap_or(rest.len());
    Some(!rest[..end].contains("<Enabled>false</Enabled>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_rules() {
        let p = policy(Media::Hdd, Health::Good, "NTFS", 1);
        assert!(p.analyze && p.defrag && !p.retrim && p.blocked.is_none());
        let p = policy(Media::Ssd, Health::Good, "NTFS", 1);
        assert!(!p.defrag && p.retrim && !p.analyze);
        let p = policy(Media::Hdd, Health::Caution, "NTFS", 1);
        assert!(p.defrag);
        assert_eq!(p.needs_confirm.as_deref(), Some("cautionHealth"));
        let p = policy(Media::Hdd, Health::Bad, "NTFS", 1);
        assert!(!p.defrag && p.analyze);
        assert_eq!(p.blocked.as_deref(), Some("badHealth"));
        let p = policy(Media::Ssd, Health::Bad, "NTFS", 1);
        assert!(!p.retrim);
        let p = policy(Media::Hdd, Health::Good, "exFAT", 1);
        assert!(!p.analyze && !p.defrag);
        assert_eq!(p.blocked.as_deref(), Some("fileSystem"));
        let p = policy(Media::Ssd, Health::Good, "ReFS", 1);
        assert!(p.retrim);
        let p = policy(Media::Unknown, Health::Unknown, "NTFS", 1);
        assert!(p.analyze && !p.defrag && !p.retrim);
        let p = policy(Media::Hdd, Health::Good, "NTFS", 2);
        assert!(!p.defrag);
        assert_eq!(p.blocked.as_deref(), Some("multiDisk"));
        assert!(Action::DefragConsolidate.allowed(&policy(Media::Hdd, Health::Good, "ntfs", 1)));
        assert!(!Action::Retrim.allowed(&policy(Media::Hdd, Health::Good, "NTFS", 1)));
    }

    #[test]
    fn parses_progress() {
        let p = |s| parse_progress(s);
        assert_eq!(
            p("Defragmentation:  42% complete..."),
            Some(Progress {
                phase: Phase::Defrag,
                percent: 42
            })
        );
        assert_eq!(
            p("Defragmentierung: 42 % abgeschlossen..."),
            Some(Progress {
                phase: Phase::Defrag,
                percent: 42
            })
        );
        assert_eq!(
            p("Analysis:  100% complete.").unwrap().phase,
            Phase::Analyze
        );
        assert_eq!(p("Analyse: 7 % abgeschlossen...").unwrap().percent, 7);
        assert_eq!(p("Retrim:  100% complete.").unwrap().phase, Phase::Retrim);
        assert_eq!(
            p("Free space consolidation:  12% complete...")
                .unwrap()
                .phase,
            Phase::Consolidate
        );
        assert_eq!(
            p("Konsolidierung des freien Speicherplatzes: 3 % abgeschlossen...")
                .unwrap()
                .phase,
            Phase::Consolidate
        );
        assert_eq!(p("Fragmented space                = 14%"), None);
        assert_eq!(p("Fragmentierter Speicherplatz    = 14 %"), None);
        assert_eq!(p("Invoking defragmentation on Data (D:)..."), None);
        assert_eq!(p("Note: about 5% of something"), None);
        let text = "Analysis:  10% complete...\rAnalysis:  20% complete...\r\nDone\n";
        let lines: Vec<_> = split_lines(text).collect();
        assert_eq!(
            lines,
            [
                "Analysis:  10% complete...",
                "Analysis:  20% complete...",
                "Done"
            ]
        );
    }

    #[test]
    fn joins_runs() {
        let e = [
            Extent {
                next_vcn: 10,
                lcn: Some(100),
            },
            Extent {
                next_vcn: 20,
                lcn: Some(110),
            },
            Extent {
                next_vcn: 25,
                lcn: Some(500),
            },
            Extent {
                next_vcn: 30,
                lcn: None,
            },
            Extent {
                next_vcn: 31,
                lcn: Some(505),
            },
        ];
        assert_eq!(runs(0, &e), vec![(100, 20), (500, 6)]);
        assert_eq!(runs(0, &[]), vec![]);
    }

    #[test]
    fn builds_map() {
        // 100 clusters, 10 cells of 10.
        let mut m = MapBuilder::new(100, 10);
        m.add_used(0, 30);
        m.add_used(55, 2);
        m.add_fragmented(20, 5);
        m.add_system(90, 10);
        assert_eq!(m.finish(), "1120000003");

        // The bitmap gives the same as runs.
        let mut b = MapBuilder::new(64, 8);
        let mut bits = [0u8; 8];
        for i in 0..20 {
            bits[i / 8] |= 1 << (i % 8);
        }
        bits[5] = 0b0000_1111;
        b.add_bitmap(0, &bits, 64);
        let mut r = MapBuilder::new(64, 8);
        r.add_used(0, 20);
        r.add_used(40, 4);
        assert_eq!(b.finish(), r.finish());
        assert_eq!(b.finish(), "11100100");
        // A run across cells counts in each.
        let mut c = MapBuilder::new(30, 3);
        c.add_used(5, 20);
        assert_eq!(c.finish(), "111");
        // More cells than clusters still works.
        let mut d = MapBuilder::new(3, 6);
        d.add_used(0, 3);
        assert_eq!(d.cells(), 6);
        assert!(d.finish().chars().all(|c| c == CELL_USED || c == CELL_FREE));
    }

    #[test]
    fn reads_task_xml() {
        let on = "<Task><Triggers><Enabled>false</Enabled></Triggers><Settings><Hidden>true</Hidden></Settings></Task>";
        assert_eq!(schedule_from_task_xml(on), Some(true));
        let off = "<Task><Settings><Enabled>false</Enabled></Settings></Task>";
        assert_eq!(schedule_from_task_xml(off), Some(false));
        assert_eq!(schedule_from_task_xml("nonsense"), None);
    }

    #[test]
    fn keeps_worst() {
        let mut w = Worst::new(2);
        w.offer(|| "a".into(), 1, 5);
        w.offer(|| "b".into(), 1, 50);
        w.offer(|| "c".into(), 1, 2);
        w.offer(|| "d".into(), 1, 9);
        let v = w.into_vec();
        assert_eq!(
            v.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["b", "d"]
        );
        assert_eq!(percent(14, 100), 14.0);
        assert_eq!(percent(1, 3), 33.3);
        assert_eq!(percent(1, 0), 0.0);
    }
}
