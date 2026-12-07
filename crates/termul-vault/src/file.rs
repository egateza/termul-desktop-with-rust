//! Format `vault.bin` versi 1 (ADR 0002 di repo Java). Baru bisa membaca; menulis menyusul di M4.
//!
//! ```text
//! "MYTV" | u8 versi=1 | i32 memKiB | i32 iterasi | i32 paralel | salt[16]          (header)
//!        | sealed(DEK)      key = Argon2id(master password), AAD = header
//!        | sealed(penanda)  key = DEK, AAD = "key-check"
//!        | i32 jumlah | { uuid[16] | u8 jenis | sealed(secret) } * jumlah
//! sealed = nonce[12] | i32 panjang | ciphertext + tag GCM
//! ```
//!
//! Semua angka big-endian. AAD setiap secret adalah `profileId|JENIS`, jadi ciphertext tidak bisa dipindah antar-profil.

use std::collections::HashMap;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use termul_core::Secret;
use uuid::Uuid;

use crate::SecretType;

const MAGIC: &[u8; 4] = b"MYTV";
const VERSION: u8 = 1;
const SALT_LENGTH: usize = 16;
const HEADER_LENGTH: usize = MAGIC.len() + 1 + 3 * 4 + SALT_LENGTH;
const NONCE_LENGTH: usize = 12;
const TAG_LENGTH: usize = 16;
const KEY_LENGTH: usize = 32;
const MAX_BLOB: usize = 1 << 20;
const MAX_ENTRIES: u32 = 100_000;
// Bagian dari format: nama lama aplikasi tidak boleh diganti, supaya vault yang ada tetap terbuka.
const CHECK_PLAINTEXT: &[u8] = b"MYTERM-VAULT-OK";
const CHECK_AAD: &[u8] = b"key-check";

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    #[error("File ini bukan vault TermUL")]
    NotAVault,
    #[error("Versi vault tidak didukung: {0}")]
    UnsupportedVersion(u8),
    #[error("File vault rusak: {0}")]
    Corrupt(&'static str),
    #[error("Master password salah")]
    WrongPassword,
    #[error("Key tidak cocok dengan vault ini")]
    WrongKey,
    #[error("Memori tidak cukup untuk membuka vault")]
    OutOfMemory,
}

/// Data key (DEK) yang sudah terbukti cocok dengan vault asalnya. Vault terbuka selama nilai ini ada.
#[derive(Debug)]
pub struct DataKey(Secret);

struct Sealed {
    nonce: [u8; NONCE_LENGTH],
    ciphertext: Vec<u8>,
}

impl Sealed {
    /// `None` kalau key salah atau datanya diubah.
    fn open(&self, key: &Secret, aad: &[u8]) -> Option<Secret> {
        let cipher = Aes256Gcm::new_from_slice(key.expose()).ok()?;
        let payload = Payload {
            msg: &self.ciphertext,
            aad,
        };
        cipher
            .decrypt(&Nonce::from(self.nonce), payload)
            .ok()
            .map(Secret::new)
    }
}

/// Isi `vault.bin`. Daftar profil dan jenis secret terbaca tanpa password; isinya butuh [`DataKey`].
pub struct VaultFile {
    header: [u8; HEADER_LENGTH],
    params: Params,
    wrapped_key: Sealed,
    key_check: Sealed,
    entries: HashMap<(Uuid, SecretType), Sealed>,
}

impl VaultFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, VaultError> {
        if !bytes.starts_with(MAGIC) {
            return Err(VaultError::NotAVault);
        }
        let mut reader = Reader(bytes);
        let header = reader.array::<HEADER_LENGTH>()?;

        let mut fields = Reader(&header[MAGIC.len()..]);
        let version = fields.u8()?;
        if version != VERSION {
            return Err(VaultError::UnsupportedVersion(version));
        }
        let params = argon2_params(fields.u32()?, fields.u32()?, fields.u32()?)?;

