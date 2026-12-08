//! Memeriksa rilis baru di GitHub dan mencatat versi yang terakhir dibuka (ADR 0010).
//!
//! Tidak ada yang diunduh atau dipasang di sini: user hanya diarahkan ke halaman rilis. Alamatnya tetap di kode, jadi
//! webview tidak bisa memakai command ini untuk membuka atau mengambil alamat lain.

use std::time::Duration;

use semver::Version;
use serde::{Deserialize, Serialize};
use termul_core::config::{ConfigError, ConfigStore};
use termul_platform::browser;
use tokio::task::spawn_blocking;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

const RELEASES_API: &str =
    "https://api.github.com/repos/egateza/termul-desktop-with-rust/releases?per_page=50";
const RELEASES_PAGE: &str = "https://github.com/egateza/termul-desktop-with-rust/releases";
const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE: u64 = 4 * 1024 * 1024;
/// Catatan rilis yang ditampilkan kalau user tertinggal beberapa versi.
const MAX_RELEASES: usize = 10;
const MAX_NOTES: usize = 20_000;

/// Versi yang sedang berjalan, dan apakah ini pertama kalinya dibuka setelah diperbarui.
pub struct RunningVersion {
    pub updated: bool,
}

impl RunningVersion {
    /// Mencatat versi ini di config. Kalau config tidak bisa ditulis, aplikasi tetap dibuka tanpa pemberitahuan.
    pub fn record(config: &ConfigStore) -> Self {
        Self::record_as(config, env!("CARGO_PKG_VERSION")).unwrap_or_else(|error| {
            log::warn!("Versi yang berjalan tidak tercatat: {error}");
            Self { updated: false }
        })
    }

    /// Instalasi baru tidak dianggap pembaruan.
    fn record_as(config: &ConfigStore, running: &str) -> Result<Self, ConfigError> {
        let last = config.load().last_version;
        if last.as_deref() == Some(running) {
            return Ok(Self { updated: false });
        }
        let updated = match &last {
            Some(last) => is_newer(running, last),
            // Versi 0.1.0 belum mencatat versinya, tetapi sudah menyimpan config.
            None => config.exists(),
        };
        config.update(|config| config.last_version = Some(running.to_owned()))?;
        Ok(Self { updated })
    }
}

fn is_newer(version: &str, than: &str) -> bool {
    match (Version::parse(version), Version::parse(than)) {
        (Ok(version), Ok(than)) => version > than,
        _ => false,
    }
}

/// Bagian jawaban GitHub yang dipakai.
#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    body: Option<String>,
    published_at: Option<String>,
    draft: bool,
    prerelease: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Release {
    version: String,
    /// Markdown dari GitHub. UI menampilkannya sebagai teks, bukan HTML.
    notes: String,
    date: Option<String>,
    /// Ditandai Pre-release di GitHub.
    test: bool,
}

/// Rilis yang lebih baru dari `running`, terbaru di depan. Rilis uji hanya ditawarkan ke pemakai rilis uji, atau versi
/// yang tidak ada di daftar, misalnya karena rilisnya ditarik.
fn newer_releases(json: &[u8], running: &Version) -> Result<Vec<Release>, serde_json::Error> {
    let releases: Vec<GitHubRelease> = serde_json::from_slice(json)?;
    let mut releases: Vec<(Version, GitHubRelease)> = releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix('v')?).ok()?;
            Some((version, release))
        })
        .collect();
    let wants_tests = releases
        .iter()
        .find(|(version, _)| version == running)
        .is_none_or(|(_, release)| release.prerelease);
    releases.retain(|(version, release)| version > running && (wants_tests || !release.prerelease));
    releases.sort_by(|(a, _), (b, _)| b.cmp(a));
    Ok(releases
        .into_iter()
        .take(MAX_RELEASES)
        .map(|(version, release)| Release {
            version: version.to_string(),
            notes: release
                .body
                .unwrap_or_default()
                .chars()
                .take(MAX_NOTES)
                .collect(),
            date: release.published_at,
            test: release.prerelease,
        })
        .collect())
}

fn fetch() -> Result<Vec<u8>, ureq::Error> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    // GitHub mewajibkan User-Agent. Versi dan data user tidak ikut dikirim.
    let agent: Agent = Agent::config_builder()
        .https_only(true)
        .max_redirects(3)
        .timeout_global(Some(TIMEOUT))
        .user_agent("TermUL")
        .tls_config(tls)
        .build()
        .into();
    let mut response = agent
        .get(RELEASES_API)
        .header("Accept", "application/vnd.github+json")
        .call()?;
    response
        .body_mut()
        .with_config()
        .limit(MAX_RESPONSE)
        .read_to_vec()
}

fn check() -> Result<Vec<Release>, String> {
    let json = fetch().map_err(|error| match error {
        ureq::Error::StatusCode(403 | 429) => {
            "GitHub sedang membatasi pemeriksaan dari jaringan ini. Coba lagi nanti.".to_owned()
        }
        ureq::Error::StatusCode(status) => format!("GitHub menjawab dengan kode {status}."),
        error => format!("GitHub tidak bisa dihubungi: {error}"),
    })?;
    let running = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|error| error.to_string())?;
    newer_releases(&json, &running).map_err(|_| "Jawaban GitHub tidak bisa dibaca.".to_owned())
}

