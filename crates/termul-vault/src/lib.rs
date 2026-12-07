//! Penyimpanan credential terenkripsi, kompatibel dengan `vault.bin` versi 1 milik versi Java.
//!
//! Baca/tulis vault (Argon2id dan AES-256-GCM) menyusul di M4. Formatnya ada di ADR 0002 repo Java.

mod key_protector;
mod secret_type;

pub use key_protector::{KeyProtector, KeyProtectorError, UnavailableKeyProtector};
pub use secret_type::{SecretType, UnknownSecretType};
