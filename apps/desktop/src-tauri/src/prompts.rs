//! Pertanyaan selama menyambung, lewat dialog native. Secret dari sini langsung ke `termul-ssh`, tanpa webview.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use serde::Deserialize;
use tauri::{State, WebviewWindow};
use termul_core::Secret;
use termul_core::config::IconPack;
use termul_platform::dialog::{self, DialogError, Palette, Prompt, Reveal, Rgb};
use termul_platform::dpapi;
use termul_platform::open_file::{self, FileType};
use termul_sftp::ftp::Certificate;
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{Answer, Prompter, Target};
use termul_vault::{KeyProtector, KeyProtectorError};
use tokio::sync::Mutex;

use crate::texts;
use crate::vault::VaultDialogs;

static FLAT_ICONS: AtomicBool = AtomicBool::new(false);

/// Ikon di dialog native mengikuti paket ikon UI. Diisi bersama `texts::set_language`.
pub fn set_icons(icons: IconPack) {
    FLAT_ICONS.store(icons == IconPack::Flat, Ordering::Relaxed);
}

#[derive(Clone, Default)]
pub struct NativePrompter {
    owner: isize,
    /// Warna dialog dari tema yang sedang dipakai; dikirim UI setiap tema berganti.
    palette: Arc<RwLock<Palette>>,
    /// Satu dialog pada satu waktu, supaya user tidak mengisi password untuk server yang salah.
    turn: Arc<Mutex<()>>,
    /// Dialog yang sedang tampil. UI membacanya saat window kehilangan fokus: dialog milik aplikasi sendiri bukan
    /// berarti user pindah ke aplikasi lain (lihat kunci host sensitif di `TerminalView.tsx`).
    showing: Arc<AtomicUsize>,
}

/// Menghitung satu dialog yang sedang tampil, sampai di-drop (juga kalau dialognya panik).
struct Showing(Arc<AtomicUsize>);

impl Showing {
    fn start(count: &Arc<AtomicUsize>) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(Arc::clone(count))
    }
}

impl Drop for Showing {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl NativePrompter {
    pub fn for_window(&self, window: &WebviewWindow) -> Self {
        Self {
            owner: window_handle(window),
            palette: Arc::clone(&self.palette),
            turn: Arc::clone(&self.turn),
            showing: Arc::clone(&self.showing),
        }
    }

    /// Ada dialog native dari aplikasi ini yang sedang tampil.
    pub fn is_showing(&self) -> bool {
        self.showing.load(Ordering::SeqCst) > 0
    }

