# Changelog

All notable changes to this project are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/).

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

[0.2.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.2.0
[0.1.0]: https://github.com/Slide789/DirtyDisk/releases/tag/v0.1.0
