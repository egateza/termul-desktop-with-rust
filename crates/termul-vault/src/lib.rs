//! Penyimpanan credential terenkripsi, kompatibel dengan `vault.bin` versi 1 milik versi Java.
//!
//! Formatnya dijelaskan di `file.rs`.

mod file;
mod key_protector;
mod secret_type;

pub use file::{DataKey, VaultError, VaultFile};
pub use key_protector::{KeyProtector, KeyProtectorError, UnavailableKeyProtector};
pub use secret_type::{SecretType, UnknownSecretType};