    /// Dialog berjalan di thread-nya sendiri. Kegagalan menampilkannya sama dengan jawaban "tidak".
    async fn show<T: Default + Send + 'static>(
        &self,
        dialog: impl FnOnce(isize) -> Result<T, DialogError> + Send + 'static,
    ) -> T {
        let owner = self.owner;
        // Ikut pindah ke thread dialog: kalau tab ditutup, dialognya masih terbuka dan dialog lain harus menunggu.
        let turn = Arc::clone(&self.turn).lock_owned().await;
        let showing = Arc::clone(&self.showing);
        let answer = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            let _showing = Showing::start(&showing);
            dialog(owner)
        });
        match answer.await {
            Ok(Ok(answer)) => answer,
            Ok(Err(error)) => {
                log::warn!("{error}");
                T::default()
            }
            Err(_) => T::default(),
        }
    }

    pub async fn pick_profile_file(&self) -> Option<PathBuf> {
        let texts = texts::current();
        let json = json_files(texts.profile_files);
        self.show(move |owner| open_file::pick(owner, texts.import_profiles, json))
            .await
    }

    pub async fn pick_snippet_file(&self) -> Option<PathBuf> {
        let texts = texts::current();
        let json = json_files(texts.snippet_files);
        self.show(move |owner| open_file::pick(owner, texts.import_snippets, json))
            .await
    }

    pub async fn save_snippet_file(&self, name: String) -> Option<PathBuf> {
        let texts = texts::current();
        let json = json_files(texts.snippet_files);
        self.show(move |owner| open_file::save(owner, texts.export_snippets, &name, json))
            .await
    }

    pub async fn pick_image_file(&self) -> Option<PathBuf> {
        let texts = texts::current();
        let images = FileType {
            label: texts.image_files,
            pattern: "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp",
        };
        self.show(move |owner| open_file::pick(owner, texts.terminal_image, images))
            .await
    }

    pub async fn save_profile_file(&self, name: String) -> Option<PathBuf> {
        let texts = texts::current();
        let json = json_files(texts.profile_files);
        self.show(move |owner| open_file::save(owner, texts.export_profiles, &name, json))
            .await
    }

    pub async fn pick_download_folder(&self) -> Option<PathBuf> {
        let title = texts::current().download_to;
        self.show(move |owner| open_file::pick_folder(owner, title))
            .await
    }

    pub async fn pick_upload_files(&self) -> Vec<PathBuf> {
        let title = texts::current().upload_files;
        self.show(move |owner| open_file::pick_files(owner, title))
            .await
    }

    pub async fn pick_upload_folder(&self) -> Option<PathBuf> {
        let title = texts::current().upload_folder;
        self.show(move |owner| open_file::pick_folder(owner, title))
            .await
    }

    /// `existing` tidak boleh kosong. `place` adalah tempat file itu berada.
    pub async fn overwrite(&self, place: &str, existing: &[String]) -> bool {
        let texts = texts::current();
        let message = (texts.overwrite)(&printable(place), &item_list(existing));
        self.confirm(texts.overwrite_title, message).await
    }

    /// `place` adalah alamat server.
    pub async fn delete_files(&self, place: &str, paths: &[String]) -> bool {
        let texts = texts::current();
        let message = (texts.delete_remote)(paths.len(), &printable(place), &item_list(paths));
        self.confirm(texts.delete_remote_title, message).await
    }

    pub async fn pick_editor(&self) -> Option<PathBuf> {
        let texts = texts::current();
        let programs = FileType {
            label: texts.program_files,
            pattern: "*.exe",
        };
        self.show(move |owner| open_file::pick(owner, texts.pick_editor, programs))
            .await
    }

    /// File yang tidak bisa disimpan user yang login. `true` = edit lewat sudo, `false` = lihat saja.
    pub async fn edit_as_root(&self, place: &str, path: &str) -> bool {
        let texts = texts::current();
        let message = (texts.edit_root)(&printable(place), &item_list(&[path.to_owned()]));
        self.confirm(texts.edit_root_title, message).await
    }

    /// Untuk satu kali memasang file lewat sudo. Tidak disimpan.
    pub async fn sudo_password(&self, place: &str) -> Option<Secret> {
        let texts = texts::current();
        self.ask(texts.sudo_title, (texts.sudo)(&printable(place)))
            .await
    }

    /// Program dan argumen editor yang baru, sebelum disimpan.
    pub async fn confirm_editors(&self, editors: &[termul_core::editors::Editor]) -> bool {
        let texts = texts::current();
        let mut message = format!("{}\n\n", texts.editors_intro);
        for editor in editors.iter().take(5) {
            let arguments = if editor.arguments.is_empty() {
                texts.editors_file_argument
            } else {
                &editor.arguments
            };
            message += &format!(
                "{}\n{}\n{}\n\n",
                printable(&editor.name),
                printable(&editor.program),
                (texts.editors_arguments)(&printable(arguments))
            );
        }
        if editors.len() > 5 {
            message += &format!("{}\n\n", (texts.more)(editors.len() - 5));
        }
        message += texts.editors_question;
        self.confirm(texts.editors_title, message).await
    }

    /// File yang diedit user sudah berubah di server. `is_gone` kalau sudah dihapus.
    pub async fn replace_changed(&self, place: &str, path: &str, is_gone: bool) -> bool {
        let texts = texts::current();
        let list = item_list(&[path.to_owned()]);
        let message = (texts.changed)(&list, &printable(place), is_gone);
        self.confirm(texts.changed_title, message).await
    }

    /// File berukuran `size` byte, di atas [`termul_sftp::edit::LARGE_SIZE`]. `opening` saat akan dibuka, selain itu
    /// saat akan diunggah setelah disimpan.
    pub async fn large_edit(&self, place: &str, path: &str, size: u64, opening: bool) -> bool {
        let texts = texts::current();
        let megabytes = size.div_ceil(1024 * 1024);
        let list = item_list(&[path.to_owned()]);
        let message = (texts.large)(megabytes, &list, &printable(place), opening);
        self.confirm(texts.large_title, message).await
    }

    pub async fn discard_edit(&self, place: &str, path: &str) -> bool {
        let texts = texts::current();
        let message = (texts.discard)(&item_list(&[path.to_owned()]), &printable(place));
        self.confirm(texts.discard_title, message).await
    }

    /// Salin antar-server. `source` dan `target` nama host; `paths` di server sumber.
    pub async fn copy_between(
        &self,
        source: &str,
        paths: &[String],
        target: &str,
        address: &str,
        directory: &str,
        sensitive: bool,
    ) -> bool {
        let texts = texts::current();
        let message = (texts.copy)(
            &printable(source),
            &item_list(paths),
            &printable(target),
            &printable(address),
            &printable(directory),
            sensitive,
        );
        self.confirm(texts.copy_title, message).await
    }

    pub async fn delete_local(&self, paths: &[String]) -> bool {
        let texts = texts::current();
        let message = (texts.delete_local)(paths.len(), &item_list(paths));
        self.confirm(texts.delete_local_title, message).await
    }

    pub async fn plain_ftp(&self, host: &str) -> bool {
        let texts = texts::current();
        self.confirm(texts.plain_ftp_title, (texts.plain_ftp)(host))
            .await
    }

    /// Sertifikat FTPS yang tidak lolos validasi OS, misalnya self-signed (TOFU, ADR 0018).
    pub async fn trust_certificate(&self, certificate: &Certificate) -> bool {
        let texts = texts::current();
        let message = (texts.certificate)(
            &certificate.host,
            certificate.port,
            &certificate.reason,
            &certificate.fingerprint,
            &certificate.fingerprint_hex,
        );
        self.confirm(texts.certificate_title, message).await
    }

    pub async fn forget_host_keys(&self, message: String) -> bool {
        self.confirm(texts::current().forget_title, message).await
    }

    fn palette(&self) -> Palette {
        *self.palette.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn confirm(&self, title: &'static str, message: String) -> Answer<'_, bool> {
        let palette = self.palette();
        let texts = texts::current();
        Box::pin(self.show(move |owner| {
            let prompt = Prompt {
                title,
                message: &message,
                accept: texts.yes,
                reject: texts.no,
                palette,
            };
            dialog::confirm_risky(owner, prompt)
        }))
    }

    fn ask(&self, title: &'static str, message: String) -> Answer<'_, Option<Secret>> {
        let palette = self.palette();
        let texts = texts::current();
        Box::pin(async move {
            let secret = self
                .show(move |owner| {
                    let prompt = Prompt {
                        title,
                        message: &message,
                        accept: texts.ok,
                        reject: texts.cancel,
                        palette,
                    };
                    let reveal = Reveal {
                        show: texts.show_secret,
                        hide: texts.hide_secret,
                        flat: FLAT_ICONS.load(Ordering::Relaxed),
                    };
                    dialog::ask_secret(owner, prompt, reveal)
                })
                .await;
            secret.map(Secret::from)
        })
    }
}

impl Prompter for NativePrompter {
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        let texts = texts::current();
        let message = (texts.new_host)(
            &host_key.host_label(),
            &host_key.algorithm,
            &host_key.fingerprint,
        );
        self.confirm(texts.new_host_title, message)
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        let texts = texts::current();
        let message = retry(attempt) + &(texts.password)(&target.address());
        self.ask(texts.password_title, message)
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        let texts = texts::current();
        let file = key_file
            .file_name()
            .unwrap_or_default()
            .display()
            .to_string();
        let message = retry(attempt) + &(texts.passphrase)(&file, &target.address());
        self.ask(texts.passphrase_title, message)
    }
}

impl VaultDialogs for NativePrompter {
    fn master_password<'a>(&'a self, purpose: &'a str, attempt: u32) -> Answer<'a, Option<Secret>> {
        let texts = texts::current();
        let wrong = if attempt > 1 {
            format!("{}\n", texts.wrong_master_password)
        } else {
            String::new()
        };
        self.ask(
            texts.open_vault_title,
            wrong + &(texts.master_password)(purpose),
        )
    }

    fn replace_vault(&self) -> Answer<'_, bool> {
        let texts = texts::current();
        self.confirm(texts.replace_vault_title, texts.replace_vault.to_owned())
    }

    fn create_vault(&self) -> Answer<'_, bool> {
        let texts = texts::current();
        self.confirm(texts.create_vault_title, texts.create_vault.to_owned())
    }

    fn new_master_password(&self, problem: Option<String>) -> Answer<'_, Option<Secret>> {
        let texts = texts::current();
        let problem = problem.map(|text| text + "\n").unwrap_or_default();
        self.ask(
            texts.create_vault_title,
            problem + texts.new_master_password,
        )
    }

    fn repeat_master_password(&self) -> Answer<'_, Option<Secret>> {
        let texts = texts::current();
        self.ask(
            texts.create_vault_title,
            texts.repeat_master_password.to_owned(),
        )
    }

    fn new_secret<'a>(&'a self, label: &'a str) -> Answer<'a, Option<Secret>> {
        let texts = texts::current();
        self.ask(texts.save_secret_title, (texts.new_secret)(label))
    }

    fn remove_secret<'a>(&'a self, label: &'a str) -> Answer<'a, bool> {
        let texts = texts::current();
        self.confirm(texts.remove_secret_title, (texts.remove_secret)(label))
    }
}

