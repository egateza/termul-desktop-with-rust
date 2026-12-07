fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Command yang terdaftar di sini hanya bisa dipanggil kalau diizinkan di capabilities/.
    let manifest = tauri_build::AppManifest::new().commands(&[
        "app_info",
        "window_ready",
        "window_action",
        "window_max_button_bounds",
        "window_backdrop",
        "window_color_scheme",
        "theme_state",
        "theme_select",
        "theme_duplicate",
        "ssh_open",
        "ssh_input",
        "ssh_resize",
        "ssh_ack",
        "ssh_close",
        "stress_open",
        "stress_close",
        "stress_flood",
        "stress_ack",
        "stress_input",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))?;
    Ok(())
}
