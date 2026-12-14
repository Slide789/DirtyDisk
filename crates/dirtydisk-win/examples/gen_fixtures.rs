//! Writes the demo drives as a raw export into fixtures/, plus the expected
//! results. Run from the repository root:
//! `cargo run -p dirtydisk-win --example gen_fixtures`

use dirtydisk_core::analyze_scan;
use dirtydisk_win::demo::DemoBackend;
use dirtydisk_win::DiskBackend;
use serde_json::json;

fn main() {
    let mut raw = DemoBackend::new().scan().expect("demo scan");
    raw.created = 1_765_000_000;
    raw.app_version = "fixture".into();
    let report = analyze_scan(&raw, true);
    let expected: Vec<_> = report
        .drives
        .iter()
        .map(|d| {
            json!({
                "diskNumber": d.disk_number,
                "model": d.model,
                "health": d.assessment.health,
                "percent": d.assessment.percent,
                "reasons": d.assessment.reasons.iter().map(|r| r.key.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    std::fs::write(
        "fixtures/synthetic-demo.json",
        serde_json::to_string_pretty(&raw).unwrap() + "\n",
    )
    .unwrap();
    std::fs::write(
        "fixtures/synthetic-demo.expected.json",
        serde_json::to_string_pretty(&expected).unwrap() + "\n",
    )
    .unwrap();
}
