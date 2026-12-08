/// Jenis secret per profil. Nilainya dipakai di format `vault.bin`, jadi tidak boleh diubah.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum SecretType {
    LoginPassword = 1,
    KeyPassphrase = 2,
    SudoPassword = 3,
    RootPassword = 4,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("Jenis secret tidak dikenal: {0}")]
pub struct UnknownSecretType(pub u8);

impl SecretType {
    pub const ALL: [Self; 4] = [
        Self::LoginPassword,
        Self::KeyPassphrase,
        Self::SudoPassword,
        Self::RootPassword,
    ];

    pub const fn code(self) -> u8 {
        self as u8
    }

    /// Nama di AAD `vault.bin`, sama dengan nama enum versi Java.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::LoginPassword => "LOGIN_PASSWORD",
            Self::KeyPassphrase => "KEY_PASSPHRASE",
            Self::SudoPassword => "SUDO_PASSWORD",
            Self::RootPassword => "ROOT_PASSWORD",
        }
    }
}

impl TryFrom<u8> for SecretType {
    type Error = UnknownSecretType;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            1 => Ok(Self::LoginPassword),
            2 => Ok(Self::KeyPassphrase),
            3 => Ok(Self::SudoPassword),
            4 => Ok(Self::RootPassword),
            _ => Err(UnknownSecretType(code)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kode_sama_dengan_format_versi_java() {
        let expected = [
            (1, SecretType::LoginPassword),
            (2, SecretType::KeyPassphrase),
            (3, SecretType::SudoPassword),
            (4, SecretType::RootPassword),
        ];

        for (code, secret_type) in expected {
            assert_eq!(secret_type.code(), code);
            assert_eq!(SecretType::try_from(code), Ok(secret_type));
        }
    }

    #[test]
    fn kode_tidak_dikenal_ditolak() {
        for code in [0, 5] {
            assert_eq!(SecretType::try_from(code), Err(UnknownSecretType(code)));
        }
    }
}
