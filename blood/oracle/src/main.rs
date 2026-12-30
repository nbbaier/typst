//! Reference oracle for the Blood port of `typst-syntax`.
//!
//! - `corpus <out-file> <dir-or-file>...`: collects `.typ` files, splits test
//!   files into their cases, parses each text in markup, code and math mode
//!   with the Rust parser and writes the texts plus canonical tree dumps into
//!   one framed binary file (see `corpus` below for the layout).
//! - `classes <out-file>`: writes the character classes the lexer uses for
//!   every code point, to check the Blood side's predicates exhaustively.
//! - `tables <out.blood>`: writes the Unicode property tables the lexer needs,
//!   taken from the exact crate versions the Rust lexer uses.
//! - `dump <mode> <file>`: prints the canonical dump of one file.
//! - `bench <corpus-file> [reps]`: times parsing every text of a corpus.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::time::Instant;

use typst_syntax::{
    DiagSpanKind, FileId, RangeMapper, SyntaxDiagnostic, SyntaxNode, parse, parse_code,
    parse_math,
};
use unicode_math_class::MathClass;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

const USAGE: &str = "usage: typst-blood-oracle <command>
  corpus <out-file> <dir-or-file>...   write a corpus of texts and their dumps
  classes <out-file>                   write per-code-point character classes
  tables <out.blood>                   write the Unicode tables for the lexer
  dump <markup|code|math> <file>       print the dump of one file
  bench <corpus-file> [reps]           time parsing every text of a corpus";

const MODES: [&str; 3] = ["markup", "code", "math"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["corpus", out, inputs @ ..] if !inputs.is_empty() => corpus(out, inputs),
        ["classes", out] => classes(out),
        ["tables", out] => tables(out),
        ["dump", mode, file] if MODES.contains(mode) => {
            read(file).map(|text| print!("{}", dump(&text, mode)))
        }
        ["bench", file] => bench(file, 5),
        ["bench", file, reps] => match reps.parse() {
            Ok(reps) if reps > 0 => bench(file, reps),
            _ => Err(format!("invalid repetition count `{reps}`")),
        },
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(message) = result {
        eprintln!("error: {message}");
        std::process::exit(1);
    }
}

fn read(path: &str) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|err| format!("cannot read {path}: {err}"))
}

fn write(path: &str, data: impl AsRef<[u8]>) -> Result<(), String> {
    std::fs::write(path, data).map_err(|err| format!("cannot write {path}: {err}"))
}

/// Parse a text in the given mode.
fn parse_as(text: &str, mode: &str) -> SyntaxNode {
    match mode {
        "markup" => parse(text),
        "code" => parse_code(text),
        "math" => parse_math(text),
        _ => unreachable!("mode was validated"),
    }
}

/// The canonical dump: one line per node, then one line per diagnostic.
fn dump(text: &str, mode: &str) -> String {
    let mut root = parse_as(text, mode);
    let mut out = String::new();
    tree(&root, 0, &mut out);

    // Give every node a raw byte-range span so diagnostics carry positions.
    let id = FileId::new_for_test("oracle.typ");
    // One range that covers the text, not a range to be collected.
    #[allow(clippy::single_range_in_vec_init)]
    let mapper = RangeMapper::new([0..text.len()]).unwrap();
    root.synthesize_mapped(id, &mapper).unwrap();
    let (errors, warnings) = root.errors_and_warnings();
    for diag in errors.iter().chain(&warnings) {
        diagnostic(diag, &mut out);
    }
    out
}

fn tree(node: &SyntaxNode, depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push(' ');
    }
    write!(out, "{:?}", node.kind()).unwrap();
    if node.children().len() == 0 && !is_inner(node) {
        out.push(' ');
        escape(node.leaf_text(), out);
        out.push('\n');
    } else {
        writeln!(out, " {}", node.len()).unwrap();
        for child in node.children() {
            tree(child, depth + 1, out);
        }
    }
}

/// Inner nodes without children exist (e.g. an empty `Markup`), so tell them
/// apart from leaves by their debug form, which is `Kind: <len>` for inners.
fn is_inner(node: &SyntaxNode) -> bool {
    if node.kind().is_error() {
        return false;
    }
    let repr = format!("{node:?}");
    let leaf_repr = format!("{:?}: {:?}", node.kind(), node.leaf_text());
    repr != leaf_repr
}

