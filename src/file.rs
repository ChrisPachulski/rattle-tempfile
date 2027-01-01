//! Temporary files. Adapted from tempfile.

use std::error;
use std::ffi::OsStr;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, IoSlice, IoSliceMut, Read, Seek, SeekFrom, Write};
use std::mem;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, RawFd};
use std::path::{Path, PathBuf};

use crate::error::WithPath;
use crate::{Builder, env, os};

/// Opens a file in `env::temp_dir()` that has no name, or loses it at once. The system removes it
/// when it is closed, also if the program is killed.
pub fn tempfile() -> io::Result<File> {
    tempfile_in(env::temp_dir())
}

/// The same, on the file system of `dir`.
pub fn tempfile_in<P: AsRef<Path>>(dir: P) -> io::Result<File> {
    let dir = dir.as_ref();
    if let Some(file) = os::nameless_file(dir)? {
        return Ok(file);
    }
    // Its errors don't name a path, since nobody is to know that there was one.
    let (path, file) = Builder::new().try_names(dir, |path| os::new_file(path, None, false))?;
    let _ = fs::remove_file(path);
    Ok(file)
}

/// The path of a temporary file, which is removed when this is dropped.
pub struct TempPath {
    path: PathBuf,
    disable_cleanup: bool,
}

impl TempPath {
    pub(crate) fn new(path: PathBuf, disable_cleanup: bool) -> TempPath {
        TempPath {
            path,
            disable_cleanup,
        }
    }

    /// Removes the file now. Unlike a drop, this reports a failure.
    pub fn close(mut self) -> io::Result<()> {
        self.disable_cleanup = true;
        fs::remove_file(&self.path).with_path(self.path.as_path())
    }

    /// Renames the file to `new_path`, in place of a file that is there. Both have to be on one file
    /// system. An error gives the path back.
    pub fn persist<P: AsRef<Path>>(mut self, new_path: P) -> Result<(), PathPersistError> {
        match fs::rename(&self.path, new_path.as_ref()) {
            Ok(()) => {
                self.disable_cleanup = true;
                Ok(())
            }
            Err(error) => Err(PathPersistError { error, path: self }),
        }
    }

    /// The same, but it fails if something is there.
    pub fn persist_noclobber<P: AsRef<Path>>(
        mut self,
        new_path: P,
    ) -> Result<(), PathPersistError> {
        match os::rename_to_new(self.path.as_path(), new_path.as_ref()) {
            Ok(()) => {
                self.disable_cleanup = true;
                Ok(())
            }
            Err(error) => Err(PathPersistError { error, path: self }),
        }
    }

    /// Leaves the file where it is, and gives its path. It never fails on Linux.
    pub fn keep(mut self) -> Result<PathBuf, PathPersistError> {
        self.disable_cleanup = true;
        Ok(mem::take(&mut self.path))
    }

    /// Whether the file stays when this is dropped.
    pub fn disable_cleanup(&mut self, disable_cleanup: bool) {
        self.disable_cleanup = disable_cleanup;
    }

    /// Takes over a file that is there.
    #[deprecated = "use TempPath::try_from_path"]
    pub fn from_path(path: impl Into<PathBuf>) -> TempPath {
        let path: PathBuf = path.into();
        let path = match std::env::current_dir() {
            Ok(current) if !is_empty(&path) && !path.is_absolute() => current.join(path),
            _ => path,
        };
        TempPath::new(path, false)
    }

    /// Takes over a file that is there. A relative path starts at the current directory as it is now.
    pub fn try_from_path(path: impl Into<PathBuf>) -> io::Result<TempPath> {
        let path: PathBuf = path.into();
        if is_empty(&path) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot construct a TempPath from an empty path",
            ));
        }
        let path = if path.is_absolute() {
            path
        } else {
            std::env::current_dir()?.join(path)
        };
        Ok(TempPath::new(path, false))
    }
}

fn is_empty(path: &Path) -> bool {
    path.as_os_str().is_empty()
}

impl fmt::Debug for TempPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.path, f)
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        if !self.disable_cleanup {
            let _ = fs::remove_file(&self.path);
        }
    }
}

