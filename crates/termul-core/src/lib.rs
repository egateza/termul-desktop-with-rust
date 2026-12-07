//! Dasar yang dipakai semua crate TermUL. Tidak bergantung pada Tauri maupun crate TermUL lain.
//!
//! Profil, config, dan impor dari versi Java menyusul di M3.

pub mod paths;
pub mod secret;

pub use paths::{AppPaths, PathsError};
pub use secret::Secret;
