//! Hook validasi untuk edit file root, seperti `ValidationHooks` di versi Java: setelah file baru dipasang lewat sudo,
//! perintah hook dijalankan sebagai root, dan kalau gagal file dikembalikan dari backup. Hook pertama yang pola path-nya
//! cocok dipakai.
//!
//! Perintahnya berjalan sebagai root, jadi daftarnya hanya bisa diubah di `config.json`, tidak lewat webview.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hook {
    /// Path absolut di server: `**` apa saja termasuk `/`, `*` apa saja di satu bagian path, `?` satu karakter. Huruf
    /// besar dan kecil dibedakan, seperti di Linux.
    pub pattern: String,
    /// Perintah shell satu baris. Path file ada di `$TERMUL_FILE`.
    pub command: String,
}

impl Hook {
    fn new(pattern: &str, command: &str) -> Self {
        Self {
            pattern: pattern.to_owned(),
            command: command.to_owned(),
        }
    }

    /// Hook dari `config.json` yang bisa dipakai: pola absolut dan perintah satu baris.
    fn is_valid(&self) -> bool {
        let one_line = |text: &str| !text.trim().is_empty() && !text.contains(['\n', '\r', '\0']);
        self.pattern.starts_with('/') && one_line(&self.pattern) && one_line(&self.command)
    }

    pub fn matches(&self, path: &str) -> bool {
        glob(self.pattern.as_bytes(), path.as_bytes())
    }
}

/// Validator bawaan untuk konfigurasi umum di Ubuntu, sama dengan versi Java.
pub fn defaults() -> Vec<Hook> {
    vec![
        Hook::new("/etc/nginx/**", "nginx -t"),
        Hook::new("/etc/ssh/sshd_config", "sshd -t"),
        Hook::new("/etc/ssh/sshd_config.d/**", "sshd -t"),
        Hook::new("/etc/sudoers", "visudo -c"),
        Hook::new("/etc/sudoers.d/**", "visudo -c"),
        Hook::new("/etc/apache2/**", "apache2ctl configtest"),
    ]
}

/// Hook yang berlaku: `None` di config berarti bawaan, daftar kosong berarti tanpa validasi. Yang tidak valid dibuang.
pub fn effective(configured: Option<&[Hook]>) -> Vec<Hook> {
    match configured {
        None => defaults(),
        Some(hooks) => hooks
            .iter()
            .filter(|hook| hook.is_valid())
            .cloned()
            .collect(),
    }
}

/// Hook pertama yang cocok dengan `path`.
pub fn find<'a>(hooks: &'a [Hook], path: &str) -> Option<&'a Hook> {
    hooks.iter().find(|hook| hook.matches(path))
}

fn glob(pattern: &[u8], text: &[u8]) -> bool {
    match pattern {
        [] => text.is_empty(),
        [b'*', b'*', rest @ ..] => (0..=text.len()).any(|skip| glob(rest, &text[skip..])),
        [b'*', rest @ ..] => {
            let segment = text
                .iter()
                .position(|byte| *byte == b'/')
                .unwrap_or(text.len());
            (0..=segment).any(|skip| glob(rest, &text[skip..]))
        }
        [b'?', rest @ ..] => {
            matches!(text, [first, tail @ ..] if *first != b'/' && glob(rest, tail))
        }
        [expected, rest @ ..] => {
            matches!(text, [first, tail @ ..] if first == expected && glob(rest, tail))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pola_seperti_versi_java() {
        let hooks = defaults();
        let command = |path| find(&hooks, path).map(|hook| hook.command.as_str());
        assert_eq!(
            command("/etc/nginx/sites-available/default"),
            Some("nginx -t")
        );
        assert_eq!(command("/etc/nginx/nginx.conf"), Some("nginx -t"));
        assert_eq!(command("/etc/ssh/sshd_config"), Some("sshd -t"));
        assert_eq!(command("/etc/ssh/ssh_config"), None);
        assert_eq!(command("/etc/sudoers.d/dev"), Some("visudo -c"));
        assert_eq!(command("/home/dev/etc/nginx/a"), None);

        let one = Hook::new("/srv/*/app?.conf", "x");
        assert!(one.matches("/srv/web/app1.conf"));
        assert!(!one.matches("/srv/web/sub/app1.conf") && !one.matches("/srv/web/App1.conf"));
    }

    #[test]
    fn hook_yang_tidak_valid_dibuang_dan_kosong_berarti_tanpa_validasi() {
        assert_eq!(effective(None), defaults());
        assert!(effective(Some(&[])).is_empty());
        let configured = [
            Hook::new("relatif/**", "x"),
            Hook::new("/a", "baris\\nkedua"),
            Hook::new("/a", "satu\nbaris"),
            Hook::new("/b", " "),
            Hook::new("/c/**", "nginx -t"),
        ];
        let kept = effective(Some(&configured));
        assert_eq!(
            kept.iter()
                .map(|hook| hook.pattern.as_str())
                .collect::<Vec<_>>(),
            ["/a", "/c/**"]
        );
    }
}