// Rattle has a trait of its own for what leads to a type without a size.
#[cfg(all(target_os = "linux", target_env = ""))]
impl<'a> std::ops::DerefUnsized<'a> for TempPath {
    type Ref = &'a Path;

    fn deref(&'a self) -> &'a Path {
        self.path.as_path()
    }
}

#[cfg(not(all(target_os = "linux", target_env = "")))]
impl std::ops::Deref for TempPath {
    type Target = Path;

    fn deref(&self) -> &Path {
        self.path.as_path()
    }
}

impl AsRef<Path> for TempPath {
    fn as_ref(&self) -> &Path {
        self.path.as_path()
    }
}

impl AsRef<OsStr> for TempPath {
    fn as_ref(&self) -> &OsStr {
        self.path.as_os_str()
    }
}

/// Why a path was not kept or renamed, and the path.
#[derive(Debug)]
pub struct PathPersistError {
    pub error: io::Error,
    pub path: TempPath,
}

impl From<PathPersistError> for io::Error {
    fn from(error: PathPersistError) -> io::Error {
        error.error
    }
}

impl From<PathPersistError> for TempPath {
    fn from(error: PathPersistError) -> TempPath {
        error.path
    }
}

impl fmt::Display for PathPersistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "failed to persist temporary file path: {}", self.error)
    }
}

impl error::Error for PathPersistError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        Some(&self.error)
    }
}

/// A file with a path, which is removed when this is dropped.
pub struct NamedTempFile<F = File> {
    path: TempPath,
    file: F,
}

impl NamedTempFile<File> {
    pub fn new() -> io::Result<NamedTempFile> {
        Builder::new().tempfile()
    }

    pub fn new_in<P: AsRef<Path>>(dir: P) -> io::Result<NamedTempFile> {
        Builder::new().tempfile_in(dir)
    }

    pub fn with_suffix<S: AsRef<OsStr>>(suffix: S) -> io::Result<NamedTempFile> {
        Builder::new().suffix(&suffix).tempfile()
    }

    pub fn with_suffix_in<S: AsRef<OsStr>, P: AsRef<Path>>(
        suffix: S,
        dir: P,
    ) -> io::Result<NamedTempFile> {
        Builder::new().suffix(&suffix).tempfile_in(dir)
    }

    pub fn with_prefix<S: AsRef<OsStr>>(prefix: S) -> io::Result<NamedTempFile> {
        Builder::new().prefix(&prefix).tempfile()
    }

    pub fn with_prefix_in<S: AsRef<OsStr>, P: AsRef<Path>>(
        prefix: S,
        dir: P,
    ) -> io::Result<NamedTempFile> {
        Builder::new().prefix(&prefix).tempfile_in(dir)
    }

    /// Opens the file again, with a position of its own. It fails if something else has its path now.
    pub fn reopen(&self) -> io::Result<File> {
        os::reopen(&self.file, self.path.path.as_path()).with_path(self.path.path.as_path())
    }
}

impl<F> NamedTempFile<F> {
    pub fn path(&self) -> &Path {
        self.path.path.as_path()
    }

    /// Removes the file now. Unlike a drop, this reports a failure.
    pub fn close(self) -> io::Result<()> {
        let NamedTempFile { path, file: _file } = self;
        path.close()
    }

    /// Renames the file to `new_path`, in place of a file that is there, and gives the open file.
    /// Both have to be on one file system.
    pub fn persist<P: AsRef<Path>>(self, new_path: P) -> Result<F, PersistError<F>> {
        let NamedTempFile { path, file } = self;
        match path.persist(new_path) {
            Ok(()) => Ok(file),
            Err(PathPersistError { error, path }) => Err(PersistError {
                error,
                file: NamedTempFile { path, file },
            }),
        }
    }

    /// The same, but it fails if something is there.
    pub fn persist_noclobber<P: AsRef<Path>>(self, new_path: P) -> Result<F, PersistError<F>> {
        let NamedTempFile { path, file } = self;
        match path.persist_noclobber(new_path) {
            Ok(()) => Ok(file),
            Err(PathPersistError { error, path }) => Err(PersistError {
                error,
                file: NamedTempFile { path, file },
            }),
        }
    }

