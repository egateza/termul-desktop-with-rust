//! Keep-alive `keepalive@termul`, sama dengan versi Java (`SessionManager.HEARTBEAT_REQUEST`), supaya mudah dikenali di
//! log server (`rtype keepalive@termul`). Keep-alive bawaan `russh` (`keepalive@openssh.com`) dimatikan.
//!
//! Server menjawab request yang tidak dikenalnya dengan `REQUEST_FAILURE`, dan jawaban itu pun tanda server masih hidup.
//! Yang dihitung hanya request yang tidak dijawab sama sekali.

use std::sync::Arc;
use std::time::Duration;

use russh::Disconnect;
use russh::client::{Handle, Handler};
use tokio::task::JoinHandle;
use tokio::time::{MissedTickBehavior, interval, timeout};

pub(crate) const REQUEST: &str = "keepalive@termul";
const INTERVAL: Duration = Duration::from_secs(10);
/// Sama dengan versi Java: tiga kali berturut-turut tanpa jawaban berarti putus, sekitar 40 detik setelah server diam.
const MISSED: usize = 3;

/// Hasil satu request keep-alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reply {
    /// Dijawab, berhasil atau ditolak.
    Answered,
    /// Tidak dijawab dalam [`INTERVAL`].
    Silent,
    /// Koneksinya sudah tertutup.
    Closed,
}

#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Alive,
    /// Server tidak menjawab terlalu lama: koneksi diputus.
    Dead,
    /// Koneksi sudah tertutup dengan sendirinya.
    Gone,
}

/// Hitungan jawaban yang hilang berturut-turut. Dipisah dari jaringan supaya bisa diuji.
#[derive(Debug, Default)]
struct Misses(usize);

impl Misses {
    fn record(&mut self, reply: Reply) -> Verdict {
        match reply {
            Reply::Answered => {
                self.0 = 0;
                Verdict::Alive
            }
            Reply::Silent => {
                self.0 += 1;
                if self.0 >= MISSED {
                    Verdict::Dead
                } else {
                    Verdict::Alive
                }
            }
            Reply::Closed => Verdict::Gone,
        }
    }
}

/// Task keep-alive untuk satu koneksi. Berhenti saat nilai ini di-drop, yaitu bersama koneksinya.
pub(crate) struct KeepAlive(JoinHandle<()>);

impl Drop for KeepAlive {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Mulai mengirim keep-alive. Kalau server diam terlalu lama, koneksinya diputus, sehingga semua shell di koneksi itu
/// selesai dan tab-nya melaporkan koneksi terputus.
pub(crate) fn start<H: Handler + 'static>(handle: Arc<Handle<H>>) -> KeepAlive {
    KeepAlive(tokio::spawn(async move {
        let mut ticks = interval(INTERVAL);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        ticks.tick().await; // Tick pertama langsung selesai; koneksi baru saja dipakai login.
        let mut misses = Misses::default();
        loop {
            ticks.tick().await;
            let reply =
                match timeout(INTERVAL, handle.send_global_request(REQUEST, &[], true)).await {
                    Ok(Ok(_) | Err(russh::Error::RequestDenied)) => Reply::Answered,
                    Ok(Err(_)) => Reply::Closed,
                    Err(_) => Reply::Silent,
                };
            match misses.record(reply) {
                Verdict::Alive => {}
                Verdict::Gone => return,
                Verdict::Dead => {
                    let goodbye = handle.disconnect(
                        Disconnect::ByApplication,
                        "keep-alive tidak dijawab",
                        "",
                    );
                    let _ = timeout(Duration::from_secs(1), goodbye).await;
                    return;
                }
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn putus_setelah_tiga_kali_tidak_dijawab_berturut_turut() {
        let mut misses = Misses::default();
        assert_eq!(misses.record(Reply::Silent), Verdict::Alive);
        assert_eq!(misses.record(Reply::Silent), Verdict::Alive);
        assert_eq!(misses.record(Reply::Silent), Verdict::Dead);
    }

    #[test]
    fn jawaban_apa_pun_mengulang_hitungan() {
        let mut misses = Misses::default();
        misses.record(Reply::Silent);
        misses.record(Reply::Silent);
        assert_eq!(misses.record(Reply::Answered), Verdict::Alive);
        assert_eq!(misses.record(Reply::Silent), Verdict::Alive);
        assert_eq!(misses.record(Reply::Silent), Verdict::Alive);
        assert_eq!(misses.record(Reply::Silent), Verdict::Dead);
    }

    #[test]
    fn koneksi_yang_sudah_tertutup_menghentikan_task() {
        assert_eq!(Misses::default().record(Reply::Closed), Verdict::Gone);
    }
}
