![DirtyDisk: SMART health for every drive in your Windows PC](docs/banner/banner-en.png)

# DirtyDisk

[Deutsch](README.de.md)

DirtyDisk shows the health of the hard drives and SSDs in a Windows PC. It reads the SMART data the drives keep about themselves, rates each drive as good, caution or bad, and explains in plain words why.

![DirtyDisk with an NVMe SSD selected](docs/screenshots/overview-en.png)

## Features

- All physical drives with model, serial number, firmware, capacity, bus, link speed, supported features and drive letters.
- SMART for NVMe and SATA drives (HDD and SSD), with a plain-language explanation next to every value.
- A health rating with the reasons behind it, and the remaining life in percent for SSDs.
- A separate temperature notice (HDDs from 55 °C, SSDs from 70 °C) that does not change the health rating.
- Scans run in the background; the window refreshes every 60 seconds while it is visible.
- A local history of temperature, wear, sector counts and data written, with charts for 24 hours, 7 days, 30 days or everything.
- Notes when something changed since yesterday, for example new pending sectors.
- A tray icon in the colour of the worst drive, background checks every 10 minutes (adjustable) and notifications when a status gets worse, new bad sectors appear or a drive runs too hot.
- Optional start with Windows, straight to the tray.
- Short and extended self-tests with progress, abort and the drive's own test log, by hand or on a plan you set (off by default).
- A read test (about 15 seconds, reads only): sequential speed at five places from start to end of the disk and random 4K access time. Results are kept, so you can see if a drive gets slower over the months.
- A lifetime forecast for SSDs from the history: when the wear will reach 100 %, and when the rated TBW is reached if you enter it.
- Reports as a standalone HTML page (printable), JSON or plain text for forums, with masked serial numbers.
- `dirtydisk-cli.exe` for scripts and terminals.
- USB drives behind a SAT bridge. NVMe enclosures with an ASMedia or Realtek bridge can be enabled in the settings (experimental).
- Raw data export as JSON, with serial numbers masked if you want, for bug reports.
- German and English, picked from the Windows language and switchable in the settings.

| Drive with pending sectors | SSD below its threshold, with details |
| --- | --- |
| ![HDD with caution status](docs/screenshots/hdd-caution-de.png) | ![SSD with bad status](docs/screenshots/ssd-bad-details-de.png) |
| **History of sector counts** | **Lifetime forecast** |
| ![Chart of reallocated and pending sectors](docs/screenshots/history-sectors-de.png) | ![Forecast for an NVMe SSD](docs/screenshots/forecast-de.png) |
| **Self-test** | **HTML report** |
| ![Short self-test running](docs/screenshots/selftest-running-de.png) | ![Exported HTML report](docs/screenshots/report-html-de.png) |
| **Read test** | |
| ![Read test of a hard drive that got slower](docs/screenshots/readtest-de.png) | |

## Download

