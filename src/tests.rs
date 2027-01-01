use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::{Builder, NamedTempFile, SpooledTempFile, TempPath, name, random};
use crate::{tempdir, tempdir_in, tempfile, tempfile_in};

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
}

fn names_in(folder: &Path) -> Vec<PathBuf> {
    let mut names = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        names.push(entry.unwrap().path());
    }
    names
}

fn path_in(folder: &str, prefix: &str, middle: &str, suffix: &str) -> String {
    let path = name::path_in(
        folder.as_bytes(),
        prefix.as_bytes(),
        middle.as_bytes(),
        suffix.as_bytes(),
    );
    String::from_utf8(path).unwrap()
}

/// The same table as `name.rt`'s contract, so Rattle and rustc agree on it.
#[test]
fn paths_are_joined_as_std_joins_them() {
    assert_eq!(path_in("/tmp", ".tmp", "aB3", ".txt"), "/tmp/.tmpaB3.txt");
    assert_eq!(path_in("/", "x", "", ""), "/x");
    assert_eq!(path_in("", "x", "y", ""), "xy");
    for folder in ["", "/", "a", "a/", "/a//", "é"] {
        for prefix in ["", "p", "/p", "p/q", "/", "é "] {
            for (middle, suffix) in [("", ""), ("m", "/s"), ("", "/s"), ("mm", "")] {
                let named = format!("{}{}{}", prefix, middle, suffix);
                let std = Path::new(folder).join(named);
                let ours = path_in(folder, prefix, middle, suffix);
                assert_eq!(OsStr::new(ours.as_str()), std.as_os_str());
            }
        }
    }
}

#[test]
fn bytes_give_each_letter_equally_often() {
    let mut all: Vec<u8> = Vec::new();
    for byte in 0..=255u8 {
        all.push(byte);
    }
    let mut letters = Vec::new();
    assert_eq!(name::add_letters(&mut letters, &all, 300), 52);
    assert_eq!(letters.len(), 248);
    let alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    for round in letters.chunks(62) {
        assert_eq!(round, alphabet.as_bytes());
    }
    let mut some = vec![b'-'];
    assert_eq!(name::add_letters(&mut some, &[255, 0, 27, 250, 61, 5], 3), 0);
    assert_eq!(some, b"-Ab9".to_vec());
    assert_eq!(name::add_letters(&mut some, &[], 2), 2);
    assert_eq!(random::letters(0).len(), 0);
    assert_eq!(random::letters(1_000).len(), 1_000);
}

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
fn names_have_the_prefix_and_suffix_and_differ() {
    let mut builder = Builder::new();
    builder.prefix("test-").suffix(".d").rand_bytes(9);
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..100 {
        let dir = builder.tempdir().unwrap();
        let name = String::from(dir.path().file_name().unwrap().to_str().unwrap());
        assert!(name.starts_with("test-") && name.ends_with(".d") && name.len() == 16);
        assert!(!seen.contains(&name));
        seen.push(name);
    }
}

#[test]
fn files_and_directories_are_made_with_their_modes() {
    let base = tempdir().unwrap();
    let file = NamedTempFile::new_in(&base).unwrap();
    assert_eq!(mode(file.path()), 0o600);
    let private = Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(&base)
        .unwrap();
    assert_eq!(mode(private.path()), 0o700);
    let shared = Builder::new()
        .permissions(Permissions::from_mode(0o444))
        .tempfile_in(&base)
        .unwrap();
    assert_eq!(mode(shared.path()), 0o444);
}

#[test]
fn a_taken_name_is_never_opened() {
    let base = tempdir().unwrap();
    let taken = base.path().join("name");
    fs::write(&taken, "theirs").unwrap();
    let mut builder = Builder::new();
    builder.prefix("name").rand_bytes(0);
    let error = builder.tempfile_in(&base).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&taken).unwrap(), "theirs");
    assert!(builder.tempdir_in(&base).is_err());
    // A link that leads nowhere counts as taken too.
    fs::remove_file(&taken).unwrap();
    std::os::unix::fs::symlink(base.path().join("elsewhere"), &taken).unwrap();
    assert!(builder.tempfile_in(&base).is_err());
    assert!(!base.path().join("elsewhere").exists());
}

