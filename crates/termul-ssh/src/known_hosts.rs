//! `known_hosts` milik aplikasi, berformat OpenSSH.
//!
//! Tidak memakai pemeriksa bawaan `russh`: di sana file yang gagal dibaca dianggap kosong, dan key dengan algoritma lain
//! dianggap host baru. Di sini keduanya menghentikan koneksi.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use hmac::{Hmac, KeyInit, Mac};
use russh::keys::ssh_key::known_hosts::{Entry, HostPatterns, Marker};
use russh::keys::{Algorithm, HashAlg, PublicKey};
use sha1::Sha1;
use termul_core::files::write_atomic;

#[derive(Debug, thiserror::Error)]
pub enum KnownHostsError {
    #[error("known_hosts tidak bisa dibaca, koneksi dihentikan")]
    Read(#[source] io::Error),
    #[error("known_hosts tidak bisa ditulis, koneksi dihentikan")]
    Write(#[source] io::Error),
    #[error("Nama host tidak valid")]
    InvalidHost,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    Match,
    /// Host tercatat, tetapi tidak ada key yang sama. Berisi fingerprint yang tersimpan.
    Mismatch(Vec<String>),
    Revoked,
    Unknown,
}

/// Satu nilai ini dipakai bersama semua koneksi, supaya penulisannya tidak saling menimpa.
pub struct KnownHosts {
    path: PathBuf,
    write_lock: Mutex<()>,
}

impl KnownHosts {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            write_lock: Mutex::default(),
        }
    }

    pub(crate) fn check(
        &self,
        host: &str,
        port: u16,
        key: &PublicKey,
    ) -> Result<Lookup, KnownHostsError> {
        let mut matched = false;
        let mut known = Vec::new();
        for entry in self.entries_for(host, port)? {
            let same = entry.public_key().key_data() == key.key_data();
            match entry.marker() {
                Some(Marker::Revoked) if same => return Ok(Lookup::Revoked),
                // Sertifikat host tidak didukung, jadi @cert-authority tidak menjamin apa pun.
                Some(_) => {}
                None => {
                    matched |= same;
                    known.push(fingerprint(entry.public_key()));
                }
            }
        }
        Ok(if matched {
            Lookup::Match
        } else if known.is_empty() {
            Lookup::Unknown
        } else {
            Lookup::Mismatch(known)
        })
    }

    /// Algoritma key yang tercatat. Harus ditawarkan lebih dulu: server biasanya punya beberapa host key, dan key
    /// lain miliknya akan terbaca sebagai key yang berubah.
    pub(crate) fn algorithms(
        &self,
        host: &str,
        port: u16,
    ) -> Result<Vec<Algorithm>, KnownHostsError> {
        Ok(self
            .entries_for(host, port)?
            .iter()
            .filter(|entry| entry.marker().is_none())
            .map(|entry| entry.public_key().algorithm())
            .collect())
    }

