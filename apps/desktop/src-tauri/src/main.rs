// Tanpa jendela console di build release Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod background;
mod bookmarks;
mod commands;
mod edits;
mod ftp;
mod host_test;
mod hosts;
mod instance;
mod known_hosts;
mod local;
mod local_term;
mod logging;
mod network;
mod prompts;
mod sftp;
mod snippets;
mod ssh;
mod texts;
mod themes;
mod updates;
mod vault;
mod window;

use std::sync::Arc;
use std::time::Instant;

use tauri::{Manager, RunEvent};
use termul_core::AppPaths;
use termul_core::bookmarks::BookmarkStore;
use termul_core::config::ConfigStore;
use termul_core::profile::ProfileStore;
use termul_ssh::KnownHosts;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    // Sebelum thread apa pun dibuat. Editor dan aplikasi yang membuka salinan file server mewarisi lingkungan ini.
    let removed = termul_platform::environment::remove_risky();
    let paths = AppPaths::detect()?;
    // Sebelum file apa pun ditulis, termasuk log.
    let Some(instance) = instance::Instance::acquire(paths.config_dir())? else {
        return Ok(());
    };
    let app_log = logging::init(&paths.log_dir());
    log::info!("TermUL {} mulai", env!("CARGO_PKG_VERSION"));
    if !removed.is_empty() {
        log::info!("Variabel lingkungan dibuang: {}", removed.join(", "));
    }
    let profiles = Arc::new(ProfileStore::new(paths.profiles_file()));
    let known_hosts = Arc::new(KnownHosts::new(paths.known_hosts_file()));
    let certs = Arc::new(termul_sftp::ftp::KnownCerts::new(
        paths.ftps_known_certs_file(),
    ));
    let config = Arc::new(ConfigStore::new(paths.config_file()));
    // Dialog native bisa muncul sebelum UI memuat pengaturannya.
    let settings = config.load().settings;
    texts::set_language(&settings.language);
    prompts::set_icons(settings.icons);
    let vault = Arc::new(vault::Vault::new(
        &paths,
        Arc::new(prompts::WindowsKeyProtector),
        Arc::clone(&profiles),
    ));

    tauri::Builder::default()
        // Hanya dipakai dari Rust lewat update_install; webview tidak diberi izin plugin ini.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Installing::default())
        .manage(app_log)
        .manage(updates::RunningVersion::record(&config))
        .manage(edits::Edits::new(&paths, Arc::clone(&config)))
        .manage(BookmarkStore::new(paths.bookmarks_file()))
        .manage(snippets::SnippetFiles::new(&paths))
        .manage(Arc::new(local::Local::new(&paths)))
        .manage(edits::FileIcons::default())
        .manage(themes::Themes::new(&paths, Arc::clone(&config)))
        .manage(commands::BellLimit::default())
        .manage(config)
        .manage(Arc::clone(&profiles))
        .manage(hosts::Hosts::new(
            &paths,
            Arc::clone(&profiles),
            Arc::clone(&known_hosts),
        ))
        .manage(host_test::HostTests::new(
            Arc::clone(&profiles),
            Arc::clone(&known_hosts),
            Arc::clone(&vault),
        ))
        .manage(Arc::clone(&known_hosts))
        .manage(ssh::Sessions::new(
            profiles,
            known_hosts,
            Arc::clone(&certs),
            Arc::clone(&vault),
        ))
        .manage(certs)
        .manage(vault)
        .manage(prompts::NativePrompter::default())
        .manage(local_term::LocalShells::default())
        .manage(sftp::Dropped::default())
        .manage(paths)
        .setup(move |app| {
            app.state::<edits::Edits>().restore(app.handle());
            window::setup(app, started, &instance)?;
            // Lock-nya harus dipegang selama aplikasi berjalan.
            app.manage(instance);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::settings_load,
            commands::settings_save,
            commands::font_list,
            commands::terminal_bell,
            commands::clipboard_text,
            network::network_check,
            background::terminal_image,
            background::terminal_image_pick,
            logging::log_state,
            logging::log_open_folder,
            updates::update_check,
            updates::update_install,
            updates::update_open_page,
            window::window_ready,
            window::window_action,
            window::window_max_button_bounds,
            window::window_backdrop,
            window::window_color_scheme,
            prompts::dialog_colors,
            prompts::native_dialog_open,
            themes::theme_state,
            themes::theme_select,
            themes::theme_duplicate,
            hosts::host_list,
            hosts::host_change,
            hosts::host_save,
            hosts::host_delete,
            hosts::user_delete,
            hosts::user_save,
            hosts::host_import,
            hosts::host_import_file,
            hosts::host_export_preview,
            hosts::host_export,
            hosts::host_java_found,
            ftp::ftps_forget,
            known_hosts::known_host_list,
            known_hosts::known_host_remove,
            known_hosts::known_host_open_folder,
            host_test::host_test,
            host_test::host_test_stop,
            vault::vault_import,
            vault::vault_state,
            vault::vault_lock,
            vault::vault_unlock,
            vault::vault_remember,
            vault::secret_list,
            vault::secret_store,
            vault::secret_draft,
            vault::secret_draft_discard,
            vault::secret_remove,
            ssh::ssh_open,
            ssh::ssh_input,
            ssh::ssh_inject,
            ssh::ssh_inject_choices,
            ssh::ssh_resize,
            ssh::ssh_ack,
            ssh::ssh_close,
            local_term::shell_list,
            local_term::shell_open,
            sftp::sftp_list,
            sftp::sftp_download,
            sftp::sftp_upload,
            sftp::sftp_copy,
            hosts::host_quick_connect,
            sftp::sftp_delete,
            sftp::sftp_change,
            sftp::sftp_cancel,
            local::local_list,
            local::local_drives,
            local::local_open,
            local::local_reveal,
            local::local_change,
            local::local_delete,
            edits::edit_open,
            edits::edit_list,
            edits::edit_act,
            edits::editor_list,
            edits::editor_pick_program,
            edits::editor_save,
            edits::validation_hooks,
            commands::config_open_folder,
            bookmarks::bookmark_list,
            bookmarks::bookmark_save,
            snippets::snippet_list,
            snippets::snippet_save,
            snippets::snippet_change,
            snippets::snippet_for_tab,
            snippets::snippet_send,
            snippets::snippet_copy,
            snippets::snippet_java_found,
            snippets::snippet_import_java,
            snippets::snippet_import_file,
            snippets::snippet_export_preview,
            snippets::snippet_export,
            edits::file_icon,
            edits::open_with_list,
            edits::open_with_icon,
            edits::program_defaults,
            edits::program_default_remove,
        ])
        .build(tauri::generate_context!())?
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<edits::Edits>().clean();
            }
        });
    Ok(())
}