fn diagnostic(diag: &SyntaxDiagnostic, out: &mut String) {
    out.push(if diag.is_error { 'E' } else { 'W' });
    range(diag.span.get(), out);
    out.push(' ');
    escape(&diag.message, out);
    out.push('\n');
    for hint in &diag.hints {
        out.push_str(" H");
        range(hint.span.get(), out);
        out.push(' ');
        escape(&hint.v, out);
        out.push('\n');
    }
}

fn range(kind: DiagSpanKind, out: &mut String) {
    match kind {
        DiagSpanKind::Range { range, .. } => {
            write!(out, " {}..{}", range.start, range.end).unwrap();
        }
        DiagSpanKind::Detached => {}
        DiagSpanKind::Number { .. } => panic!("unexpected numbered span"),
    }
}

/// Quote a string, escaping only ASCII control characters, `"` and `\`.
fn escape(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                write!(out, "\\x{:02x}", c as u32).unwrap();
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// Corpus
// ---------------------------------------------------------------------------

/// Identifies a corpus file and its layout version.
const CORPUS_MAGIC: &[u8; 8] = b"TYPBLD\x02\n";

/// Write a corpus.
///
/// Layout: the magic, a little-endian `u32` case count, then for each case
/// six fields, each a `u32` length followed by that many bytes: name, text,
/// markup dump, code dump, math dump, grapheme boundaries.
///
/// A test file contributes each of its cases and the file as a whole. Texts
/// that occurred before are skipped, so each text is in the corpus once.
fn corpus(out: &str, inputs: &[&str]) -> Result<(), String> {
    let mut files = Vec::new();
    for input in inputs {
        let path = Path::new(input);
        if path.is_dir() {
            collect(path, &mut files)?;
        } else if path.is_file() {
            files.push(path.to_path_buf());
        } else {
            return Err(format!("{input} is neither a file nor a directory"));
        }
    }
    files.sort();
    files.dedup();

    let mut cases: Vec<(String, String)> = Vec::new();
    let mut skipped = 0;
    for path in &files {
        let name = path.display().to_string();
        match std::fs::read_to_string(path) {
            Ok(text) => {
                split_cases(&name, &text, &mut cases);
                cases.push((name, text));
            }
            Err(err) => {
                // Not valid UTF-8, so not something the parser can be given.
                eprintln!("skipping {name}: {err}");
                skipped += 1;
            }
        }
    }

    let total = cases.len();
    let mut seen = HashSet::new();
    cases.retain(|(_, text)| seen.insert(text.clone()));
    let count = u32::try_from(cases.len()).map_err(|_| "too many cases".to_string())?;

    let file =
        std::fs::File::create(out).map_err(|err| format!("cannot write {out}: {err}"))?;
    let mut w = BufWriter::new(file);
    let mut bytes = CORPUS_MAGIC.len() + 4;
    let mut emit = |data: &[u8]| -> Result<(), String> {
        w.write_all(data).map_err(|err| format!("cannot write {out}: {err}"))
    };
    emit(CORPUS_MAGIC)?;
    emit(&count.to_le_bytes())?;
    for (name, text) in &cases {
        let fields = [
            name.clone(),
            text.clone(),
            dump(text, "markup"),
            dump(text, "code"),
            dump(text, "math"),
            graphemes(text),
        ];
        for field in &fields {
            let len = u32::try_from(field.len())
                .map_err(|_| format!("a field of {name} is too long"))?;
            emit(&len.to_le_bytes())?;
            emit(field.as_bytes())?;
            bytes += 4 + field.len();
        }
    }
    drop(emit);
    w.flush().map_err(|err| format!("cannot write {out}: {err}"))?;

    eprintln!(
        "{count} cases from {} files ({} duplicate texts dropped, {skipped} files skipped), {bytes} bytes",
        files.len(),
        total - cases.len(),
    );
    Ok(())
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|err| format!("cannot read {}: {err}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|err| format!("cannot read {}: {err}", dir.display()))?
            .path();
        if path.is_dir() {
            collect(&path, files)?;
        } else if path.extension().is_some_and(|e| e == "typ") {
            files.push(path);
        }
    }
    Ok(())
}

/// The texts of a corpus file.
fn corpus_texts(path: &str) -> Result<Vec<String>, String> {
    let data = std::fs::read(path).map_err(|err| format!("cannot read {path}: {err}"))?;
    let malformed = || format!("{path} is not a corpus file of this version");
    let mut at = CORPUS_MAGIC.len();
    if data.get(..at) != Some(CORPUS_MAGIC.as_slice()) {
        return Err(malformed());
    }
    let u32_at = |at: &mut usize| -> Result<usize, String> {
        let bytes = data.get(*at..*at + 4).ok_or_else(malformed)?;
        *at += 4;
        Ok(u32::from_le_bytes(bytes.try_into().unwrap()) as usize)
    };
    let count = u32_at(&mut at)?;
    let mut texts = Vec::with_capacity(count);
    for _ in 0..count {
        for field in 0..6 {
            let len = u32_at(&mut at)?;
            let bytes = data.get(at..at + len).ok_or_else(malformed)?;
            at += len;
            if field == 1 {
                texts.push(String::from_utf8(bytes.to_vec()).map_err(|_| malformed())?);
            }
        }
    }
    Ok(texts)
}

/// Time parsing every text of a corpus in all three modes.
fn bench(path: &str, reps: usize) -> Result<(), String> {
    let texts = corpus_texts(path)?;
    let bytes: usize = texts.iter().map(String::len).sum();
    let mut best = f64::INFINITY;
    for _ in 0..reps {
        let start = Instant::now();
        for text in &texts {
            for mode in MODES {
                std::hint::black_box(parse_as(std::hint::black_box(text), mode));
            }
        }
        best = best.min(start.elapsed().as_secs_f64());
    }
    let megabytes = (bytes * MODES.len()) as f64 / 1e6;
    println!(
        "texts={} bytes={bytes} parses={} best_ms={:.1} mb_per_s={:.1}",
        texts.len(),
        texts.len() * MODES.len(),
        best * 1e3,
        megabytes / best,
    );
    Ok(())
}

/// Split a test file at its `--- name ---` headers.
fn split_cases(file: &str, text: &str, cases: &mut Vec<(String, String)>) {
    let mut name: Option<String> = None;
    let mut body = String::new();
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end();
        let header = trimmed
            .strip_prefix("--- ")
            .and_then(|rest| rest.strip_suffix(" ---"));
        if let Some(header) = header {
            if let Some(name) = name.take() {
                cases.push((name, std::mem::take(&mut body)));
            }
            body.clear();
            name = Some(format!("{file} :: {header}"));
        } else {
            body.push_str(line);
        }
    }
    if let Some(name) = name {
        cases.push((name, body));
    }
}

