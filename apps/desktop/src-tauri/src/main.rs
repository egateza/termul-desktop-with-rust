// Tanpa jendela console di build release Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod prompts;
mod ssh;
mod stress;
mod themes;
mod window;

use std::time::Instant;

use termul_core::AppPaths;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let paths = AppPaths::detect()?;

    tauri::Builder::default()
        .manage(themes::Themes::new(&paths))
        .manage(ssh::Sessions::new(&paths))
        .manage(paths)
        .manage(stress::Sessions::default())
        .setup(move |app| window::setup(app, started))
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            window::window_ready,
            window::window_action,
            window::window_max_button_bounds,
            window::window_backdrop,
            window::window_color_scheme,
            themes::theme_state,
            themes::theme_select,
            themes::theme_duplicate,
            ssh::ssh_open,
            ssh::ssh_input,
            ssh::ssh_resize,
            ssh::ssh_ack,
            ssh::ssh_close,
            stress::stress_open,
            stress::stress_close,
            stress::stress_flood,
            stress::stress_ack,
            stress::stress_input,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
