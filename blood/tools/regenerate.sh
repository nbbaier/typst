#!/bin/sh
# Regenerate the generated sources of the port from the Rust side.
#
#   tools/regenerate.sh           rewrite the files in syntax/
#   tools/regenerate.sh --check   only verify that they are up to date
#
# Needs the oracle to be built (`cargo build --release --manifest-path
# oracle/Cargo.toml`).
set -eu
cd "$(dirname "$0")/.."

oracle=oracle/target/release/typst-blood-oracle
if [ ! -x "$oracle" ]; then
    echo "error: build the oracle first: cargo build --release --manifest-path oracle/Cargo.toml" >&2
    exit 1
fi

out=syntax
if [ "${1:-}" = "--check" ]; then
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
elif [ "$#" -gt 0 ]; then
    sed -n '2,8p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
fi

python3 tools/gen_kind.py ../crates/typst-syntax/src/kind.rs "$out/kind.blood"
"$oracle" tables "$out/ucd.blood"
python3 tools/grapheme_tables.py oracle/Cargo.toml "$out/grapheme_data.blood"
python3 tools/gen_tests.py "$oracle" "$out/parser_tests.blood"

if [ "$out" != syntax ]; then
    stale=0
    for file in kind.blood ucd.blood grapheme_data.blood parser_tests.blood; do
        if ! cmp -s "$out/$file" "syntax/$file"; then
            echo "stale: syntax/$file (run tools/regenerate.sh)" >&2
            stale=1
        fi
    done
    [ "$stale" = 0 ] || exit 1
    echo "generated files are up to date"
fi
