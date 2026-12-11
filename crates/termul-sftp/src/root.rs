//! Mengganti file yang tidak bisa ditulis user yang login, misalnya milik root, lewat sudo. Seperti `SudoWriter` di versi
//! Java:
//!
//! 1. lewat SFTP, isi baru ditulis ke folder `/tmp/termul-<acak>` yang dibuat dengan mode 700 sebelum ada isinya;
//! 2. satu `sudo sh -c <script>` sebagai root memeriksa bahwa file di server belum berubah, mengikuti symlink, membuat
//!    backup di [`BACKUP_DIR`], memasang isi baru dengan pemilik, grup, dan mode file lama lewat file sementara di folder
//!    yang sama lalu `mv` (atomic), menjalankan hook validasi, dan mengembalikan backup kalau validasi gagal. Semuanya
//!    dalam satu sudo, jadi rollback tetap jalan walaupun yang rusak `sudoers`;
//! 3. folder sementara dihapus, juga kalau gagal.
//!
//! Password sudo hanya lewat stdin (`sudo -S -k -p ''`), tidak pernah di argumen perintah. `-k` membuat sudo selalu
//! membaca password, jadi stdin tidak pernah sampai ke script. Password yang salah tidak dicoba lagi, supaya tidak memicu
//! penguncian akun.

use std::time::Duration;

use russh_sftp::protocol::{FileAttributes, OpenFlags};
use termul_core::Secret;
use termul_ssh::{Connection, ExecOutput, SshError};
use uuid::Uuid;

use crate::{CHUNK, Sftp, SftpError, Version, paths};

/// Folder backup di server, hanya untuk root.
pub const BACKUP_DIR: &str = "/var/backups/termul";
const KEEP_BACKUPS: u32 = 10;
/// Supaya backup file besar tidak menghabiskan disk server.
const KEEP_LARGE_BACKUPS: u32 = 3;
const LARGE: u64 = 20 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(90);
/// Pesan dari server yang ditampilkan, dalam karakter.
const MAX_MESSAGE: usize = 2000;

const EXIT_ROLLED_BACK: u32 = 10;
const EXIT_ROLLBACK_FAILED: u32 = 11;
const EXIT_TARGET: u32 = 20;
const EXIT_BACKUP: u32 = 21;
const EXIT_INSTALL: u32 = 22;
const EXIT_CHANGED: u32 = 23;
/// Exit code sudo sendiri saat menolak.
const SUDO_FAILED: u32 = 1;

/// Argumen: $1 target, $2 isi baru, $3 hook (boleh kosong), $4 folder backup, $5 jumlah backup, $6 versi yang diharapkan
/// (`ukuran waktu`, boleh kosong). Baris terakhir stdout adalah path backup; pesan dan output hook ke stderr.
const SCRIPT: &str = r#"target=$1; src=$2; hook=$3; bakdir=$4; keep=$5; expect=$6
dst=$(readlink -f "$target") || { echo "Path tidak valid: $target" >&2; exit 20; }
[ -f "$dst" ] || { echo "Bukan file biasa: $dst" >&2; exit 20; }
if [ -n "$expect" ] && [ "$(stat -c '%s %Y' "$dst")" != "$expect" ]; then echo "Sudah berubah di server: $dst" >&2; exit 23; fi
mode=$(stat -c %a "$dst") && owner=$(stat -c %u "$dst") && group=$(stat -c %g "$dst") || exit 20
dir=$(dirname "$dst"); base=$(basename "$dst")
tmp="$dir/.$base.termul-$$.tmp"
umask 077
mkdir -p "$bakdir" && chmod 700 "$bakdir" || { echo "Gagal membuat folder backup $bakdir" >&2; exit 21; }
key=$(printf '%s' "$dst" | tr '/' '%')
bak="$bakdir/$key.$(date +%Y%m%d-%H%M%S).$$"
cp -p "$dst" "$bak" || { echo "Gagal membuat backup $bak" >&2; exit 21; }
install -m "$mode" -o "$owner" -g "$group" "$src" "$tmp" || { rm -f "$tmp"; echo "Gagal memasang file baru" >&2; exit 22; }
mv -f "$tmp" "$dst" || { rm -f "$tmp"; echo "Gagal mengganti $dst" >&2; exit 22; }
if [ -n "$hook" ]; then
  if ! TERMUL_FILE="$dst" sh -c "$hook" >&2 </dev/null; then
    rtmp="$dir/.$base.termul-$$.rollback"
    if cp -p "$bak" "$rtmp" && mv -f "$rtmp" "$dst"; then exit 10; fi
    rm -f "$rtmp"; exit 11
  fi
fi
ls -1t "$bakdir/$key".* 2>/dev/null | tail -n +$((keep + 1)) | while IFS= read -r old; do rm -f "$old"; done
printf '%s\n' "$bak"
exit 0
"#;

