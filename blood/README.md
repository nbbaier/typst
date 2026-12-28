# Typst's parser in Blood

An experimental port of Typst's parser (`crates/typst-syntax`) to
[Blood](https://github.com/anomalyco/blood) (written against Blood 0.0.25),
checked against the Rust parser tree by tree.

## What is ported

| Rust (`crates/typst-syntax/src`) | Blood (`syntax/`) |
| --- | --- |
| `kind.rs` | `kind.blood` |
| `set.rs` | `set.blood` |
| `node.rs` (tree, errors, warnings, hints) | `node.blood` |
| `lexer.rs` | `lexer.blood`, `chars.blood` |
| `parser.rs` | `parser.blood` |

Entry points: `typst.syntax.parse` (markup), `parse_code` and `parse_math`.
Each returns the concrete syntax tree with its errors and warnings.

Not ported: the typed AST (`ast.rs`), incremental reparsing, syntax
highlighting, spans and numbering, `Source`, line/column lookup, paths and
package specs. Nodes carry no span; positions are computed from lengths.

Unicode data (`ucd.blood`, `grapheme_data.blood`) is generated from the same
crates the Rust lexer uses, so character classes and grapheme clusters agree
exactly. Grapheme segmentation is a port of `unicode-segmentation` rather
than Blood's `std.text.next_grapheme`, which disagrees with it on rule GB9c
(it joins an Indic linker with a following consonant even when no consonant
precedes the linker).

## Checking it against Rust

`oracle/` is a small Rust program that links the real `typst-syntax`. It
writes a corpus: every test in `tests/suite`, each with a dump of its tree
and diagnostics in all three modes. The Blood side parses the same texts and
must produce identical dumps (the format is described in `syntax/dump.blood`).

```bash
cd blood
cargo build --release --manifest-path oracle/Cargo.toml
```

```bash
oracle/target/release/typst-blood-oracle corpus ../tests/suite build/corpus.bin
```

```bash
blood run -- corpus build/corpus.bin
```

The last line of the output counts the cases, the trees compared and the
mismatches; the first mismatches are shown with the line where they diverge.

For inputs the test suite does not cover, `tools/fuzz.py` generates mutated
snippets, token soup, deeply nested input and Unicode edge cases:

```bash
python3 tools/fuzz.py ../tests/suite build/fuzz 30000 7
```

```bash
oracle/target/release/typst-blood-oracle corpus build/fuzz build/fuzz.bin
```

```bash
blood run -- corpus build/fuzz.bin
```

`blood test` runs a handful of cases with their expected trees inlined
(`syntax/parser_tests.blood`), so it needs no corpus.

To print one file's tree with either parser:

```bash
blood run -- dump markup file.typ
```

```bash
oracle/target/release/typst-blood-oracle dump markup file.typ
```

## Regenerating generated files

```bash
oracle/target/release/typst-blood-oracle tables syntax/ucd.blood
```

```bash
python3 tools/grapheme_tables.py ~/.cargo/registry/src/*/unicode-segmentation-1.12.0/src/tables.rs syntax/grapheme_data.blood
```

```bash
python3 tools/gen_tests.py oracle/target/release/typst-blood-oracle syntax/parser_tests.blood
```
