//! Translations for the CLI, read from the same language files as the app.

use serde_json::Value as Json;

const DE: &str = include_str!("../../../src/lib/i18n/de.json");
const EN: &str = include_str!("../../../src/lib/i18n/en.json");

pub struct Tr {
    lang: Json,
    en: Json,
    pub code: &'static str,
}

impl Tr {
    pub fn new(code: &str) -> Tr {
        let en: Json = serde_json::from_str(EN).expect("en.json is valid");
        let (lang, code) = if code == "de" {
            (serde_json::from_str(DE).expect("de.json is valid"), "de")
        } else {
            (en.clone(), "en")
        };
        Tr { lang, en, code }
    }

    fn lookup<'a>(d: &'a Json, key: &str) -> Option<&'a str> {
        let mut cur = d;
        for part in key.split('.') {
            cur = cur.get(part)?;
        }
        cur.as_str()
    }

    /// Translates `key` and fills `{name}` placeholders.
    pub fn t(&self, key: &str, params: &[(&str, String)]) -> String {
        let s = Self::lookup(&self.lang, key)
            .or_else(|| Self::lookup(&self.en, key))
            .unwrap_or(key);
        let mut out = s.to_string();
        for (k, v) in params {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }

    pub fn s(&self, key: &str) -> String {
        self.t(key, &[])
    }

    /// Name of a SMART row key such as `ata.197`. Keys contain dots, so
    /// they are looked up directly below `smart`.
    pub fn attr_name(&self, key: &str) -> String {
        for d in [&self.lang, &self.en] {
            if let Some(n) = d
                .get("smart")
                .and_then(|s| s.get(key))
                .and_then(|a| a.get("name"))
                .and_then(Json::as_str)
            {
                return n.to_string();
            }
        }
        self.lang
            .get("smart")
            .and_then(|s| s.get("ata.unknown"))
            .and_then(|a| a.get("name"))
            .and_then(Json::as_str)
            .unwrap_or(key)
            .to_string()
    }

    /// Formats an integer with the thousands separator of the language.
    pub fn num(&self, n: u64) -> String {
        let s = n.to_string();
        let sep = if self.code == "de" { '.' } else { ',' };
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i) % 3 == 0 {
                out.push(sep);
            }
            out.push(c);
        }
        out
    }

    /// Decimal units like the app (1.00 TB / 1,00 TB).
    pub fn bytes(&self, b: u64) -> String {
        let units = ["B", "KB", "MB", "GB", "TB", "PB", "EB"];
        let mut v = b as f64;
        let mut i = 0;
        while v >= 1000.0 && i < units.len() - 1 {
            v /= 1000.0;
            i += 1;
        }
        let digits = if i == 0 || v >= 100.0 {
            0
        } else if v >= 10.0 {
            1
        } else {
            2
        };
        let mut s = format!("{v:.digits$}");
        if self.code == "de" {
            s = s.replace('.', ",");
        }
        format!("{s} {}", units[i])
    }
}

/// Language of the Windows user interface, `de` or `en`.
pub fn system_lang() -> &'static str {
    if let Ok(l) = std::env::var("DIRTYDISK_LANG") {
        return if l.starts_with("de") { "de" } else { "en" };
    }
    #[cfg(windows)]
    {
        // SAFETY: plain query without arguments.
        let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
        // Primary language ID 0x07 is German.
        if id & 0x3ff == 0x07 {
            return "de";
        }
        "en"
    }
    #[cfg(not(windows))]
    {
        match std::env::var("LANG") {
            Ok(l) if l.starts_with("de") => "de",
            _ => "en",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_both_languages() {
        let de = Tr::new("de");
        let en = Tr::new("en");
        assert_eq!(de.s("status.good"), "GUT");
        assert_eq!(en.s("status.good"), "GOOD");
        assert_eq!(en.attr_name("ata.197"), "Current Pending Sectors");
        assert_eq!(de.num(1234567), "1.234.567");
        assert_eq!(en.num(999), "999");
        assert_eq!(de.bytes(1_000_000_000_000), "1,00 TB");
        assert_eq!(en.bytes(21_500_000_000_000), "21.5 TB");
    }
}