fn json_files(label: &'static str) -> FileType<'static> {
    FileType {
        label,
        pattern: "*.json",
    }
}

/// Warna tema untuk dialog native, dalam bentuk `#RRGGBB`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DialogColors {
    dark: bool,
    background: String,
    foreground: String,
    field: String,
    border: String,
    accent: String,
    on_accent: String,
    danger: String,
    radius: u8,
}

impl DialogColors {
    fn palette(&self) -> Option<Palette> {
        Some(Palette {
            dark: self.dark,
            background: Rgb::parse(&self.background)?,
            foreground: Rgb::parse(&self.foreground)?,
            field: Rgb::parse(&self.field)?,
            border: Rgb::parse(&self.border)?,
            accent: Rgb::parse(&self.accent)?,
            on_accent: Rgb::parse(&self.on_accent)?,
            danger: Rgb::parse(&self.danger)?,
            radius: self.radius,
        })
    }
}

/// Dialog native mengikuti warna tema. Warna yang membuat teks sulit dibaca diganti warna bawaan, supaya peringatan
/// keamanan tetap terbaca apa pun yang dikirim webview.
#[tauri::command]
pub fn dialog_colors(
    prompter: State<'_, NativePrompter>,
    colors: DialogColors,
) -> Result<(), String> {
    let palette = colors
        .palette()
        .ok_or_else(|| "Warna dialog tidak valid".to_owned())?;
    let palette = palette.readable().unwrap_or_else(|fallback| {
        log::warn!("Warna tema kurang kontras untuk dialog; dialog memakai warna bawaan");
        fallback
    });
    *prompter
        .palette
        .write()
        .unwrap_or_else(PoisonError::into_inner) = palette;
    Ok(())
}

