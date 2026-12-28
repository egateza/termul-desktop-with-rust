//! Teks dialog native per bahasa (ADR 0006 butir 4). Dialog native sengaja tidak bergantung pada webview, jadi teksnya
//! ada di Rust, tidak di `src/i18n`. Bahasa Indonesia acuannya; bahasa lain harus mengisi semua kolom [`Texts`], jadi
//! terjemahan yang kurang menjadi error saat build.
//!
//! Bahasanya mengikuti setting `language`, diisi saat aplikasi mulai dan setiap kali pengaturan disimpan. Nilai dari
//! server atau user dimasukkan apa adanya oleh pemanggil, setelah `printable`.

use std::sync::atomic::{AtomicU8, Ordering};

static LANGUAGE: AtomicU8 = AtomicU8::new(0);

const LANGUAGES: [(&str, &Texts); 2] = [("id", &ID), ("en", &EN)];

pub fn set_language(tag: &str) {
    let index = LANGUAGES
        .iter()
        .position(|(known, _)| *known == tag)
        .unwrap_or(0);
    LANGUAGE.store(index as u8, Ordering::Relaxed);
}

/// Teks dalam bahasa yang sedang dipakai.
pub fn current() -> &'static Texts {
    let index = usize::from(LANGUAGE.load(Ordering::Relaxed));
    LANGUAGES.get(index).map_or(&ID, |(_, texts)| texts)
}

/// Tag yang tidak dikenal memakai Bahasa Indonesia, sama dengan UI.
#[cfg(test)]
fn for_tag(tag: &str) -> &'static Texts {
    LANGUAGES
        .iter()
        .find(|(known, _)| *known == tag)
        .map_or(&ID, |(_, texts)| texts)
}

pub struct Texts {
    // Tombol.
    pub ok: &'static str,
    pub cancel: &'static str,
    /// Nama tombol mata di dialog password, untuk pembaca layar.
    pub show_secret: &'static str,
    pub hide_secret: &'static str,
    pub yes: &'static str,
    pub no: &'static str,

    // Dialog file.
    pub profile_files: &'static str,
    pub snippet_files: &'static str,
    pub image_files: &'static str,
    pub program_files: &'static str,
    pub import_profiles: &'static str,
    pub export_profiles: &'static str,
    pub import_snippets: &'static str,
    pub export_snippets: &'static str,
    pub terminal_image: &'static str,
    pub download_to: &'static str,
    pub upload_files: &'static str,
    pub upload_folder: &'static str,
    pub pick_editor: &'static str,

    /// "dan 3 lainnya", untuk daftar yang dipotong.
    pub more: fn(usize) -> String,

    // File di server dan di PC. `list` sudah berisi daftar path, diakhiri baris baru.
    pub overwrite_title: &'static str,
    pub overwrite: fn(place: &str, list: &str) -> String,
    pub delete_remote_title: &'static str,
    pub delete_remote: fn(count: usize, place: &str, list: &str) -> String,
    pub delete_local_title: &'static str,
    pub delete_local: fn(count: usize, list: &str) -> String,
    pub copy_title: &'static str,
    /// Salin antar-server. `source` dan `target` nama host, `list` daftar item yang disalin.
    pub copy: fn(
        source: &str,
        list: &str,
        target: &str,
        address: &str,
        directory: &str,
        sensitive: bool,
    ) -> String,

    // Edit file server.
    pub edit_root_title: &'static str,
    pub edit_root: fn(place: &str, list: &str) -> String,
    pub sudo_title: &'static str,
    pub sudo: fn(place: &str) -> String,
    pub editors_title: &'static str,
    pub editors_intro: &'static str,
    pub editors_arguments: fn(arguments: &str) -> String,
    pub editors_file_argument: &'static str,
    pub editors_question: &'static str,
    pub changed_title: &'static str,
    pub changed: fn(list: &str, place: &str, is_gone: bool) -> String,
    pub large_title: &'static str,
    pub large: fn(megabytes: u64, list: &str, place: &str, opening: bool) -> String,
    pub discard_title: &'static str,
    pub discard: fn(list: &str, place: &str) -> String,

