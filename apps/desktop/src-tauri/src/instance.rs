//! Satu aplikasi per folder data, supaya vault, `known_hosts`, dan daftar host tidak ditulis dua proses sekaligus.

use std::fs::{self, File, TryLockError};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::Path;
use std::time::Duration;

use termul_platform::instance;

/// Aplikasi pertama mungkin masih memuat dan belum punya window.
const ATTEMPTS: u32 = 30;
const RETRY: Duration = Duration::from_millis(100);

pub struct Instance {
    /// Dilepas OS saat proses berakhir, termasuk kalau crash.
    _lock: File,
    name: String,
}

impl Instance {
    /// `None` kalau aplikasi sudah berjalan; window-nya dibawa ke depan.
    pub fn acquire(config_dir: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(config_dir)?;
        let mut hasher = DefaultHasher::new();
        fs::canonicalize(config_dir)?.hash(&mut hasher);
        let name = format!("TermUL-Rust-{:016x}", hasher.finish());

        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(config_dir.join("instance.lock"))?;
        match lock.try_lock() {
            Ok(()) => Ok(Some(Self { _lock: lock, name })),
            Err(TryLockError::WouldBlock) => {
                for _ in 0..ATTEMPTS {
                    if instance::activate(&name) {
                        break;
                    }
                    std::thread::sleep(RETRY);
                }
                Ok(None)
            }
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Menandai window utama, supaya bisa ditemukan aplikasi kedua.
    pub fn mark(&self, window: isize) {
        if let Err(error) = instance::mark(window, &self.name) {
            log::warn!("{error}");
        }
    }
}
