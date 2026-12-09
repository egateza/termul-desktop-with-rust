//! Dasar yang dipakai semua crate TermUL. Tidak bergantung pada Tauri maupun crate TermUL lain.

pub mod bookmarks;
pub mod config;
pub mod editors;
pub mod files;
pub mod hooks;
pub mod image;
pub mod paths;
pub mod profile;
pub mod secret;
pub mod theme;

pub use paths::{AppPaths, PathsError};
pub use secret::Secret;
