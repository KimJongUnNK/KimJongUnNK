fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(&["save_credentials", "store_credentials", "load_credentials"])),
    )
    .expect("tauri-build ist gescheitert");
}
