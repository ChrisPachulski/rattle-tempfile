#!/bin/bash
# Builds the three programs and times them. Run it on x86-64 Linux, in this folder:
#   RATTLE=/path/to/rattle/rattle OUT=/some/folder ./run.sh build
#   OUT=/some/folder ./run.sh measure > raw.txt
set -eu
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$OUT"
if [ "$1" = build ]; then
    (cd "$here/.." && bazel --output_base="$OUT/bazel-tempfile" build --override_module=rattle="$RATTLE" ${DISK:+--disk_cache=$DISK} //bench:bench_tempfile)
    install -m 755 "$here/../bazel-bin/bench/bench_tempfile" "$OUT/tempfile-ours-rattle"
    export CARGO_TARGET_DIR=$OUT/cargo
    (cd "$here" && cargo build --release) && install -m 755 "$CARGO_TARGET_DIR/release/bench_tempfile" "$OUT/tempfile-ours-rustc"
    (cd "$here/original" && cargo build --release) && install -m 755 "$CARGO_TARGET_DIR/release/bench_tempfile_original" "$OUT/tempfile-original-rustc"
    exit
fi
# In memory, so that the disk doesn't hide the rest.
folder=$(mktemp -d /dev/shm/bench-tempfile.XXXXXX)
trap 'rm -rf "$folder"' EXIT
for run in 1 2 3 4 5 6 7; do
    for what in dir file nameless kept; do
        for program in original-rustc ours-rustc ours-rattle; do
            echo "$run $what $program $("$OUT/tempfile-$program" "$folder" $what 15)"
        done
    done
done