    /// Mencatat host yang baru dipercaya user.
    pub(crate) fn add(
        &self,
        host: &str,
        port: u16,
        key: &PublicKey,
    ) -> Result<(), KnownHostsError> {
        // Karakter yang berarti khusus di known_hosts bisa membuat satu entry berlaku untuk host lain.
        let special = |c: char| c.is_whitespace() || c.is_control() || "*?!,|#@".contains(c);
        if host.is_empty() || host.contains(special) {
            return Err(KnownHostsError::InvalidHost);
        }
        let name = host_name(host, port);
        let key = PublicKey::new(key.key_data().clone(), "")
            .to_openssh()
            .map_err(|error| KnownHostsError::Write(io::Error::other(error)))?;

        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut text = self.read()?;
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("{name} {}\n", key.trim_end()));
        write_atomic(&self.path, text.as_bytes()).map_err(KnownHostsError::Write)
    }

    /// Menambahkan isi `known_hosts` lain. Host yang sudah tercatat di sini tidak mendapat key tambahan: key yang berbeda
    /// harus tetap terbaca sebagai key yang berubah. Entry `@revoked` selalu ikut karena hanya memperketat.
    pub fn import(&self, other: &str) -> Result<KnownHostsImport, KnownHostsError> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut text = self.read()?;
        let ours: Vec<Entry> = entries(&text).map(|(_, entry)| entry).collect();
        let mut report = KnownHostsImport::default();
        let mut added = String::new();
        for (line, entry) in entries(other) {
            let same = |known: &Entry| {
                known.marker() == entry.marker()
                    && known.host_patterns() == entry.host_patterns()
                    && known.public_key().key_data() == entry.public_key().key_data()
            };
            if ours.iter().any(same) {
                continue;
            }
            let accepted = match entry.marker() {
                Some(Marker::Revoked) => true,
                Some(Marker::CertAuthority) => false,
                None => !ours.iter().any(|known| {
                    known.marker().is_none()
                        && overlap(known.host_patterns(), entry.host_patterns())
                }),
            };
            if accepted {
                added.push_str(line);
                added.push('\n');
                report.added += 1;
            } else {
                report.skipped += 1;
            }
        }
        if !added.is_empty() {
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&added);
            write_atomic(&self.path, text.as_bytes()).map_err(KnownHostsError::Write)?;
        }
        Ok(report)
    }

    /// Semua entry yang bisa dibaca, sesuai urutan file. Baris kembar hanya muncul sekali.
    pub fn list(&self) -> Result<Vec<KnownHost>, KnownHostsError> {
        let mut seen = HashSet::new();
        Ok(entries(&self.read()?)
            .filter(|(line, _)| seen.insert(line.to_owned()))
            .map(|(line, entry)| KnownHost::new(line, &entry))
            .collect())
    }

    /// Yang membuat host ini dipercaya, termasuk lewat pola dan nama yang di-hash. Tanpa `@revoked` dan
    /// `@cert-authority`.
    pub fn list_for(&self, host: &str, port: u16) -> Result<Vec<KnownHost>, KnownHostsError> {
        let name = host_name(host, port);
        Ok(entries(&self.read()?)
            .filter(|(_, entry)| entry.marker().is_none() && matches(entry.host_patterns(), &name))
            .map(|(line, entry)| KnownHost::new(line, &entry))
            .collect())
    }

    /// Menghapus entry yang barisnya sama persis dengan salah satu `lines` ([`KnownHost::line`]). Baris lain, termasuk
    /// komentar dan yang tidak bisa dibaca, tetap apa adanya. Hasilnya jumlah baris yang dihapus.
    pub fn remove(&self, lines: &[String]) -> Result<usize, KnownHostsError> {
        let _guard = self
            .write_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let text = self.read()?;
        let mut kept = String::with_capacity(text.len());
        let mut removed = 0;
        for line in text.split_inclusive('\n') {
            let chosen = entries(line).any(|(entry, _)| lines.iter().any(|other| other == entry));
            if chosen {
                removed += 1;
            } else {
                kept.push_str(line);
            }
        }
        if removed > 0 {
            write_atomic(&self.path, kept.as_bytes()).map_err(KnownHostsError::Write)?;
        }
        Ok(removed)
    }

    fn entries_for(&self, host: &str, port: u16) -> Result<Vec<Entry>, KnownHostsError> {
        let name = host_name(host, port);
        Ok(entries(&self.read()?)
            .map(|(_, entry)| entry)
            .filter(|entry| matches(entry.host_patterns(), &name))
            .collect())
    }

    fn read(&self) -> Result<String, KnownHostsError> {
        match fs::read_to_string(&self.path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            result => result.map_err(KnownHostsError::Read),
        }
    }
}

/// Satu entry untuk ditampilkan dan dihapus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHost {
    /// Isi barisnya, sekaligus identitasnya untuk [`KnownHosts::remove`].
    pub line: String,
    /// Nama atau pola host. `None` kalau di-hash.
    pub hosts: Option<String>,
    /// `@revoked` atau `@cert-authority`.
    pub marker: Option<String>,
    pub algorithm: String,
    pub fingerprint: String,
}

