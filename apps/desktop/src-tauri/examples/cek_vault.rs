//! Memeriksa apakah salinan vault versi Java terbuka di versi Rust. Hanya membaca, dan tidak menampilkan isi secret.
//!
//! ```text
//! cargo run --example cek_vault -- <folder salinan>\vault.bin
//! ```
//!
//! Kalau `vault.bin.dpapi` ada di sampingnya, jalur "Ingat di PC ini" ikut diperiksa.

use std::fs;
use std::path::PathBuf;

use termul_core::Secret;
use termul_platform::dialog::{Palette, Prompt, Reveal, ask_secret};
use termul_platform::dpapi;
use termul_vault::{DataKey, VaultFile};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(std::env::args_os().nth(1).ok_or("Isi lokasi vault.bin")?);
    let vault = VaultFile::parse(&fs::read(&path)?)?;
    println!("Format dikenali, {} secret", vault.entries().count());

    let mut blob = path.clone().into_os_string();
    blob.push(".dpapi");
    if fs::exists(&blob)? {
        let key = dpapi::unprotect(&fs::read(&blob)?)?;
        let key = vault.unlock_with_key(Secret::from(key))?;
        println!("DPAPI: {}", check(&vault, &key));
    } else {
        println!("DPAPI: dilewati, vault.bin.dpapi tidak ada");
    }

    let prompt = Prompt {
        title: "Periksa vault",
        message: "Master password vault versi Java",
        accept: "Lanjut",
        reject: "Batal",
        palette: Palette::DARK,
    };
    let reveal = Reveal {
        show: "Tampilkan",
        hide: "Sembunyikan",
        flat: false,
    };
    match ask_secret(0, prompt, reveal)? {
        Some(password) => {
            let key = vault.unlock(&Secret::from(password))?;
            println!("Master password: {}", check(&vault, &key));
        }
        None => println!("Master password: dilewati"),
    }
    Ok(())
}

fn check(vault: &VaultFile, key: &DataKey) -> String {
    let total = vault.entries().count();
    let readable = vault
        .entries()
        .filter(|(profile, secret_type)| {
            matches!(vault.get(key, *profile, *secret_type), Ok(Some(_)))
        })
        .count();
    format!("{readable} dari {total} secret terbaca")
}