/// The byte offsets of all extended grapheme cluster boundaries.
fn graphemes(text: &str) -> String {
    let mut out = String::new();
    for (i, _) in text.grapheme_indices(true) {
        write!(out, "{i} ").unwrap();
    }
    out
}

// ---------------------------------------------------------------------------
// Unicode tables
// ---------------------------------------------------------------------------

/// The classes of every code point, as little-endian `u16` bit sets indexed
/// by code point. Surrogates have no bits set.
fn classes(out: &str) -> Result<(), String> {
    let mut data = Vec::with_capacity(0x110000 * 2);
    for cp in 0..=0x10FFFF_u32 {
        let mut bits: u16 = 0;
        if let Some(c) = char::from_u32(cp) {
            let flags = [
                unicode_ident::is_xid_start(c),
                unicode_ident::is_xid_continue(c),
                c.is_whitespace(),
                c.is_alphabetic(),
                c.is_numeric(),
                is_cjk_script(c),
                typst_utils::default_math_class(c) == Some(MathClass::Opening),
                typst_utils::default_math_class(c) == Some(MathClass::Closing),
                typst_syntax::is_newline(c),
                typst_syntax::is_id_start(c),
                typst_syntax::is_id_continue(c),
            ];
            for (i, flag) in flags.into_iter().enumerate() {
                bits |= (flag as u16) << i;
            }
        }
        data.extend_from_slice(&bits.to_le_bytes());
    }
    write(out, data)
}

fn is_cjk_script(c: char) -> bool {
    matches!(
        c.script(),
        Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul
    )
}

fn tables(out: &str) -> Result<(), String> {
    let mut s = String::new();
    s.push_str("// Generated by `blood/oracle` (`oracle tables`). Do not edit.\n");
    s.push_str(
        "//\n// Inclusive code point ranges, flattened as `lo, hi, lo, hi, ...`.\n",
    );
    s.push_str("namespace typst.syntax.ucd\n");
    table(&mut s, "XID_START", unicode_ident::is_xid_start);
    table(&mut s, "XID_CONTINUE", unicode_ident::is_xid_continue);
    table(&mut s, "WHITESPACE", char::is_whitespace);
    table(&mut s, "ALPHABETIC", char::is_alphabetic);
    table(&mut s, "NUMERIC", char::is_numeric);
    table(&mut s, "CJK_SCRIPT", is_cjk_script);
    table(&mut s, "MATH_OPENING", |c| {
        typst_utils::default_math_class(c) == Some(MathClass::Opening)
    });
    table(&mut s, "MATH_CLOSING", |c| {
        typst_utils::default_math_class(c) == Some(MathClass::Closing)
    });
    write(out, s)
}

