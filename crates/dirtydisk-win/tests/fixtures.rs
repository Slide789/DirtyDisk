//! Runs every raw export in fixtures/ through the analysis and compares the
//! result with the matching `*.expected.json`.

use dirtydisk_core::{analyze_scan, RawScan};
use serde_json::Value;
use std::path::Path;

#[test]
fn fixtures_match_expectations() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("fixtures dir") {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".json") || name.ends_with(".expected.json") {
            continue;
        }
        let raw: RawScan = serde_json::from_str(&std::fs::read_to_string(&path).unwrap())
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let report = analyze_scan(&raw, false);
        let exp_path = path.with_file_name(name.replace(".json", ".expected.json"));
        let Ok(exp) = std::fs::read_to_string(&exp_path) else {
            // A fixture without expectations must at least parse.
            continue;
        };
        let exp: Vec<Value> = serde_json::from_str(&exp).unwrap();
        assert_eq!(exp.len(), report.drives.len(), "{name}: drive count");
        for (e, d) in exp.iter().zip(&report.drives) {
            assert_eq!(e["model"], d.model.as_str(), "{name}");
            assert_eq!(
                e["health"],
                serde_json::to_value(d.assessment.health).unwrap(),
                "{name}: {}",
                d.model
            );
            assert_eq!(
                e["percent"],
                serde_json::to_value(d.assessment.percent).unwrap(),
                "{name}: {}",
                d.model
            );
            let keys: Vec<&str> = d
                .assessment
                .reasons
                .iter()
                .map(|r| r.key.as_str())
                .collect();
            let exp_keys: Vec<&str> = e["reasons"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap())
                .collect();
            assert_eq!(exp_keys, keys, "{name}: {}", d.model);
        }
        checked += 1;
    }
    assert!(checked > 0, "no fixtures checked");
}
