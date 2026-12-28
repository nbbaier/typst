//! Reference oracle for the Blood port of `typst-syntax`.
//!
//! - `corpus <suite-dir> <out-file> [extra-dir]`: splits the test suite into
//!   cases, parses each in markup, code and math mode with the Rust parser and
//!   writes the texts plus canonical tree dumps into one framed binary file.
//! - `tables <out.blood>`: writes the Unicode property tables the lexer needs,
//!   taken from the exact crate versions the Rust lexer uses.
//! - `dump <mode> <file>`: prints the canonical dump of one file.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use typst_syntax::{
    DiagSpanKind, FileId, RangeMapper, SyntaxDiagnostic, SyntaxNode, parse, parse_code,
    parse_math,
};
use unicode_math_class::MathClass;
use unicode_script::{Script, UnicodeScript};
use unicode_segmentation::UnicodeSegmentation;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("corpus") => corpus(&args[1], &args[2], args.get(3).map(String::as_str)),
        Some("tables") => tables(&args[1]),
        Some("dump") => {
            let text = std::fs::read_to_string(&args[2]).unwrap();
            print!("{}", dump(&text, &args[1]));
        }
        _ => {
            eprintln!("usage: oracle corpus <suite-dir> <out> [extra-dir] | tables <out> | dump <markup|code|math> <file>");
            std::process::exit(2);
        }
    }
}

/// The canonical dump: one line per node, then one line per diagnostic.
fn dump(text: &str, mode: &str) -> String {
    let mut root = match mode {
        "markup" => parse(text),
        "code" => parse_code(text),
        "math" => parse_math(text),
        _ => panic!("unknown mode {mode}"),
    };
    let mut out = String::new();
    tree(&root, 0, &mut out);

    // Give every node a raw byte-range span so diagnostics carry positions.
    let id = FileId::new_for_test("oracle.typ");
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
            write!(out, " {}..{}", range.start, range.end).unwrap()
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
                write!(out, "\\x{:02x}", c as u32).unwrap()
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

// ---------------------------------------------------------------------------
// Corpus
// ---------------------------------------------------------------------------

fn corpus(suite: &str, out: &str, extra: Option<&str>) {
    let mut files = Vec::new();
    collect(Path::new(suite), &mut files);
    if let Some(extra) = extra {
        collect(Path::new(extra), &mut files);
    }
    files.sort();

    let mut cases: Vec<(String, String)> = Vec::new();
    for path in &files {
        let Ok(text) = std::fs::read_to_string(path) else { continue };
        let name = path.display().to_string();
        split_cases(&name, &text, &mut cases);
        cases.push((name, text));
    }

    let mut buf: Vec<u8> = Vec::new();
    buf.extend_from_slice(&(cases.len() as u32).to_le_bytes());
    for (name, text) in &cases {
        field(&mut buf, name);
        field(&mut buf, text);
        field(&mut buf, &dump(text, "markup"));
        field(&mut buf, &dump(text, "code"));
        field(&mut buf, &dump(text, "math"));
        field(&mut buf, &graphemes(text));
    }
    std::fs::write(out, &buf).unwrap();
    eprintln!("{} cases from {} files, {} bytes", cases.len(), files.len(), buf.len());
}

fn field(buf: &mut Vec<u8>, s: &str) {
    buf.extend_from_slice(&(s.len() as u32).to_le_bytes());
    buf.extend_from_slice(s.as_bytes());
}

fn collect(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|e| e == "typ") {
            files.push(path);
        }
    }
}

/// Split a test file at its `--- name ---` headers.
fn split_cases(file: &str, text: &str, cases: &mut Vec<(String, String)>) {
    let mut name: Option<String> = None;
    let mut body = String::new();
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_end();
        if trimmed.starts_with("--- ") && trimmed.ends_with(" ---") {
            if let Some(name) = name.take() {
                cases.push((name, std::mem::take(&mut body)));
            }
            body.clear();
            name = Some(format!("{file} :: {}", &trimmed[4..trimmed.len() - 4]));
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

fn tables(out: &str) {
    let mut s = String::new();
    s.push_str("// Generated by `blood/oracle` (`oracle tables`). Do not edit.\n");
    s.push_str("//\n// Inclusive code point ranges, flattened as `lo, hi, lo, hi, ...`.\n");
    s.push_str("namespace typst.syntax.ucd\n");
    table(&mut s, "XID_START", unicode_ident::is_xid_start);
    table(&mut s, "XID_CONTINUE", unicode_ident::is_xid_continue);
    table(&mut s, "WHITESPACE", char::is_whitespace);
    table(&mut s, "ALPHABETIC", char::is_alphabetic);
    table(&mut s, "NUMERIC", char::is_numeric);
    table(&mut s, "CJK_SCRIPT", |c| {
        matches!(
            c.script(),
            Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul
        )
    });
    table(&mut s, "MATH_OPENING", |c| {
        typst_utils::default_math_class(c) == Some(MathClass::Opening)
    });
    table(&mut s, "MATH_CLOSING", |c| {
        typst_utils::default_math_class(c) == Some(MathClass::Closing)
    });
    std::fs::write(out, s).unwrap();
}

fn table(out: &mut String, name: &str, pred: impl Fn(char) -> bool) {
    let mut ranges: Vec<(u32, u32)> = Vec::new();
    let mut start: Option<u32> = None;
    for cp in 0..=0x10FFFFu32 {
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
