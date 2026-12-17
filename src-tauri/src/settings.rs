//! User settings, stored as JSON in %APPDATA%\DirtyDisk\settings.json.

use crate::schedule::TestPlan;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// `auto`, `de` or `en`.
    pub language: String,
    /// `c` or `f`.
    pub temperature_unit: String,
    /// Auto-refresh interval of the visible window, in seconds (0 = off).
    pub refresh_seconds: u32,
    /// Experimental: query known NVMe-to-USB bridges.
    pub usb_nvme_bridges: bool,
    /// Closing the window hides it in the tray instead of quitting.
    pub close_to_tray: bool,
    /// Background check interval in minutes (0 = off).
    pub monitor_minutes: u32,
    /// Desktop notifications for new problems.
    pub notifications: bool,
    /// Looks for a new release on GitHub once a day.
    pub update_check: bool,
    /// Planned short self-test (off by default).
    pub short_test: TestPlan,
    /// Planned extended self-test (off by default).
    pub extended_test: TestPlan,
    /// Drive identities the planned self-tests leave out.
    pub self_test_skip: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "auto".into(),
            temperature_unit: "c".into(),
            refresh_seconds: 60,
            usb_nvme_bridges: false,
            close_to_tray: true,
            monitor_minutes: 10,
            notifications: true,
            update_check: true,
            short_test: TestPlan::default(),
            extended_test: TestPlan::default(),
            self_test_skip: Vec::new(),
        }
    }
}

impl Settings {
    /// Clamps values coming from the UI into sane ranges.
    pub fn sanitized(mut self) -> Self {
        if !matches!(self.language.as_str(), "auto" | "de" | "en") {
            self.language = "auto".into();
        }
        if !matches!(self.temperature_unit.as_str(), "c" | "f") {
            self.temperature_unit = "c".into();
        }
        if self.refresh_seconds != 0 {
            self.refresh_seconds = self.refresh_seconds.clamp(15, 3600);
        }
        if self.monitor_minutes != 0 {
            self.monitor_minutes = self.monitor_minutes.clamp(1, 1440);
        }
        self.short_test = self.short_test.sanitized();
        self.extended_test = self.extended_test.sanitized();
        self.self_test_skip.retain(|s| !s.is_empty());
        self.self_test_skip.dedup();
        self
    }
}

/// %APPDATA%\DirtyDisk (roaming), or ~/.config/dirtydisk elsewhere.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("DirtyDisk"));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|p| p.join("dirtydisk"))
}

/// %LOCALAPPDATA%\DirtyDisk, or ~/.local/share/dirtydisk elsewhere.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return Some(PathBuf::from(local).join("DirtyDisk"));
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .map(|p| p.join("dirtydisk"))
}

fn settings_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.json"))
}

pub fn load() -> Settings {
    settings_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .unwrap_or_default()
        .sanitized()
}

pub fn save(s: &Settings) -> Result<(), String> {
    let path = settings_path().ok_or("no settings directory")?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    // Write to a temp file first so a crash never leaves half a file.
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes() {
        let s = Settings {
            language: "fr".into(),
            temperature_unit: "k".into(),
            refresh_seconds: 1,
            usb_nvme_bridges: true,
            close_to_tray: false,
            monitor_minutes: 99_999,
            notifications: true,
            short_test: TestPlan {
                every: "yearly".into(),
                ..TestPlan::default()
            },
            update_check: false,
            ..Settings::default()
        }
        .sanitized();
        assert_eq!(s.monitor_minutes, 1440);
        assert_eq!(s.short_test.every, "off");
        assert_eq!(s.language, "auto");
        assert_eq!(s.temperature_unit, "c");
        assert_eq!(s.refresh_seconds, 15);
        let s: Settings = serde_json::from_str("{\"language\":\"de\"}").unwrap();
        assert_eq!(s.refresh_seconds, 60);
        assert_eq!(s.monitor_minutes, 10);
        assert!(s.close_to_tray);
        assert!(s.update_check);
        assert!(!s.short_test.is_on());
        assert!(!s.extended_test.is_on());
    }
}