/// Password sudo untuk satu percobaan.
pub enum Password {
    /// Dari vault. Kalau ditolak, user perlu memperbaruinya di profil host.
    Stored(Secret),
    /// Diketik user untuk percobaan ini saja.
    Typed(Secret),
    /// Coba `sudo -n`, untuk server dengan `NOPASSWD`.
    None,
}

/// Hasil yang berhasil.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Isi lama di server.
    pub backup: String,
    pub version: Option<Version>,
}

/// Argumen: $1 file yang dibaca, $2 salinannya di folder pribadi user. Baris terakhir stdout adalah `ukuran waktu` file
/// asli, dibaca sebelum disalin. `$SUDO_UID` dan `$SUDO_GID` diisi sudo: user yang login.
const READ_SCRIPT: &str = r#"target=$1; copy=$2
src=$(readlink -f "$target") || { echo "Path tidak valid: $target" >&2; exit 20; }
[ -f "$src" ] || { echo "Bukan file biasa: $src" >&2; exit 20; }
version=$(stat -c '%s %Y' "$src") || exit 20
umask 077
cp -- "$src" "$copy" || { echo "Gagal menyalin $src" >&2; exit 22; }
chown "$SUDO_UID:$SUDO_GID" "$copy" && chmod 600 "$copy" || { rm -f "$copy"; echo "Gagal menyerahkan salinan" >&2; exit 22; }
printf '%s\n' "$version"
exit 0
"#;

