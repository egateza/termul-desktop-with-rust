//! Dasar yang dipakai semua crate TermUL. Tidak bergantung pada Tauri maupun crate TermUL lain.

pub mod bookmarks;
pub mod config;
pub mod editors;
pub mod files;
pub mod hooks;
pub mod image;
mod json;
pub mod local_shell;
pub mod os;
pub mod paths;
pub mod profile;
pub mod secret;
pub mod snippets;
pub mod theme;

pub use paths::{AppPaths, PathsError};
pub use secret::Secret;
