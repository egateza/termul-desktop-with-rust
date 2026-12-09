//! Membaca JSON yang ditulis versi Java.

use serde::{Deserialize, Deserializer};

/// Versi Java menulis `null` untuk nilai kosong, misalnya daftar yang tidak dipakai. `#[serde(default)]` hanya berlaku
/// kalau field-nya tidak ada, jadi field yang bisa `null` memakai `deserialize_with = "or_default"`.
pub(crate) fn or_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}
