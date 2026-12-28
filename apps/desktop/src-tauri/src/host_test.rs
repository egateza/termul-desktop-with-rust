//! Tombol Tes di pengelola host: mencoba login ke host yang tersimpan, lalu langsung menutup koneksinya.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{State, WebviewWindow};
use termul_core::Secret;
use termul_core::profile::ProfileStore;
use termul_ssh::host_key::HostKeyInfo;
use termul_ssh::{
    Answer, KnownHosts, LoginTest, Outcome, Prompter, Reached, SshError, Target, test_login,
};
use termul_vault::SecretType;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;
use uuid::Uuid;

use crate::prompts::NativePrompter;
use crate::ssh::{resolve, summary};
use crate::texts;
use crate::vault::{Vault, VaultDialogs, VaultPrompter};

pub struct HostTests {
    /// Paling banyak satu tes. Tes berhenti saat sender-nya di-drop.
    running: Mutex<Option<(Uuid, oneshot::Sender<()>)>>,
    profiles: Arc<ProfileStore>,
    known_hosts: Arc<KnownHosts>,
    vault: Arc<Vault>,
}

impl HostTests {
    pub fn new(
        profiles: Arc<ProfileStore>,
        known_hosts: Arc<KnownHosts>,
        vault: Arc<Vault>,
    ) -> Self {
        Self {
            running: Mutex::default(),
            profiles,
            known_hosts,
            vault,
        }
    }

    fn running(&self) -> MutexGuard<'_, Option<(Uuid, oneshot::Sender<()>)>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Menghentikan tes sebelumnya. Receiver-nya selesai saat tes yang baru ini dihentikan.
    fn start(&self, host: Uuid) -> oneshot::Receiver<()> {
        let (running, stopped) = oneshot::channel();
        *self.running() = Some((host, running));
        stopped
    }

    fn stop(&self, host: Uuid) {
        self.running().take_if(|(running, _)| *running == host);
    }
}

#[derive(Debug, PartialEq, Serialize)]
pub struct TestResult {
    reached: Vec<ReachedHost>,
    outcome: TestOutcome,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ReachedHost {
    address: String,
    millis: u64,
}

impl From<&Reached> for ReachedHost {
    fn from(hop: &Reached) -> Self {
        Self {
            address: hop.address.clone(),
            millis: u64::try_from(hop.time.as_millis()).unwrap_or(u64::MAX),
        }
    }
}

/// Kemajuan tes, dikirim sebelum hasil akhirnya.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TestProgress {
    /// Server yang akan dilewati, mulai dari jump host terjauh sampai tujuan.
    Route { hops: Vec<String> },
    /// Satu server tercapai dan host key-nya cocok.
    Reached(ReachedHost),
}

/// Alamat semua server di rute `target`, mulai dari jump host terjauh.
fn hops(target: &Target) -> Vec<String> {
    let mut hops = Vec::new();
    let mut next = Some(target);
    while let Some(hop) = next {
        hops.push(hop.address());
        next = hop.jump.as_deref();
    }
    hops.reverse();
    hops
}

/// Kalimatnya disusun UI, kecuali `message`.
#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum TestOutcome {
    SignedIn { password: bool },
    NewHostKey { host: String, fingerprint: String },
    SecretMissing { address: String },
    Failed { stage: Stage, message: String },
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
enum Stage {
    Connect,
    HostKey,
    Login,
}

impl From<LoginTest> for TestResult {
    fn from(test: LoginTest) -> Self {
        let outcome = match test.outcome {
            Outcome::SignedIn { password } => TestOutcome::SignedIn { password },
            Outcome::NewHostKey(key) => TestOutcome::NewHostKey {
                host: key.host_label(),
                fingerprint: key.fingerprint,
            },
            Outcome::SecretMissing { address } => TestOutcome::SecretMissing { address },
            Outcome::Failed(error) => TestOutcome::Failed {
                stage: match error {
                    SshError::HostKey(_) => Stage::HostKey,
                    SshError::Unreachable { .. }
                    | SshError::TimedOut { .. }
                    | SshError::JumpFailed { .. }
                    | SshError::KnownHosts(_)
                    | SshError::TooManyJumps => Stage::Connect,
                    _ => Stage::Login,
                },
                message: summary(&error),
            },
        };
        Self {
            reached: test.reached.iter().map(ReachedHost::from).collect(),
            outcome,
        }
    }
}

/// Hanya secret dari vault. Yang tidak tersimpan tidak ditanyakan; paling jauh user diminta membuka vault.
struct StoredOnly<P>(VaultPrompter<P>);

impl<P: Prompter + VaultDialogs> Prompter for StoredOnly<P> {
    fn trust_new_host<'a>(&'a self, _: &'a HostKeyInfo) -> Answer<'a, bool> {
        Box::pin(async { false })
    }

    fn password<'a>(&'a self, target: &'a Target, _: u32) -> Answer<'a, Option<Secret>> {
        let label = texts::current().password_word;
        Box::pin(self.0.stored(target, SecretType::LoginPassword, label))
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        _: &'a Path,
        _: u32,
    ) -> Answer<'a, Option<Secret>> {
        let label = texts::current().key_passphrase;
        Box::pin(self.0.stored(target, SecretType::KeyPassphrase, label))
    }
}

