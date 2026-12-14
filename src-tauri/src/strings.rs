//! Texts for the tray and for notifications.
//!
//! All translations live in the frontend (de.json, en.json). The frontend
//! sends the few strings the native side needs whenever the language
//! changes; until then the keys themselves are shown.

use crate::AppState;
use tauri::{AppHandle, Manager};

pub fn get(app: &AppHandle, key: &str) -> String {
    app.state::<AppState>()
        .strings
        .read()
        .ok()
        .and_then(|s| s.get(key).cloned())
        .unwrap_or_else(|| key.to_string())
}

/// Replaces `{name}` placeholders.
pub fn format(template: &str, params: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (k, v) in params {
        out = out.replace(&format!("{{{k}}}"), v);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn formats_placeholders() {
        let s = super::format("{a} and {b}, {a}", &[("a", "1".into()), ("b", "2".into())]);
        assert_eq!(s, "1 and 2, 1");
    }
}