impl KnownHost {
    fn new(line: &str, entry: &Entry) -> Self {
        Self {
            line: line.to_owned(),
            hosts: match entry.host_patterns() {
                HostPatterns::Patterns(patterns) => Some(patterns.join(",")),
                HostPatterns::HashedName { .. } => None,
            },
            marker: entry.marker().map(|marker| marker.as_str().to_owned()),
            algorithm: entry.public_key().algorithm().to_string(),
            fingerprint: fingerprint(entry.public_key()),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct KnownHostsImport {
    pub added: usize,
    /// Host-nya sudah tercatat dengan key lain, atau jenis entry-nya tidak didukung.
    pub skipped: usize,
}

fn entries(text: &str) -> impl Iterator<Item = (&str, Entry)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| Some((line, line.parse().ok()?)))
}

/// Apakah dua entry bisa berlaku untuk host yang sama. Dua nama yang sama-sama di-hash hanya bisa dibandingkan persis.
fn overlap(a: &HostPatterns, b: &HostPatterns) -> bool {
    let covers = |names: &HostPatterns, patterns: &HostPatterns| match names {
        HostPatterns::Patterns(names) => names
            .iter()
            .any(|name| matches(patterns, &name.to_ascii_lowercase())),
        HostPatterns::HashedName { .. } => false,
    };
    a == b || covers(a, b) || covers(b, a)
}

pub(crate) fn fingerprint(key: &PublicKey) -> String {
    key.fingerprint(HashAlg::Sha256).to_string()
}

/// Nama host tidak membedakan huruf besar, jadi disamakan seperti yang dilakukan OpenSSH.
fn host_name(host: &str, port: u16) -> String {
    let host = host.to_ascii_lowercase();
    if port == 22 {
        host
    } else {
        format!("[{host}]:{port}")
    }
}

fn matches(patterns: &HostPatterns, name: &str) -> bool {
    match patterns {
        HostPatterns::Patterns(patterns) => {
            let mut matched = false;
            for pattern in patterns {
                let pattern = pattern.to_ascii_lowercase();
                match pattern.strip_prefix('!') {
                    Some(excluded) if glob(excluded.as_bytes(), name.as_bytes()) => return false,
                    Some(_) => {}
                    None => matched |= glob(pattern.as_bytes(), name.as_bytes()),
                }
            }
            matched
        }
        HostPatterns::HashedName { salt, hash } => Hmac::<Sha1>::new_from_slice(salt)
            .is_ok_and(|mac| mac.chain_update(name).verify_slice(hash).is_ok()),
    }
}

/// `*` cocok dengan teks apa pun, `?` dengan satu karakter.
fn glob(pattern: &[u8], text: &[u8]) -> bool {
    let (mut p, mut t) = (0, 0);
    let mut star = None;
    while t < text.len() {
        match pattern.get(p) {
            Some(b'*') => {
                star = Some((p, t));
                p += 1;
            }
            Some(c) if *c == b'?' || *c == text[t] => {
                p += 1;
                t += 1;
            }
            _ => {
                let Some((star_p, star_t)) = star else {
                    return false;
                };
                star = Some((star_p, star_t + 1));
                p = star_p + 1;
                t = star_t + 1;
            }
        }
    }
    pattern[p..].iter().all(|c| *c == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_A: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJdD7y3aLq454yWBdwLWbieU1ebz9/cu7/QEXn9OIeZJ";
    const KEY_B: &str =
        "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIA6rWI3G1sz07DnfFlrouTcysQlj2P+jpNSOEWD9OJ3X";
    const ECDSA: &str = "ecdsa-sha2-nistp256 AAAAE2VjZHNhLXNoYTItbmlzdHAyNTYAAAAIbmlzdHAyNTYAAABBBEmKSENjQEezOmxkZMy7opKgwFB9nkt5YRrYMjNuG5N87uRgg6CLrbo5wAdT/y6v0mKV0U2w0WZ2YB/++Tpockg=";
    /// `example.com` yang di-hash, dari test `russh`.
    const HASHED_NAME: &str = "|1|O33ESRMWPVkMYIwJ1Uw+n877jTo=|nuuC5vEqXlEZ/8BXQR7m619W6Ak=";

    fn key(text: &str) -> PublicKey {
        text.parse().unwrap()
    }

    fn store(content: &str) -> (tempfile::TempDir, KnownHosts) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("known_hosts");
        fs::write(&path, content).unwrap();
        (dir, KnownHosts::new(path))
    }

    /// Hasil pemeriksaan `KEY_A` terhadap isi file.
    fn check(content: &str, host: &str, port: u16) -> Lookup {
        store(content).1.check(host, port, &key(KEY_A)).unwrap()
    }

    #[test]
    fn host_baru_dicatat_lalu_dikenali() {
        let dir = tempfile::tempdir().unwrap();
        let known = KnownHosts::new(dir.path().join("baru").join("known_hosts"));
        let (a, b) = (key(KEY_A), key(KEY_B));
        assert_eq!(known.check("srv", 2222, &a).unwrap(), Lookup::Unknown);

        known.add("srv", 2222, &a).unwrap();

        assert_eq!(known.check("SRV", 2222, &a).unwrap(), Lookup::Match);
        assert_eq!(known.check("srv", 22, &a).unwrap(), Lookup::Unknown);
        assert_eq!(
            known.check("srv", 2222, &b).unwrap(),
            Lookup::Mismatch(vec![fingerprint(&a)])
        );
    }

    #[test]
    fn menambah_host_tidak_merusak_isi_lama() {
        let (_dir, known) = store(&format!("# komentar\nlama {KEY_B}"));

        known.add("srv", 22, &key(KEY_A)).unwrap();

        let content = fs::read_to_string(&known.path).unwrap();
        assert_eq!(content, format!("# komentar\nlama {KEY_B}\nsrv {KEY_A}\n"));
    }

    /// Host yang sudah dikenal tidak boleh dianggap baru hanya karena server mengirim algoritma lain.
    #[test]
    fn algoritma_lain_untuk_host_yang_dikenal_dianggap_berubah() {
        let result = check(&format!("srv {ECDSA}\n"), "srv", 22);

        assert_eq!(result, Lookup::Mismatch(vec![fingerprint(&key(ECDSA))]));
    }

    #[test]
    fn nama_yang_di_hash_dikenali() {
        let content = format!("{HASHED_NAME} {KEY_A}\n");

        assert_eq!(check(&content, "example.com", 22), Lookup::Match);
        assert_eq!(check(&content, "example.org", 22), Lookup::Unknown);
        assert_eq!(check(&content, "example.com", 2222), Lookup::Unknown);
    }

    #[test]
    fn pola_dan_pengecualian() {
        let content = format!("*.lokal,10.0.0.?,!rahasia.lokal\t{KEY_A}\n");

        assert_eq!(check(&content, "web.lokal", 22), Lookup::Match);
        assert_eq!(check(&content, "10.0.0.7", 22), Lookup::Match);
        assert_eq!(check(&content, "10.0.0.77", 22), Lookup::Unknown);
        assert_eq!(check(&content, "rahasia.lokal", 22), Lookup::Unknown);
    }

    #[test]
    fn key_yang_dicabut_ditolak_walau_juga_tercatat() {
        let content = format!("srv {KEY_A}\n@revoked * {KEY_A}\n");

        assert_eq!(check(&content, "srv", 22), Lookup::Revoked);
    }

    #[test]
    fn cert_authority_tidak_memercayai_key_biasa() {
        let content = format!("@cert-authority * {KEY_A}\n");

        assert_eq!(check(&content, "srv", 22), Lookup::Unknown);
    }

    #[test]
    fn impor_tidak_menambah_key_untuk_host_yang_sudah_dikenal() {
        let (_dir, known) = store(&format!("srv {KEY_B}\nexample.com {KEY_B}"));
        let java = format!(
            "# java\nSRV,alias {KEY_A}\n{HASHED_NAME} {KEY_A}\nsrv {KEY_B}\nbaru {KEY_A}\nbaru {ECDSA}\n\
             @revoked * {ECDSA}\n@cert-authority * {KEY_A}\nrusak\n"
        );

        let report = known.import(&java).unwrap();

        assert_eq!((report.added, report.skipped), (3, 3));
        let a = key(KEY_A);
        for host in ["srv", "example.com"] {
            let lookup = known.check(host, 22, &a).unwrap();
            assert!(matches!(lookup, Lookup::Mismatch(_)), "{host}");
        }
        assert_eq!(known.check("baru", 22, &a).unwrap(), Lookup::Match);
        let revoked = known.check("baru", 22, &key(ECDSA)).unwrap();
        assert_eq!(revoked, Lookup::Revoked);
        assert_eq!(known.import(&java).unwrap().added, 0);
    }

    #[test]
    fn daftar_menyebut_host_jenis_dan_fingerprint() {
        let (_dir, known) = store(&format!(
            "# komentar\nsrv,10.0.0.1 {KEY_A}\nsrv,10.0.0.1 {KEY_A}\n{HASHED_NAME} {KEY_B}\n@revoked * {ECDSA}\nrusak\n"
        ));

        let list = known.list().unwrap();

        let shown: Vec<_> = list
            .iter()
            .map(|entry| (entry.hosts.as_deref(), entry.marker.as_deref()))
            .collect();
        assert_eq!(
            shown,
            [
                (Some("srv,10.0.0.1"), None),
                (None, None),
                (Some("*"), Some("@revoked"))
            ]
        );
        assert_eq!(list[0].fingerprint, fingerprint(&key(KEY_A)));
        assert_eq!(list[2].algorithm, "ecdsa-sha2-nistp256");

        let found = |host, port| known.list_for(host, port).unwrap().len();
        assert_eq!(found("SRV", 22), 2);
        assert_eq!(found("example.com", 22), 1);
        assert_eq!((found("srv", 2222), found("lain", 22)), (0, 0));
    }

    #[test]
    fn menghapus_hanya_baris_yang_dipilih() {
        let (_dir, known) = store(&format!(
            "# komentar\r\ntetap {KEY_A}\r\nsrv {KEY_A}\n\n@revoked srv {KEY_B}\nrusak\n{HASHED_NAME} {KEY_A}"
        ));
        let mut chosen: Vec<_> = ["srv", "example.com"]
            .iter()
            .flat_map(|host| known.list_for(host, 22).unwrap())
            .map(|entry| entry.line)
            .collect();
        // Yang bukan entry tidak bisa dihapus lewat sini.
        chosen.extend(["# komentar", "rusak", ""].map(str::to_owned));

        assert_eq!(known.remove(&chosen).unwrap(), 2);

        let content = fs::read_to_string(&known.path).unwrap();
        assert_eq!(
            content,
            format!("# komentar\r\ntetap {KEY_A}\r\n\n@revoked srv {KEY_B}\nrusak\n")
        );
        // Host-nya ditanyakan lagi, dan key yang dicabut tetap ditolak.
        let check = |text| known.check("srv", 22, &key(text)).unwrap();
        assert_eq!(
            (check(KEY_A), check(KEY_B)),
            (Lookup::Unknown, Lookup::Revoked)
        );
        assert_eq!(known.remove(&chosen).unwrap(), 0);
    }

    #[test]
    fn daftar_kosong_kalau_filenya_belum_ada() {
        let dir = tempfile::tempdir().unwrap();
        let known = KnownHosts::new(dir.path().join("known_hosts"));

        assert_eq!(known.list().unwrap(), []);
        assert_eq!(known.remove(&["srv".to_owned()]).unwrap(), 0);
        assert!(!known.path.exists());
    }

    /// File yang gagal dibaca tidak boleh membuat semua host dianggap baru.
    #[test]
    fn file_yang_tidak_bisa_dibaca_menghentikan_koneksi() {
        let dir = tempfile::tempdir().unwrap();
        let known = KnownHosts::new(dir.path().to_path_buf());

        let result = known.check("srv", 22, &key(KEY_A));

        assert!(matches!(result, Err(KnownHostsError::Read(_))));
    }

    #[test]
    fn nama_host_yang_berarti_khusus_tidak_dicatat() {
        let (_dir, known) = store("");

        for host in [
            "", "*", "a,b", "a b", "a\nb", "!a", "|1|a", "#a", "@revoked",
        ] {
            let result = known.add(host, 22, &key(KEY_A));
            assert!(
                matches!(result, Err(KnownHostsError::InvalidHost)),
                "{host:?}"
            );
        }
    }
}