    /// Leaves the file where it is.
    pub fn keep(self) -> Result<(F, PathBuf), PersistError<F>> {
        let NamedTempFile { path, file } = self;
        match path.keep() {
            Ok(path) => Ok((file, path)),
            Err(PathPersistError { error, path }) => Err(PersistError {
                error,
                file: NamedTempFile { path, file },
            }),
        }
    }

    /// Whether the file stays when this is dropped.
    pub fn disable_cleanup(&mut self, disable_cleanup: bool) {
        self.path.disable_cleanup = disable_cleanup;
    }

    pub fn as_file(&self) -> &F {
        &self.file
    }

    pub fn as_file_mut(&mut self) -> &mut F {
        &mut self.file
    }

    /// The open file. Its path is removed.
    pub fn into_file(self) -> F {
        self.file
    }

    /// The path. The file is closed.
    pub fn into_temp_path(self) -> TempPath {
        self.path
    }

    pub fn into_parts(self) -> (F, TempPath) {
        (self.file, self.path)
    }

    pub fn from_parts(file: F, path: TempPath) -> NamedTempFile<F> {
        NamedTempFile { path, file }
    }
}

impl<F> fmt::Debug for NamedTempFile<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NamedTempFile({:?})", self.path)
    }
}

impl<F> AsRef<Path> for NamedTempFile<F> {
    fn as_ref(&self) -> &Path {
        self.path.path.as_path()
    }
}

impl<F: Read> Read for NamedTempFile<F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.file.read(buf).with_path(self.path.path.as_path())
    }

    fn read_vectored(&mut self, bufs: &mut [IoSliceMut<'_>]) -> io::Result<usize> {
        self.file.read_vectored(bufs).with_path(self.path.path.as_path())
    }

    fn read_to_end(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        self.file.read_to_end(buf).with_path(self.path.path.as_path())
    }

    fn read_to_string(&mut self, buf: &mut String) -> io::Result<usize> {
        self.file.read_to_string(buf).with_path(self.path.path.as_path())
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> io::Result<()> {
        self.file.read_exact(buf).with_path(self.path.path.as_path())
    }
}

impl<F: Write> Write for NamedTempFile<F> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf).with_path(self.path.path.as_path())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush().with_path(self.path.path.as_path())
    }

    fn write_vectored(&mut self, bufs: &[IoSlice<'_>]) -> io::Result<usize> {
        self.file.write_vectored(bufs).with_path(self.path.path.as_path())
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        self.file.write_all(buf).with_path(self.path.path.as_path())
    }
}

impl<F: Seek> Seek for NamedTempFile<F> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.file.seek(position).with_path(self.path.path.as_path())
    }
}

impl Read for &NamedTempFile<File> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&self.file).read(buf).with_path(self.path.path.as_path())
    }
}

impl Write for &NamedTempFile<File> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&self.file).write(buf).with_path(self.path.path.as_path())
    }

    fn flush(&mut self) -> io::Result<()> {
        (&self.file).flush().with_path(self.path.path.as_path())
    }
}

impl Seek for &NamedTempFile<File> {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        (&self.file).seek(position).with_path(self.path.path.as_path())
    }
}

impl<F: AsFd> AsFd for NamedTempFile<F> {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.file.as_fd()
    }
}

impl<F: AsRawFd> AsRawFd for NamedTempFile<F> {
    fn as_raw_fd(&self) -> RawFd {
        self.file.as_raw_fd()
    }
}

/// Why a file was not kept or renamed, and the file.
pub struct PersistError<F = File> {
    pub error: io::Error,
    pub file: NamedTempFile<F>,
}

impl<F> fmt::Debug for PersistError<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PersistError({:?})", self.error)
    }
}

impl<F> From<PersistError<F>> for io::Error {
    fn from(error: PersistError<F>) -> io::Error {
        error.error
    }
}

impl<F> From<PersistError<F>> for NamedTempFile<F> {
    fn from(error: PersistError<F>) -> NamedTempFile<F> {
        error.file
    }
}

impl<F> fmt::Display for PersistError<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "failed to persist temporary file: {}", self.error)
    }
}

impl<F> error::Error for PersistError<F> {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        Some(&self.error)
    }
}
