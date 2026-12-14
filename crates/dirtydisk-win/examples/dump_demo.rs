//! Prints the analysed demo scan as JSON. The browser mock of the UI uses it:
//! `npm run mock` writes it to src/lib/mock/demo.json.

use dirtydisk_core::analyze_scan;
use dirtydisk_win::demo::DemoBackend;
use dirtydisk_win::DiskBackend;

fn main() {
    let b = DemoBackend::new();
    let mut raw = b.scan().expect("demo scan");
    raw.created = 0;
    let report = analyze_scan(&raw, true);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).expect("serialise")
    );
}
