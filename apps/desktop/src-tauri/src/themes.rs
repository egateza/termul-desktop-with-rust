//! Daftar tema, pilihan user, dan pemantauan folder tema.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;
use termul_core::AppPaths;
use termul_core::config::ConfigStore;
use termul_core::theme::{DEFAULT_THEME, Theme, ThemeProblem, ThemeStore};

/// Dicek berkala, bukan lewat notifikasi OS: foldernya kecil dan mungkin belum ada saat aplikasi dibuka.
const POLL: Duration = Duration::from_millis(700);

pub struct Themes {
    store: ThemeStore,
    config: ConfigStore,
    /// Nomor pemantau yang berlaku. Pemantau lama berhenti saat UI dimuat ulang.
    watcher: Arc<AtomicU64>,
}

impl Themes {
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            store: ThemeStore::new(paths.themes_dir()),
            config: ConfigStore::new(paths.config_file()),
            watcher: Arc::default(),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct ThemeCatalog {
    themes: Vec<Theme>,
    problems: Vec<ThemeProblem>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeState {
    catalog: ThemeCatalog,
    /// Bisa menunjuk tema yang filenya sedang rusak atau hilang; UI memakai `default_id` sampai filenya kembali.
    selected: String,
    default_id: &'static str,
}

#[derive(Serialize)]
pub struct ThemeCopy {
    id: String,
    path: String,
    catalog: ThemeCatalog,
}

fn catalog(store: &ThemeStore) -> ThemeCatalog {
    let list = store.list();
    ThemeCatalog {
        themes: list.themes,
        problems: list.problems,
    }
}

/// Keadaan saat ini. `on_change` dipanggil setiap kali isi folder tema berubah.
#[tauri::command(async)]
pub fn theme_state(
    themes: State<'_, Themes>,
    on_change: Channel<ThemeCatalog>,
) -> Result<ThemeState, String> {
    // Diambil sebelum daftar dibaca, supaya perubahan di antaranya tetap terdeteksi.
    let seen = themes.store.fingerprint();
    let state = ThemeState {
        catalog: catalog(&themes.store),
        selected: themes
            .config
            .load()
            .theme
            .unwrap_or_else(|| DEFAULT_THEME.to_owned()),
        default_id: DEFAULT_THEME,
    };
    watch(&themes, seen, on_change);
    Ok(state)
}

fn watch(
    themes: &Themes,
    mut seen: termul_core::theme::Fingerprint,
    on_change: Channel<ThemeCatalog>,
) {
    let current = Arc::clone(&themes.watcher);
    let ticket = current.fetch_add(1, Ordering::Relaxed) + 1;
    let store = themes.store.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(POLL);
            if current.load(Ordering::Relaxed) != ticket {
                return;
            }
            let now = store.fingerprint();
            if now != seen {
                seen = now;
                if on_change.send(catalog(&store)).is_err() {
                    return;
                }
            }
        }
    });
}

#[tauri::command(async)]
pub fn theme_select(themes: State<'_, Themes>, id: String) -> Result<(), String> {
    if !themes.store.list().themes.iter().any(|t| t.id == id) {
        return Err("Tema tidak ditemukan".to_owned());
    }
    themes
        .config
        .update(|config| config.theme = Some(id))
        .map_err(|error| error.to_string())
}

/// Membuat salinan yang bisa diedit di folder tema user.
#[tauri::command(async)]
pub fn theme_duplicate(themes: State<'_, Themes>, id: String) -> Result<ThemeCopy, String> {
    let (id, path) = themes
        .store
        .duplicate(&id)
        .map_err(|error| error.to_string())?;
    Ok(ThemeCopy {
        id,
        path: path.display().to_string(),
        catalog: catalog(&themes.store),
    })
}
