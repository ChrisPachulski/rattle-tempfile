//! Temporary directories. Adapted from tempfile.

use std::ffi::OsStr;
use std::fs;
use std::mem;
use std::path::{Path, PathBuf};
use std::{fmt, io};

use crate::Builder;
use crate::error::WithPath;

/// Creates a directory in `env::temp_dir()`.
pub fn tempdir() -> io::Result<TempDir> {
    TempDir::new()
}

/// Creates a directory in `dir`.
pub fn tempdir_in<P: AsRef<Path>>(dir: P) -> io::Result<TempDir> {
    TempDir::new_in(dir)
}

/// A directory that is removed, with all it holds, when this is dropped.
pub struct TempDir {
    path: PathBuf,
    disable_cleanup: bool,
}

impl TempDir {
    pub(crate) fn at(path: PathBuf, disable_cleanup: bool) -> TempDir {
        TempDir {
            path,
            disable_cleanup,
        }
    }

    pub fn new() -> io::Result<TempDir> {
        Builder::new().tempdir()
    }

    pub fn new_in<P: AsRef<Path>>(dir: P) -> io::Result<TempDir> {
        Builder::new().tempdir_in(dir)
    }

    pub fn with_prefix<S: AsRef<OsStr>>(prefix: S) -> io::Result<TempDir> {
        Builder::new().prefix(&prefix).tempdir()
    }

    pub fn with_suffix<S: AsRef<OsStr>>(suffix: S) -> io::Result<TempDir> {
        Builder::new().suffix(&suffix).tempdir()
    }

    pub fn with_suffix_in<S: AsRef<OsStr>, P: AsRef<Path>>(
        suffix: S,
        dir: P,
    ) -> io::Result<TempDir> {
        Builder::new().suffix(&suffix).tempdir_in(dir)
    }

    pub fn with_prefix_in<S: AsRef<OsStr>, P: AsRef<Path>>(
        prefix: S,
        dir: P,
    ) -> io::Result<TempDir> {
        Builder::new().prefix(&prefix).tempdir_in(dir)
    }

    pub fn path(&self) -> &Path {
        self.path.as_path()
    }

    /// The older name of `keep`.
    #[deprecated = "use TempDir::keep()"]
    pub fn into_path(self) -> PathBuf {
        self.keep()
    }

    /// Leaves the directory where it is, and gives its path.
    pub fn keep(mut self) -> PathBuf {
        self.disable_cleanup = true;
        mem::take(&mut self.path)
    }

    /// Whether the directory stays when this is dropped.
    pub fn disable_cleanup(&mut self, disable_cleanup: bool) {
        self.disable_cleanup = disable_cleanup;
    }

    /// Removes the directory now. Unlike a drop, this reports a failure.
    pub fn close(mut self) -> io::Result<()> {
        self.disable_cleanup = true;
        fs::remove_dir_all(&self.path).with_path(self.path.as_path())
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        // Not through `path`, which has no contract for the proof to use.
        self.path.as_path()
    }
}

impl fmt::Debug for TempDir {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TempDir").field("path", &self.path).finish()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if !self.disable_cleanup {
            // It may be gone already, or hold what this user cannot remove.
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