#[test]
fn a_named_file_is_written_reopened_and_removed() {
    let mut file = NamedTempFile::with_suffix(".txt").unwrap();
    let path = file.path().to_path_buf();
    assert!(path.to_str().unwrap().ends_with(".txt"));
    write!(file, "one {}", 2).unwrap();
    let mut text = String::new();
    file.reopen().unwrap().read_to_string(&mut text).unwrap();
    assert_eq!(text, "one 2");
    file.seek(SeekFrom::Start(4)).unwrap();
    text.clear();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "2");
    fs::remove_file(&path).unwrap();
    fs::write(&path, "another").unwrap();
    assert_eq!(file.reopen().unwrap_err().kind(), ErrorKind::NotFound);
    file.close().unwrap();
    assert!(!path.exists());
}

#[test]
fn appending_ignores_the_position() {
    let mut file = Builder::new().append(true).tempfile().unwrap();
    file.write_all(b"abc").unwrap();
    file.rewind().unwrap();
    file.write_all(b"def").unwrap();
    assert_eq!(fs::read_to_string(file.path()).unwrap(), "abcdef");
}

#[test]
fn kept_and_persisted_files_stay() {
    let base = tempdir().unwrap();
    let (target, other) = (base.path().join("target"), base.path().join("other"));

    let mut file = NamedTempFile::new_in(&base).unwrap();
    file.write_all(b"first").unwrap();
    let old = file.path().to_path_buf();
    drop(file.persist(&target).unwrap());
    assert!(!old.exists());
    assert_eq!(fs::read_to_string(&target).unwrap(), "first");

    let file = NamedTempFile::new_in(&base).unwrap();
    let error = file.persist_noclobber(&target).unwrap_err();
    assert_eq!(error.error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&target).unwrap(), "first");
    drop(error.file.persist_noclobber(&other).unwrap());
    assert!(other.exists());

    let (_, kept) = NamedTempFile::new_in(&base).unwrap().keep().unwrap();
    assert!(kept.exists());
    let dir = tempdir_in(&base).unwrap().keep();
    assert!(dir.is_dir());
    assert_eq!(names_in(base.path()).len(), 4);

    let mut off = NamedTempFile::new_in(&base).unwrap();
    off.disable_cleanup(true);
    let path = off.into_temp_path().to_path_buf();
    assert!(path.exists());
    drop(TempPath::try_from_path(path.clone()).unwrap());
    assert!(!path.exists());
    assert!(TempPath::try_from_path("").is_err());
}

#[test]
fn closing_says_what_failed() {
    let dir = tempdir().unwrap();
    let path = dir.path().to_path_buf();
    fs::remove_dir(&path).unwrap();
    let text = dir.close().unwrap_err().to_string();
    assert!(text.ends_with(format!("at path {:?}", path).as_str()), "{}", text);
}

#[test]
fn a_nameless_file_leaves_nothing() {
    let base = tempdir().unwrap();
    let mut file = tempfile_in(&base).unwrap();
    file.write_all(b"text").unwrap();
    file.rewind().unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "text");
    assert!(names_in(base.path()).is_empty());
    assert_eq!(file.metadata().unwrap().nlink(), 0);
    assert!(tempfile().is_ok());
    assert!(tempfile_in("/nowhere/at/all").is_err());
}

#[test]
fn a_spooled_file_moves_to_the_disk() {
    let mut file = SpooledTempFile::new(5);
    file.write_all(b"12345").unwrap();
    assert!(!file.is_rolled());
    file.write_all(b"6").unwrap();
    assert!(file.is_rolled());
    file.rewind().unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "123456");
}

#[test]
fn a_path_with_a_zero_is_refused() {
    let error = Builder::new().prefix("a\0b").tempfile().unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidInput);
    let long = "x".repeat(5_000);
    assert!(Builder::new().prefix(&long).tempdir().is_err());
}
