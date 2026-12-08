//! Variabel lingkungan yang diwarisi program yang dijalankan TermUL.
//!
//! Editor dan aplikasi bawaan OS membuka salinan file dari server. Beberapa variabel mengubah program itu menjadi
//! penjalan script: dengan `ELECTRON_RUN_AS_NODE`, VS Code menjalankan file yang diberikan sebagai JavaScript, dan
//! `NODE_OPTIONS` bisa memuat script lain. Variabel seperti ini ikut terwarisi kalau TermUL dijalankan dari VS Code,
//! misalnya lewat debugger.

/// Nama variabel yang tidak boleh sampai ke program yang dijalankan TermUL.
pub fn is_risky(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["ELECTRON_", "NODE_", "VSCODE_"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// Membuang variabel berisiko dari proses ini, dan mengembalikan namanya. Harus dipanggil di awal `main`, sebelum thread
/// lain dibuat.
pub fn remove_risky() -> Vec<String> {
    let mut removed = Vec::new();
    for (name, _) in std::env::vars_os() {
        let Some(text) = name.to_str() else { continue };
        if is_risky(text) {
            // SAFETY: dipanggil di awal `main` sebelum thread lain ada, jadi tidak ada yang membaca lingkungan proses
            // bersamaan dengan perubahan ini.
            unsafe { std::env::remove_var(&name) };
            removed.push(text.to_owned());
        }
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variabel_yang_mengubah_program_lain_dikenali() {
        for name in [
            "ELECTRON_RUN_AS_NODE",
            "electron_run_as_node",
            "NODE_OPTIONS",
            "VSCODE_IPC_HOOK_CLI",
        ] {
            assert!(is_risky(name), "{name}");
        }
        for name in ["PATH", "APPDATA", "USERPROFILE", "NODENAME", "TERMUL_HOME"] {
            assert!(!is_risky(name), "{name}");
        }
    }
}