fn table(out: &mut String, name: &str, pred: impl Fn(char) -> bool) {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut start: Option<u32> = None;
    for cp in 0..=0x10FFFF_u32 {
        let hit = char::from_u32(cp).is_some_and(&pred);
        match (hit, start) {
            (true, None) => start = Some(cp),
            (false, Some(lo)) => {
                ranges.push((lo, cp - 1));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(lo) = start {
        ranges.push((lo, 0x10FFFF));
    }
    writeln!(out, "\npub const {name}: [u32; {}] = [", ranges.len() * 2).unwrap();
    for chunk in ranges.chunks(6) {
        out.push_str("   ");
        for (lo, hi) in chunk {
            write!(out, " {lo}, {hi},").unwrap();
        }
        out.push('\n');
    }
    out.push_str("]\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_only_quotes_backslashes_and_controls() {
        let mut out = String::new();
        escape("a\"b\\c\n\r\t\u{1}\u{7f}\u{e9}\u{2028}", &mut out);
        assert_eq!(out, "\"a\\\"b\\\\c\\n\\r\\t\\x01\\x7f\u{e9}\u{2028}\"");
    }

    #[test]
    fn splits_test_files_at_headers() {
        let mut cases = Vec::new();
        split_cases("f.typ", "// top\n--- a paged ---\nA\n--- b ---\nB\nC\n", &mut cases);
        assert_eq!(
            cases,
            [
                ("f.typ :: a paged".to_string(), "A\n".to_string()),
                ("f.typ :: b".to_string(), "B\nC\n".to_string())
            ],
        );
        cases.clear();
        // `--- ---` is too short to be a header: the dashes would overlap.
        split_cases("f.typ", "no headers\n--- ---\n---  ---\n", &mut cases);
        assert_eq!(cases, [("f.typ :: ".to_string(), String::new())]);
    }

    #[test]
    fn dumps_trees_and_diagnostics() {
        assert_eq!(
            dump("*a", "markup"),
            "Markup 2\n Strong 2\n  Error \"*\"\n  Markup 1\n   Text \"a\"\nE 0..1 \"unclosed delimiter\"\n"
        );
        assert_eq!(dump("", "math"), "Math 0\n");
        assert_eq!(graphemes("e\u{301}x"), "0 3 ");
    }

    #[test]
    fn corpus_round_trips_its_texts() {
        let dir = std::env::temp_dir()
            .join(format!("typst-blood-oracle-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("t.typ");
        std::fs::write(&input, "--- a ---\n= A\n--- b ---\n= A\n--- c ---\n$x$\n")
            .unwrap();
        let out = dir.join("corpus.bin");
        corpus(out.to_str().unwrap(), &[input.to_str().unwrap()]).unwrap();
        // Case `b` repeats the text of `a`; the whole file is a case too.
        let texts = corpus_texts(out.to_str().unwrap()).unwrap();
        assert_eq!(texts.len(), 3);
        assert_eq!(texts[0], "= A\n");
        assert_eq!(texts[1], "$x$\n");
        std::fs::write(&out, b"junk").unwrap();
        assert!(corpus_texts(out.to_str().unwrap()).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // The same vectors are asserted against the port's `line_column` in
    // `syntax/unit_tests.blood`.
    #[test]
    fn line_column_vectors() {
        let text = "a\r\nb\u{e9}\n\rc\u{2028}d\u{85}\u{b}\u{c}e\r";
        let lines = typst_syntax::Lines::new(text);
        let expected = [
            (0, 0, 0),
            (1, 0, 1),
            (2, 0, 2),
            (3, 1, 0),
            (4, 1, 1),
            (6, 1, 2),
            (7, 2, 0),
            (8, 3, 0),
            (9, 3, 1),
            (12, 4, 0),
            (13, 4, 1),
            (15, 5, 0),
            (16, 6, 0),
            (17, 7, 0),
            (18, 7, 1),
            (19, 8, 0),
        ];
        for (offset, line, column) in expected {
            assert_eq!(lines.byte_to_line_column(offset), Some((line, column)));
        }
        assert_eq!(expected.len(), text.chars().count() + 1);
    }
}
