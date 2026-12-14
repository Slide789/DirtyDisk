//! Prints the analysed demo scan plus its invented history as JSON, with
//! timestamps relative to "now" = 0. The browser mock of the UI uses it:
//! `npm run mock` writes it to src/lib/mock/demo.json.

use dirtydisk_core::analyze_scan;
use dirtydisk_core::forecast::forecast;
use dirtydisk_core::model::Media;
use dirtydisk_core::trend::trends;
use dirtydisk_win::demo::DemoBackend;
use dirtydisk_win::demo_history::{demo_series, demo_tbw};
use dirtydisk_win::DiskBackend;
use serde_json::json;
use std::collections::BTreeMap;

fn main() {
    let b = DemoBackend::new();
    let mut raw = b.scan().expect("demo scan");
    raw.created = 0;
    let mut report = analyze_scan(&raw, true);
    let mut history = BTreeMap::new();
    for d in &mut report.drives {
        if d.smart_unavailable() {
            continue;
        }
        let series = demo_series(d, 0);
        d.trends = trends(&series);
        d.summary.temperature_max_today_c = series
            .iter()
            .filter(|s| s.ts > -12 * 3600)
            .filter_map(|s| s.temperature)
            .max();
        if d.media == Media::Ssd {
            d.forecast = Some(forecast(&series, 0, demo_tbw(d)));
        }
        history.insert(d.identity.clone(), series);
    }
    let out = json!({ "scan": report, "history": history });
    println!("{}", serde_json::to_string(&out).expect("serialise"));
}
