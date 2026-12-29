#!/bin/sh
# Run every check of the Blood port against the Rust parser.
#
#   ./check.sh                  static checks, tests, character classes,
#                               every Typst file in this repository and
#                               30000 fuzzed inputs from seed 7
#   ./check.sh --fuzz N [S]     the same with N fuzzed inputs from seed S
#   ./check.sh --no-fuzz        the same without fuzzed inputs
#
# If build/GraphemeBreakTest.txt exists (the file of that name from the
# Unicode Character Database, version 16.0.0), Unicode's own grapheme break
# tests are run as well.
#
# Needs `blood`, `cargo` (with clippy) and `python3` on the PATH. Stops at the
# first failing step and exits non-zero.
set -eu
cd "$(dirname "$0")"

fuzz=1
count=30000
seed=7
skipped=""
if [ "${1:-}" = "--fuzz" ]; then
    count="${2:-$count}"
    seed="${3:-$seed}"
elif [ "${1:-}" = "--no-fuzz" ] && [ "$#" -eq 1 ]; then
    fuzz=0
    skipped="$skipped, fuzzed inputs"
elif [ "$#" -gt 0 ]; then
    sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
fi

oracle=oracle/target/release/typst-blood-oracle
step() { printf '\n== %s\n' "$1"; }

step "build and test the Rust oracle"
python3 tools/check_lock.py oracle/Cargo.lock ../Cargo.lock
cargo build --quiet --release --locked --manifest-path oracle/Cargo.toml
cargo test --quiet --release --locked --manifest-path oracle/Cargo.toml
cargo clippy --quiet --release --locked --all-targets --manifest-path oracle/Cargo.toml -- -D warnings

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
else
    skipped="$skipped, Unicode's grapheme break tests"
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

if [ -n "$skipped" ]; then
    printf '\nall checks that ran passed; skipped: %s\n' "${skipped#, }"
else
    printf '\nall checks passed\n'
fi
