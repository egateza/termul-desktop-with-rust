//! Login dengan secret dari vault. Vault dibuka saat dibutuhkan, lalu terkunci lagi setelah lama tidak dipakai.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::{State, WebviewWindow};
use termul_core::files::write_atomic;
use termul_core::{AppPaths, Secret};
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{Answer, Prompter, Target};
use termul_vault::{DataKey, SecretType, VaultError, VaultFile};
use tokio::sync::Mutex;
use tokio::task::{JoinError, spawn_blocking};
use tokio::time::{Instant, sleep_until};
use uuid::Uuid;

use crate::prompts::NativePrompter;

const IDLE_LOCK: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    Vault(#[from] VaultError),
    #[error("File vault gagal diakses: {0}")]
    Io(#[from] io::Error),
    #[error("Proses vault terhenti")]
    Stopped(#[from] JoinError),
}

/// Pertanyaan ke user tentang vault itu sendiri.
pub trait VaultDialogs: Send + Sync {
    /// `purpose` menyebut secret yang akan dipakai. `None` berarti user membatalkan.
    fn master_password<'a>(&'a self, purpose: &'a str, attempt: u32) -> Answer<'a, Option<Secret>>;

    fn replace_vault(&self) -> Answer<'_, bool>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum VaultImport {
    /// Versi Java tidak punya vault.
    Missing,
    Imported,
    Unchanged,
    /// User memilih mempertahankan vault yang sekarang.
    Kept,
}

struct Opened {
    file: VaultFile,
    key: DataKey,
    last_use: Instant,
}

pub struct Vault {
    path: PathBuf,
    java_path: PathBuf,
    idle_lock: Duration,
    opened: std::sync::Mutex<Option<Opened>>,
    /// Satu proses buka atau impor pada satu waktu, supaya master password tidak ditanyakan dua kali.
    turn: Mutex<()>,
}

impl Vault {
    pub fn new(paths: &AppPaths) -> Self {
        Self {
            path: paths.vault_file(),
            java_path: paths.java_config_dir().join("vault.bin"),
            idle_lock: IDLE_LOCK,
            opened: std::sync::Mutex::default(),
            turn: Mutex::default(),
        }
    }

    /// Vault yang sedang terbuka. Yang sudah melewati batas waktu dikunci di sini juga, tanpa menunggu timer.
    fn opened(&self) -> MutexGuard<'_, Option<Opened>> {
        let mut opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        if opened
            .as_ref()
            .is_some_and(|vault| vault.last_use.elapsed() >= self.idle_lock)
        {
            *opened = None;
            log::info!("Vault dikunci otomatis");
        }
        opened
    }

    /// `None` kalau secret-nya tidak tersimpan atau user batal membuka vault.
    async fn find(
        self: &Arc<Self>,
        profile: Uuid,
        secret_type: SecretType,
        purpose: &str,
        dialogs: &dyn VaultDialogs,
    ) -> Result<Option<Secret>, Error> {
        let _turn = self.turn.lock().await;
        if let Some(vault) = self.opened().as_mut() {
            vault.last_use = Instant::now();
            return Ok(vault.file.get(&vault.key, profile, secret_type)?);
        }
        let path = self.path.clone();
        let Some(bytes) = spawn_blocking(move || read(&path)).await?? else {
            return Ok(None);
        };
        let mut file = VaultFile::parse(&bytes)?;
        if !file.contains(profile, secret_type) {
            return Ok(None);
        }
        // Tanpa batas percobaan: kalau berhenti sendiri, dialog password SSH berikutnya mudah dikira dialog ini, dan
        // master password terkirim ke server.
        let mut attempt = 1;
        let key = loop {
            let Some(password) = dialogs.master_password(purpose, attempt).await else {
                return Ok(None);
            };
            let (returned, result) = spawn_blocking(move || {
                let result = file.unlock(&password);
                (file, result)
            })
            .await?;
            file = returned;
            match result {
                Err(VaultError::WrongPassword) => attempt += 1,
                result => break result?,
            }
        };
        let secret = file.get(&key, profile, secret_type);
        *self.opened() = Some(Opened {
            file,
            key,
            last_use: Instant::now(),
        });
        log::info!("Vault dibuka");
        self.lock_when_idle();
        Ok(secret?)
    }

    fn lock_when_idle(self: &Arc<Self>) {
        let vault = Arc::downgrade(self);
        let mut deadline = Instant::now() + self.idle_lock;
        tokio::spawn(async move {
            loop {
                sleep_until(deadline).await;
                let Some(vault) = vault.upgrade() else { return };
                let Some(last_use) = vault.opened().as_ref().map(|opened| opened.last_use) else {
                    return;
                };
                deadline = last_use + vault.idle_lock;
            }
        });
    }

    /// Menyalin vault versi Java apa adanya, tetap terenkripsi. `vault.bin.dpapi` sengaja tidak ikut.
    async fn import(&self, dialogs: &dyn VaultDialogs) -> Result<VaultImport, Error> {
        let _turn = self.turn.lock().await;
        let (path, java_path) = (self.path.clone(), self.java_path.clone());
        let (current, java) =
            spawn_blocking(move || io::Result::Ok((read(&path)?, read(&java_path)?))).await??;
        let Some(java) = java else {
            return Ok(VaultImport::Missing);
        };
        VaultFile::parse(&java)?;
        if current.as_ref() == Some(&java) {
            return Ok(VaultImport::Unchanged);
        }
        if current.is_some() && !dialogs.replace_vault().await {
            return Ok(VaultImport::Kept);
        }
        let path = self.path.clone();
        spawn_blocking(move || write_atomic(&path, &java)).await??;
        // Isi dan key vault yang lama tidak berlaku lagi.
        *self.opened() = None;
        log::info!("Vault versi Java diimpor");
        Ok(VaultImport::Imported)
    }
}

fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[tauri::command]
pub async fn vault_import(
    window: WebviewWindow,
    vault: State<'_, Arc<Vault>>,
    prompter: State<'_, NativePrompter>,
) -> Result<VaultImport, String> {
    let dialogs = prompter.for_window(&window);
    let imported = vault.import(&dialogs).await;
    imported.map_err(|error| format!("Vault versi Java gagal diimpor. {error}"))
}

/// Percobaan pertama memakai secret dari vault. Kalau tidak ada, batal dibuka, atau ditolak server, user yang mengisi.
pub struct VaultPrompter<P> {
    pub vault: Arc<Vault>,
    pub manual: P,
}

impl<P: Prompter + VaultDialogs> VaultPrompter<P> {
    async fn stored(
        &self,
        target: &Target,
        secret_type: SecretType,
        label: &str,
    ) -> Option<Secret> {
        let address = target.address();
        let purpose = format!("{label} {address}");
        let found = self
            .vault
            .find(target.profile, secret_type, &purpose, &self.manual);
        found.await.unwrap_or_else(|error| {
            log::warn!("{address}: secret dari vault tidak bisa dipakai. {error}");
            None
        })
    }
}

impl<P: Prompter + VaultDialogs> Prompter for VaultPrompter<P> {
    fn trust_new_host<'a>(&'a self, host_key: &'a HostKeyInfo) -> Answer<'a, bool> {
        self.manual.trust_new_host(host_key)
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt == 1 {
                let stored = self.stored(target, SecretType::LoginPassword, "password");
                if let Some(secret) = stored.await {
                    return Some(secret);
                }
            }
            self.manual.password(target, attempt).await
        })
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt == 1 {
                let stored = self.stored(target, SecretType::KeyPassphrase, "passphrase key");
                if let Some(secret) = stored.await {
                    return Some(secret);
                }
            }
            self.manual.key_passphrase(target, key_file, attempt).await
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use termul_ssh::AuthMethod;
    use uuid::uuid;

    use super::*;

    /// Vault palsu buatan kode versi Java.
    const JAVA: &[u8] =
        include_bytes!("../../../../crates/termul-vault/tests/fixtures/vault-java.bin");
    const MASTER: &str = "master-palsu-é";
    const STORED: Uuid = uuid!("0f8fad5b-d9cb-469f-a165-70867728950e");
    const OTHER: Uuid = uuid!("7c9e6679-7425-40de-944b-e07fc1f90ae7");

    /// User yang menjawab dialog master password sesuai urutan, lalu membatalkan.
    #[derive(Default)]
    struct User {
        masters: std::sync::Mutex<VecDeque<&'static str>>,
        replace: bool,
        asked: std::sync::Mutex<Vec<String>>,
    }

    impl User {
        fn ask(&self, what: String) {
            self.asked.lock().unwrap().push(what);
        }

        fn manual(&self, what: String) -> Answer<'_, Option<Secret>> {
            self.ask(what);
            Box::pin(async { Some(Secret::new(b"manual".to_vec())) })
        }
    }

    impl VaultDialogs for User {
        fn master_password<'a>(
            &'a self,
            purpose: &'a str,
            attempt: u32,
        ) -> Answer<'a, Option<Secret>> {
            self.ask(format!("master {attempt}: {purpose}"));
            let answer = self.masters.lock().unwrap().pop_front();
            Box::pin(async move { answer.map(|text| Secret::new(text.into())) })
        }

        fn replace_vault(&self) -> Answer<'_, bool> {
            self.ask("ganti".into());
            Box::pin(async { self.replace })
        }
    }

    impl Prompter for User {
        fn trust_new_host<'a>(&'a self, _: &'a HostKeyInfo) -> Answer<'a, bool> {
            Box::pin(async { false })
        }

        fn password<'a>(&'a self, _: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
            self.manual(format!("password {attempt}"))
        }

        fn key_passphrase<'a>(
            &'a self,
            _: &'a Target,
            _: &'a Path,
            attempt: u32,
        ) -> Answer<'a, Option<Secret>> {
            self.manual(format!("passphrase {attempt}"))
        }
    }

    struct Fixture {
        dir: tempfile::TempDir,
        prompter: VaultPrompter<User>,
    }

    impl Fixture {
        fn new(masters: &[&'static str], idle_lock: Duration) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut vault = Vault::new(&AppPaths::under_root(dir.path()));
            vault.idle_lock = idle_lock;
            fs::create_dir(dir.path().join("java")).unwrap();
            let manual = User {
                masters: std::sync::Mutex::new(masters.iter().copied().collect()),
                ..User::default()
            };
            let vault = Arc::new(vault);
            Self {
                dir,
                prompter: VaultPrompter { vault, manual },
            }
        }

        async fn imported(masters: &[&'static str], idle_lock: Duration) -> Self {
            let fixture = Self::new(masters, idle_lock);
            fs::write(&fixture.prompter.vault.java_path, JAVA).unwrap();
            assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
            fixture
        }

        async fn import(&self) -> Result<VaultImport, Error> {
            self.prompter.vault.import(&self.prompter.manual).await
        }

        async fn password(&self, profile: Uuid, attempt: u32) -> Vec<u8> {
            let answer = self.prompter.password(&target(profile), attempt).await;
            answer.unwrap().expose().to_vec()
        }

        async fn passphrase(&self, profile: Uuid) -> Vec<u8> {
            let target = target(profile);
            let answer = self.prompter.key_passphrase(&target, Path::new("key"), 1);
            answer.await.unwrap().expose().to_vec()
        }

        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut self.prompter.manual.asked.lock().unwrap())
        }
    }

    fn target(profile: Uuid) -> Target {
        Target {
            profile,
            host: "h".into(),
            port: 22,
            username: "dev".into(),
            auth: AuthMethod::Password,
            jump: None,
        }
    }

    #[tokio::test]
    async fn percobaan_pertama_dari_vault_dan_master_password_cukup_sekali() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;

        assert_eq!(fixture.password(STORED, 1).await, b"login-palsu");
        assert_eq!(fixture.passphrase(STORED).await, b"passphrase palsu");
        assert_eq!(fixture.asked(), ["master 1: password dev@h"]);

        // Yang ditolak server tidak dikirim lagi.
        assert_eq!(fixture.password(STORED, 2).await, b"manual");
        assert_eq!(fixture.asked(), ["password 2"]);
    }

    #[tokio::test]
    async fn secret_yang_tidak_tersimpan_tidak_membuka_vault() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;

        assert_eq!(fixture.password(OTHER, 1).await, b"manual");
        assert_eq!(fixture.passphrase(OTHER).await, b"manual");

        assert_eq!(fixture.asked(), ["password 1", "passphrase 1"]);
    }

    #[tokio::test]
    async fn master_password_salah_ditanya_lagi_dan_batal_berarti_isi_sendiri() {
        let fixture = Fixture::imported(&["salah"], IDLE_LOCK).await;

        assert_eq!(fixture.password(STORED, 1).await, b"manual");

        assert_eq!(
            fixture.asked(),
            [
                "master 1: password dev@h",
                "master 2: password dev@h",
                "password 1"
            ]
        );
        assert!(fixture.prompter.vault.opened().is_none());
    }

    #[tokio::test]
    async fn vault_terkunci_sendiri_setelah_lama_tidak_dipakai() {
        let fixture = Fixture::imported(&[MASTER], Duration::from_millis(300)).await;
        fixture.password(STORED, 1).await;
        // Mutex dibaca langsung, supaya yang diuji timernya dan bukan pemeriksaan di `opened()`.
        let is_open = || fixture.prompter.vault.opened.lock().unwrap().is_some();
        assert!(is_open());

        tokio::time::sleep(Duration::from_millis(900)).await;

        assert!(!is_open());
    }

    #[tokio::test]
    async fn vault_rusak_tidak_menghalangi_login_manual() {
        let fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fs::write(&fixture.prompter.vault.path, b"rusak").unwrap();

        assert_eq!(fixture.password(STORED, 1).await, b"manual");
        assert_eq!(fixture.asked(), ["password 1"]);
    }

    #[tokio::test]
    async fn impor_hanya_menyalin_vault_dan_tidak_mengubah_folder_java() {
        let fixture = Fixture::new(&[], IDLE_LOCK);
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Missing);
        let java = fixture.dir.path().join("java");
        fs::write(java.join("vault.bin"), JAVA).unwrap();
        fs::write(java.join("vault.bin.dpapi"), b"blob").unwrap();

        assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Unchanged);

        assert_eq!(fs::read(java.join("vault.bin")).unwrap(), JAVA);
        assert_eq!(fs::read_dir(&java).unwrap().count(), 2);
        let own = fixture.prompter.vault.path.parent().unwrap();
        assert_eq!(fs::read_dir(own).unwrap().count(), 1);
        assert!(fixture.asked().is_empty());
    }

    #[tokio::test]
    async fn vault_yang_berbeda_hanya_diganti_setelah_konfirmasi() {
        let mut fixture = Fixture::imported(&[MASTER], IDLE_LOCK).await;
        fixture.password(STORED, 1).await;
        fixture.asked();
        let mut changed = JAVA.to_vec();
        *changed.last_mut().unwrap() ^= 1;
        fs::write(&fixture.prompter.vault.java_path, &changed).unwrap();

        assert_eq!(fixture.import().await.unwrap(), VaultImport::Kept);
        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), JAVA);
        assert!(fixture.prompter.vault.opened().is_some());

        fixture.prompter.manual.replace = true;
        assert_eq!(fixture.import().await.unwrap(), VaultImport::Imported);
        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), changed);
        assert!(fixture.prompter.vault.opened().is_none());
        assert_eq!(fixture.asked(), ["ganti", "ganti"]);
    }

    #[tokio::test]
    async fn file_java_yang_bukan_vault_tidak_menggantikan_apa_pun() {
        let mut fixture = Fixture::imported(&[], IDLE_LOCK).await;
        fixture.prompter.manual.replace = true;
        fs::write(&fixture.prompter.vault.java_path, &JAVA[..100]).unwrap();

        assert!(fixture.import().await.is_err());

        assert_eq!(fs::read(&fixture.prompter.vault.path).unwrap(), JAVA);
    }
}
