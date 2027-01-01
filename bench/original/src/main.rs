//! The same as `../../src/main.rs`, for tempfile itself.
//!
//! Times temporary files: `bench_tempfile FOLDER WHAT ROUNDS`, where WHAT is `dir`, `file` (a
//! `NamedTempFile`), `nameless` (`tempfile_in`) or `kept` (100 directories that exist at once). Each
//! round makes and removes 1,000. It prints the median and the least nanoseconds of a round.

use std::path::Path;
use std::time::Instant;

use tempfile::{Builder, tempfile_in};

const COUNT: usize = 1_000;

fn round(folder: &Path, what: &str) {
    match what {
        "dir" => {
            for _ in 0..COUNT {
                drop(Builder::new().prefix("bench-").tempdir_in(folder).expect("a directory"));
            }
        }
        "file" => {
            for _ in 0..COUNT {
                drop(Builder::new().suffix(".txt").tempfile_in(folder).expect("a file"));
            }
        }
        "nameless" => {
            for _ in 0..COUNT {
                drop(tempfile_in(folder).expect("a file"));
            }
        }
        _ => {
            for _ in 0..COUNT / 100 {
                let mut all = Vec::new();
                for _ in 0..100 {
                    all.push(Builder::new().tempdir_in(folder).expect("a directory"));
                }
            }
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let (folder, what) = (Path::new(arguments[1].as_str()), arguments[2].as_str());
    let rounds: usize = arguments[3].parse().expect("how many rounds");
    round(folder, what);
    let mut times: Vec<u64> = Vec::new();
    for _ in 0..rounds {
        let start = Instant::now();
        round(folder, what);
        times.push(start.elapsed().as_nanos() as u64);
    }
    times.sort();
    println!("{} {}", times[rounds / 2], times[0]);
}