    // FTP dan host key.
    pub plain_ftp_title: &'static str,
    pub plain_ftp: fn(host: &str) -> String,
    pub certificate_title: &'static str,
    pub certificate: fn(host: &str, port: u16, reason: &str, sha256: &str, hex: &str) -> String,
    pub forget_title: &'static str,
    pub forget_certificate: fn(host: &str, port: u16, fingerprint: &str) -> String,
    pub forget_host_keys: fn(count: usize) -> String,
    pub forget_revoked: &'static str,
    pub forget_host_keys_after: &'static str,
    pub hashed_host: &'static str,
    pub new_host_title: &'static str,
    pub new_host: fn(host: &str, algorithm: &str, fingerprint: &str) -> String,

    // Login.
    pub retry: &'static str,
    pub password_title: &'static str,
    pub password: fn(address: &str) -> String,
    pub passphrase_title: &'static str,
    pub passphrase: fn(file: &str, address: &str) -> String,

    // Vault.
    pub open_vault_title: &'static str,
    pub master_password: fn(purpose: &str) -> String,
    pub wrong_master_password: &'static str,
    pub replace_vault_title: &'static str,
    pub replace_vault: &'static str,
    pub create_vault_title: &'static str,
    pub create_vault: &'static str,
    pub new_master_password: &'static str,
    pub weak_master_password: &'static str,
    pub master_password_mismatch: &'static str,
    pub repeat_master_password: &'static str,
    pub save_secret_title: &'static str,
    pub new_secret: fn(label: &str) -> String,
    pub remove_secret_title: &'static str,
    pub remove_secret: fn(label: &str) -> String,

    // Secret di vault, dan untuk apa vault dibuka.
    pub login_password: &'static str,
    pub key_passphrase: &'static str,
    pub sudo_password: &'static str,
    pub root_password: &'static str,
    /// Login tanpa menyebut jenisnya, misalnya saat Tes koneksi.
    pub password_word: &'static str,
    pub unsaved_secret: fn(kind: &str) -> String,
    pub host_password: fn(host: &str) -> String,
    pub for_saving: fn(label: &str) -> String,
    pub for_using: fn(label: &str, address: &str) -> String,
    pub for_sending: fn(label: &str) -> String,
    pub for_sudo_file: fn(path: &str) -> String,
}

