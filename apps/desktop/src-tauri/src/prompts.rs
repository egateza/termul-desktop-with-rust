//! Pertanyaan selama menyambung, lewat dialog native. Secret dari sini langsung ke `termul-ssh`, tanpa webview.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use serde::Deserialize;
use tauri::{State, WebviewWindow};
use termul_core::Secret;
use termul_platform::dialog::{self, DialogError, Palette, Rgb, SecretPrompt};
use termul_platform::dpapi;
use termul_platform::open_file::{self, FileType};
use termul_sftp::ftp::Certificate;
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{Answer, Prompter, Target};
use termul_vault::{KeyProtector, KeyProtectorError};
use tokio::sync::Mutex;

use crate::vault::VaultDialogs;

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
        let json = FileType {
            label: "File profil TermUL (*.json)",
            pattern: "*.json",
        };
        self.show(move |owner| open_file::pick(owner, "Impor profil", json))
            .await
    }

    pub async fn pick_snippet_file(&self) -> Option<PathBuf> {
        let json = FileType {
            label: "File snippet TermUL (*.json)",
            pattern: "*.json",
        };
        self.show(move |owner| open_file::pick(owner, "Impor snippet", json))
            .await
    }

    pub async fn save_snippet_file(&self, name: String) -> Option<PathBuf> {
        let json = FileType {
            label: "File snippet TermUL (*.json)",
            pattern: "*.json",
        };
        self.show(move |owner| open_file::save(owner, "Ekspor snippet", &name, json))
            .await
    }

    pub async fn pick_image_file(&self) -> Option<PathBuf> {
        let images = FileType {
            label: "Gambar (*.png, *.jpg, *.webp, *.gif, *.bmp)",
            pattern: "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp",
        };
        self.show(move |owner| open_file::pick(owner, "Gambar latar terminal", images))
            .await
    }

    pub async fn save_profile_file(&self, name: String) -> Option<PathBuf> {
        let json = FileType {
            label: "File profil TermUL (*.json)",
            pattern: "*.json",
        };
        self.show(move |owner| open_file::save(owner, "Ekspor profil", &name, json))
            .await
    }

    pub async fn pick_download_folder(&self) -> Option<PathBuf> {
        self.show(move |owner| open_file::pick_folder(owner, "Unduh ke folder"))
            .await
    }

    pub async fn pick_upload_files(&self) -> Vec<PathBuf> {
        self.show(move |owner| open_file::pick_files(owner, "Unggah file"))
            .await
    }

    pub async fn pick_upload_folder(&self) -> Option<PathBuf> {
        self.show(move |owner| open_file::pick_folder(owner, "Unggah folder"))
            .await
    }

    /// `existing` tidak boleh kosong. `place` adalah tempat file itu berada.
    pub async fn overwrite(&self, place: &str, existing: &[String]) -> bool {
        let message = format!(
            "Sudah ada di {}:\n\n{}\nTimpa? Di dalam folder, hanya file bernama sama yang ditimpa.",
            printable(place),
            item_list(existing)
        );
        self.confirm("Timpa file", message).await
    }

    /// `place` adalah alamat server.
    pub async fn delete_files(&self, place: &str, paths: &[String]) -> bool {
        let message = format!(
            "Hapus {} item ini dari {}?\n\n{}\nFolder dihapus beserta seluruh isinya, dan tidak bisa dikembalikan.",
            paths.len(),
            printable(place),
            item_list(paths)
        );
        self.confirm("Hapus file di server", message).await
    }

    pub async fn pick_editor(&self) -> Option<PathBuf> {
        let programs = FileType {
            label: "Program (*.exe)",
            pattern: "*.exe",
        };
        self.show(move |owner| open_file::pick(owner, "Pilih editor", programs))
            .await
    }

    /// File yang tidak bisa disimpan user yang login. `true` = edit lewat sudo, `false` = lihat saja.
    pub async fn edit_as_root(&self, place: &str, path: &str) -> bool {
        let message = format!(
            "File ini tidak bisa disimpan {}:\n\n{}\nEdit sebagai root dengan sudo? Setiap simpan dipasang lewat sudo, dengan \
             backup di /var/backups/termul dan validasi seperti nginx -t kalau ada. Kalau tidak, file dibuka sebagai Lihat saja.",
            printable(place),
            item_list(&[path.to_owned()]),
        );
        self.confirm("Edit sebagai root", message).await
    }

    /// Untuk satu kali memasang file lewat sudo. Tidak disimpan.
    pub async fn sudo_password(&self, place: &str) -> Option<Secret> {
        let message = format!("Password sudo untuk {}. Tidak disimpan.", printable(place));
        self.ask("Password sudo", message).await
    }

    /// Program dan argumen editor yang baru, sebelum disimpan.
    pub async fn confirm_editors(&self, editors: &[termul_core::editors::Editor]) -> bool {
        let mut message =
            String::from("TermUL akan menjalankan program ini untuk membuka file dari server:\n\n");
        for editor in editors.iter().take(5) {
            let arguments = if editor.arguments.is_empty() {
                "(path file)"
            } else {
                &editor.arguments
            };
            message += &format!(
                "{}\n{}\nArgumen: {}\n\n",
                printable(&editor.name),
                printable(&editor.program),
                printable(arguments)
            );
        }
        if editors.len() > 5 {
            message += &format!("dan {} lainnya\n\n", editors.len() - 5);
        }
        message += "Simpan? Pastikan ini program yang Anda pilih sendiri.";
        self.confirm("Simpan editor", message).await
    }

    /// File yang diedit user sudah berubah di server. `is_gone` kalau sudah dihapus.
    pub async fn replace_changed(&self, place: &str, path: &str, is_gone: bool) -> bool {
        let (what, question) = if is_gone {
            ("sudah dihapus", "Buat lagi dengan versi Anda?")
        } else {
            (
                "sudah diubah di server sejak Anda membukanya",
                "Timpa dengan versi Anda?",
            )
        };
        let message = format!(
            "File ini {what}:\n\n{}{}\n\n{question} Kalau tidak, perubahan Anda tetap tersimpan di komputer ini dan bisa \
             diunggah lagi dari daftar file yang diedit.",
            item_list(&[path.to_owned()]),
            printable(place),
        );
        self.confirm("File berubah di server", message).await
    }

    pub async fn discard_edit(&self, place: &str, path: &str) -> bool {
        let message = format!(
            "Perubahan Anda di file ini belum terunggah:\n\n{}{}\n\nBuang perubahan itu? Tidak bisa dikembalikan.",
            item_list(&[path.to_owned()]),
            printable(place),
        );
        self.confirm("Buang perubahan", message).await
    }

    pub async fn delete_local(&self, paths: &[String]) -> bool {
        let message = format!(
            "Pindahkan {} item ini ke Recycle Bin?\n\n{}\nFolder ikut dipindah beserta seluruh isinya.",
            paths.len(),
            item_list(paths)
        );
        self.confirm("Hapus file di PC", message).await
    }

    pub async fn plain_ftp(&self, host: &str) -> bool {
        let message = format!(
            "FTP biasa mengirim username, password, dan isi file ke {host} tanpa enkripsi. Siapa pun di jaringan yang \
             sama bisa membacanya.\n\nPakai FTPS kalau server mendukungnya. Tetap simpan dengan FTP biasa?"
        );
        self.confirm("FTP tanpa enkripsi", message).await
    }

    /// Sertifikat FTPS yang tidak lolos validasi OS, misalnya self-signed (TOFU, ADR 0018).
    pub async fn trust_certificate(&self, certificate: &Certificate) -> bool {
        let message = format!(
            "Sertifikat FTPS {}:{} tidak lolos pemeriksaan: {}.\n\n{}\n{}\n\n\
             Cocokkan fingerprint di atas dengan milik server. Percayai dan simpan?",
            certificate.host,
            certificate.port,
            certificate.reason,
            certificate.fingerprint,
            certificate.fingerprint_hex,
        );
        self.confirm("Sertifikat FTPS baru", message).await
    }

    pub async fn forget_host_keys(&self, message: String) -> bool {
        self.confirm("Hapus host key", message).await
    }

    fn palette(&self) -> Palette {
        *self.palette.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn confirm(&self, title: &'static str, message: String) -> Answer<'_, bool> {
        let palette = self.palette();
        Box::pin(self.show(move |owner| dialog::confirm_risky(owner, title, &message, palette)))
    }

    fn ask(&self, title: &'static str, message: String) -> Answer<'_, Option<Secret>> {
        let palette = self.palette();
        Box::pin(async move {
            let secret = self
                .show(move |owner| {
                    let prompt = SecretPrompt {
                        title,
                        message: &message,
                        palette,
                    };
                    dialog::ask_secret(owner, prompt)
                })
                .await;
            secret.map(Secret::from)
        })
    }
}

impl Prompter for NativePrompter {
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        let message = format!(
            "Server {} belum pernah disambung dari aplikasi ini.\n\n{}\n{}\n\n\
             Cocokkan fingerprint di atas dengan milik server. Percayai dan simpan?",
            host_key.host_label(),
            host_key.algorithm,
            host_key.fingerprint,
        );
        self.confirm("Host baru", message)
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        self.ask(
            "Password login",
            format!("{}Password untuk {}", retry(attempt), target.address()),
        )
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        let file = key_file.file_name().unwrap_or_default().display();
        self.ask(
            "Passphrase private key",
            format!(
                "{}Passphrase key {file} untuk {}",
                retry(attempt),
                target.address()
            ),
        )
    }
}

impl VaultDialogs for NativePrompter {
    fn master_password<'a>(&'a self, purpose: &'a str, attempt: u32) -> Answer<'a, Option<Secret>> {
        let wrong = if attempt > 1 {
            "Master password salah, coba lagi.\n"
        } else {
            ""
        };
        self.ask(
            "Buka vault",
            format!("{wrong}Master password vault, untuk {purpose}"),
        )
    }

    fn replace_vault(&self) -> Answer<'_, bool> {
        let message = "Vault versi Java berbeda dengan vault di aplikasi ini.\n\n\
             Ganti vault di aplikasi ini dengan salinan dari versi Java? Password yang hanya ada di vault sekarang akan \
             hilang.";
        self.confirm("Ganti vault", message.to_owned())
    }

    fn create_vault(&self) -> Answer<'_, bool> {
        let message = "Vault belum ada. Buat vault baru untuk menyimpan password secara terenkripsi?\n\n\
             Anda akan membuat master password. Master password yang lupa tidak bisa dipulihkan.";
        self.confirm("Buat vault", message.to_owned())
    }

    fn new_master_password(&self, problem: Option<String>) -> Answer<'_, Option<Secret>> {
        let problem = problem.map(|text| text + "\n").unwrap_or_default();
        self.ask(
            "Buat vault",
            format!("{problem}Master password baru, minimal 8 karakter"),
        )
    }

    fn repeat_master_password(&self) -> Answer<'_, Option<Secret>> {
        self.ask("Buat vault", "Ulangi master password baru".to_owned())
    }

    fn new_secret<'a>(&'a self, label: &'a str) -> Answer<'a, Option<Secret>> {
        self.ask("Simpan ke vault", format!("Isi {label}"))
    }

    fn remove_secret<'a>(&'a self, label: &'a str) -> Answer<'a, bool> {
        self.confirm("Hapus password", format!("Hapus {label} dari vault?"))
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
        list += &format!("dan {} lainnya\n", items.len() - SHOWN);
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

fn retry(attempt: u32) -> &'static str {
    if attempt > 1 {
        "Belum diterima, coba lagi.\n"
    } else {
        ""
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
