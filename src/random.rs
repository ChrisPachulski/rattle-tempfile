//! Letters that nobody can guess. The system gives the keys of a hash once, and each eight bytes are
//! the hash of the next number, so a name costs no system call.

use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::name;

static KEYS: OnceLock<RandomState> = OnceLock::new();
static NEXT: AtomicU64 = AtomicU64::new(0);

pub fn letters(count: usize) -> Vec<u8> {
    let keys = KEYS.get_or_init(RandomState::new);
    let mut letters = Vec::new();
    let mut missing = count;
    while missing > 0 {
        let word = keys.hash_one(NEXT.fetch_add(1, Ordering::Relaxed));
        missing = name::add_letters(&mut letters, &word.to_le_bytes(), missing);
    }
    letters
}
