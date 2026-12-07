//! Login sesuai [`AuthMethod`]. Secret hanya diminta saat server benar-benar membutuhkannya.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use russh::client::{AuthResult, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{PrivateKey, PrivateKeyWithHashAlg, decode_secret_key};
use russh::{MethodKind, MethodSet};
use termul_core::Secret;
use tokio::task::spawn_blocking;
use tokio::time::timeout;
use zeroize::Zeroizing;

use crate::connection::Client;
use crate::{AuthMethod, Prompter, SshError, Target};

/// Batas per jawaban server, bukan waktu user mengetik. PAM bisa sengaja menunda jawaban password yang salah.
const REPLY_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_ATTEMPTS: u32 = 3;
/// Server bisa terus mengirim pertanyaan kosong.
const MAX_INTERACTIVE_ROUNDS: usize = 10;
const MAX_KEY_FILE: u64 = 1024 * 1024;
const DEFAULT_KEYS: [&str; 3] = ["id_ed25519", "id_ecdsa", "id_rsa"];

enum Progress {
    Done,
    /// `partial`: metode terakhir diterima, tetapi server meminta metode lain juga.
    Remaining {
        methods: MethodSet,
        partial: bool,
    },
}

impl From<AuthResult> for Progress {
    fn from(result: AuthResult) -> Self {
        match result {
            AuthResult::Success => Self::Done,
            AuthResult::Failure {
                remaining_methods: methods,
                partial_success: partial,
            } => Self::Remaining { methods, partial },
        }
    }
}

pub(crate) async fn authenticate(
    handle: &mut Handle<Client>,
    target: &Target,
    prompter: &dyn Prompter,
) -> Result<(), SshError> {
    let mut login = Login {
        handle,
        target,
        prompter,
        attempts: 0,
    };
    // Permintaan "none" memberi tahu metode apa saja yang diterima server.
    let request = login.handle.authenticate_none(target.username.as_str());
    let mut progress: Progress = reply(target, request).await?.into();

    let (keys, then_password) = match &target.auth {
        AuthMethod::Key(path) => (vec![path.clone()], false),
        AuthMethod::DefaultKeys => (default_keys(), true),
        AuthMethod::Password => (Vec::new(), true),
    };
    let mut key_accepted = false;
    for path in keys {
        let Progress::Remaining { methods, .. } = &progress else {
            return Ok(());
        };
        if !methods.contains(&MethodKind::PublicKey) {
            break;
        }
        let key = match login.load_key(&path).await {
            // Key default yang rusak tidak menghalangi key lain atau password.
            Err(SshError::KeyFile { .. }) if then_password => continue,
            result => result?,
        };
        progress = login.public_key(key).await?;
        if let Progress::Remaining { partial: true, .. } = progress {
            key_accepted = true;
            break;
        }
    }
    login
        .passwords(progress, then_password || key_accepted)
        .await
}

async fn reply<T>(
    target: &Target,
    request: impl Future<Output = Result<T, russh::Error>>,
) -> Result<T, SshError> {
    match timeout(REPLY_TIMEOUT, request).await {
        Ok(answer) => Ok(answer?),
        Err(_) => Err(SshError::TimedOut {
            address: target.address(),
        }),
    }
}

struct Login<'a> {
    handle: &'a mut Handle<Client>,
    target: &'a Target,
    prompter: &'a dyn Prompter,
    /// Password yang sudah diminta, untuk metode password dan keyboard-interactive bersama-sama.
    attempts: u32,
}

