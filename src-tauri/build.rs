fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .windows_attributes(
                tauri_build::WindowsAttributes::new().window_icon_path("icons/icon.ico"),
            )
            .app_manifest(tauri_build::AppManifest::new().commands(&[
                "sync_playback_state",
                "clear_presence",
                "update_presence",
            ])),
    )
    .expect("failed to run tauri-build");
}
