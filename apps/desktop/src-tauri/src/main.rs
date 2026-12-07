// Tanpa jendela console di build release Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use termul_core::AppPaths;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = AppPaths::detect()?;

    tauri::Builder::default()
        .manage(paths)
        .invoke_handler(tauri::generate_handler![commands::app_info])
        .run(tauri::generate_context!())?;
    Ok(())
}
