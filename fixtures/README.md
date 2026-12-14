# Fixtures

Raw exports (`dirtydisk-raw/1` JSON) that the tests run through the analysis.

- `synthetic-demo.json` holds the demo drives. Every buffer in it was built from the public specs (ATA/ACS, NVMe Base Specification) by `dirtydisk_core::synth`. Regenerate it with `cargo run -p dirtydisk-win --example gen_fixtures`.
- `*.expected.json` lists the expected status, percentage and reasons per drive.

To add a real drive, export the raw data in the app (Settings → Export raw data, with masked serial numbers), drop the file here and add an `.expected.json` next to it.
