# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

## [1.1.0] - unreleased

### Added

- Auto-update. Once a day (Settings → Updates, on by default) the installed app asks GitHub for `latest.json` of the newest release. A new version shows an "Update" button in the header and a notification; installing downloads the NSIS installer, verifies its minisign signature against the public key in `tauri.conf.json` and runs it in passive mode. Settings → About has "Check for updates". The portable exe only points to the download page. See `docs/updates.md`.
- The release workflow signs the installer with the `TAURI_SIGNING_PRIVATE_KEY` secret and attaches the `.sig` and `latest.json`. It stops if the secret or the public key is missing.

### Changed

- DirtyDisk is no longer fully offline: the update check is its only network request, and it can be switched off.

## [1.0.1] - 2026-12-18

### Fixed

- The Optimize tab showed "no partition with a drive letter" for every drive. The new commands of 1.0.0 were missing from the app's list of allowed commands, so Windows' app shell refused them. They are allowed now, and if loading the partitions fails, the tab shows the error instead.
- CI now checks that every registered command is also allowed.

## [1.0.0] - 2026-12-17

### Added

- New tab "Optimize" next to "Health" in the header. It lists the partitions of the selected drive with file system, size, free space, fragmentation and when they were last optimized.
- Fragmentation analysis for NTFS partitions on hard drives: DirtyDisk reads the volume bitmap (`FSCTL_GET_VOLUME_BITMAP`) and the extents of every file (`FSCTL_GET_RETRIEVAL_POINTERS`) and draws a block map of free, used, fragmented and system (MFT) areas. It shows the fragmented share, fragmented files, fragments, free space, the 15 most fragmented files and a recommendation. Read-only; can be stopped.
- Defragmentation (optionally with free space consolidation) for hard drives and ReTrim for SSDs. The data is moved by Windows' own optimizer (`defrag.exe /U /V`), which DirtyDisk starts, follows and can cancel. After a defrag it analyses again and shows before and after. SSDs are never defragmented.
- Safety rules: drives at BAD are not optimized, drives at CAUTION only after you confirm a backup. FAT32, exFAT and partitions spanning several disks are left out; for an unknown drive type only the analysis is offered. Only one partition runs at a time, never during a self-test or read test, and not on battery. The PC stays awake while it runs.
- Shows whether Windows' weekly optimization is switched on. DirtyDisk has no schedule of its own for this.
- Analyses and optimizations are stored in the history (new `volume_runs` table) and a notification tells you when an optimization has finished or failed.
- `dirtydisk-cli optimize`: list partitions, `--analyze`, `--defrag`, `--consolidate`, `--retrim`, `--yes` for drives at CAUTION, `--json`. Ctrl+C cancels. New exit codes 4 (refused) and 5 (cancelled).

### Changed

- Planned self-tests can start at any time of day (for example 15:15), not only on the full hour.
- README rewritten for the two tabs. DirtyDisk still sends only reading commands to the drives; defragmenting and ReTrim are done by Windows and only when you start them.

## [0.5.1] - 2026-12-17

### Added

- Planned self-tests in the settings: a short and an extended test can each run daily, weekly (on a chosen weekday) or monthly (on a chosen day, 1 to 28), at a chosen hour. Both are off by default; nothing runs until you set a plan. You can leave single drives out. If the PC was off at the planned time, DirtyDisk catches up once when it runs again; switching a plan on never starts a test right away. When both fall on the same time, only the extended test runs. Tests only start while DirtyDisk is open or in the notification area, and a notification says which drives started one. The self-test panel follows them like tests started by hand.

## [0.5.0] - 2026-12-16

### Added

- Read test in the drive view: sequential reads in 8 MiB blocks at five places from the start to the end of the disk (up to 512 MiB or 2 s each) and random 4 KiB reads one at a time for 4 s. Shows the average and slowest sequential speed, random IOPS and access time, and the speed by position. Takes about 15 seconds and can be cancelled. The disk is opened with `GENERIC_READ` only and without the file cache (`FILE_FLAG_NO_BUFFERING`), so nothing can be written and the numbers come from the drive, not from RAM. Not possible while a self-test runs.
- Every read test is stored in the history (new `benchmarks` table). The panel compares the latest run with the first measurements and shows a chart of sequential speed or access time over time. If a drive reads 20 % slower or takes 50 % longer per access than at first, it says so.

## [0.4.7] - 2026-12-16

### Added

- Easter egg: click the caretaker on the self-test progress bar ten times (with at most 2.5 s between clicks) and he runs at the screen with his broom raised, screaming. From the seventh click on he twitches as a warning. A click or Esc ends it early. Footsteps and scream are made with Web Audio, no sound files. With "reduce motion" on he only stands there, close up, without sound, flash or shaking.

## [0.4.6] - 2026-12-16

### Changed

- The self-test progress bar is now a floor that a pixel caretaker sweeps: a chubby, bald man in a white vest who pushes a street broom. Every few seconds he walks in from the left, pulls a fresh yellow strip along to the current progress and sweeps the dust off the part still to do. When the progress moves on, he walks over to the new mark. If the drive stops answering mid-test, he waits at the edge, leaning on his broom. With "reduce motion" switched on in Windows, the bar stays still.

## [0.4.5] - 2026-12-15

### Fixed

