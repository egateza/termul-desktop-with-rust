//! Pertanyaan selama menyambung, lewat dialog native. Secret dari sini langsung ke `termul-ssh`, tanpa webview.

use std::path::Path;
use std::sync::Arc;

use tauri::{Theme, WebviewWindow};
use termul_core::Secret;
use termul_platform::dialog::{self, DialogError, SecretPrompt};
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{Answer, Prompter, Target};
use tokio::sync::Mutex;

use crate::vault::VaultDialogs;

#[derive(Clone, Default)]
pub struct NativePrompter {
    owner: isize,
    dark: bool,
    /// Satu dialog pada satu waktu, supaya user tidak mengisi password untuk server yang salah.
    turn: Arc<Mutex<()>>,
}

impl NativePrompter {
    pub fn for_window(&self, window: &WebviewWindow) -> Self {
        Self {
            owner: window_handle(window),
            dark: !matches!(window.theme(), Ok(Theme::Light)),
            turn: Arc::clone(&self.turn),
        }
    }

    /// Dialog berjalan di thread-nya sendiri. Kegagalan menampilkannya sama dengan jawaban "tidak".
    async fn show<T: Default + Send + 'static>(
        &self,
        dialog: impl FnOnce(isize) -> Result<T, DialogError> + Send + 'static,
    ) -> T {
        let owner = self.owner;
        // Ikut pindah ke thread dialog: kalau tab ditutup, dialognya masih terbuka dan dialog lain harus menunggu.
        let turn = Arc::clone(&self.turn).lock_owned().await;
        let answer = tokio::task::spawn_blocking(move || {
            let _turn = turn;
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

    fn ask(&self, title: &'static str, message: String) -> Answer<'_, Option<Secret>> {
        let dark = self.dark;
        Box::pin(async move {
            let secret = self
                .show(move |owner| {
                    let prompt = SecretPrompt {
                        title,
                        message: &message,
                        dark,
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
        Box::pin(self.show(move |owner| dialog::confirm_risky(owner, "Host baru", &message)))
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        self.ask(
            "Password SSH",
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
            format!("{wrong}Master password vault, untuk memakai {purpose}"),
        )
    }

    fn replace_vault(&self) -> Answer<'_, bool> {
        let message = "Vault versi Java berbeda dengan vault di aplikasi ini.\n\n\
             Ganti vault di aplikasi ini dengan salinan dari versi Java? Password yang hanya ada di vault sekarang akan \
             hilang.";
        Box::pin(self.show(move |owner| dialog::confirm_risky(owner, "Ganti vault", message)))
    }
}

fn retry(attempt: u32) -> &'static str {
    if attempt > 1 {
        "Belum diterima, coba lagi.\n"
    } else {
        ""
    }
}

#[cfg(windows)]
fn window_handle(window: &WebviewWindow) -> isize {
    window.hwnd().map_or(0, |hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
fn window_handle(_window: &WebviewWindow) -> isize {
    0
}
