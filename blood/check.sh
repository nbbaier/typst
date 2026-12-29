#!/bin/sh
# Run every check of the Blood port against the Rust parser.
#
#   ./check.sh                  static checks, tests, character classes and
#                               every Typst file in this repository
#   ./check.sh --fuzz [N [S]]   also N fuzzed inputs from seed S
#                               (defaults: 30000 inputs, seed 7)
#
# If build/GraphemeBreakTest.txt exists (the file of that name from the
# Unicode Character Database, version 16.0.0), Unicode's own grapheme break
# tests are run as well.
#
# Needs `blood`, `cargo` and `python3` on the PATH. Stops at the first failing
# step and exits non-zero.
set -eu
cd "$(dirname "$0")"

fuzz=0
count=30000
seed=7
if [ "${1:-}" = "--fuzz" ]; then
    fuzz=1
    count="${2:-$count}"
    seed="${3:-$seed}"
elif [ "$#" -gt 0 ]; then
    sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
fi

oracle=oracle/target/release/typst-blood-oracle
step() { printf '\n== %s\n' "$1"; }

step "build and test the Rust oracle"
python3 tools/check_lock.py oracle/Cargo.lock ../Cargo.lock
cargo build --quiet --release --locked --manifest-path oracle/Cargo.toml
cargo test --quiet --release --locked --manifest-path oracle/Cargo.toml

step "blood check, lint, test"
blood check
# `blood lint` exits 0 even with findings, so look at what it says.
lint=$(blood lint 2>&1)
printf '%s\n' "$lint"
[ "$lint" = "ok: 0 lint findings" ]
blood test

step "generated files are up to date"
tools/regenerate.sh --check

mkdir -p build

step "character classes of every code point"
"$oracle" classes build/classes.bin
blood run --release -- classes build/classes.bin

if [ -f build/GraphemeBreakTest.txt ]; then
    step "Unicode's grapheme break tests"
    blood run --release -- graphemes build/GraphemeBreakTest.txt
fi

step "every Typst file in the repository, as markup, code and math"
"$oracle" corpus build/corpus.bin ../tests/suite ../tests/packages ../docs
blood run --release -- corpus build/corpus.bin

if [ "$fuzz" = 1 ]; then
    step "$count fuzzed inputs (seed $seed)"
    rm -rf build/fuzz
    python3 tools/fuzz.py ../tests/suite build/fuzz "$count" "$seed"
    "$oracle" corpus build/fuzz.bin build/fuzz
    blood run --release -- corpus build/fuzz.bin
fi

printf '\nall checks passed\n'
