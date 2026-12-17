![DirtyDisk: SMART health for every drive in your Windows PC](docs/banner/banner-en.png)

# DirtyDisk

[Deutsch](README.de.md)

DirtyDisk is a Windows app for the hard drives and SSDs in your PC. It has two tabs at the top:

- **Health** reads the SMART data the drives keep about themselves, rates each drive as good, caution or bad, and explains in plain words why.
- **Optimize** shows how fragmented each partition is on a block map and lets Windows defragment hard drives or retrim SSDs. DirtyDisk checks the drive's health first and refuses when the drive is in bad shape.

![DirtyDisk with an NVMe SSD selected](docs/screenshots/overview-en.png)

## Health

- All physical drives with model, serial number, firmware, capacity, bus, link speed, supported features and drive letters.
- SMART for NVMe and SATA drives (HDD and SSD), with a plain-language explanation next to every value.
- A health rating with the reasons behind it, and the remaining life in percent for SSDs.
- A separate temperature notice (HDDs from 55 °C, SSDs from 70 °C) that does not change the health rating.
- Scans run in the background; the window refreshes every 60 seconds while it is visible.
- A local history of temperature, wear, sector counts and data written, with charts for 24 hours, 7 days, 30 days or everything, plus a note when something changed since yesterday.
- Short and extended self-tests with progress, abort and the drive's own test log. You can start them by hand or plan them in the settings (daily, weekly or monthly, at any time of day such as 15:15). Plans are off until you set one.
- A read test (about 15 seconds, reads only): sequential speed at five places from start to end of the disk and random 4K access time. Results are kept, so you can see if a drive gets slower over the months.
- A lifetime forecast for SSDs: when the wear will reach 100 %, and when the rated TBW is reached if you enter it.
- Reports as a standalone HTML page (printable), JSON or plain text for forums, with masked serial numbers.

| Drive with pending sectors | SSD below its threshold, with details |
| --- | --- |
| ![HDD with caution status](docs/screenshots/hdd-caution-de.png) | ![SSD with bad status](docs/screenshots/ssd-bad-details-de.png) |
| **History of sector counts** | **Lifetime forecast** |
| ![Chart of reallocated and pending sectors](docs/screenshots/history-sectors-de.png) | ![Forecast for an NVMe SSD](docs/screenshots/forecast-de.png) |
| **Self-test** | **Read test** |
| ![Short self-test running](docs/screenshots/selftest-running-de.png) | ![Read test of a hard drive that got slower](docs/screenshots/readtest-de.png) |
| **HTML report** | |
| ![Exported HTML report](docs/screenshots/report-html-de.png) | |

## Optimize

The Optimize tab lists the partitions of the selected drive. What you can do depends on the drive:

| Drive | What DirtyDisk offers |
| --- | --- |
| Hard drive (HDD), NTFS | Analysis with block map, defragmentation, optionally with free space consolidation |
| SSD (NVMe or SATA), NTFS or ReFS | ReTrim: Windows tells the SSD which areas are free. SSDs are never defragmented |
| Drive at CAUTION | Same as above, but only after you tick that you have a recent backup |
| Drive at BAD | No defrag or ReTrim (hard drives can still be analysed). Defragmenting would put heavy load on a failing drive |
| FAT32, exFAT, partitions over several drives, drive type unknown | Nothing, or the analysis only |

The analysis reads where the files of a partition sit and draws a map: free, used, fragmented and the system area (MFT). It shows the fragmented share, the number of fragmented files and fragments, and the files that are split into the most pieces. It only reads and usually takes one to three minutes.

The moving itself is done by Windows, with the same optimizer that "Defragment and Optimize Drives" uses (`defrag.exe`). DirtyDisk starts it, shows its progress and can cancel it. After a defrag it analyses again and shows before and after. Only one partition is optimized at a time, never during a self-test or read test, and not while a laptop runs on battery. The PC stays awake while it runs.

DirtyDisk has no schedule of its own for this. Windows already optimizes drives once a week; the tab shows whether that is switched on.