impl Login<'_> {
    fn failed(&self) -> SshError {
        if self.handle.is_closed() {
            SshError::Disconnected
        } else {
            SshError::AuthFailed {
                address: self.target.address(),
            }
        }
    }

    async fn public_key(&mut self, key: PrivateKey) -> Result<Progress, SshError> {
        // Server lama yang tidak menyebut algoritmanya hanya mengenal ssh-rsa.
        let hash = if key.algorithm().is_rsa() {
            reply(self.target, self.handle.best_supported_rsa_hash())
                .await?
                .flatten()
        } else {
            None
        };
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
        let user = self.target.username.as_str();
        let request = self.handle.authenticate_publickey(user, key);
        Ok(reply(self.target, request).await?.into())
    }

    async fn load_key(&self, path: &Path) -> Result<PrivateKey, SshError> {
        let failed = |reason| SshError::KeyFile {
            path: path.to_owned(),
            reason,
        };
        let mut passphrase = None;
        let mut attempt = 0;
        loop {
            let file = path.to_owned();
            // Passphrase diproses dengan KDF yang sengaja lambat.
            let loaded = spawn_blocking(move || read_key(&file, passphrase.as_ref())).await;
            match loaded.unwrap_or(Err(KeyError::Invalid)) {
                Ok(key) => return Ok(key),
                Err(KeyError::Locked) if attempt < MAX_ATTEMPTS => attempt += 1,
                Err(KeyError::Locked) => return Err(failed("passphrase salah")),
                Err(KeyError::Missing) => return Err(failed("file tidak bisa dibuka")),
                Err(KeyError::Invalid) => return Err(failed("format tidak dikenali")),
            }
            let answer = self.prompter.key_passphrase(self.target, path, attempt);
            passphrase = Some(answer.await.ok_or(SshError::Cancelled)?);
        }
    }

    async fn passwords(mut self, mut progress: Progress, allowed: bool) -> Result<(), SshError> {
        loop {
            let Progress::Remaining { methods, .. } = progress else {
                return Ok(());
            };
            // Password didahulukan: russh meng-zero isinya, sedangkan jawaban keyboard-interactive tidak.
            progress = if allowed && methods.contains(&MethodKind::Password) {
                let password = self.next_password().await?;
                let user = self.target.username.as_str();
                let request = self.handle.authenticate_password(user, password);
                reply(self.target, request).await?.into()
            } else if allowed && methods.contains(&MethodKind::KeyboardInteractive) {
                self.keyboard_interactive().await?
            } else {
                return Err(self.failed());
            };
        }
    }

    /// `russh` hanya menerima `String`. Dibuat tepat sebelum dikirim; pemanggil langsung menyerahkannya ke `russh`.
    async fn next_password(&mut self) -> Result<String, SshError> {
        if self.attempts == MAX_ATTEMPTS || self.handle.is_closed() {
            return Err(self.failed());
        }
        self.attempts += 1;
        let answer = self.prompter.password(self.target, self.attempts);
        let secret = answer.await.ok_or(SshError::Cancelled)?;
        std::str::from_utf8(secret.expose())
            .map(str::to_owned)
            .map_err(|_| self.failed())
    }

    async fn keyboard_interactive(&mut self) -> Result<Progress, SshError> {
        let user = self.target.username.as_str();
        let request = self
            .handle
            .authenticate_keyboard_interactive_start(user, None);
        let mut response = reply(self.target, request).await?;
        let mut asked = false;
        for _ in 0..MAX_INTERACTIVE_ROUNDS {
            let prompts = match response {
                KeyboardInteractiveAuthResponse::Success => return Ok(Progress::Done),
                // Tanpa pertanyaan sama sekali, mengulang hanya akan berputar.
                KeyboardInteractiveAuthResponse::Failure { .. } if !asked => break,
                KeyboardInteractiveAuthResponse::Failure {
                    remaining_methods: methods,
                    partial_success: partial,
                } => return Ok(Progress::Remaining { methods, partial }),
                KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => prompts,
            };
            let mut answers = Vec::new();
            for prompt in &prompts {
                // Jawaban yang boleh terlihat berarti bukan password; password tidak boleh dikirim ke sana.
                if prompt.echo {
                    return Err(SshError::UnsupportedPrompt {
                        address: self.target.address(),
                    });
                }
                asked = true;
                answers.push(self.next_password().await?);
            }
            let request = self
                .handle
                .authenticate_keyboard_interactive_respond(answers);
            response = reply(self.target, request).await?;
        }
        Err(self.failed())
    }
}

fn default_keys() -> Vec<PathBuf> {
    let Some(home) = std::env::home_dir() else {
        return Vec::new();
    };
    DEFAULT_KEYS
        .iter()
        .map(|name| home.join(".ssh").join(name))
        .filter(|path| path.is_file())
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum KeyError {
    Missing,
    /// Butuh passphrase, atau passphrase-nya salah.
    Locked,
    Invalid,
}

fn read_key(path: &Path, passphrase: Option<&Secret>) -> Result<PrivateKey, KeyError> {
    let size = fs::metadata(path).map_err(|_| KeyError::Missing)?.len();
    if size > MAX_KEY_FILE {
        return Err(KeyError::Invalid);
    }
    let content = Zeroizing::new(fs::read(path).map_err(|_| KeyError::Missing)?);
    let content = std::str::from_utf8(&content).map_err(|_| KeyError::Invalid)?;
    let passphrase = passphrase
        .map(|secret| std::str::from_utf8(secret.expose()))
        .transpose()
        .map_err(|_| KeyError::Locked)?;
    decode_secret_key(content, passphrase).map_err(|error| {
        if passphrase.is_some()
            || matches!(error, russh::keys::Error::KeyIsEncrypted)
            || looks_encrypted(content)
        {
            KeyError::Locked
        } else {
            KeyError::Invalid
        }
    })
}

/// Untuk format yang dibaca `russh` sebagai key rusak kalau passphrase-nya belum ada.
fn looks_encrypted(content: &str) -> bool {
    content.lines().any(|line| {
        line.starts_with("-----BEGIN ENCRYPTED")
            || line.starts_with("Proc-Type: 4,ENCRYPTED")
            || line
                .strip_prefix("Encryption: ")
                .is_some_and(|method| method != "none")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(content: &str) -> KeyError {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("key");
        fs::write(&path, content).unwrap();
        read_key(&path, None).unwrap_err()
    }

    #[test]
    fn key_terkunci_dibedakan_dari_key_rusak() {
        let pkcs8 =
            "-----BEGIN ENCRYPTED PRIVATE KEY-----\nAAAA\n-----END ENCRYPTED PRIVATE KEY-----\n";
        let putty = "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: aes256-cbc\n";

        assert_eq!(read(pkcs8), KeyError::Locked);
        assert_eq!(read(putty), KeyError::Locked);
        assert_eq!(read("bukan key"), KeyError::Invalid);
        assert_eq!(
            read_key(Path::new("tidak-ada"), None).unwrap_err(),
            KeyError::Missing
        );
    }
}
