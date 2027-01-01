//! What the system does for temporary files. In Rattle the calls that make something are those of
//! `sys.rt`, which have contracts. Cargo's build makes the same ones through std.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

pub use calls::{new_file, new_folder, rename_to_new};

#[cfg(all(target_os = "linux", target_env = ""))]
mod calls {
    use std::fs::File;
    use std::io;
    use std::os::fd::FromRawFd;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    use crate::sys;

    pub fn new_file(path: &Path, mode: Option<u32>, appends: bool) -> io::Result<File> {
        match sys::new_file(path.as_os_str().as_bytes(), mode, appends) {
            // The call just gave it, and nothing else has it.
            Ok(descriptor) => Ok(unsafe { File::from_raw_fd(descriptor as i32) }),
            Err(number) => Err(error(number)),
        }
    }

    pub fn new_folder(path: &Path, mode: Option<u32>) -> io::Result<()> {
        sys::new_folder(path.as_os_str().as_bytes(), mode).map_err(error)
    }

    pub fn rename_to_new(from: &Path, to: &Path) -> io::Result<()> {
        let (from_bytes, to_bytes) = (from.as_os_str().as_bytes(), to.as_os_str().as_bytes());
        match sys::rename_to_new(from_bytes, to_bytes) {
            Ok(()) => Ok(()),
            // The kernel or the file system can't.
            Err(22 | 38) => super::link_to_new(from, to),
            Err(number) => Err(error(number)),
        }
    }

    fn error(number: i32) -> io::Error {
        if number == sys::HAS_ZERO {
            return io::Error::new(
                io::ErrorKind::InvalidInput,
                "file name contained an unexpected NUL byte",
            );
        }
        io::Error::from_raw_os_error(number)
    }
}

#[cfg(not(all(target_os = "linux", target_env = "")))]
mod calls {
    use std::fs::{DirBuilder, File, OpenOptions};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    use std::path::Path;

    pub use super::link_to_new as rename_to_new;

    pub fn new_file(path: &Path, mode: Option<u32>, appends: bool) -> io::Result<File> {
        OpenOptions::new()
            .append(appends)
            .read(true)
            .write(true)
            .create_new(true)
            .mode(mode.unwrap_or(0o600))
            .open(path)
    }

    pub fn new_folder(path: &Path, mode: Option<u32>) -> io::Result<()> {
        DirBuilder::new().mode(mode.unwrap_or(0o777)).create(path)
    }
}

/// Gives the file its new name, which fails if that is taken, and then takes the old one away.
pub fn link_to_new(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)?;
    let _ = fs::remove_file(from);
    Ok(())
}

/// A file without a name, which the system removes when it is closed. An error says that the system
/// or the file system has none.
pub fn nameless_file(dir: &Path) -> io::Result<Option<File>> {
    if !cfg!(target_os = "linux") {
        return Ok(None);
    }
    const O_TMPFILE: i32 = 0o20_200_000;
    match OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(O_TMPFILE)
        .open(dir)
    {
        Ok(file) => Ok(Some(file)),
        // `ENOENT`, `EISDIR` and `EOPNOTSUPP`.
        Err(error) if matches!(error.raw_os_error(), Some(2 | 21 | 95)) => Ok(None),
        Err(error) => Err(error),
    }
}

/// Opens `path` again, if it is still the same file.
pub fn reopen(file: &File, path: &Path) -> io::Result<File> {
    let again = OpenOptions::new().read(true).write(true).open(path)?;
    let (old, new) = (file.metadata()?, again.metadata()?);
    if old.dev() != new.dev() || old.ino() != new.ino() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "original tempfile has been replaced",
        ));
    }
    Ok(again)
}
