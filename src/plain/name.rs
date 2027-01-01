//! Names and paths of temporary files. Each function has a contract, in terms of `specs/Lib.antt`.
//! This is `../name.rt` without its contracts, for cargo. `oracle/tests/twin.rs` compares the two.

/// The letter or digit with this number.
fn letter(number: u8) -> u8 {
    if number < 26 {
        b'A' + number
    } else if number < 52 {
        b'a' + (number - 26)
    } else {
        b'0' + (number - 52)
    }
}

/// Adds the letters that `random` gives, up to `wanted`, and returns how many are still missing.
pub fn add_letters(name: &mut Vec<u8>, random: &[u8], wanted: usize) -> usize {
    let mut missing = wanted;
    for &byte in random {
        if missing > 0 && byte < 248 {
            name.push(letter(byte % 62));
            missing -= 1;
        }
    }
    missing
}

fn starts_with_slash(text: &[u8]) -> bool {
    text.len() > 0 && text[0] == b'/'
}

fn ends_with_slash(text: &[u8]) -> bool {
    text.len() > 0 && text[text.len() - 1] == b'/'
}

/// The path in `folder` of the file that is named by the other three, as `Path::join` has it.
pub fn path_in(folder: &[u8], prefix: &[u8], middle: &[u8], suffix: &[u8]) -> Vec<u8> {
    let mut name = Vec::with_capacity(prefix.len().saturating_add(middle.len()).saturating_add(suffix.len()));
    name.extend_from_slice(prefix);
    name.extend_from_slice(middle);
    name.extend_from_slice(suffix);
    if starts_with_slash(name.as_slice()) {
        return name;
    }
    let mut path = Vec::with_capacity(folder.len().saturating_add(name.len()).saturating_add(1));
    path.extend_from_slice(folder);
    if folder.len() > 0 && !ends_with_slash(folder) {
        path.push(b'/');
    }
    path.extend_from_slice(name.as_slice());
    path
}
