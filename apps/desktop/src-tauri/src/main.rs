// Tanpa jendela console di build release Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod hosts;
mod logging;
mod prompts;
mod ssh;
mod themes;
mod vault;
mod window;

use std::sync::Arc;
use std::time::Instant;

use termul_core::AppPaths;
use termul_core::profile::ProfileStore;
use termul_ssh::KnownHosts;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    let paths = AppPaths::detect()?;
    logging::init(&paths.log_dir());
    log::info!("TermUL {} mulai", env!("CARGO_PKG_VERSION"));
    let profiles = Arc::new(ProfileStore::new(paths.profiles_file()));
    let known_hosts = Arc::new(KnownHosts::new(paths.known_hosts_file()));
    let vault = Arc::new(vault::Vault::new(&paths));

    tauri::Builder::default()
        .manage(themes::Themes::new(&paths))
        .manage(hosts::Hosts::new(
            &paths,
            Arc::clone(&profiles),
            Arc::clone(&known_hosts),
        ))
        .manage(ssh::Sessions::new(
            profiles,
            known_hosts,
            Arc::clone(&vault),
        ))
        .manage(vault)
        .manage(prompts::NativePrompter::default())
        .manage(paths)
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
            hosts::host_list,
            hosts::host_save,
            hosts::host_delete,
            hosts::host_import,
            vault::vault_import,
            ssh::ssh_open,
            ssh::ssh_input,
            ssh::ssh_resize,
            ssh::ssh_ack,
            ssh::ssh_close,
        ])
        .run(tauri::generate_context!())?;
    Ok(())
}