/// Window kehilangan fokus karena dialog native aplikasi ini, bukan karena user pindah ke aplikasi lain.
#[tauri::command]
pub fn native_dialog_open(prompter: State<'_, NativePrompter>) -> bool {
    prompter.is_showing()
}

/// "Ingat di PC ini" lewat DPAPI: hanya akun Windows ini yang bisa membuka key-nya.
pub struct WindowsKeyProtector;

impl KeyProtector for WindowsKeyProtector {
    fn is_available(&self) -> bool {
        cfg!(windows)
    }

    fn protect(&self, key: &Secret) -> Result<Vec<u8>, KeyProtectorError> {
        dpapi::protect(key.expose()).map_err(|_| KeyProtectorError::Failed)
    }

    fn unprotect(&self, blob: &[u8]) -> Result<Secret, KeyProtectorError> {
        let key = dpapi::unprotect(blob).map_err(|_| KeyProtectorError::Failed)?;
        Ok(Secret::from(key))
    }

    fn blob_suffix(&self) -> &'static str {
        ".dpapi"
    }
}

/// Satu nama atau path per baris. Yang panjang dipotong di tengah, karena awal dan akhirnya yang membedakan.
fn item_list(items: &[String]) -> String {
    const SHOWN: usize = 6;
    const LENGTH: usize = 80;
    let mut list = String::new();
    for item in items.iter().take(SHOWN) {
        let text: Vec<char> = printable(item).chars().collect();
        if text.len() > LENGTH {
            list.extend(&text[..LENGTH / 2]);
            list.push('…');
            list.extend(&text[text.len() - LENGTH / 2..]);
        } else {
            list.extend(text);
        }
        list.push('\n');
    }
    if items.len() > SHOWN {
        list += &format!("{}\n", (texts::current().more)(items.len() - SHOWN));
    }
    list
}

