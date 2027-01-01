//! Errors that say at which path they happened. Adapted from tempfile.

use std::path::{Path, PathBuf};
use std::{error, fmt, io};

#[derive(Debug)]
struct PathError {
    path: PathBuf,
    error: io::Error,
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at path {:?}", self.error, self.path)
    }
}

impl error::Error for PathError {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        self.error.source()
    }
}

pub trait WithPath: Sized {
    fn with_path(self, path: &Path) -> Self;
}

impl<T> WithPath for io::Result<T> {
    fn with_path(self, path: &Path) -> io::Result<T> {
        match self {
            Ok(value) => Ok(value),
            Err(error) => Err(io::Error::new(
                error.kind(),
                PathError {
                    path: path.to_path_buf(),
                    error,
                },
            )),
        }
    }
}