        let wrapped_key = reader.sealed()?;
        let key_check = reader.sealed()?;
        let count = reader.u32()?;
        if count > MAX_ENTRIES {
            return Err(VaultError::Corrupt("jumlah entry"));
        }
        let mut entries = HashMap::new();
        for _ in 0..count {
            let profile = Uuid::from_bytes(reader.array()?);
            let secret_type = SecretType::try_from(reader.u8()?)
                .map_err(|_| VaultError::Corrupt("jenis secret"))?;
            entries.insert((profile, secret_type), reader.sealed()?);
        }
        if !reader.0.is_empty() {
            return Err(VaultError::Corrupt("data berlebih"));
        }
        Ok(Self {
            header,
            params,
            wrapped_key,
            key_check,
            entries,
        })
    }

    /// Sengaja lambat (Argon2id). Dari kode async, panggil lewat `spawn_blocking`.
    pub fn unlock(&self, master_password: &Secret) -> Result<DataKey, VaultError> {
        let mut key = Secret::new(vec![0; KEY_LENGTH]);
        let salt = &self.header[HEADER_LENGTH - SALT_LENGTH..];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, self.params.clone())
            .hash_password_into(master_password.expose(), salt, key.expose_mut())
            .map_err(|error| match error {
                argon2::Error::OutOfMemory => VaultError::OutOfMemory,
                _ => VaultError::WrongPassword,
            })?;
        let data_key = self
            .wrapped_key
            .open(&key, &self.header)
            .ok_or(VaultError::WrongPassword)?;
        self.unlock_with_key(data_key)
            .map_err(|_| VaultError::Corrupt("pemeriksaan key"))
    }

    /// Membuka dengan data key yang disimpan OS ("Ingat di PC ini").
    pub fn unlock_with_key(&self, key: Secret) -> Result<DataKey, VaultError> {
        let check = self.key_check.open(&key, CHECK_AAD);
        if check.is_some_and(|plain| plain.expose() == CHECK_PLAINTEXT) {
            Ok(DataKey(key))
        } else {
            Err(VaultError::WrongKey)
        }
    }

    pub fn get(
        &self,
        key: &DataKey,
        profile: Uuid,
        secret_type: SecretType,
    ) -> Result<Option<Secret>, VaultError> {
        let Some(sealed) = self.entries.get(&(profile, secret_type)) else {
            return Ok(None);
        };
        let aad = format!("{profile}|{}", secret_type.name());
        sealed
            .open(&key.0, aad.as_bytes())
            .map(Some)
            .ok_or(VaultError::Corrupt("entry diubah"))
    }

    pub fn contains(&self, profile: Uuid, secret_type: SecretType) -> bool {
        self.entries.contains_key(&(profile, secret_type))
    }

    pub fn entries(&self) -> impl Iterator<Item = (Uuid, SecretType)> + '_ {
        self.entries.keys().copied()
    }
}

/// Batasnya sama dengan versi Java, supaya file yang rusak tidak memakan memori atau waktu tanpa batas.
fn argon2_params(memory_kib: u32, iterations: u32, lanes: u32) -> Result<Params, VaultError> {
    let in_range = (8..=4 * 1024 * 1024).contains(&memory_kib)
        && (1..=100).contains(&iterations)
        && (1..=64).contains(&lanes);
    in_range
        .then(|| Params::new(memory_kib, iterations, lanes, Some(KEY_LENGTH)).ok())
        .flatten()
        .ok_or(VaultError::Corrupt("parameter Argon2"))
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], VaultError> {
        let (head, tail) = self
            .0
            .split_at_checked(length)
            .ok_or(VaultError::Corrupt("terpotong"))?;
        self.0 = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], VaultError> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    fn u8(&mut self) -> Result<u8, VaultError> {
        self.array().map(|[byte]| byte)
    }

    /// Java menulis `int` bertanda. Nilai negatif menjadi sangat besar di sini dan ditolak oleh batas pemanggil.
    fn u32(&mut self) -> Result<u32, VaultError> {
        self.array().map(u32::from_be_bytes)
    }

    fn sealed(&mut self) -> Result<Sealed, VaultError> {
        let nonce = self.array()?;
        let length = usize::try_from(self.u32()?).unwrap_or(usize::MAX);
        if !(TAG_LENGTH..=MAX_BLOB).contains(&length) {
            return Err(VaultError::Corrupt("panjang blob"));
        }
        Ok(Sealed {
            nonce,
            ciphertext: self.take(length)?.to_vec(),
        })
    }
}
