// Copied from the tests of tempfile 3.27.0 (MIT: see NOTICE), and changed only to name this library.

#![deny(rust_2018_idioms)]

use std::path::Path;

#[test]
fn test_override_temp_dir() {
    #[cfg(not(target_os = "wasi"))]
    assert_eq!(rattle_tempfile::env::temp_dir(), std::env::temp_dir());

    let new_tmp = Path::new("/tmp/override");
    rattle_tempfile::env::override_temp_dir(new_tmp).unwrap();
    assert_eq!(rattle_tempfile::env::temp_dir(), new_tmp);

    let new_tmp2 = Path::new("/tmp/override2");
    rattle_tempfile::env::override_temp_dir(new_tmp2).expect_err("override should only be possible once");
}