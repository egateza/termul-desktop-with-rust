//! Membuka dan mengubah vault yang dibuat kode versi Java (`fixtures/BuatVault.java`). Semua secret-nya palsu.

#![allow(clippy::unwrap_used)] // Pengecualian di clippy.toml tidak mencakup fungsi pembantu di folder tests.

use termul_core::Secret;
use termul_vault::{DataKey, SecretType, VaultError, VaultFile};
use uuid::{Uuid, uuid};

const VAULT: &[u8] = include_bytes!("fixtures/vault-java.bin");
const MASTER: &str = "master-palsu-é";
const A: Uuid = uuid!("0f8fad5b-d9cb-469f-a165-70867728950e");
const B: Uuid = uuid!("7c9e6679-7425-40de-944b-e07fc1f90ae7");

/// Header 33 + DEK terbungkus 64 + pemeriksaan key 47 + jumlah 4.
const FIRST_ENTRY: usize = 148;

fn secret(text: &str) -> Secret {
    Secret::new(text.as_bytes().to_vec())
}

fn open(bytes: &[u8]) -> (VaultFile, DataKey) {
    let vault = VaultFile::parse(bytes).unwrap();
    let key = vault.unlock(&secret(MASTER)).unwrap();
    (vault, key)
}

fn edited(change: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
    let mut bytes = VAULT.to_vec();
    change(&mut bytes);
    bytes
}

#[test]
fn semua_secret_terbaca_sama_seperti_di_java() {
    let (vault, key) = open(VAULT);
    let expected = [
        (A, SecretType::LoginPassword, "login-palsu"),
        (A, SecretType::KeyPassphrase, "passphrase palsu"),
        (A, SecretType::SudoPassword, "sudo-pässwörd-日本-😀"),
        (B, SecretType::RootPassword, "root-palsu!"),
    ];

    assert_eq!(vault.entries().count(), expected.len());
    for (profile, secret_type, text) in expected {
        let found = vault.get(&key, profile, secret_type).unwrap().unwrap();
        assert!(found.expose() == text.as_bytes(), "{secret_type:?}");
    }
    assert!(!vault.contains(B, SecretType::LoginPassword));
    let missing = vault.get(&key, B, SecretType::LoginPassword).unwrap();
    assert!(missing.is_none());
}

#[test]
fn master_password_salah_ditolak() {
    let vault = VaultFile::parse(VAULT).unwrap();

    let result = vault.unlock(&secret("salah-salah"));

    assert_eq!(result.unwrap_err(), VaultError::WrongPassword);
}

#[test]
fn salt_yang_diubah_terdeteksi() {
    let vault = VaultFile::parse(&edited(|bytes| bytes[20] ^= 1)).unwrap();

    let result = vault.unlock(&secret(MASTER));

    assert_eq!(result.unwrap_err(), VaultError::WrongPassword);
}

#[test]
fn key_dari_vault_lain_ditolak() {
    let vault = VaultFile::parse(VAULT).unwrap();

    for length in [0, 16, 32, 33] {
        let result = vault.unlock_with_key(Secret::new(vec![7; length]));
        assert_eq!(result.unwrap_err(), VaultError::WrongKey);
    }
}

#[test]
fn entry_yang_diubah_atau_dipindah_ke_profil_lain_terdeteksi() {
    let changed = edited(|bytes| *bytes.last_mut().unwrap() ^= 1);
    let (vault, key) = open(&changed);
    let result = vault.get(&key, B, SecretType::RootPassword);
    assert_eq!(result.unwrap_err(), VaultError::Corrupt("entry diubah"));

    // Entry pertama milik A; ID-nya diganti B tanpa mengubah ciphertext.
    let moved = edited(|bytes| {
        bytes[FIRST_ENTRY..FIRST_ENTRY + 16].copy_from_slice(B.as_bytes());
    });
    let (vault, key) = open(&moved);
    let result = vault.get(&key, B, SecretType::LoginPassword);
    assert_eq!(result.unwrap_err(), VaultError::Corrupt("entry diubah"));
}

#[test]
fn file_terpotong_di_mana_pun_ditolak_tanpa_panic() {
    for length in 0..VAULT.len() {
        assert!(
            VaultFile::parse(&VAULT[..length]).is_err(),
            "panjang {length}"
        );
    }
}

