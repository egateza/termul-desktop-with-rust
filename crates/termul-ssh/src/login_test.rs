//! Mencoba menyambung dan login tanpa membuka shell. Koneksinya selalu ditutup sebelum hasilnya dikembalikan.
//!
//! Host baru tidak dipercaya dan tidak dicatat, jadi tidak ada secret yang dikirim ke host yang belum diverifikasi.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use termul_core::Secret;

use crate::host_key::{HostKeyInfo, HostKeyRejection};
use crate::{Answer, KnownHosts, Prompter, SshError, Target, connect};

#[derive(Debug)]
pub struct LoginTest {
    /// Server yang tercapai dengan host key yang cocok, mulai dari jump host terjauh.
    pub reached: Vec<Reached>,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    pub address: String,
    pub time: Duration,
}

#[derive(Debug)]
pub enum Outcome {
    /// `password`: login memakai password, bukan hanya key.
    SignedIn {
        password: bool,
    },
    /// Login tidak dites, karena user belum memercayai host ini.
    NewHostKey(HostKeyInfo),
    /// Login tidak dites, karena `secrets` tidak punya password atau passphrase-nya.
    SecretMissing {
        address: String,
    },
    Failed(SshError),
}

/// Dari `secrets` hanya jawaban pertama yang dipakai: yang ditolak server tidak diminta ulang. Men-drop future ini
/// membatalkan tesnya. `progress` dipanggil setiap kali satu server tercapai, dengan isi yang sama seperti di
/// [`LoginTest::reached`], supaya UI bisa menampilkan kemajuannya sebelum tes selesai.
pub async fn test_login(
    target: &Target,
    known_hosts: &Arc<KnownHosts>,
    secrets: &dyn Prompter,
    progress: &(dyn Fn(&Reached) + Sync),
) -> LoginTest {
    let recorder = Recorder {
        secrets,
        progress,
        record: Mutex::new(Record {
            since: Instant::now(),
            reached: Vec::new(),
            password: false,
            stopped: None,
        }),
    };
    let signed_in = match connect(target, known_hosts, &recorder).await {
        Ok(connection) => {
            connection.close().await;
            Ok(())
        }
        Err(error) => Err(error),
    };
    let record = recorder
        .record
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    let outcome = match signed_in {
        Ok(()) => Outcome::SignedIn {
            password: record.password,
        },
        Err(SshError::HostKey(HostKeyRejection::RejectedByUser(key))) => Outcome::NewHostKey(key),
        Err(SshError::Cancelled) => record
            .stopped
            .unwrap_or(Outcome::Failed(SshError::Cancelled)),
        Err(error) => Outcome::Failed(error),
    };
    LoginTest {
        reached: record.reached,
        outcome,
    }
}

struct Record {
    /// Mulai menyambung, atau secret terakhir diterima. Waktu user membuka vault tidak ikut dihitung.
    since: Instant,
    reached: Vec<Reached>,
    /// Untuk server yang terakhir tercapai.
    password: bool,
    /// Alasan secret tidak diberikan, yang oleh `connect` hanya dilaporkan sebagai dibatalkan.
    stopped: Option<Outcome>,
}

struct Recorder<'a> {
    secrets: &'a dyn Prompter,
    progress: &'a (dyn Fn(&Reached) + Sync),
    record: Mutex<Record>,
}

impl Recorder<'_> {
    fn record(&self) -> MutexGuard<'_, Record> {
        self.record.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stop(&self, reason: Outcome) -> Option<Secret> {
        self.record().stopped = Some(reason);
        None
    }

    fn answered(&self, target: &Target, secret: Option<Secret>) -> Option<Secret> {
        self.record().since = Instant::now();
        secret.or_else(|| {
            self.stop(Outcome::SecretMissing {
                address: target.address(),
            })
        })
    }
}

impl Prompter for Recorder<'_> {
    fn trust_new_host<'a>(&'a self, _: &'a HostKeyInfo) -> Answer<'a, bool> {
        Box::pin(async { false })
    }

    fn host_verified(&self, target: &Target) {
        let reached = {
            let mut record = self.record();
            let reached = Reached {
                address: target.address(),
                time: record.since.elapsed(),
            };
            record.since = Instant::now();
            record.password = false;
            record.reached.push(reached.clone());
            reached
        };
        // Di luar lock: pemanggilnya bebas melakukan apa pun di sini.
        (self.progress)(&reached);
    }

    fn password<'a>(&'a self, target: &'a Target, attempt: u32) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt > 1 {
                return self.stop(Outcome::Failed(SshError::AuthFailed {
                    address: target.address(),
                }));
            }
            let secret = self.secrets.password(target, attempt).await;
            self.record().password = true;
            self.answered(target, secret)
        })
    }

    fn key_passphrase<'a>(
        &'a self,
        target: &'a Target,
        key_file: &'a Path,
        attempt: u32,
    ) -> Answer<'a, Option<Secret>> {
        Box::pin(async move {
            if attempt > 1 {
                return self.stop(Outcome::Failed(SshError::KeyFile {
                    path: key_file.to_owned(),
                    reason: "passphrase salah",
                }));
            }
            let secret = self.secrets.key_passphrase(target, key_file, attempt);
            self.answered(target, secret.await)
        })
    }
}
