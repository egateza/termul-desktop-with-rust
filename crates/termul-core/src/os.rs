//! OS server dari `/etc/os-release`, seperti `OsInfo` versi Java. Isinya berasal dari server, jadi tidak tepercaya: id
//! hanya boleh `[a-z0-9._-]`, teks dibuang karakter kontrolnya lalu dipotong.

use std::collections::HashMap;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Perintah tetap, tanpa isian dari user atau profil.
pub const OS_RELEASE_COMMAND: &str =
    "cat /etc/os-release 2>/dev/null || cat /usr/lib/os-release 2>/dev/null";

const MAX_ID: usize = 32;
const MAX_TEXT: usize = 80;
/// `ID_LIKE` yang dipakai; distro biasanya menulis satu atau dua.
const MAX_LIKE: usize = 4;
/// Baris yang dibaca, seperti versi Java.
const MAX_LINES: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "RawOs")]
pub struct OsInfo {
    /// Huruf kecil, misalnya `ubuntu`, `debian`, `alpine`. Versi Java memakai `sftp` untuk host yang hanya dibuka lewat
    /// SFTP dan OS-nya tidak terbaca.
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pretty_name: Option<String>,
    /// Distro induknya, misalnya `ubuntu debian` untuk Linux Mint. Untuk memilih ikon distro yang tidak dikenal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub id_like: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawOs {
    id: Option<String>,
    version_id: Option<String>,
    pretty_name: Option<String>,
    #[serde(default)]
    id_like: Option<Vec<String>>,
}

impl TryFrom<RawOs> for OsInfo {
    type Error = &'static str;

    fn try_from(raw: RawOs) -> Result<Self, Self::Error> {
        let id = raw
            .id
            .as_deref()
            .and_then(safe_id)
            .ok_or("ID OS tidak valid")?;
        let id_like = raw.id_like.unwrap_or_default();
        Ok(Self {
            id,
            version_id: raw.version_id.as_deref().and_then(clean),
            pretty_name: raw.pretty_name.as_deref().and_then(clean),
            id_like: id_like
                .iter()
                .filter_map(|like| safe_id(like))
                .take(MAX_LIKE)
                .collect(),
        })
    }
}

impl OsInfo {
    /// Isi `os-release` (`KEY=value`, nilainya boleh dikutip). `None` kalau tidak ada `ID` yang valid.
    pub fn parse(content: &str) -> Option<Self> {
        let mut values = HashMap::new();
        for line in content.lines().take(MAX_LINES) {
            let line = line.trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if line.starts_with('#') || key.trim().is_empty() {
                continue;
            }
            values
                .entry(key.trim())
                .or_insert_with(|| unquote(value.trim()));
        }
        let text = |key: &str| values.get(key).map(|value| (*value).to_owned());
        let id_like = values
            .get("ID_LIKE")
            .map(|like| like.split_whitespace().map(str::to_owned).collect());
        let raw = RawOs {
            id: text("ID"),
            version_id: text("VERSION_ID"),
            pretty_name: text("PRETTY_NAME"),
            id_like,
        };
        Self::try_from(raw).ok()
    }

    /// Untuk tooltip: `PRETTY_NAME`, atau id dan versinya.
    pub fn label(&self) -> String {
        match (&self.pretty_name, &self.version_id) {
            (Some(pretty), _) => pretty.clone(),
            (None, Some(version)) => format!("{} {version}", self.id),
            (None, None) => self.id.clone(),
        }
    }
}

/// Untuk field `os` di profil: nilai yang rusak dibaca sebagai belum terdeteksi, bukan membuat seluruh file gagal dibaca.
pub(crate) fn lenient<'de, D>(deserializer: D) -> Result<Option<OsInfo>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

fn safe_id(id: &str) -> Option<String> {
    let id = id.trim().to_lowercase();
    let allowed =
        |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-');
    (!id.is_empty() && id.len() <= MAX_ID && id.chars().all(allowed)).then_some(id)
}

fn clean(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    let text = text.trim();
    (!text.is_empty()).then(|| text.chars().take(MAX_TEXT).collect())
}

fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner;
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ubuntu_terbaca_beserta_distro_induknya() {
        let content = "PRETTY_NAME=\"Ubuntu 22.04.4 LTS\"\nNAME=\"Ubuntu\"\nVERSION_ID=\"22.04\"\n\
                       VERSION=\"22.04.4 LTS (Jammy Jellyfish)\"\nID=ubuntu\nID_LIKE=debian\n";
        let os = OsInfo::parse(content);
        assert_eq!(
            os,
            Some(OsInfo {
                id: "ubuntu".into(),
                version_id: Some("22.04".into()),
                pretty_name: Some("Ubuntu 22.04.4 LTS".into()),
                id_like: vec!["debian".into()],
            })
        );
    }

    #[test]
    fn alpine_dan_kutip_tunggal() {
        let alpine = OsInfo::parse("NAME=\"Alpine Linux\"\nID=alpine\nVERSION_ID=3.20.3\n");
        assert_eq!(alpine.map(|os| os.label()), Some("alpine 3.20.3".into()));
        let rocky = OsInfo::parse("ID='rocky'\nID_LIKE=\"rhel centos fedora\"\n");
        assert_eq!(rocky.as_ref().map(|os| os.id.as_str()), Some("rocky"));
        assert_eq!(
            rocky.map(|os| os.id_like),
            Some(vec!["rhel".into(), "centos".into(), "fedora".into()])
        );
    }

    #[test]
    fn isian_yang_tidak_wajar_ditolak_atau_dibersihkan() {
        assert_eq!(OsInfo::parse(""), None);
        assert_eq!(OsInfo::parse("bash: /etc/os-release: No such file"), None);
        assert_eq!(OsInfo::parse("ID=\"<script>\""), None);
        assert_eq!(OsInfo::parse(&format!("ID={}", "a".repeat(100))), None);

        let os =
            OsInfo::parse("ID=Debian\nPRETTY_NAME=\"Debian\u{1b}[31m 12\"\nID_LIKE=\"<x> ok\"\n");
        let os = os.unwrap_or_else(|| panic!("Debian harus terbaca"));
        assert_eq!(os.id, "debian");
        assert_eq!(os.pretty_name.as_deref(), Some("Debian[31m 12"));
        assert_eq!(os.id_like, vec!["ok".to_owned()]);
        let long = OsInfo::parse(&format!("ID=x\nPRETTY_NAME={}", "p".repeat(500)));
        assert_eq!(
            long.and_then(|os| os.pretty_name)
                .map(|name| name.chars().count()),
            Some(80)
        );
    }

    #[test]
    fn json_dari_versi_java_terbaca_dan_yang_rusak_dianggap_belum_terdeteksi() {
        let java: OsInfo =
            serde_json::from_str(r#"{"id":"debian","versionId":"12","prettyName":null}"#)
                .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(java.label(), "debian 12");
        assert!(serde_json::from_str::<OsInfo>(r#"{"id":"<bad>"}"#).is_err());
        assert_eq!(
            serde_json::to_string(&java).ok().as_deref(),
            Some(r#"{"id":"debian","versionId":"12"}"#)
        );
    }
}