pub static ID: Texts = Texts {
    ok: "Lanjut",
    cancel: "Batal",
    show_secret: "Tampilkan password",
    hide_secret: "Sembunyikan password",
    yes: "Ya",
    no: "Tidak",

    profile_files: "File profil TermUL (*.json)",
    snippet_files: "File snippet TermUL (*.json)",
    image_files: "Gambar (*.png, *.jpg, *.webp, *.gif, *.bmp)",
    program_files: "Program (*.exe)",
    import_profiles: "Impor profil",
    export_profiles: "Ekspor profil",
    import_snippets: "Impor snippet",
    export_snippets: "Ekspor snippet",
    terminal_image: "Gambar latar terminal",
    download_to: "Unduh ke folder",
    upload_files: "Unggah file",
    upload_folder: "Unggah folder",
    pick_editor: "Pilih editor",

    more: |count| format!("dan {count} lainnya"),

    overwrite_title: "Timpa file",
    overwrite: |place, list| {
        format!(
            "Sudah ada di {place}:\n\n{list}\nTimpa? Di dalam folder, hanya file bernama sama yang ditimpa."
        )
    },
    delete_remote_title: "Hapus file di server",
    delete_remote: |count, place, list| {
        format!(
            "Hapus {count} item ini dari {place}?\n\n{list}\nFolder dihapus beserta seluruh isinya, dan tidak bisa \
             dikembalikan."
        )
    },
    delete_local_title: "Hapus file di PC",
    delete_local: |count, list| {
        format!(
            "Pindahkan {count} item ini ke Recycle Bin?\n\n{list}\nFolder ikut dipindah beserta seluruh isinya."
        )
    },
    copy_title: "Unggah ke server lain",
    copy: |source, list, target, address, directory, sensitive| {
        let warning = if sensitive {
            format!("\n\nPERHATIAN: {target} adalah host sensitif, misalnya server produksi.")
        } else {
            String::new()
        };
        format!(
            "Salin langsung ke {target} ({address})?\n\nFolder tujuan: {directory}\n\nDari {source}:\n{list}\nFile yang \
             sudah ada ditanyakan dulu sebelum ditimpa.{warning}"
        )
    },

    edit_root_title: "Edit sebagai root",
    edit_root: |place, list| {
        format!(
            "File ini tidak bisa disimpan {place}:\n\n{list}\nEdit sebagai root dengan sudo? Setiap simpan dipasang lewat \
             sudo, dengan backup di /var/backups/termul dan validasi seperti nginx -t kalau ada. Kalau tidak, file dibuka \
             sebagai Lihat saja."
        )
    },
    sudo_title: "Password sudo",
    sudo: |place| format!("Password sudo untuk {place}. Tidak disimpan."),
    editors_title: "Simpan editor",
    editors_intro: "TermUL akan menjalankan program ini untuk membuka file dari server:",
    editors_arguments: |arguments| format!("Argumen: {arguments}"),
    editors_file_argument: "(path file)",
    editors_question: "Simpan? Pastikan ini program yang Anda pilih sendiri.",
    changed_title: "File berubah di server",
    changed: |list, place, is_gone| {
        let (what, question) = if is_gone {
            ("sudah dihapus", "Buat lagi dengan versi Anda?")
        } else {
            (
                "sudah diubah di server sejak Anda membukanya",
                "Timpa dengan versi Anda?",
            )
        };
        format!(
            "File ini {what}:\n\n{list}{place}\n\n{question} Kalau tidak, perubahan Anda tetap tersimpan di komputer ini \
             dan bisa diunggah lagi dari daftar file yang diedit."
        )
    },
    large_title: "File besar",
    large: |megabytes, list, place, opening| {
        let question = if opening {
            "Editor teks bisa lambat, dan setiap kali disimpan seluruh isinya diunggah lagi. Tetap buka?"
        } else {
            "Seluruh isinya akan diunggah ke server. Unggah sekarang? Kalau tidak, perubahan Anda tetap tersimpan di \
             komputer ini dan bisa diunggah dari daftar file yang diedit."
        };
        format!("File ini {megabytes} MB:\n\n{list}{place}\n\n{question}")
    },
    discard_title: "Buang perubahan",
    discard: |list, place| {
        format!(
            "Perubahan Anda di file ini belum terunggah:\n\n{list}{place}\n\nBuang perubahan itu? Tidak bisa \
             dikembalikan."
        )
    },

    plain_ftp_title: "FTP tanpa enkripsi",
    plain_ftp: |host| {
        format!(
            "FTP biasa mengirim username, password, dan isi file ke {host} tanpa enkripsi. Siapa pun di jaringan yang \
             sama bisa membacanya.\n\nPakai FTPS kalau server mendukungnya. Tetap simpan dengan FTP biasa?"
        )
    },
    certificate_title: "Sertifikat FTPS baru",
    certificate: |host, port, reason, sha256, hex| {
        format!(
            "Sertifikat FTPS {host}:{port} tidak lolos pemeriksaan: {reason}.\n\n{sha256}\n{hex}\n\nCocokkan \
             fingerprint di atas dengan milik server. Percayai dan simpan?"
        )
    },
    forget_title: "Hapus host key",
    forget_certificate: |host, port, fingerprint| {
        format!(
            "Lupakan sertifikat FTPS {host}:{port}?\n\n{fingerprint}\n\nSambungan berikutnya akan menanyakan sertifikat \
             server ini lagi. Lakukan hanya kalau admin server memang menggantinya."
        )
    },
    forget_host_keys: |count| format!("Hapus {count} host key ini?"),
    forget_revoked: "Key bertanda @revoked tidak akan ditolak lagi.",
    forget_host_keys_after: "Koneksi berikutnya akan menanyakan fingerprint lagi. Lakukan hanya kalau key-nya memang \
                             berubah, misalnya karena server di-install ulang.",
    hashed_host: "(nama di-hash)",
    new_host_title: "Host baru",
    new_host: |host, algorithm, fingerprint| {
        format!(
            "Server {host} belum pernah disambung dari aplikasi ini.\n\n{algorithm}\n{fingerprint}\n\nCocokkan \
             fingerprint di atas dengan milik server. Percayai dan simpan?"
        )
    },

    retry: "Belum diterima, coba lagi.",
    password_title: "Password login",
    password: |address| format!("Password untuk {address}"),
    passphrase_title: "Passphrase private key",
    passphrase: |file, address| format!("Passphrase key {file} untuk {address}"),

    open_vault_title: "Buka vault",
    master_password: |purpose| format!("Master password vault, untuk {purpose}"),
    wrong_master_password: "Master password salah, coba lagi.",
    replace_vault_title: "Ganti vault",
    replace_vault: "Vault versi Java berbeda dengan vault di aplikasi ini.\n\nGanti vault di aplikasi ini dengan \
                    salinan dari versi Java? Password yang hanya ada di vault sekarang akan hilang.",
    create_vault_title: "Buat vault",
    create_vault: "Vault belum ada. Buat vault baru untuk menyimpan password secara terenkripsi?\n\nAnda akan membuat \
                   master password. Master password yang lupa tidak bisa dipulihkan.",
    new_master_password: "Master password baru, minimal 8 karakter",
    weak_master_password: "Master password minimal 8 karakter.",
    master_password_mismatch: "Kedua isian tidak sama.",
    repeat_master_password: "Ulangi master password baru",
    save_secret_title: "Simpan ke vault",
    new_secret: |label| format!("Isi {label}"),
    remove_secret_title: "Hapus password",
    remove_secret: |label| format!("Hapus {label} dari vault?"),

    login_password: "password login",
    key_passphrase: "passphrase key",
    sudo_password: "password sudo",
    root_password: "password root",
    password_word: "password",
    unsaved_secret: |kind| format!("{kind} baru"),
    host_password: |host| format!("password {host}"),
    for_saving: |label| format!("menyimpan {label}"),
    for_using: |label, address| format!("memakai {label} {address}"),
    for_sending: |label| format!("mengirim {label}"),
    for_sudo_file: |path| format!("membuka {path} dengan sudo"),
};

