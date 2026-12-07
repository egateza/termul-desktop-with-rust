//! Dasar yang dipakai semua crate TermUL. Tidak bergantung pada Tauri maupun crate TermUL lain.
//!
//! Profil dan impor dari versi Java menyusul di M3.

pub mod config;
pub mod files;
pub mod paths;
pub mod secret;
pub mod theme;

pub use paths::{AppPaths, PathsError};
pub use secret::Secret;