/// Rilis yang lebih baru, terbaru di depan. Kosong = sudah versi terbaru.
#[tauri::command]
pub async fn update_check() -> Result<Vec<Release>, String> {
    let result = spawn_blocking(check)
        .await
        .map_err(|_| "Pemeriksaan update gagal".to_owned())?;
    match &result {
        Ok(releases) => match releases.first() {
            Some(release) => log::info!("Update {} tersedia", release.version),
            None => log::info!("Tidak ada update"),
        },
        // Wajar saat offline, jadi bukan peringatan.
        Err(error) => log::info!("Pemeriksaan update gagal: {error}"),
    }
    result
}

/// Versi dibaca ulang sebagai semver, jadi tidak bisa menyisipkan alamat lain.
fn release_page(version: &str) -> Result<String, String> {
    let version = Version::parse(version).map_err(|_| "Nomor versi tidak valid".to_owned())?;
    Ok(format!("{RELEASES_PAGE}/tag/v{version}"))
}

/// Membuka halaman rilis di browser bawaan.
#[tauri::command(async)]
pub fn update_open_page(version: String) -> Result<(), String> {
    browser::open(&release_page(&version)?)
        .map_err(|error| format!("Browser tidak bisa dibuka: {error}"))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const LIST: &str = r#"[
        {"tag_name":"v0.3.0","body":null,"published_at":null,"draft":true,"prerelease":false},
        {"tag_name":"v0.2.0","body":"Dua","published_at":"2026-12-10T00:00:00Z","draft":false,"prerelease":false},
        {"tag_name":"v0.10.0","body":"Sepuluh","published_at":null,"draft":false,"prerelease":true,"lain":1},
        {"tag_name":"v0.1.0","body":"Satu","published_at":null,"draft":false,"prerelease":true},
        {"tag_name":"percobaan","body":"x","published_at":null,"draft":false,"prerelease":false}
    ]"#;

    fn offered(running: &str) -> Vec<String> {
        newer_releases(LIST.as_bytes(), &Version::parse(running).unwrap())
            .unwrap()
            .into_iter()
            .map(|release| release.version)
            .collect()
    }

    #[test]
    fn hanya_rilis_yang_lebih_baru_dan_terurut() {
        assert_eq!(offered("0.1.0"), ["0.10.0", "0.2.0"]);
        assert!(offered("0.10.0").is_empty());
        assert!(offered("1.0.0").is_empty());
    }

    #[test]
    fn rilis_uji_tidak_ditawarkan_ke_pemakai_rilis_biasa() {
        assert!(offered("0.2.0").is_empty());
        // Tidak ada di daftar, misalnya rilisnya ditarik.
        assert_eq!(offered("0.2.1"), ["0.10.0"]);
    }

    #[test]
    fn jawaban_yang_bukan_daftar_rilis_ditolak() {
        let running = Version::new(0, 1, 0);
        assert!(newer_releases(br#"{"message":"Not Found"}"#, &running).is_err());
        assert!(newer_releases(b"<html>", &running).is_err());
    }

    #[test]
    fn halaman_rilis_selalu_di_repo_ini() {
        assert_eq!(
            release_page("0.1.1").unwrap(),
            "https://github.com/egateza/termul-desktop-with-rust/releases/tag/v0.1.1"
        );
        for bad in [
            "",
            "0.1",
            "0.1.1/../../..",
            "https://contoh.test",
            "0.1.1 &calc",
        ] {
            assert!(release_page(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn yang_baru_hanya_setelah_versinya_naik() {
        let dir = tempfile::tempdir().unwrap();
        let config = ConfigStore::new(dir.path().join("config.json"));
        let updated = |version| RunningVersion::record_as(&config, version).unwrap().updated;

        assert!(!updated("0.1.1"), "instalasi baru");
        assert!(!updated("0.1.1"), "dibuka lagi");
        assert!(updated("0.2.0"), "naik versi");
        assert!(!updated("0.2.0"));
        assert!(!updated("0.1.1"), "turun versi");
    }

    #[test]
    fn config_dari_versi_yang_belum_mencatat_dianggap_pembaruan() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, r#"{"theme":"nord"}"#).unwrap();
        let config = ConfigStore::new(path);

        assert!(RunningVersion::record_as(&config, "0.1.1").unwrap().updated);
        assert_eq!(config.load().theme.as_deref(), Some("nord"));
    }

    /// Butuh internet: `cargo test -p termul-desktop github -- --ignored`.
    #[test]
    #[ignore = "butuh internet"]
    fn daftar_rilis_di_github_terbaca() {
        let json = fetch().unwrap();
        let releases = newer_releases(&json, &Version::new(0, 0, 1)).unwrap();
        assert!(releases.iter().any(|release| release.version == "0.1.0"));
    }
}
