//! Status internet di panel bawah, seperti versi Java (`NetworkProbe`): TCP connect tanpa mengirim data ke beberapa
//! alamat IP publik berurutan, dan online kalau salah satunya tersambung. Alamatnya IP literal supaya hasilnya tidak
//! bergantung pada DNS. Jadwal pemeriksaannya diatur UI.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use serde::Serialize;
use tokio::net::TcpStream;

/// Cloudflare, Google, dan Quad9 di port HTTPS, yang hampir selalu diizinkan firewall.
const TARGETS: [([u8; 4], u16); 3] = [
    ([1, 1, 1, 1], 443),
    ([8, 8, 8, 8], 443),
    ([9, 9, 9, 9], 443),
];
const TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NetworkStatus {
    /// `latency_ms` = lama TCP handshake ke `target`.
    Online {
        target: String,
        #[serde(rename = "latencyMs")]
        latency_ms: u64,
    },
    /// `tried` = alamat yang dicoba, dipisah koma.
    Offline { tried: String },
}

/// Mencoba alamat satu per satu dan berhenti di yang pertama tersambung.
async fn probe(targets: &[SocketAddr], timeout: Duration) -> NetworkStatus {
    for target in targets {
        let started = Instant::now();
        if let Ok(Ok(_)) = tokio::time::timeout(timeout, TcpStream::connect(target)).await {
            return NetworkStatus::Online {
                target: target.to_string(),
                latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            };
        }
    }
    let tried: Vec<String> = targets.iter().map(SocketAddr::to_string).collect();
    NetworkStatus::Offline {
        tried: tried.join(", "),
    }
}

#[tauri::command]
pub async fn network_check() -> NetworkStatus {
    let targets: Vec<SocketAddr> = TARGETS
        .iter()
        .map(|&(ip, port)| SocketAddr::from((ip, port)))
        .collect();
    probe(&targets, TIMEOUT).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    /// Port lokal yang baru saja ditutup, jadi koneksinya ditolak.
    async fn closed_port() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap()
    }

    #[tokio::test]
    async fn online_kalau_alamat_pertama_tersambung() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open = listener.local_addr().unwrap();
        let status = probe(&[open], TIMEOUT).await;
        assert!(
            matches!(status, NetworkStatus::Online { target, .. } if target == open.to_string())
        );
    }

    #[tokio::test]
    async fn coba_alamat_berikutnya_kalau_gagal() {
        let closed = closed_port().await;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let open = listener.local_addr().unwrap();
        let status = probe(&[closed, open], TIMEOUT).await;
        assert!(
            matches!(status, NetworkStatus::Online { target, .. } if target == open.to_string())
        );
    }

    #[tokio::test]
    async fn offline_kalau_semua_gagal() {
        let first = closed_port().await;
        let second = closed_port().await;
        assert_eq!(
            probe(&[first, second], TIMEOUT).await,
            NetworkStatus::Offline {
                tried: format!("{first}, {second}")
            }
        );
    }

    #[test]
    fn bentuk_json_sama_dengan_yang_dibaca_ui() {
        let online = NetworkStatus::Online {
            target: "1.1.1.1:443".into(),
            latency_ms: 12,
        };
        assert_eq!(
            serde_json::to_string(&online).unwrap(),
            r#"{"kind":"online","target":"1.1.1.1:443","latencyMs":12}"#
        );
    }
}
