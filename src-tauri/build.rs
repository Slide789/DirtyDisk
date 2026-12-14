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
    ]);
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(windows)
            .app_manifest(app),
    )
    .expect("failed to run tauri-build");
}