#[test]
fn isi_yang_tidak_wajar_ditolak() {
    let error = |change: fn(&mut Vec<u8>)| VaultFile::parse(&edited(change)).err();

    assert_eq!(error(|b| b[0] = b'X'), Some(VaultError::NotAVault));
    assert_eq!(error(|b| b[4] = 2), Some(VaultError::UnsupportedVersion(2)));
    assert_eq!(
        error(|b| b[5] = 0x7f),
        Some(VaultError::Corrupt("parameter Argon2"))
    );
    assert_eq!(
        error(|b| b[45] = 0xff),
        Some(VaultError::Corrupt("panjang blob"))
    );
    assert_eq!(
        error(|b| b[FIRST_ENTRY - 4] = 0xff),
        Some(VaultError::Corrupt("jumlah entry"))
    );
    assert_eq!(
        error(|b| b[FIRST_ENTRY + 16] = 9),
        Some(VaultError::Corrupt("jenis secret"))
    );
    assert_eq!(
        error(|b| b.push(0)),
        Some(VaultError::Corrupt("data berlebih"))
    );
}

#[test]
fn ditulis_ulang_tanpa_perubahan_menghasilkan_file_yang_sama() {
    // Java menulis menurut urutan penyimpanan, yang di fixture ini sama dengan urutan di sini.
    assert!(VaultFile::parse(VAULT).unwrap().to_bytes() == VAULT);
}

#[test]
fn secret_yang_disimpan_diganti_dan_dihapus_tetap_benar_setelah_ditulis() {
    let (mut vault, key) = open(VAULT);

    vault
        .set(&key, B, SecretType::SudoPassword, &secret("baru-日本"))
        .unwrap();
    vault
        .set(&key, A, SecretType::LoginPassword, &secret("ganti"))
        .unwrap();
    assert!(vault.remove(A, SecretType::KeyPassphrase));
    assert!(!vault.remove(A, SecretType::KeyPassphrase));

    let (vault, key) = open(&vault.to_bytes());
    let text = |profile, secret_type| {
        let found = vault.get(&key, profile, secret_type).unwrap();
        found.map(|secret| secret.expose().to_vec())
    };
    assert!(text(B, SecretType::SudoPassword).unwrap() == "baru-日本".as_bytes());
    assert!(text(A, SecretType::LoginPassword).unwrap() == b"ganti");
    assert!(text(A, SecretType::KeyPassphrase).is_none());
    assert!(text(B, SecretType::RootPassword).unwrap() == b"root-palsu!");
}

#[test]
fn secret_yang_sama_tidak_menghasilkan_ciphertext_yang_sama() {
    let (mut vault, key) = open(VAULT);
    let mut write = || {
        vault
            .set(&key, A, SecretType::LoginPassword, &secret("sama"))
            .unwrap();
        vault.to_bytes()
    };

    assert!(write() != write());
}

#[test]
fn vault_baru_terbuka_dengan_master_password_nya() {
    let (mut vault, key) = VaultFile::create(&secret("kata sandi baru")).unwrap();
    vault
        .set(&key, A, SecretType::RootPassword, &secret("palsu"))
        .unwrap();
    let vault = VaultFile::parse(&vault.to_bytes()).unwrap();

    assert_eq!(
        vault.unlock(&secret(MASTER)).unwrap_err(),
        VaultError::WrongPassword
    );
    let key = vault.unlock(&secret("kata sandi baru")).unwrap();
    let found = vault.get(&key, A, SecretType::RootPassword).unwrap();
    assert!(found.unwrap().expose() == b"palsu");
}

#[test]
fn isian_yang_tidak_bisa_dipakai_ditolak() {
    // Delapan byte, tetapi hanya empat karakter.
    let weak = VaultFile::create(&secret("éééé")).err();
    assert_eq!(weak, Some(VaultError::WeakPassword));

    let (mut vault, key) = open(VAULT);
    let mut set = |key, text: &str| vault.set(key, A, SecretType::LoginPassword, &secret(text));
    assert_eq!(set(&key, ""), Err(VaultError::InvalidSecret));
    assert_eq!(
        set(&key, &"x".repeat(1 << 20)),
        Err(VaultError::InvalidSecret)
    );
    let (_, other) = VaultFile::create(&secret("vault lain")).unwrap();
    assert_eq!(set(&other, "palsu"), Err(VaultError::WrongKey));
}