- When a drive aborts SMART READ DATA over ATA pass-through, DirtyDisk tries again with LBA Low = 1 (as Microsoft's SMART IOCTL samples send it) and then over the driver's SMART IOCTLs, which CrystalDiskInfo also uses. CrystalDiskInfo read a WD5000AAKX whose SMART data DirtyDisk had been refused.

### Added

- If a drive refuses the SMART self-test log (06h), DirtyDisk reads page 0 of the extended self-test log (READ LOG EXT 07h) instead. Raw exports carry it as `selftestLogExt`.
- If neither log is readable, the self-test panel says so instead of showing nothing. The WD5000AAKX that led to the last releases refuses its self-test log even when idle.

## [0.4.4] - 2026-12-15

### Changed

- While a self-test DirtyDisk started is running on an ATA drive, scans and progress polls read only IDENTIFY, SMART data, thresholds and status, no logs or device statistics, and the self-test panel polls every 15 s instead of 5 s. A WD5000AAKX, which refuses those logs anyway, aborted its extended test at 10 % ("aborted by host") while DirtyDisk polled with them. smartctl also polls with SMART READ DATA only.

### Added

- When a drive stays busy far longer than the self-test DirtyDisk started should take (twice the drive's own estimate plus 10 minutes), the self-test panel says the test most likely hangs and explains how to switch the PC off completely (Shift + Shut down, unplug). A restart is not enough: the WD5000AAKX that showed this only recovered after a real power-off, and then reported its short test as passed.
- DirtyDisk remembers per drive that it got stuck and asks for confirmation before the next self-test on it.

## [0.4.3] - 2026-12-15

### Fixed

- Hard drives that answer SMART RETURN STATUS but abort SMART READ DATA (seen on a WD5000AAKX during and long after its short self-test) now show "drive busy" instead of "no data" and "self-test not supported". The self-test panel keeps an Abort button for them and keeps polling until the drive hands out its values again.

## [0.4.2] - 2026-12-15

### Fixed

- Self-test on hard drives that stop answering SMART reads while they test themselves (seen on a WD5000AAKX): the drive no longer jumps to "no data" and "self-test not supported" at 10 %. DirtyDisk keeps the last good values, says that the drive is busy and keeps polling until the result is in. SMART READ DATA is also tried three times before a drive counts as silent.

## [0.4.1] - 2026-12-15

### Changed

- New logo: a sector map of nine sectors, one dirty (yellow) and one dead. App icon, tray icons and the logo in the header and About dialog are drawn on whole pixels from `scripts/icons.py`, so they stay sharp at 16 px. In the tray the dirty sector takes the colour of the worst drive.

## [0.4.0] - 2026-12-14

### Added

- Report export as a standalone HTML page in the app's look (with print styles), as JSON or as plain text for forums. Serial numbers are masked unless you untick the box. The text version can go straight to the clipboard.
- `dirtydisk-cli.exe` with `list`, `info <disk>` and `health`, text or `--json` output, German and English from the same language files as the app. It runs with the caller's rights and exits with code 3 and a clear message when administrator rights are missing. Exit codes 0, 1 and 2 follow the worst drive status.
- Lifetime forecast for SSDs from at least 7 days of history: a linear fit over the wear and the write rate, with the expected month for 100 % wear and a range that accounts for the whole-percent steps drives report. An optional TBW rating per drive adds a second estimate.

## [0.3.0] - 2026-12-14

### Added

- Tray icon in the colour of the worst drive status, with Open, Rescan and Quit. Closing the window can keep the app running in the tray (on by default).
- Background checks at an adjustable interval (default 10 minutes).
- Notifications when a drive's status gets worse, new pending or reallocated sectors or media errors appear, or a drive gets too hot. Temperature notifications wait three hours before repeating.
- Start with Windows through a Task Scheduler task with the highest privileges, so there is no UAC prompt at logon. The app then starts in the tray.
- Self-tests: short and extended for SATA, and for NVMe drives that support the Device Self-test command. Progress, abort, a warning before the extended test and the drive's own test log.
- A second start of the app brings the running window to the front.

## [0.2.0] - 2026-12-14

### Added

- USB drives behind a SAT bridge (ATA PASS-THROUGH 16, with 12 as fallback).
- Experimental support for USB NVMe enclosures with ASMedia ASM2362/2364 and Realtek RTL9210/9220/9221 bridges. It is off by default and can be switched on in the settings.
- A local history in `%LOCALAPPDATA%\DirtyDisk\history.db`. DirtyDisk stores a data point when a SMART value changes and otherwise at most one per hour.
- Charts for temperature, wear, reallocated and pending sectors and data written, over 24 hours, 7 days, 30 days or the whole history.
- Notes on what changed since yesterday, such as new pending or reallocated sectors, media errors or more wear.
- The highest temperature of the day now comes from the history, so it survives a restart of the app.
- The demo mode comes with 30 days of invented history.

## [0.1.0] - 2026-12-14

### Added

- Drive detection through SetupAPI, with model, serial number, firmware, capacity, bus, link speed, features and drive letters.
- SMART for NVMe (Identify Controller, SMART/health log) and SATA (IDENTIFY, SMART data, thresholds, return status, device statistics log). The older SMART IOCTLs are used when ATA pass-through fails.
- Health rating (good, caution, bad) with reasons in plain words, the remaining life of SSDs in percent, and a separate temperature notice.
- Plain-language explanations for the common SMART attributes and NVMe values, in German and English.
- Scans on a background thread, a rescan button and auto refresh every 60 seconds while the window is visible.
- Error screens for missing administrator rights, drives without SMART data and an empty drive list.
- Raw data export as JSON, with optional serial masking.
- Settings for language, °C/°F and refresh interval; an about dialog with the licenses.
- Demo mode (`--demo`) with five invented drives, also used by the browser preview.

[0.4.1]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.4.1
[0.4.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.4.0
[0.3.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.3.0
[0.2.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.2.0
[0.1.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.1.0