pub static EN: Texts = Texts {
    ok: "Continue",
    cancel: "Cancel",
    show_secret: "Show password",
    hide_secret: "Hide password",
    yes: "Yes",
    no: "No",

    profile_files: "TermUL profile files (*.json)",
    snippet_files: "TermUL snippet files (*.json)",
    image_files: "Images (*.png, *.jpg, *.webp, *.gif, *.bmp)",
    program_files: "Programs (*.exe)",
    import_profiles: "Import profiles",
    export_profiles: "Export profiles",
    import_snippets: "Import snippets",
    export_snippets: "Export snippets",
    terminal_image: "Terminal background image",
    download_to: "Download to folder",
    upload_files: "Upload files",
    upload_folder: "Upload folder",
    pick_editor: "Choose editor",

    more: |count| format!("and {count} more"),

    overwrite_title: "Replace files",
    overwrite: |place, list| {
        format!(
            "Already on {place}:\n\n{list}\nReplace? Inside folders, only files with the same name are replaced."
        )
    },
    delete_remote_title: "Delete files on server",
    delete_remote: |count, place, list| {
        let items = if count == 1 {
            "this item"
        } else {
            "these items"
        };
        format!(
            "Delete {count} {items} from {place}?\n\n{list}\nFolders are deleted with everything in them, and this \
             cannot be undone."
        )
    },
    delete_local_title: "Delete files on this PC",
    delete_local: |count, list| {
        let items = if count == 1 { "item" } else { "items" };
        format!(
            "Move {count} {items} to the Recycle Bin?\n\n{list}\nFolders are moved with everything in them."
        )
    },
    copy_title: "Upload to another server",
    copy: |source, list, target, address, directory, sensitive| {
        let warning = if sensitive {
            format!("\n\nWARNING: {target} is a sensitive host, such as a production server.")
        } else {
            String::new()
        };
        format!(
            "Copy straight to {target} ({address})?\n\nTarget folder: {directory}\n\nFrom {source}:\n{list}\nExisting \
             files are asked about before they are replaced.{warning}"
        )
    },

    edit_root_title: "Edit as root",
    edit_root: |place, list| {
        format!(
            "This file cannot be saved by {place}:\n\n{list}\nEdit as root with sudo? Every save is installed with sudo, \
             with a backup in /var/backups/termul and validation such as nginx -t when available. Otherwise the file \
             opens as View only."
        )
    },
    sudo_title: "Sudo password",
    sudo: |place| format!("Sudo password for {place}. It is not saved."),
    editors_title: "Save editors",
    editors_intro: "TermUL will run these programs to open files from servers:",
    editors_arguments: |arguments| format!("Arguments: {arguments}"),
    editors_file_argument: "(file path)",
    editors_question: "Save? Make sure these are programs you chose yourself.",
    changed_title: "File changed on server",
    changed: |list, place, is_gone| {
        let (what, question) = if is_gone {
            ("has been deleted", "Create it again with your version?")
        } else {
            (
                "has changed on the server since you opened it",
                "Replace it with your version?",
            )
        };
        format!(
            "This file {what}:\n\n{list}{place}\n\n{question} Otherwise your changes stay on this computer and can be \
             uploaded later from the list of edited files."
        )
    },
    large_title: "Large file",
    large: |megabytes, list, place, opening| {
        let question = if opening {
            "Text editors may be slow, and every save uploads the whole file again. Open it anyway?"
        } else {
            "The whole file will be uploaded to the server. Upload now? Otherwise your changes stay on this computer \
             and can be uploaded from the list of edited files."
        };
        format!("This file is {megabytes} MB:\n\n{list}{place}\n\n{question}")
    },
    discard_title: "Discard changes",
    discard: |list, place| {
        format!(
            "Your changes to this file have not been uploaded:\n\n{list}{place}\n\nDiscard them? This cannot be undone."
        )
    },

    plain_ftp_title: "Unencrypted FTP",
    plain_ftp: |host| {
        format!(
            "Plain FTP sends the username, password, and file contents to {host} without encryption. Anyone on the \
             same network can read them.\n\nUse FTPS if the server supports it. Save with plain FTP anyway?"
        )
    },
    certificate_title: "New FTPS certificate",
    certificate: |host, port, reason, sha256, hex| {
        format!(
            "The FTPS certificate of {host}:{port} did not pass verification: {reason}.\n\n{sha256}\n{hex}\n\nCompare \
             the fingerprint above with the server's. Trust and save it?"
        )
    },
    forget_title: "Delete host key",
    forget_certificate: |host, port, fingerprint| {
        format!(
            "Forget the FTPS certificate of {host}:{port}?\n\n{fingerprint}\n\nThe next connection will ask about this \
             server's certificate again. Only do this if the server admin really replaced it."
        )
    },
    forget_host_keys: |count| {
        if count == 1 {
            "Delete this host key?".to_owned()
        } else {
            format!("Delete these {count} host keys?")
        }
    },
    forget_revoked: "Keys marked @revoked will no longer be refused.",
    forget_host_keys_after: "The next connection will ask about the fingerprint again. Only do this if the key really \
                             changed, for example because the server was reinstalled.",
    hashed_host: "(hashed name)",
    new_host_title: "New host",
    new_host: |host, algorithm, fingerprint| {
        format!(
            "This app has never connected to {host}.\n\n{algorithm}\n{fingerprint}\n\nCompare the fingerprint above \
             with the server's. Trust and save it?"
        )
    },

    retry: "Not accepted, try again.",
    password_title: "Login password",
    password: |address| format!("Password for {address}"),
    passphrase_title: "Private key passphrase",
    passphrase: |file, address| format!("Passphrase of key {file} for {address}"),

    open_vault_title: "Open vault",
    master_password: |purpose| format!("Vault master password, for {purpose}"),
    wrong_master_password: "Wrong master password, try again.",
    replace_vault_title: "Replace vault",
    replace_vault: "The Java version's vault differs from this app's vault.\n\nReplace this app's vault with the copy \
                    from the Java version? Passwords that exist only in the current vault will be lost.",
    create_vault_title: "Create vault",
    create_vault: "There is no vault yet. Create a new vault to store passwords encrypted?\n\nYou will create a master \
                   password. A forgotten master password cannot be recovered.",
    new_master_password: "New master password, at least 8 characters",
    weak_master_password: "The master password needs at least 8 characters.",
    master_password_mismatch: "The two entries do not match.",
    repeat_master_password: "Repeat the new master password",
    save_secret_title: "Save to vault",
    new_secret: |label| format!("Enter the {label}"),
    remove_secret_title: "Delete password",
    remove_secret: |label| format!("Delete the {label} from the vault?"),

    login_password: "login password",
    key_passphrase: "key passphrase",
    sudo_password: "sudo password",
    root_password: "root password",
    password_word: "password",
    unsaved_secret: |kind| format!("new {kind}"),
    host_password: |host| format!("password of {host}"),
    for_saving: |label| format!("saving the {label}"),
    for_using: |label, address| format!("using the {label} of {address}"),
    for_sending: |label| format!("sending the {label}"),
    for_sudo_file: |path| format!("opening {path} with sudo"),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tag_yang_tidak_dikenal_memakai_bahasa_indonesia() {
        assert_eq!(for_tag("en").yes, "Yes");
        assert_eq!(for_tag("fr").yes, "Ya");
        assert_eq!(for_tag("id").yes, "Ya");
        // Tanpa set_language, misalnya selama test lain berjalan.
        assert_eq!(current().yes, "Ya");
    }
}