Get the installer (`DirtyDisk_<version>_x64-setup.exe`), the portable exe or the command line tool (`dirtydisk-cli.exe`) from the [releases page](https://github.com/Slide789/DirtyDisk/releases). `SHA256SUMS.txt` lists the checksums.

Releases from 0.4.5 on are tested on real hardware. Older versions were only tested in CI with synthetic data.

The files are not code-signed, so Windows SmartScreen may warn on first start. Click "More info" and then "Run anyway".

## Requirements

- Windows 10 or 11, 64-bit (x64)
- Microsoft Edge WebView2 Runtime. Windows 11 ships with it; the installer sets it up on Windows 10 if it is missing. The portable exe needs it to be installed already.
- Administrator rights (see the FAQ)

## Supported drives and limits

| Drive | Status |
| --- | --- |
| NVMe SSDs on the Windows NVMe driver | Supported (identify data and the SMART/health log) |
| SATA HDDs and SSDs on AHCI | Supported (ATA pass-through, with the older SMART IOCTLs as fallback) |
| USB drives with a SAT bridge (most SATA enclosures and docks) | Supported (SAT ATA PASS-THROUGH 16, then 12) |
| USB NVMe enclosures with ASMedia ASM2362/2364 or Realtek RTL9210/9220/9221 | Experimental, off by default (Settings) |
| USB NVMe enclosures with JMicron bridges, USB sticks | Shown as "no SMART data" |
| Hardware RAID, Intel RST in RAID mode, adapters that do not pass commands through | Shown as "no SMART data" |
| Virtual drives and Storage Spaces | Shown as "no SMART data" |

The "total host writes" attribute (241) on SATA drives uses a different unit for each vendor. DirtyDisk only converts it for vendors whose unit is known and shows the raw number otherwise.

DirtyDisk only sends reading commands to the drives. Every command passes an allow list in `dirtydisk-core` before it reaches a device.

## FAQ

### Why does DirtyDisk need administrator rights?

Windows only lets programs with administrator rights send ATA and NVMe commands to a drive. Without them, the SMART values cannot be read. The app asks for the rights when it starts.

### What do the status levels mean?

- Good: no warning signs.
- Caution: the drive has reallocated, pending or uncorrectable sectors, has reported uncorrectable errors, has NVMe media errors, or has used 90 % or more of its rated endurance. Back up your data and keep an eye on it.
- Bad: the drive reports a failure itself, an attribute is at or below the vendor threshold, or an NVMe drive is out of spare blocks. Back up your data now and replace the drive.
- No data: the drive or its controller does not provide SMART data.

The percentage is only shown for SSDs: 100 minus the wear the drive reports.

### Does DirtyDisk write anything to my drives?

No. It only sends reading commands. The one exception is a self-test, and only when you click the button for it or set a plan for it in the settings. A self-test does not change any data; the drive reads its own surface and records the result in its log.

The read test only reads, too. It opens the disk with read access only, so Windows itself would refuse any write through it.

### How does the start with Windows work?

DirtyDisk creates a task named "DirtyDisk Autostart" in the Windows Task Scheduler. It runs at your logon with the highest privileges, so there is no administrator prompt, and starts the app in the tray. Turning the option off deletes the task.

### Why do I not get notifications for problems that were already there?

The first check after the start only records the current state. Notifications are for changes after that, so an old pending sector does not pop up at every logon. The window always shows the full state.

## History

DirtyDisk keeps the history in `%LOCALAPPDATA%\DirtyDisk\history.db` (SQLite). It stores a data point whenever a SMART value changes and otherwise at most one per hour while the app runs. Delete the file to start over.

## Command line

`dirtydisk-cli.exe` reads the same data as the app. It needs a terminal with administrator rights; without them it says so and exits with code 3.

```
dirtydisk-cli list              all drives with their status
dirtydisk-cli info 0            details and SMART values of disk 0
dirtydisk-cli health            short status of all drives
dirtydisk-cli health --json     the same as JSON
```

Options: `--json`, `--serial` (show serial numbers, masked otherwise), `--lang de|en`, `--demo`.

Exit codes: 0 good, 1 caution, 2 bad, 3 error or missing administrator rights. A drive without SMART data counts as good. That makes a scheduled check simple:

```
dirtydisk-cli health
if %errorlevel% geq 1 echo Check your drives!
```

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

The UI also runs in a normal browser with demo data, which is how the screenshots are made:

```
npm run dev                # http://localhost:5173
npm run build && npm run screenshots
```

## Project layout

- `crates/dirtydisk-core`: parsers (ATA IDENTIFY, SMART data and thresholds, device statistics, NVMe identify and health log), attribute table, health rating. No Windows code.
- `crates/dirtydisk-win`: the `DiskBackend` trait, the Windows IOCTL backend and the demo backend.
- `crates/dirtydisk-cli`: the command line tool.
- `src-tauri`: the desktop app (tray, monitor, autostart, notifications).
- `src`: the Svelte frontend, including the `de.json` and `en.json` translations.
- `fixtures`: raw exports used by the tests.

## License

MIT, see [LICENSE](LICENSE). The bundled fonts Chakra Petch and JetBrains Mono are under the SIL Open Font License 1.1, the Lucide icons under the ISC license. The license texts are in [licenses](licenses).