/// Nama dari server untuk dialog dan log. Baris baru bisa memalsukan baris log atau isi dialog, dan pembalik arah teks bisa
/// membuat sebuah nama terlihat sebagai nama lain.
pub fn printable(text: &str) -> String {
    let is_hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.replace(is_hidden, "?")
}

fn retry(attempt: u32) -> String {
    if attempt > 1 {
        format!("{}\n", texts::current().retry)
    } else {
        String::new()
    }
}

#[cfg(windows)]
pub fn window_handle(window: &WebviewWindow) -> isize {
    window.hwnd().map_or(0, |hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
pub fn window_handle(_window: &WebviewWindow) -> isize {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dialog_dihitung_selama_tampil() {
        let prompter = NativePrompter::default();
        assert!(!prompter.is_showing());
        let seen = prompter.clone();
        assert!(prompter.show(move |_| Ok(seen.is_showing())).await);
        assert!(!prompter.is_showing());

        let failed: bool = prompter.show(|_| Err(DialogError::Failed)).await;
        assert!(!failed);
        assert!(!prompter.is_showing());
    }

    fn colors(foreground: &str) -> DialogColors {
        DialogColors {
            dark: true,
            background: "#16181D".to_owned(),
            foreground: foreground.to_owned(),
            field: "#16181D".to_owned(),
            border: "#30343D".to_owned(),
            accent: "#4B9EFF".to_owned(),
            on_accent: "#000000".to_owned(),
            danger: "#F14C4C".to_owned(),
            radius: 3,
        }
    }

    #[test]
    fn daftar_di_dialog_tetap_pendek_dan_tidak_bisa_dipalsukan() {
        let items: Vec<_> = (0..8)
            .map(|index| format!("/srv/{index}{}akhir{index}", "x".repeat(200)))
            .collect();
        let list = item_list(&items);
        assert!(list.contains("/srv/5x") && list.contains("xakhir5\n"));
        assert!(!list.contains("/srv/6x") && list.ends_with("dan 2 lainnya\n"));
        assert!(list.chars().count() < 600);

        let forged = ["a\n\nTimpa? b\u{202e}gpj.exe".to_owned()];
        assert_eq!(item_list(&forged), "a??Timpa? b?gpj.exe\n");
    }

    #[test]
    fn warna_tema_dipakai_dialog() {
        let palette = colors("#E6E6E6").palette();
        assert_eq!(palette, Some(Palette::DARK));
    }

    #[test]
    fn warna_yang_bukan_hex_ditolak() {
        assert_eq!(colors("red").palette(), None);
        assert_eq!(colors("#E6E6E6; x").palette(), None);
    }

    #[test]
    fn json_dengan_field_asing_ditolak() {
        let json = r##"{"dark":true,"background":"#000000","foreground":"#FFFFFF","field":"#000000",
            "border":"#333333","accent":"#4B9EFF","onAccent":"#000000","danger":"#F14C4C","radius":3,"html":"<b>"}"##;
        assert!(serde_json::from_str::<DialogColors>(json).is_err());
    }
}
