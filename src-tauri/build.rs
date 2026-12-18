fn main() {
    let windows =
        tauri_build::WindowsAttributes::new().app_manifest(include_str!("dirtydisk.manifest"));
    let app = tauri_build::AppManifest::new().commands(&[
        "app_info",
        "scan",
        "get_settings",
        "set_settings",
        "export_raw",
        "history",
        "read_drive",
        "self_test_start",
        "self_test_abort",
        "set_native_strings",
        "get_autostart",
        "set_autostart",
        "set_tbw",
        "save_report",
        "check_update",
        "install_update",
        "open_release_page",
        "benchmark_run",
        "benchmark_cancel",
        "benchmarks",
        "volumes",
        "optimize_schedule",
        "volume_job",
        "volume_analysis",
        "volume_analyze",
        "volume_optimize",
        "volume_cancel",
    ]);
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(windows)
            .app_manifest(app),
    )
    .expect("failed to run tauri-build");
}
