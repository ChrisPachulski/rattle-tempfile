//! The directory for temporary files, which a program can replace. Adapted from tempfile.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static REPLACED: OnceLock<PathBuf> = OnceLock::new();

/// Replaces `std::env::temp_dir()` for the whole program. Only the first call can: a later one gives
/// back the path that is in use.
pub fn override_temp_dir(path: &Path) -> Result<(), PathBuf> {
    match REPLACED.set(path.to_path_buf()) {
        Ok(()) => Ok(()),
        Err(_) => Err(temp_dir()),
    }
}

/// The path given to `override_temp_dir`, or else `std::env::temp_dir()`. It may not exist.
pub fn temp_dir() -> PathBuf {
    match REPLACED.get() {
        Some(path) => path.clone(),
        None => std::env::temp_dir(),
    }
}
