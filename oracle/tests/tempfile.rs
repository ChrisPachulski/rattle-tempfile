//! Temporary directories and files, made, used and refused.

use std::fs::{File, Permissions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use oracle_tempfile::*;

/// The umask, `TMPDIR` and the current directory belong to the whole process, so one test runs at a time.
static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

unsafe extern "C" {
    fn umask(mask: u32) -> u32;
}

/// What can be seen of a path, its random letters aside.
fn describe(path: &Path, prefix: &str, suffix: &str) -> (String, u32, bool, bool, usize) {
    let name = path.file_name().unwrap().to_str().unwrap();
    let random = name.strip_prefix(prefix).unwrap().strip_suffix(suffix).unwrap();
    assert!(random.bytes().all(|b| b.is_ascii_alphanumeric()), "{name}");
    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    let parent = path.parent().unwrap().display().to_string();
    (parent, mode, path.is_absolute(), path.is_dir(), random.len())
}

/// The flags of an open file that `fcntl` tells of.
fn flags(file: &File) -> String {
    use std::os::fd::AsRawFd;
    let text = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", file.as_raw_fd())).unwrap();
    text.lines().find(|line| line.starts_with("flags")).unwrap().to_string()
}

/// An error, with `.tmp` and its six letters cut out.
fn told(error: io::Error) -> String {
    let text = error.to_string();
    match text.find(".tmp") {
        Some(at) if text.len() >= at + 10 => format!("{:?} {}{}", error.kind(), &text[..at], &text[at + 10..]),
        _ => format!("{:?} {text}", error.kind()),
    }
}

#[test]
fn names_modes_and_errors() {
    let _alone = ALONE.lock().unwrap();
    let base = tempfile::tempdir().unwrap();
    let mut n = 0;
    let mut names = std::collections::HashSet::new();
    std::env::set_current_dir(base.path()).unwrap();
    std::fs::create_dir(base.path().join("inner")).unwrap();
    for tmp in [None, Some(base.path().to_str().unwrap()), Some("inner"), Some("")] {
        // Nothing else in this process reads the environment.
        unsafe {
            match tmp {
                Some(tmp) => std::env::set_var("TMPDIR", tmp),
                None => std::env::remove_var("TMPDIR"),
            }
        }
        for mask in [0o022, 0, 0o077] {
            unsafe { umask(mask) };
            for prefix in [".tmp", "some-prefix-", "", "é "] {
                for suffix in ["", ".txt", " ü"] {
                    for random in [6, 1, 20] {
                        for mode in [None, Some(0o700), Some(0o666), Some(0o640)] {
                            let append = n % 2 == 0;
                            macro_rules! make {
                                ($krate:ident) => {{
                                    let mut builder = $krate::Builder::new();
                                    builder.prefix(prefix).suffix(suffix).rand_bytes(random).append(append);
                                    if let Some(mode) = mode {
                                        builder.permissions(Permissions::from_mode(mode));
                                    }
                                    (builder.tempdir().unwrap(), builder.tempfile().unwrap())
                                }};
                            }
                            let (real, ours) = (make!(tempfile), make!(rattle_tempfile));
                            assert_eq!(describe(real.0.path(), prefix, suffix), describe(ours.0.path(), prefix, suffix), "{tmp:?}");
                            assert_eq!(describe(real.1.path(), prefix, suffix), describe(ours.1.path(), prefix, suffix), "{tmp:?}");
                            assert_eq!(flags(real.1.as_file()), flags(ours.1.as_file()));
                            if random > 1 {
                                assert!(names.insert(ours.0.path().to_path_buf()), "a repeated name");
                                assert!(names.insert(ours.1.path().to_path_buf()), "a repeated name");
                            }
                            // Without the right to enter it, only root can fill it.
                            if matches!(mode, None | Some(0o700)) {
                                std::fs::create_dir_all(ours.0.path().join("a/b")).unwrap();
                                std::fs::write(ours.0.path().join("a/b/c"), "x").unwrap();
                            }
                            let paths = (ours.0.path().to_path_buf(), ours.1.path().to_path_buf());
                            assert_eq!(AsRef::<Path>::as_ref(&ours.0), paths.0);
                            assert_eq!(AsRef::<Path>::as_ref(&ours.1), paths.1);
                            drop(ours);
                            assert!(!paths.0.exists() && !paths.1.exists());
                            n += 2;
                        }
                    }
                }
            }
        }
        unsafe { umask(0o022) };
    }
    for tmp in ["/nowhere/at/all", "/dev/null", "/proc"] {
        unsafe { std::env::set_var("TMPDIR", tmp) };
        assert_eq!(told(tempfile::tempdir().unwrap_err()), told(rattle_tempfile::tempdir().unwrap_err()));
        assert_eq!(
            told(tempfile::NamedTempFile::new().unwrap_err()),
            told(rattle_tempfile::NamedTempFile::new().unwrap_err())
        );
        assert_eq!(told(tempfile::tempfile().unwrap_err()), told(rattle_tempfile::tempfile().unwrap_err()));
        n += 3;
    }
    unsafe { std::env::remove_var("TMPDIR") };
    report("tempfile names, modes and errors", 0, n, "");
}

/// Names that are taken, or that the system refuses.
#[test]
fn refusals() {
    let _alone = ALONE.lock().unwrap();
    let base = tempfile::tempdir().unwrap();
    std::fs::write(base.path().join("taken"), "").unwrap();
    std::os::unix::fs::symlink("nowhere", base.path().join("link")).unwrap();
    std::fs::create_dir(base.path().join("folder")).unwrap();
    let long = "x".repeat(300);
    let longer = "y/".repeat(3_000);
    let mut n = 0;
    for prefix in ["taken", "link", "folder", "no/such", "a\0b", long.as_str(), longer.as_str(), "", "folder/in", "/nowhere/x"] {
        macro_rules! try_all {
            ($krate:ident) => {{
                let mut builder = $krate::Builder::new();
                builder.prefix(prefix).rand_bytes(0);
                let file = builder.tempfile_in(&base).map(|it| it.path().to_path_buf()).map_err(told);
                let dir = builder.tempdir_in(&base).map(|it| it.path().to_path_buf()).map_err(told);
                let mut tries = 0;
                let made = builder.rand_bytes(2).make_in(&base, |_| {
                    tries += 1;
                    Err::<(), _>(io::Error::from(if tries < 9 { io::ErrorKind::AddrInUse } else { io::ErrorKind::Other }))
                });
                (file, dir, made.map(|_| ()).map_err(told), tries)
            }};
        }
        assert_eq!(try_all!(tempfile), try_all!(rattle_tempfile), "{prefix:?}");
        n += 3;
    }
    report("tempfile refusals", 0, n, "");
}

/// What happens to a file after it was made, step by step, in two folders that are alike.
#[test]
fn lives_of_files() {
    let _alone = ALONE.lock().unwrap();
    let s = seed() ^ 7;
    let mut r = Rng(s);
    let rounds = 3_000;
    for round in 0..rounds {
        let steps: Vec<usize> = (0..r.below(8)).map(|_| r.below(9)).collect();
        let end = r.below(8);
        macro_rules! live {
            ($krate:ident) => {{
                let base = tempfile::tempdir().unwrap();
                std::fs::write(base.path().join("taken"), "theirs").unwrap();
                let mut seen: Vec<String> = Vec::new();
                let mut builder = $krate::Builder::new();
                builder.prefix("only").rand_bytes(0).append(round % 3 == 0);
                let mut file = builder.tempfile_in(&base).unwrap();
                let clean = |text: String| text.replace(base.path().to_str().unwrap(), "BASE");
                for &step in &steps {
                    match step {
                        0 => seen.push(format!("{:?}", file.write(b"hello").map_err(told))),
                        1 => seen.push(format!("{:?}", file.write_all(b"more text").map_err(told))),
                        2 => seen.push(format!("{:?}", file.seek(SeekFrom::Start(3)).map_err(told))),
                        3 => seen.push(clean(format!("{:?}", file.seek(SeekFrom::Current(-100)).map_err(told)))),
                        4 => {
                            let mut text = String::new();
                            seen.push(format!("{:?} {text}", file.read_to_string(&mut text).map_err(told)));
                        }
                        5 => {
                            let mut bytes = [0; 4];
                            seen.push(clean(format!("{:?} {bytes:?}", file.read_exact(&mut bytes).map_err(told))));
                        }
                        6 => {
                            let mut text = String::new();
                            let again = file.reopen().and_then(|mut it| it.read_to_string(&mut text)).map_err(told);
                            seen.push(clean(format!("{again:?} {text}")));
                        }
                        7 => {
                            let _ = std::fs::remove_file(file.path());
                        }
                        _ => std::fs::write(file.path(), "replaced").unwrap(),
                    }
                }
                seen.push(clean(format!("{file:?}")));
                let (taken, new) = (base.path().join("taken"), base.path().join("new"));
                match end {
                    0 => seen.push(clean(format!("{:?}", file.close().map_err(told)))),
                    1 => seen.push(clean(format!("{:?}", file.persist(&taken).map(|_| ()).map_err(|it| format!("{it} {it:?}"))))),
                    2 => seen.push(clean(format!("{:?}", file.persist_noclobber(&taken).map(|_| ()).map_err(|it| format!("{it} {it:?}"))))),
                    3 => seen.push(clean(format!("{:?}", file.persist_noclobber(&new).map(|_| ()).map_err(|it| format!("{it} {it:?}"))))),
                    4 => seen.push(clean(format!("{:?}", file.persist("/nowhere/at/all").map(|_| ()).map_err(|it| it.to_string())))),
                    5 => seen.push(clean(format!("{:?}", file.keep().unwrap().1))),
                    6 => {
                        let path = file.into_temp_path();
                        seen.push(clean(format!("{path:?} {:?}", path.exists())));
                        seen.push(clean(format!("{:?}", path.persist(&new).map_err(|it| it.to_string()))));
                    }
                    _ => {
                        file.disable_cleanup(true);
                        drop(file);
                    }
                }
                let mut left: Vec<String> = std::fs::read_dir(&base).unwrap().map(|it| {
                    let it = it.unwrap();
                    format!("{:?} {:o} {:?}", it.file_name(), it.metadata().unwrap().mode(), std::fs::read(it.path()).unwrap())
                }).collect();
                left.sort();
                (seen, left)
            }};
        }
        assert_eq!(live!(tempfile), live!(rattle_tempfile), "{steps:?} {end}");
    }
    report("tempfile lives of files", s, rounds, "");
}

#[test]
fn spooled() {
    let _alone = ALONE.lock().unwrap();
    let s = seed() ^ 8;
    let mut r = Rng(s);
    let rounds = 3_000;
    for _ in 0..rounds {
        let limit = r.below(20);
        let steps: Vec<(usize, usize)> = (0..r.below(12)).map(|_| (r.below(7), r.below(30))).collect();
        macro_rules! live {
            ($krate:ident) => {{
                let mut file = $krate::spooled_tempfile(limit);
                let mut seen = Vec::new();
                for &(step, size) in &steps {
                    let done = match step {
                        0 | 1 => file.write(&vec![b'a' + size as u8; size]).map(|n| n as u64),
                        2 => file.seek(SeekFrom::Start(size as u64)),
                        3 => file.read(&mut vec![0; size]).map(|n| n as u64),
                        4 => file.set_len(size as u64).map(|_| 0),
                        5 => file.seek(SeekFrom::End(-(size as i64))),
                        _ => file.flush().map(|_| 0),
                    };
                    seen.push(format!("{:?} {}", done.map_err(|it| it.kind()), file.is_rolled()));
                }
                let mut all = Vec::new();
                file.rewind().unwrap();
                file.read_to_end(&mut all).unwrap();
                let mut file = file.into_file().unwrap();
                seen.push(format!("{all:?} {} {:?}", file.metadata().unwrap().len(), file.stream_position().unwrap()));
                seen
            }};
        }
        assert_eq!(live!(tempfile), live!(rattle_tempfile), "{limit} {steps:?}");
    }
    report("tempfile spooled", s, rounds, "");
}
