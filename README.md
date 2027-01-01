<h1 align="center">rattle-tempfile</h1>

<p align="center"><em>The directory goes when its owner does.</em></p>

A test that makes a directory has to remove it, also when it returns early. Here dropping the value does that.

rattle-tempfile makes temporary directories for Rattle that are removed when their owner is dropped. It replaces a part of the
[tempfile](https://crates.io/crates/tempfile) crate (compared with 3.27.0) and depends on nothing but std.

```rust
let dir = rattle_tempfile::tempdir()?;
std::fs::write(dir.path().join("a.txt"), "text")?;
let named = rattle_tempfile::Builder::new().prefix("build-").tempdir()?;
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
    builder["tempdir or Builder::tempdir"] --> name["prefix and six random letters or digits"]
    name --> create["create_dir"]
    create -->|"the name is taken"| name
    create --> dir["TempDir"]
    dir -->|"dropped"| gone["remove_dir_all"]
    class builder source
    class name,create,dir step
    class gone output
    classDef source fill:#2a4858,stroke:#00f0ff,color:#e0e0e0
    classDef step fill:#1a1a2a,stroke:#8888cc,color:#c0c0c0
    classDef output fill:#1a3a2a,stroke:#00ff88,color:#e0e0e0
```

## Tests

```sh
bazel test //:rattle_tempfile_test   # the unit tests, built by Rattle
cargo test                      # the same, built by rustc
(cd oracle && cargo test)        # against the real crate
```

| | Passed |
|---|---|
| Unit tests, Rattle | 3 of 3 |
| Unit tests, rustc | 3 of 3 |
| Oracle, rustc | 1 of 1: 4,802 directories and errors compared with tempfile 3.27.0 |

Run with Rattle at commit `3237c1496`, Bazel 9.3.1 and rustc 1.96.1.

## Proof status

`bazel build` proves this library: it has no undefined behaviour, as far as Rattle's own assumptions hold
(see its docs). That is all that is proved. It has no contracts of its own, so it may still panic, loop or give
a wrong answer, and only the tests speak against that.
`specs/Impls.antt` says which path a `TempDir` stands for, and `proofs/Lib.antt` names the tactic. Neither has an axiom.
The harness that runs the tests is built with `proved = False`.

## Limits

- It has `tempdir`, `Builder` with `prefix`, `TempDir::path` and `AsRef<Path>`. There are no temporary files
  (`NamedTempFile`, `tempfile()`), no suffix, and no `keep` or `close`.
- A panic ends a Rattle program without unwinding, so its directories stay behind.
- An error while a directory is removed on drop is ignored, as in tempfile.

## Licence and credits

MIT: see [LICENSE](LICENSE). It follows the names and behaviour of tempfile by Steven Allen and contributors. See [NOTICE](NOTICE).
Rattle is a separate project under the Apache License 2.0.
