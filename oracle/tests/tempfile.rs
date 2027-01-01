//! Temporary directories. One test, because it changes `TMPDIR`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use oracle_tempfile::*;

/// What can be seen of a directory, its random letters aside.
fn describe(path: &Path, prefix: &str) -> (String, u32, bool, bool, usize) {
    let name = path.file_name().unwrap().to_str().unwrap();
    let random = name.strip_prefix(prefix).unwrap();
    assert!(random.bytes().all(|b| b.is_ascii_alphanumeric()), "{name}");
    let mode = std::fs::metadata(path).unwrap().permissions().mode();
    let parent = path.parent().unwrap().display().to_string();
    (parent, mode, path.is_absolute(), path.is_dir(), random.len())
}

#[test]
fn directories() {
    let base = tempfile::tempdir().unwrap();
    let mut n = 0;
    let mut names = std::collections::HashSet::new();
    std::env::set_current_dir(base.path()).unwrap();
    std::fs::create_dir(base.path().join("inner")).unwrap();
    for tmp in [None, Some(base.path().to_str().unwrap()), Some("inner"), Some("")] {
        // Nothing else runs in this process.
        unsafe {
            match tmp {
                Some(tmp) => std::env::set_var("TMPDIR", tmp),
                None => std::env::remove_var("TMPDIR"),
            }
        }
        for prefix in [None, Some("some-prefix-"), Some(""), Some("é ")] {
            for _ in 0..300 {
                let (real, ours) = match prefix {
                    None => (tempfile::tempdir().unwrap(), rattle_tempfile::tempdir().unwrap()),
                    Some(prefix) => (
                        tempfile::Builder::new().prefix(prefix).tempdir().unwrap(),
                        rattle_tempfile::Builder::new().prefix(prefix).tempdir().unwrap(),
                    ),
                };
                let prefix = prefix.unwrap_or(".tmp");
                assert_eq!(describe(real.path(), prefix), describe(ours.path(), prefix), "{tmp:?} {prefix:?}");
                assert!(names.insert(ours.path().to_path_buf()), "a repeated name");
                std::fs::create_dir_all(ours.path().join("a/b")).unwrap();
                std::fs::write(ours.path().join("a/b/c"), "x").unwrap();
                let path = ours.path().to_path_buf();
                assert_eq!(AsRef::<Path>::as_ref(&ours), path);
                drop(ours);
                assert!(!path.exists());
                n += 1;
            }
        }
    }
    // The errors differ only in the random letters.
    for tmp in ["/nowhere/at/all", "/dev/null"] {
        unsafe { std::env::set_var("TMPDIR", tmp) };
        let (real, ours) = (tempfile::tempdir().unwrap_err(), rattle_tempfile::tempdir().unwrap_err());
        assert_eq!(real.kind(), ours.kind());
        let without_name = |e: std::io::Error| {
            let text = e.to_string();
            let at = text.find(".tmp").unwrap();
            format!("{}{}", &text[..at], &text[at + 10..])
        };
        assert_eq!(without_name(real), without_name(ours));
        n += 1;
    }
    report("tempfile directories", 0, n, "");
}
