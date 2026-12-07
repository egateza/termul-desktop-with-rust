fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Command yang terdaftar di sini hanya bisa dipanggil kalau diizinkan di capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&["app_info"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