#[tauri::command]
pub async fn host_test(
    window: WebviewWindow,
    tests: State<'_, HostTests>,
    prompter: State<'_, NativePrompter>,
    host: Uuid,
    progress: Channel<TestProgress>,
) -> Result<TestResult, String> {
    let stopped = tests.start(host);
    let profiles = Arc::clone(&tests.profiles);
    let loaded = spawn_blocking(move || resolve(&profiles.load()?, host)).await;
    let (target, _) = loaded
        .map_err(|_| "Daftar host gagal dibaca")?
        .map_err(|error| error.to_string())?;
    let secrets = StoredOnly(VaultPrompter {
        vault: Arc::clone(&tests.vault),
        manual: prompter.for_window(&window),
    });
    let address = target.address();
    log::info!("{address}: tes dimulai");
    // Kalau UI sudah tidak mendengarkan, tes tetap berjalan sampai dihentikan lewat host_test_stop.
    let _ = progress.send(TestProgress::Route {
        hops: hops(&target),
    });
    let report = |hop: &Reached| {
        let _ = progress.send(TestProgress::Reached(hop.into()));
    };
    let test = tokio::select! {
        test = test_login(&target, &tests.known_hosts, &secrets, &report) => test,
        _ = stopped => {
            log::info!("{address}: tes dibatalkan");
            return Err("Tes dibatalkan".to_owned());
        }
    };
    match &test.outcome {
        Outcome::SignedIn { .. } => log::info!("{address}: tes berhasil, koneksi ditutup"),
        Outcome::NewHostKey(key) => {
            log::info!(
                "{address}: tes berhenti, host key {} belum dikenal",
                key.host_label()
            );
        }
        Outcome::SecretMissing { address: at } => {
            log::info!("{address}: tes berhenti, password atau passphrase {at} tidak tersedia");
        }
        Outcome::Failed(error) => log::warn!("{address}: tes gagal. {error}"),
    }
    Ok(test.into())
}

/// Dipanggil saat tes selesai, atau saat user meninggalkan host yang sedang dites.
#[tauri::command]
pub fn host_test_stop(tests: State<'_, HostTests>, host: Uuid) {
    tests.stop(host);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;
    use termul_core::AppPaths;
    use termul_ssh::AuthMethod;
    use tokio::sync::oneshot::error::TryRecvError;

    use super::*;
    use crate::prompts::WindowsKeyProtector;

    fn serialized(outcome: Outcome) -> serde_json::Value {
        let reached = vec![Reached {
            address: "dev@db".to_owned(),
            time: Duration::from_millis(12),
        }];
        serde_json::to_value(TestResult::from(LoginTest { reached, outcome })).unwrap()
    }

    #[test]
    fn hasil_untuk_ui() {
        assert_eq!(
            serialized(Outcome::SignedIn { password: true }),
            json!({
                "reached": [{ "address": "dev@db", "millis": 12 }],
                "outcome": { "kind": "signedIn", "password": true }
            })
        );
    }

    #[test]
    fn kemajuan_menyebut_rute_dari_jump_host_terjauh() {
        let target = |host: &str, jump: Option<Box<Target>>| Target {
            profile: Uuid::nil(),
            host: host.to_owned(),
            port: 22,
            username: "dev".to_owned(),
            auth: AuthMethod::Password,
            jump,
        };
        let bastion = target("bastion", None);
        let gateway = target("gateway", Some(Box::new(bastion)));
        let db = target("db", Some(Box::new(gateway)));

        let route = TestProgress::Route { hops: hops(&db) };
        let reached = TestProgress::Reached(ReachedHost {
            address: "dev@bastion".to_owned(),
            millis: 8,
        });

        assert_eq!(
            serde_json::to_value(route).unwrap(),
            json!({ "kind": "route", "hops": ["dev@bastion", "dev@gateway", "dev@db"] })
        );
        assert_eq!(
            serde_json::to_value(reached).unwrap(),
            json!({ "kind": "reached", "address": "dev@bastion", "millis": 8 })
        );
    }

    #[test]
    fn kegagalan_menyebut_tahapnya_tanpa_pesan_teknis_dari_os() {
        let address = || "dev@db".to_owned();
        let unreachable = SshError::Unreachable {
            address: address(),
            reason: "os error 10061".to_owned(),
        };
        let rejected = SshError::AuthFailed { address: address() };
        let cases = [
            (unreachable, "connect", "Tidak bisa tersambung ke dev@db"),
            (rejected, "login", "Login ke dev@db ditolak"),
        ];
        for (error, stage, message) in cases {
            assert_eq!(
                serialized(Outcome::Failed(error))["outcome"],
                json!({ "kind": "failed", "stage": stage, "message": message })
            );
        }
    }

    #[test]
    fn tes_berhenti_saat_ditinggalkan_atau_diganti_tes_lain() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::under_root(dir.path());
        let tests = HostTests::new(
            Arc::new(ProfileStore::new(paths.profiles_file())),
            Arc::new(KnownHosts::new(paths.known_hosts_file())),
            Arc::new(Vault::new(
                &paths,
                Arc::new(WindowsKeyProtector),
                Arc::new(ProfileStore::new(paths.profiles_file())),
            )),
        );
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));

        let mut first = tests.start(a);
        let mut second = tests.start(b);
        assert_eq!(first.try_recv(), Err(TryRecvError::Closed));

        // Pesan berhenti yang terlambat untuk host pertama tidak mengenai tes kedua.
        tests.stop(a);
        assert_eq!(second.try_recv(), Err(TryRecvError::Empty));
        tests.stop(b);
        assert_eq!(second.try_recv(), Err(TryRecvError::Closed));
    }
}