| Hard drive after the analysis | After defragmenting |
| --- | --- |
| ![Block map of a fragmented hard drive](docs/screenshots/optimize-hdd-de.png) | ![Block map after defragmenting](docs/screenshots/optimize-done-de.png) |
| **SSD** | |
| ![SSD with ReTrim](docs/screenshots/optimize-ssd-en.png) | |

## More

- A tray icon in the colour of the worst drive, background checks every 10 minutes (adjustable) and notifications when a status gets worse, new bad sectors appear, a drive runs too hot or an optimization finishes.
- Optional start with Windows, straight to the tray.
- `dirtydisk-cli.exe` for scripts and terminals, including `optimize`.
- USB drives behind a SAT bridge. NVMe enclosures with an ASMedia or Realtek bridge can be enabled in the settings (experimental).
- Raw data export as JSON for bug reports, with serial numbers masked if you want.
- German and English, picked from the Windows language and switchable in the settings.

## Download

Get the installer (`DirtyDisk_<version>_x64-setup.exe`), the portable exe or the command line tool (`dirtydisk-cli.exe`) from the [releases page](https://github.com/Slide789/DirtyDisk/releases). `SHA256SUMS.txt` lists the checksums.

The health part is tested on real hardware from 0.4.5 on. The Optimize tab is new in 1.0.0 and has so far only been tested in CI and with simulated drives.

The files are not code-signed, so Windows SmartScreen may warn on first start. Click "More info" and then "Run anyway".

## Requirements

- Windows 10 or 11, 64-bit (x64)
- Microsoft Edge WebView2 Runtime. Windows 11 ships with it; the installer sets it up on Windows 10 if it is missing. The portable exe needs it to be installed already.
- Administrator rights (see the FAQ)

## Supported drives and limits

| Drive | SMART |
| --- | --- |
| NVMe SSDs on the Windows NVMe driver | Supported (identify data and the SMART/health log) |
| SATA HDDs and SSDs on AHCI | Supported (ATA pass-through, with the older SMART IOCTLs as fallback) |
| USB drives with a SAT bridge (most SATA enclosures and docks) | Supported (SAT ATA PASS-THROUGH 16, then 12) |
| USB NVMe enclosures with ASMedia ASM2362/2364 or Realtek RTL9210/9220/9221 | Experimental, off by default (Settings) |
| USB NVMe enclosures with JMicron bridges, USB sticks | Shown as "no SMART data" |
| Hardware RAID, Intel RST in RAID mode, adapters that do not pass commands through | Shown as "no SMART data" |
| Virtual drives and Storage Spaces | Shown as "no SMART data" |

The "total host writes" attribute (241) on SATA drives uses a different unit for each vendor. DirtyDisk only converts it for vendors whose unit is known and shows the raw number otherwise.

## FAQ

### Why does DirtyDisk need administrator rights?

Windows only lets programs with administrator rights send ATA and NVMe commands to a drive or read the cluster map of a partition. Without them, neither the SMART values nor the analysis work. The app asks for the rights when it starts.

### What do the status levels mean?

- Good: no warning signs.
- Caution: the drive has reallocated, pending or uncorrectable sectors, has reported uncorrectable errors, has NVMe media errors, or has used 90 % or more of its rated endurance. Back up your data and keep an eye on it.
- Bad: the drive reports a failure itself, an attribute is at or below the vendor threshold, or an NVMe drive is out of spare blocks. Back up your data now and replace the drive.
- No data: the drive or its controller does not provide SMART data.

The percentage is only shown for SSDs: 100 minus the wear the drive reports.

### Does DirtyDisk write anything to my drives?

DirtyDisk itself only sends reading commands to the drives. Every command passes an allow list in `dirtydisk-core` before it reaches a device. The read test and the fragmentation analysis only read as well.

Two things change something, and both only when you click the button for them:

- A self-test (or a plan you set for it). It does not change any data; the drive reads its own surface and records the result in its log.
- Defragmenting or ReTrim in the Optimize tab. Here Windows moves files or tells the SSD which areas are free. DirtyDisk does not move any data itself.

### Should I defragment my SSD?

No, and DirtyDisk does not offer it. Fragmentation hardly slows an SSD down, and moving files only wears it. For SSDs DirtyDisk offers ReTrim, which Windows also runs once a week on its own.

### Is it safe to cancel a defragmentation?

Yes. Windows moves one file at a time and only switches over when the copy is complete. If you cancel, the files that were already moved stay where they are, and the rest stays where it was.

### How does the start with Windows work?

DirtyDisk creates a task named "DirtyDisk Autostart" in the Windows Task Scheduler. It runs at your logon with the highest privileges, so there is no administrator prompt, and starts the app in the tray. Turning the option off deletes the task.

### Why do I not get notifications for problems that were already there?

The first check after the start only records the current state. Notifications are for changes after that, so an old pending sector does not pop up at every logon. The window always shows the full state.

## History

DirtyDisk keeps the history in `%LOCALAPPDATA%\DirtyDisk\history.db` (SQLite): SMART values (whenever one changes, otherwise at most once an hour while the app runs), read tests, and the analyses and optimizations of each partition. Delete the file to start over.

## Command line

`dirtydisk-cli.exe` reads the same data as the app. It needs a terminal with administrator rights; without them it says so and exits with code 3.

```
dirtydisk-cli list                      all drives with their status
dirtydisk-cli info 0                    details and SMART values of disk 0
dirtydisk-cli health                    short status of all drives
dirtydisk-cli health --json             the same as JSON

dirtydisk-cli optimize                  partitions and what can be done with them
dirtydisk-cli optimize D: --analyze     analyse D: (reads only)
dirtydisk-cli optimize D: --defrag      defragment D: (hard drives)
dirtydisk-cli optimize D: --consolidate defragment and consolidate free space
dirtydisk-cli optimize C: --retrim      ReTrim C: (SSDs)
```

Options: `--json`, `--serial` (show serial numbers, masked otherwise), `--lang de|en`, `--demo`. For `optimize` on a drive at CAUTION, add `--yes` to confirm that you have a backup. Ctrl+C cancels a running optimization.

Exit codes for `list`, `info` and `health`: 0 good, 1 caution, 2 bad, 3 error or missing administrator rights. A drive without SMART data counts as good. That makes a scheduled check simple:

```
dirtydisk-cli health
if %errorlevel% geq 1 echo Check your drives!
```

Exit codes for `optimize`: 0 done, 3 error, 4 refused (drive health, file system, missing `--yes`), 5 cancelled.

## Privacy

DirtyDisk has no telemetry and sends no data about your drives. Its only network request is the update check: once a day it asks GitHub for `latest.json` of the newest release (switch it off under Settings → Updates). Updates are only installed after you click, and only if the installer's signature matches the key built into the app ([details](docs/updates.md)). Settings live in `%APPDATA%\DirtyDisk\settings.json`.

## Building from source

You need Rust (stable), Node.js 22 and, on Windows, the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```
npm ci
npm run tauri dev          # app with the real Windows backend
npm run tauri dev -- -- --demo   # app with demo drives
npm run tauri build        # installer in target/release/bundle/nsis
```

The analysis is platform independent and fully tested on any OS:

```
cargo test -p dirtydisk-core -p dirtydisk-win -p dirtydisk-cli --features dirtydisk-core/history
```

The UI also runs in a normal browser with demo data, which is how the screenshots are made. Add `?fast` to the address to speed up the simulated optimizations.

```
npm run dev                # http://localhost:5173
npm run build && npm run screenshots
```

## Project layout

- `crates/dirtydisk-core`: parsers (ATA IDENTIFY, SMART data and thresholds, device statistics, NVMe identify and health log), attribute table, health rating, the rules for what may be optimized, the block map and the parser for the optimizer's progress. No Windows code.
- `crates/dirtydisk-win`: the `DiskBackend` trait, the Windows backend (IOCTLs, volume bitmap and file extents, `defrag.exe`) and the demo backend.
- `crates/dirtydisk-cli`: the command line tool.
- `src-tauri`: the desktop app (tray, monitor, autostart, notifications, planned self-tests).
- `src`: the Svelte frontend, including the `de.json` and `en.json` translations.
- `fixtures`: raw exports used by the tests.

## License

MIT, see [LICENSE](LICENSE). The bundled fonts Chakra Petch and JetBrains Mono are under the SIL Open Font License 1.1, the Lucide icons under the ISC license. The license texts are in [licenses](licenses).