impl Sftp {
    /// Mengunduh `remote` yang tidak bisa dibaca user yang login, lewat sudo, ke `local`. Hasilnya versi file asli saat
    /// disalin, untuk pemeriksaan konflik saat disimpan.
    pub async fn read_as_root(
        &self,
        connection: &Connection,
        remote: &str,
        local: &std::path::Path,
        password: Password,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Version, SftpError> {
        if !paths::is_entry(remote) {
            return Err(SftpError::RemoteName(remote.to_owned()));
        }
        let directory = format!("/tmp/termul-{}", Uuid::new_v4().simple());
        let copy = paths::join_text(&directory, "isi");
        let result = async {
            let made = self.0.mkdir(directory.as_str(), private(0o700)).await;
            made.map_err(|error| SftpError::new(error, &directory))?;
            let command = [
                "sh",
                "-c",
                &quote(READ_SCRIPT),
                "termul",
                &quote(remote),
                &quote(&copy),
            ]
            .join(" ");
            let output = run(connection, &command, password, TIMEOUT).await?;
            if output.status != Some(0) {
                return Err(match output.status {
                    Some(20 | 22) => SftpError::Sudo(message(&output.stderr)),
                    _ => sudo_failure(&output, remote),
                });
            }
            let version = parse_version(&output.stdout).ok_or_else(|| {
                SftpError::Sudo(format!("hasil yang tidak dikenal dari {remote}"))
            })?;
            self.download_to(&copy, local, progress).await?;
            Ok(version)
        }
        .await;
        // Salinannya milik user ini di folder milik user ini, jadi selalu bisa dihapus selama koneksinya hidup.
        let _ = self.0.remove(copy.as_str()).await;
        let _ = self.0.rmdir(directory.as_str()).await;
        result
    }

    /// Mengganti isi `remote` dengan `content` lewat sudo, dengan hook validasi `hook` (boleh kosong). Kalau `expected` sudah
    /// bukan versi yang ada di server, hasilnya [`SftpError::Changed`] dan tidak ada yang diganti. `progress` menerima
    /// jumlah byte yang sudah dikirim ke file sementara; setelah semuanya terkirim, script sudo yang memasangnya.
    #[expect(clippy::too_many_arguments, reason = "semua dibutuhkan script sudo")]
    pub async fn install_as_root(
        &self,
        connection: &Connection,
        content: &[u8],
        remote: &str,
        expected: Option<Version>,
        hook: &str,
        password: Password,
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<Installed, SftpError> {
        if !paths::is_entry(remote) {
            return Err(SftpError::RemoteName(remote.to_owned()));
        }
        let directory = format!("/tmp/termul-{}", Uuid::new_v4().simple());
        let staged = paths::join_text(&directory, "isi");
        let result = async {
            self.stage(&directory, &staged, content, progress).await?;
            let size = content.len() as u64;
            let command = command(remote, &staged, hook, keep_backups(size), expected);
            let limit = TIMEOUT + Duration::from_secs(size / (1024 * 1024));
            let output = run(connection, &command, password, limit).await?;
            let backup = interpret(&output, remote, hook)?;
            Ok(Installed {
                backup,
                version: self.version(remote).await.ok().flatten(),
            })
        }
        .await;
        // Hasilnya sudah ada; kegagalan membersihkan hanya meninggalkan file di folder yang hanya bisa dibuka user ini.
        let _ = self.0.remove(staged.as_str()).await;
        let _ = self.0.rmdir(directory.as_str()).await;
        result
    }

    /// Folder baru, jadi tidak mungkin milik orang lain atau symlink, dan isinya hanya bisa dibaca user ini.
    async fn stage(
        &self,
        directory: &str,
        staged: &str,
        content: &[u8],
        progress: &(dyn Fn(u64) + Sync),
    ) -> Result<(), SftpError> {
        let made = self.0.mkdir(directory, private(0o700)).await;
        made.map_err(|error| SftpError::new(error, directory))?;
        let flags = OpenFlags::WRITE | OpenFlags::CREATE | OpenFlags::EXCLUDE;
        let opened = self.0.open(staged, flags, private(0o600)).await;
        let handle = opened
            .map_err(|error| SftpError::new(error, staged))?
            .handle;
        let mut written = Ok(());
        for (index, chunk) in content.chunks(CHUNK as usize).enumerate() {
            let offset = index as u64 * u64::from(CHUNK);
            written = self
                .0
                .write(handle.clone(), offset, chunk.to_vec())
                .await
                .map(drop);
            if written.is_err() {
                break;
            }
            progress(offset + chunk.len() as u64);
        }
        let closed = self.0.close(handle).await.map(drop);
        written
            .and(closed)
            .map_err(|error| SftpError::new(error, staged))
    }
}

fn private(mode: u32) -> FileAttributes {
    FileAttributes {
        permissions: Some(mode),
        ..FileAttributes::empty()
    }
}

/// `ukuran waktu` di baris terakhir.
fn parse_version(stdout: &[u8]) -> Option<Version> {
    let text = String::from_utf8_lossy(stdout);
    let (size, modified) = text.lines().last()?.trim().split_once(' ')?;
    Some(Version {
        size: size.parse().ok()?,
        modified: Some(modified.parse().ok()?),
    })
}

/// Perintah sudo tanpa awalan `sudo`. Semua argumen dikutip, jadi path yang aneh tidak bisa menyisipkan perintah.
fn command(remote: &str, staged: &str, hook: &str, keep: u32, expected: Option<Version>) -> String {
    let expect = expected
        .and_then(|version| Some(format!("{} {}", version.size, version.modified?)))
        .unwrap_or_default();
    [
        "sh".to_owned(),
        "-c".to_owned(),
        quote(SCRIPT),
        "termul".to_owned(),
        quote(remote),
        quote(staged),
        quote(hook),
        quote(BACKUP_DIR),
        keep.to_string(),
        quote(&expect),
    ]
    .join(" ")
}

/// Kutip tunggal POSIX.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

fn keep_backups(size: u64) -> u32 {
    if size >= LARGE {
        KEEP_LARGE_BACKUPS
    } else {
        KEEP_BACKUPS
    }
}

async fn run(
    connection: &Connection,
    command: &str,
    password: Password,
    limit: Duration,
) -> Result<ExecOutput, SftpError> {
    let (sudo, secret, stored) = match password {
        Password::Stored(secret) => ("sudo -S -k -p ''", Some(secret), true),
        Password::Typed(secret) => ("sudo -S -k -p ''", Some(secret), false),
        Password::None => ("sudo -n", None, false),
    };
    let had_password = secret.is_some();
    let stdin = secret.map(|secret| secret.with_suffix(b'\n'));
    // LC_ALL=C supaya pesan sudo bisa dikenali.
    let output = connection
        .exec(&format!("env LC_ALL=C {sudo} {command}"), stdin, limit)
        .await
        .map_err(|error| match error {
            SshError::ExecTimedOut => SftpError::TimedOut,
            _ => SftpError::Closed,
        })?;
    if output.status == Some(SUDO_FAILED) {
        let message = lower(&output.stderr);
        if !had_password && message.contains("a password is required") {
            return Err(SftpError::SudoPasswordNeeded);
        }
        if [
            "incorrect password",
            "sorry, try again",
            "no password was provided",
        ]
        .iter()
        .any(|text| message.contains(text))
        {
            return Err(SftpError::SudoWrongPassword { stored });
        }
    }
    Ok(output)
}

fn lower(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_lowercase()
}

/// Pesan dari server, dipotong.
fn message(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    let mut short: String = text.chars().take(MAX_MESSAGE).collect();
    if short.len() < text.len() {
        short.push('…');
    }
    short
}

fn interpret(output: &ExecOutput, remote: &str, hook: &str) -> Result<String, SftpError> {
    let reason = message(&output.stderr);
    match output.status {
        Some(0) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let backup = stdout.lines().last().unwrap_or_default().trim().to_owned();
            if backup.starts_with(BACKUP_DIR) {
                Ok(backup)
            } else {
                Err(SftpError::Sudo(format!(
                    "hasil yang tidak dikenal dari {remote}"
                )))
            }
        }
        Some(EXIT_ROLLED_BACK) => Err(SftpError::Validation {
            path: remote.to_owned(),
            hook: hook.to_owned(),
            output: reason,
            rolled_back: true,
        }),
        Some(EXIT_ROLLBACK_FAILED) => Err(SftpError::Validation {
            path: remote.to_owned(),
            hook: hook.to_owned(),
            output: reason,
            rolled_back: false,
        }),
        Some(EXIT_CHANGED) => Err(SftpError::Changed(remote.to_owned())),
        Some(EXIT_TARGET | EXIT_BACKUP | EXIT_INSTALL) => Err(SftpError::Sudo(reason)),
        _ => Err(sudo_failure(output, remote)),
    }
}

/// Kegagalan sudo sendiri, atau perintah yang tidak dikenal hasilnya.
fn sudo_failure(output: &ExecOutput, remote: &str) -> SftpError {
    let reason = message(&output.stderr);
    let lower = reason.to_lowercase();
    if lower.contains("not in the sudoers") || lower.contains("is not allowed to") {
        return SftpError::SudoDenied(remote.to_owned());
    }
    if lower.contains("a password is required") {
        return SftpError::SudoPasswordNeeded;
    }
    let code = output.status.map_or_else(
        || "tanpa exit code".to_owned(),
        |code| format!("exit {code}"),
    );
    SftpError::Sudo(format!("sudo gagal ({code}). {reason}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output(status: u32, stdout: &str, stderr: &str) -> ExecOutput {
        ExecOutput {
            status: Some(status),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.as_bytes().to_vec(),
        }
    }

    #[test]
    fn argumen_dikutip_sehingga_path_aneh_tidak_bisa_menyisipkan_perintah() {
        let version = Version {
            size: 12,
            modified: Some(34),
        };
        let command = command(
            "/etc/a'; reboot; '",
            "/tmp/termul-x/isi",
            "",
            10,
            Some(version),
        );
        let tail = r" termul '/etc/a'\''; reboot; '\''' '/tmp/termul-x/isi' '' '/var/backups/termul' 10 '12 34'";
        assert!(command.ends_with(tail), "{command}");
        assert!(command.starts_with("sh -c '"));
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote(""), "''");
    }

    #[test]
    fn hasil_script_diterjemahkan() {
        let backup = format!("{BACKUP_DIR}/%etc%app.conf.20261208-101010.42");
        let done = interpret(&output(0, &format!("{backup}\n"), ""), "/etc/app.conf", "");
        assert_eq!(done.ok(), Some(backup));
        let failed = interpret(
            &output(10, "", "nginx: [emerg] unexpected \"}\"\n"),
            "/etc/nginx/a",
            "nginx -t",
        );
        assert!(
            matches!(failed, Err(SftpError::Validation { rolled_back: true, ref output, .. }) if output.contains("unexpected"))
        );
        assert!(matches!(
            interpret(&output(11, "", ""), "/a", "x"),
            Err(SftpError::Validation {
                rolled_back: false,
                ..
            })
        ));
        assert!(matches!(
            interpret(&output(23, "", ""), "/a", ""),
            Err(SftpError::Changed(_))
        ));
        assert!(matches!(
            interpret(&output(22, "", "Gagal memasang"), "/a", ""),
            Err(SftpError::Sudo(_))
        ));
        let denied = output(1, "", "dev is not in the sudoers file.");
        assert!(matches!(
            interpret(&denied, "/a", ""),
            Err(SftpError::SudoDenied(_))
        ));
        assert!(matches!(
            interpret(&output(0, "aneh\n", ""), "/a", ""),
            Err(SftpError::Sudo(_))
        ));
    }

    #[test]
    fn versi_dari_script_baca() {
        let version = Version {
            size: 12,
            modified: Some(1_796_000_000),
        };
        assert_eq!(parse_version(b"12 1796000000\n"), Some(version));
        for bad in [&b""[..], b"12", b"x 1", b"12 -1"] {
            assert_eq!(parse_version(bad), None);
        }
    }

    #[test]
    fn file_besar_menyimpan_lebih_sedikit_backup() {
        assert_eq!(keep_backups(1), KEEP_BACKUPS);
        assert_eq!(keep_backups(LARGE), KEEP_LARGE_BACKUPS);
    }

    #[test]
    fn pesan_server_dipotong() {
        let long = "x".repeat(MAX_MESSAGE + 10);
        assert_eq!(message(long.as_bytes()).chars().count(), MAX_MESSAGE + 1);
        assert_eq!(message(b"  ok \n"), "ok");
    }
}
