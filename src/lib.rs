//! Temporary files and directories that are removed when their owner is dropped: a replacement for
//! `tempfile` 3.
//!
//! What a name and a path are is proved in `name.rt`, and which system calls make a file or a
//! directory in `sys.rt`. In Rattle a panic aborts, so a program that panics leaves its files behind.

use std::ffi::{OsStr, OsString};
use std::fs::Permissions;
use std::io;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

mod dir;
pub mod env;
mod error;
mod file;
mod os;
mod random;
mod spooled;

// Rattle's target has no `target_env`. Cargo takes the twin, which says the same without contracts.
#[cfg(all(target_os = "linux", target_env = ""))]
mod name;
#[cfg(not(all(target_os = "linux", target_env = "")))]
#[path = "plain/name.rs"]
mod name;
#[cfg(all(target_os = "linux", target_env = ""))]
mod sys;

pub use dir::{TempDir, tempdir, tempdir_in};
pub use file::{NamedTempFile, PathPersistError, PersistError, TempPath, tempfile, tempfile_in};
pub use spooled::{SpooledData, SpooledTempFile, spooled_tempfile, spooled_tempfile_in};

use error::WithPath;

const RANDOM_CHARACTERS: usize = 6;
const ATTEMPTS: u32 = 1 << 16;

/// Chooses how a file or directory is named and made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Builder<'a, 'b> {
    random_len: usize,
    prefix: &'a OsStr,
    suffix: &'b OsStr,
    append: bool,
    permissions: Option<Permissions>,
    disable_cleanup: bool,
}

impl Default for Builder<'_, '_> {
    fn default() -> Self {
        Builder {
            random_len: RANDOM_CHARACTERS,
            prefix: OsStr::new(".tmp"),
            suffix: OsStr::new(""),
            append: false,
            permissions: None,
            disable_cleanup: false,
        }
    }
}

impl<'a, 'b> Builder<'a, 'b> {
    pub fn new() -> Self {
        Self::default()
    }

    /// What the name starts with, in place of `.tmp`.
    pub fn prefix<S: AsRef<OsStr> + ?Sized>(&mut self, prefix: &'a S) -> &mut Self {
        self.prefix = prefix.as_ref();
        self
    }

    /// What the name ends with, such as `.txt`.
    pub fn suffix<S: AsRef<OsStr> + ?Sized>(&mut self, suffix: &'b S) -> &mut Self {
        self.suffix = suffix.as_ref();
        self
    }

    /// How many random letters and digits are between the two, in place of 6. With 0 there is only
    /// one attempt.
    pub fn rand_bytes(&mut self, count: usize) -> &mut Self {
        self.random_len = count;
        self
    }

    /// Whether each write to the file goes to its end.
    pub fn append(&mut self, append: bool) -> &mut Self {
        self.append = append;
        self
    }

    /// In place of 0600 for a file and 0777 for a directory. The umask still takes some away.
    pub fn permissions(&mut self, permissions: Permissions) -> &mut Self {
        self.permissions = Some(permissions);
        self
    }

    /// Whether the file or directory stays when its owner is dropped.
    pub fn disable_cleanup(&mut self, disable_cleanup: bool) -> &mut Self {
        self.disable_cleanup = disable_cleanup;
        self
    }

    /// The older name of `disable_cleanup`.
    #[deprecated = "Use Builder::disable_cleanup"]
    pub fn keep(&mut self, keep: bool) -> &mut Self {
        self.disable_cleanup(keep)
    }

    pub fn tempfile(&self) -> io::Result<NamedTempFile> {
        self.tempfile_in(env::temp_dir())
    }

    pub fn tempfile_in<P: AsRef<Path>>(&self, dir: P) -> io::Result<NamedTempFile> {
        let mode = self.mode();
        let (path, file) = self.try_names(dir.as_ref(), |path| {
            os::new_file(path, mode, self.append).with_path(path)
        })?;
        Ok(NamedTempFile::from_parts(file, TempPath::new(path, self.disable_cleanup)))
    }

    pub fn tempdir(&self) -> io::Result<TempDir> {
        self.tempdir_in(env::temp_dir())
    }

    pub fn tempdir_in<P: AsRef<Path>>(&self, dir: P) -> io::Result<TempDir> {
        let mode = self.mode();
        let (path, ()) = self.try_names(dir.as_ref(), |path| {
            os::new_folder(path, mode).with_path(path)
        })?;
        Ok(TempDir::at(path, self.disable_cleanup))
    }

    /// Lets `make` create something of its own at each path, such as a socket, until it doesn't say
    /// that the path is taken. `make` has to fail if something is there.
    pub fn make<F, R>(&self, make: F) -> io::Result<NamedTempFile<R>>
    where
        F: FnMut(&Path) -> io::Result<R>,
    {
        self.make_in(env::temp_dir(), make)
    }

    pub fn make_in<F, R, P>(&self, dir: P, make: F) -> io::Result<NamedTempFile<R>>
    where
        F: FnMut(&Path) -> io::Result<R>,
        P: AsRef<Path>,
    {
        let (path, made) = self.try_names(dir.as_ref(), make)?;
        Ok(NamedTempFile::from_parts(made, TempPath::new(path, self.disable_cleanup)))
    }

    fn mode(&self) -> Option<u32> {
        match &self.permissions {
            Some(permissions) => Some(permissions.mode()),
            None => None,
        }
    }

    /// Calls `make` with one random path after another, until it gives something other than that the
    /// path is taken.
    pub(crate) fn try_names<F, R>(&self, dir: &Path, mut make: F) -> io::Result<(PathBuf, R)>
    where
        F: FnMut(&Path) -> io::Result<R>,
    {
        // A relative path would mean another place once the current directory changes.
        let absolute;
        let folder = if dir.is_absolute() {
            dir
        } else {
            absolute = std::env::current_dir()?.join(dir);
            absolute.as_path()
        };
        let attempts = if self.random_len == 0 { 1 } else { ATTEMPTS };
        for _ in 0..attempts {
            let letters = random::letters(self.random_len);
            let path = PathBuf::from(OsString::from_vec(name::path_in(
                folder.as_os_str().as_bytes(),
                self.prefix.as_bytes(),
                letters.as_slice(),
                self.suffix.as_bytes(),
            )));
            match make(path.as_path()) {
                Ok(made) => return Ok((path, made)),
                Err(error) if attempts > 1 && is_taken(&error) => {}
                Err(error) => return Err(error),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "too many temporary files exist",
        ))
        .with_path(folder)
    }
}

/// A socket's path gives `AddrInUse`.
fn is_taken(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::AlreadyExists | io::ErrorKind::AddrInUse
    )
}

#[cfg(test)]
mod tests;
