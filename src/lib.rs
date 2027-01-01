//! Temporary directories that are removed when their owner is dropped: a replacement for that part
//! of `tempfile` 3.
//!
//! Names are six random letters and digits from the operating system. In Rattle a panic aborts, so
//! a program that panics leaves its directories behind.

use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const RANDOM_CHARACTERS: usize = 6;
const ATTEMPTS: usize = 1 << 16;

/// A directory that is removed, with all it holds, when this is dropped.
#[derive(Debug)]
pub struct TempDir {
    path: PathBuf,
}

/// Creates a directory in `std::env::temp_dir()`.
pub fn tempdir() -> io::Result<TempDir> {
    Builder::new().tempdir()
}

/// Chooses how a directory is named.
#[derive(Debug, Clone)]
pub struct Builder {
    prefix: OsString,
}

impl Builder {
    pub fn new() -> Builder {
        Builder {
            prefix: OsString::from(".tmp"),
        }
    }

    /// What the name starts with, in place of `.tmp`.
    pub fn prefix<S: AsRef<OsStr> + ?Sized>(&mut self, prefix: &S) -> &mut Builder {
        self.prefix = prefix.as_ref().to_os_string();
        self
    }

    pub fn tempdir(&self) -> io::Result<TempDir> {
        let mut parent = env::temp_dir();
        if !parent.is_absolute() {
            parent = env::current_dir()?.join(parent);
        }
        for _ in 0..ATTEMPTS {
            let mut name = self.prefix.clone();
            name.push(random_name()?.as_str());
            let path = parent.join(name);
            match fs::create_dir(&path) {
                Ok(()) => return Ok(TempDir { path }),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(at_path(error, path.as_path())),
            }
        }
        Err(at_path(
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "too many temporary files exist",
            ),
            parent.as_path(),
        ))
    }
}

impl Default for Builder {
    fn default() -> Builder {
        Builder::new()
    }
}

impl TempDir {
    pub fn path(&self) -> &Path {
        self.path.as_path()
    }
}

impl AsRef<Path> for TempDir {
    fn as_ref(&self) -> &Path {
        // Not through `path`, which has no contract for the proof to use.
        self.path.as_path()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // It may be gone already, or hold what this user cannot remove.
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn at_path(error: io::Error, path: &Path) -> io::Error {
    io::Error::new(error.kind(), format!("{} at path {:?}", error, path))
}

fn random_name() -> io::Result<String> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    // Bytes from here on would make the first letters likelier.
    let limit = 256 / LETTERS.len() * LETTERS.len();
    let mut source = File::open("/dev/urandom")?;
    let mut name = String::with_capacity(RANDOM_CHARACTERS);
    while name.len() < RANDOM_CHARACTERS {
        let mut bytes = [0u8; 16];
        source.read_exact(&mut bytes)?;
        for byte in bytes {
            let byte = usize::from(byte);
            if byte < limit && name.len() < RANDOM_CHARACTERS {
                name.push(char::from(LETTERS[byte % LETTERS.len()]));
            }
        }
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::{Builder, tempdir};

    #[test]
    fn a_directory_lives_as_long_as_its_owner() {
        let dir = tempdir().unwrap();
        let path = dir.path().to_path_buf();
        assert!(path.is_absolute());
        fs::create_dir_all(path.join("a/b")).unwrap();
        fs::write(path.join("a/b/c.txt"), "text").unwrap();
        assert!(path.is_dir());
        drop(dir);
        assert!(!path.exists());
    }

    #[test]
    fn dropping_an_owner_whose_directory_is_gone_is_fine() {
        let dir = tempdir().unwrap();
        fs::remove_dir(dir.path()).unwrap();
    }

    #[test]
    fn names_have_the_prefix_and_differ() {
        let mut builder = Builder::new();
        builder.prefix("test-");
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..100 {
            let dir = builder.tempdir().unwrap();
            let name = String::from(dir.path().file_name().unwrap().to_str().unwrap());
            assert!(name.starts_with("test-") && name.len() == "test-".len() + 6);
            assert!(!seen.contains(&name));
            seen.push(name);
        }
    }
}
