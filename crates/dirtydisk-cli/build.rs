// Embeds a manifest that runs the CLI with the caller's rights (asInvoker).
// Without administrator rights it says so and exits with code 3 instead of
// raising a UAC prompt from inside a terminal.
use embed_manifest::manifest::ExecutionLevel;
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest(
            new_manifest("DirtyDisk.Cli").requested_execution_level(ExecutionLevel::AsInvoker),
        )
        .expect("unable to embed manifest");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
