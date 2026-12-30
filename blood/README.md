# Typst's parser in Blood

An experimental port of Typst's parser (`crates/typst-syntax`) to
[Blood](https://github.com/anomalyco/blood) (written against Blood 0.0.26),
checked against the Rust parser tree by tree. It is the first stage of the
[roadmap to Typst in Blood](https://github.com/nbbaier/typst/issues/1).

## What is ported

| Rust (`crates/typst-syntax/src`) | Blood (`syntax/`) |
| --- | --- |
| `kind.rs` | `kind.blood` (generated) |
| `set.rs` | `set.blood` |
| `node.rs` (tree, errors, warnings, hints) | `node.blood`, `diagnostics.blood` |
| `lexer.rs` | `lexer.blood`, `chars.blood`, `grapheme.blood` |
| `parser.rs` | `parser.blood` |

Entry points: `typst.syntax.parse` (markup), `parse_code` and `parse_math`.
Each returns the concrete syntax tree. `typst.syntax.diagnostics` collects
its errors and warnings with their positions, and `typst.syntax.report`
formats them for a reader.

Not ported: the typed AST (`ast.rs`), incremental reparsing, syntax
highlighting, spans and numbering, `Source`, paths and package specs. Nodes
carry no span; positions are computed from lengths.

Unicode data (`ucd.blood`, `grapheme_data.blood`) is generated from the same
crates, at the same versions, that the Rust lexer uses, so character classes
and grapheme clusters agree exactly. Grapheme segmentation is a port of
`unicode-segmentation` rather than Blood's `std.text.next_grapheme`, which
disagrees with it on rule GB9c (it joins an Indic linker with a following
consonant even when no consonant precedes the linker).

## Using it

Run these from this directory. `package.blood` pins the version of `blood`
(0.0.26), which any `blood` on the `PATH` switches to if it is installed.

Report the syntax errors and warnings of files, as
`<file>:<line>:<column>: error: <message>`. The exit status is 1 if any file
has an error:

```bash
blood run -- check file.typ
```

Print a file's tree and diagnostics in the format the comparison uses
(described in `syntax/dump.blood`), parsed as `markup`, `code` or `math`:

```bash
blood run -- dump markup file.typ
```

## Checking it against Rust

`oracle/` is a small Rust program that links the real `typst-syntax`. One
command builds it and runs every check, and stops with a non-zero exit status
at the first one that fails:

```bash
./check.sh
```

It runs, in order:

1. the oracle's own tests and lints, and a check that the oracle is built
   with the dependency versions Typst's `Cargo.lock` pins;
2. `blood check`, `blood lint` (which must report nothing) and `blood test`;
3. that the generated files are what their generators produce;
4. the character classes the lexer uses, compared with Rust's for every code
   point;
5. every `.typ` file in `tests/suite`, `tests/packages` and `docs`: each file
   and each test case in it is parsed as markup, as code and as math, and the
   dump of the tree and its diagnostics must be identical to the Rust
   parser's;
6. the same for 30,000 fuzzed inputs.

For another number of fuzzed inputs, optionally from another seed, or for
none:

```bash
./check.sh --fuzz 100000 42
```

```bash
./check.sh --no-fuzz
```

`tools/fuzz.py --help` lists what the fuzzer generates.

If `build/GraphemeBreakTest.txt` exists, `check.sh` also runs Unicode's own
grapheme break tests. The file is not in this repository; it is
`auxiliary/GraphemeBreakTest.txt` of the Unicode Character Database, version
16.0.0.

`blood test` alone needs neither Rust nor a corpus: `parser_tests.blood`
holds inputs with the trees the Rust parser gives for them (together they
produce every kind of node that can occur in a tree), and `unit_tests.blood`
tests the port's own pieces.

### What a comparison reports

```
cases=4255 trees=12765 matched=12765 mismatched=0 grapheme_mismatches=0 inconsistent=0 lossy=0
```

- `mismatched`: trees whose dump differs from the Rust parser's. The first of
  them are shown with the line where they diverge.
- `grapheme_mismatches`: texts whose grapheme clusters differ from
  `unicode-segmentation`'s.
- `inconsistent`: trees in which a node is not as long as its text or its
  children.
- `lossy`: trees whose text is not the source text. This is reported but is
  not a failure, because the Rust parser builds such trees too (see below).
  `--verbose` after the corpus file names them.

Any of the first three makes the exit status 1, and so does a corpus without
cases.

### The steps by hand

```bash
cargo build --release --manifest-path oracle/Cargo.toml
```

```bash
oracle/target/release/typst-blood-oracle corpus build/corpus.bin ../tests/suite ../tests/packages ../docs
```

```bash
blood run --release -- corpus build/corpus.bin
```

The oracle prints the same dump as the port's `dump` command, to compare one
file by eye:

```bash
oracle/target/release/typst-blood-oracle dump markup file.typ
```

## Speed

Both sides can time parsing every text of a corpus in all three modes, and
report the fastest of a number of passes:

```bash
oracle/target/release/typst-blood-oracle bench build/corpus.bin 25
```

```bash
blood run --release -- bench build/corpus.bin 25
```

On the machine this was written on, over the corpus `check.sh` builds, the
port reached about 41 MB/s and the Rust parser about 40 MB/s (the best of ten
runs each, taken in turns; the median runs were 40 and 38 MB/s). That is the
same speed within what such a measurement can tell apart. The Rust figure is
for `typst-syntax` as the oracle builds it.

What the time goes to is moving nodes, not lexing. Two changes took the port
from four fifths of the Rust parser's speed to level with it: collecting the
children of a new inner node in one pass over the node stack, and keeping
`Node` at 72 bytes, with the diagnostics few nodes have behind a `Box`. At 88
bytes the compiler copied a node with overlapping moves, which cost over a tenth
of the time while executing no more instructions, so instruction counts are a
poor guide here and timings taken in turns are a better one.

## A bug in the Rust parser that the port reproduces

The tree of a raw block is missing the whitespace of its first line if that
line and the line with the closing backticks are both blank and nothing lies
between them. For the eight bytes `` "``` \n```" `` (`\n` is a newline) both
parsers return a tree that is seven bytes long. In `blocky_raw` of `lexer.rs`, the final trimmed node takes
the text after the cursor, which by then has moved past that whitespace. The
port keeps this behaviour, since matching the Rust parser exactly is what it
is checked for; the fuzzer finds such inputs and the comparison counts them
as `lossy`.

## Regenerating generated files

`kind.blood`, `ucd.blood`, `grapheme_data.blood` and `parser_tests.blood` are
generated from the Rust side. After a change to it or to the generators in
`tools/`, with the oracle built:

```bash
tools/regenerate.sh
```
