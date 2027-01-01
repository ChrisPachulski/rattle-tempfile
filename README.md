<h1 align="center">rattle-tempfile</h1>

<p align="center"><em>The directory goes when its owner does.</em></p>

A test that makes a file has to remove it, also when it returns early. Here dropping the value does that.

rattle-tempfile makes temporary files and directories for Rattle that are removed when their owner is dropped. It has the whole API that
the [tempfile](https://crates.io/crates/tempfile) crate has on Linux (compared with 3.27.0), and depends on nothing but std.

```rust
use std::io::Write;

let dir = rattle_tempfile::tempdir()?;
std::fs::write(dir.path().join("a.txt"), "text")?;

let mut file = rattle_tempfile::Builder::new().prefix("report-").suffix(".txt").tempfile_in(&dir)?;
writeln!(file, "done")?;
file.persist("/srv/report.txt")?;
```

## Quick start

It is for x86-64 Linux, like [Rattle](https://github.com/anthropics/rattle) itself. In `MODULE.bazel`:

```python
bazel_dep(name = "rattle_tempfile")
git_override(
    module_name = "rattle_tempfile",
    remote = "https://github.com/ChrisPachulski/rattle-tempfile.git",
    branch = "main",  # or pin it: commit = "..."
)
```

and in `BUILD.bazel`, `"@rattle_tempfile//:rattle_tempfile"` among the `deps`. Bazel reads overrides only
from the module that you build, so yours needs one for `rattle` too, as in this repository's `MODULE.bazel`.
Change the path of `rattle` to your checkout of it.

With cargo: `rattle_tempfile = { git = "https://github.com/ChrisPachulski/rattle-tempfile" }`.

## How it works

```mermaid
%%{init: {"flowchart": {"defaultRenderer": "elk"}} }%%
flowchart TD
    builder["Builder"] --> name["prefix, random letters or digits, suffix"]
    name --> create["openat with O_EXCL, or mkdir"]
    create -->|"the name is taken"| name
    create --> owner["NamedTempFile or TempDir"]
    owner -->|"dropped or closed"| gone["removed"]
    owner -->|"keep or persist"| stays["stays"]
    class builder source
    class name,create,owner step
    class gone,stays output
    classDef source fill:#2a4858,stroke:#00f0ff,color:#e0e0e0
    classDef step fill:#1a1a2a,stroke:#8888cc,color:#c0c0c0
    classDef output fill:#1a3a2a,stroke:#00ff88,color:#e0e0e0
```

The letters are a hash of a counter, with keys that the system gives once, so a name costs no system call.
`tempfile()` opens a file that never had a name, where the file system can do that.

## Tests

```sh
bazel test //:rattle_tempfile_test   # the unit tests, built by Rattle
cargo test                      # the same, built by rustc
(cd oracle && cargo test)        # against the real crate
```

| | Passed |
|---|---|
| Unit tests, Rattle and rustc | 14 of 14 |
| Oracle, rustc | 4 of 4: 9,495 cases compared with tempfile 3.27.0: names, modes, open flags, errors, and what becomes of files step by step |
| tempfile's own tests, rustc | 63 of 63, and one left out (below) |

tempfile's `test_reseed` is left out. It seeds that crate's generator to guess its names, and there is none here.

Run with Rattle at commit `3237c1496`, Bazel 9.3.1 and rustc 1.96.1. [bench/RESULTS.md](bench/RESULTS.md) has timings.

## Proof status

`bazel build` proves this library, with no axiom and nothing left out. All of it has no undefined behaviour, as far as
Rattle's own assumptions hold (see its docs). These functions also have contracts, in terms of [specs/Lib.antt](specs/Lib.antt):

| | What is proved |
|---|---|
| `name::path_in` | The path is the folder, a slash if it needs one, and then prefix, letters and suffix, as `Path::join` has it. It ends and doesn't panic. |
| `name::add_letters` | Which letters random bytes give, that it adds no more than it was asked for, and how many are missing. It ends and doesn't panic. `specs/Lemmas.antt` proves that no letter is likelier than another. |
| `sys::new_file` | A descriptor that it returns came from `openat` of just this path with `O_CREAT` and `O_EXCL`, and mode 0600 unless another was given. |
| `sys::new_folder`, `sys::rename_to_new` | The same for `mkdir`, and for `renameat2` with `RENAME_NOREPLACE`. |

An error from the last three means that Linux refused that call, or that the path can't be passed to it.

What is around them is in `.rs` files and has no contracts: the loop that tries one name after another, removal on drop, `persist`,
`reopen`, `tempfile()` and the spooled files. Only the tests speak for those.

Cargo builds `src/plain/name.rs`, a copy of `src/name.rt` without the contracts. A test in `oracle/` compares the two. It uses std
in place of `sys.rt`.

## Limits

- A directory gets mode 0777 less the umask, as in tempfile. Ask for 0700 with
  `Builder::permissions(Permissions::from_mode(0o700))`.
- It is for Unix only. With cargo, `persist_noclobber` makes a hard link and then removes the old name. On a file system without
  hard links it fails there, where tempfile would rename.
- A panic ends a Rattle program without unwinding, so its files and directories stay behind.
- An error while something is removed on drop is ignored, as in tempfile. `close` reports it.

## Licence and credits

MIT: see [LICENSE](LICENSE). It follows the names and behaviour of tempfile by Steven Allen and contributors. See [NOTICE](NOTICE).
Rattle is a separate project under the Apache License 2.0.
