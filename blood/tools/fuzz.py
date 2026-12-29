#!/usr/bin/env python3
"""Generate adversarial parser inputs for the differential test.

Writes one `.typ` file per case. The differential test parses every case as
markup, code and math, so each strategy exercises all three modes:

- snippets of the Typst test suite with characters mutated, two snippets
  spliced together, or lines re-indented, reordered and given other line
  endings (list, enum and term items depend on columns);
- snippets wrapped in a construct that switches the mode;
- random token soup;
- deeply nested input around the parser's depth limit;
- raw blocks, numbers and strings built from their edge cases;
- Unicode edge cases for grapheme segmentation and character classes.

The output is deterministic for a given seed.
"""
import argparse
import os
import random

VOCAB = (
    "( ) [ ] { } $ # * _ ` ``` = == - -- --- + / . .. ... , ; : \" ' \\ < > @ ! ^ & | ~ % "
    "let set show if else for in while import include as not and or none auto true false "
    "context return break continue 1 1.5 2pt 3 em 0x1F 0b12 0o9 1e 1e-3 2.5e+2pt 4d 5fr 6% "
    "=> != += -= *= /= <= >= x y foo bar-baz _ it <lab> <> @ref @a.b: http://a.b/c(d) https://x.y "
    "\\u{41} \\u{} \\u{110000} \\u{d800} \\[ \\] \\# \\ // /* */ #! "
    "√ ∛ ∑ α β́ é e\u0301 한 中 あ \u2212 \u00a0 \u2028 \u2029 \u0085 \u000b \u000c \u200d \ufeff "
    "👨‍👩‍👧 🇩🇪🇫🇷 क्षि \u0600a \u1100\u1161\u11a8 ⟨ ⟩ ⌈ ⌉ [| |] || -> <= := ::= !! ' '' "
    "1. 12. + - / Term: = == === "
).split(" ")
SPACES = [" ", " ", " ", "", "", "\n", "\n\n", "\r\n", "\t", "  ", "\n  ", "\n    ", "\r"]


def snippets(suite):
    out = []
    for root, _, files in sorted(os.walk(suite)):
        for name in sorted(files):
            if not name.endswith(".typ"):
                continue
            with open(os.path.join(root, name), encoding="utf-8") as f:
                text = f.read()
            chunk = []
            for line in text.split("\n"):
                if line.startswith("--- ") and line.endswith(" ---"):
                    if chunk:
                        out.append("\n".join(chunk))
                    chunk = []
                else:
                    chunk.append(line)
            if chunk:
                out.append("\n".join(chunk))
    return [s for s in out if s.strip()]


def mutate(rng, text):
    chars = list(text)
    if len(chars) > 240:
        start = rng.randrange(len(chars) - 240)
        chars = chars[start:start + rng.randrange(20, 240)]
    for _ in range(rng.randrange(1, 6)):
        if not chars:
            break
        i = rng.randrange(len(chars))
        op = rng.randrange(6)
        if op == 0:
            del chars[i]
        elif op == 1:
            chars.insert(i, rng.choice(VOCAB))
        elif op == 2:
            j = rng.randrange(len(chars))
            chars[i], chars[j] = chars[j], chars[i]
        elif op == 3:
            chars.insert(i, chars[i])
        elif op == 4:
            del chars[i:i + rng.randrange(1, 12)]
        else:
            chars.insert(i, rng.choice(SPACES))
    return "".join(chars)


def soup(rng):
    return "".join(rng.choice(VOCAB) + rng.choice(SPACES) for _ in range(rng.randrange(1, 40)))


# Characters that exercise grapheme segmentation and the lexer's character
# classes: combining marks, Hangul jamo, regional indicators, emoji with ZWJ
# and modifiers, Indic consonants/linkers/vowel signs, prepended marks,
# controls, CJK, and math delimiters.
UNICODE = [
    0x301, 0x308, 0x20DD, 0x200D, 0x200C, 0xFE0F, 0x1100, 0x1161, 0x11A8, 0xAC00, 0xAC01,
    0x1F1E6, 0x1F1E9, 0x1F1EA, 0x1F468, 0x1F469, 0x1F467, 0x1F3FD, 0x2764, 0xA9, 0x1F600,
    0x915, 0x937, 0x94D, 0x93F, 0x93C, 0x9A8, 0x9CD, 0xB95, 0xBCD, 0xD15, 0xD4D, 0x600, 0x605, 0x110BD,
    0x0D, 0x0A, 0x85, 0x2028, 0xAD, 0x9, 0x20, 0xA0, 0x3000, 0x4E2D, 0x3042, 0x30AB, 0xD55C,
    0x61, 0x62, 0x31, 0x5F, 0x2D, 0x2E, 0x28, 0x29, 0x24, 0x23, 0x2A, 0x5E, 0x2F, 0x27, 0x3A,
    0x221A, 0x2211, 0x3B1, 0x27E8, 0x27E9, 0x2308, 0x2309, 0x2016, 0x7C, 0x5B, 0x5D, 0xE01EF, 0x1D49C, 0xFF21,
]


def unicode_soup(rng):
    body = "".join(chr(rng.choice(UNICODE)) for _ in range(rng.randrange(1, 30)))
    return rng.choice(["$", "$ ", "", "#", "*", "#f(", "= "]) + body + rng.choice(["$", " $", "", ")", "*"])


def nested(rng):
    n = rng.choice([3, 50, 127, 128, 129, 250, 255, 256, 257, 258, 300, 600])
    opener, closer = rng.choice([
        ("(", ")"), ("[", "]"), ("{", "}"), ("#(", ")"), ("#[", "]"), ("#{", "}"), ("$(", ")$"),
        ("*", "*"), ("_", "_"), ("- ", ""), ("-", ""), ("not ", ""), ("#f(", ")"), ("#(x: ", ")"),
        ("#((", ") => 1)"), ("#{(", ") = 1}"), ("$a^", "$"), ("$a_(", ")$"), ("$√", "$"), ("#f[", "]"),
        ("$x/(", ")$"), ("#if x {", "}"), ("#let (", ") = 1"), ("*_", "_*"), ("$f(", ")$"), ("#a.", "b"),
    ])
    middle = rng.choice(["", "x", "1 pt", "\n", "a: 1", "..", "=>", "= 1", ","])
    close_count = rng.choice([n, n, n - 1, 0, n + 1])
    prefix = rng.choice(["", "", "#", "$", "#{", "#("])
    return prefix + opener * n + middle + closer * max(close_count, 0)


def splice(rng, base):
    a, b = rng.choice(base), rng.choice(base)
    i = rng.randrange(len(a) + 1)
    j = rng.randrange(len(b) + 1)
    return a[max(0, i - 120):i] + rng.choice(["", "", " ", "\n"]) + b[j:j + 120]


MARKERS = ["- ", "+ ", "/ ", "= ", "== ", "1. ", "12. ", "/ T: ", "-", "+", "#", "$", "// ", "] ", "  ", "\t"]
NEWLINES = ["\n", "\n", "\n", "\r\n", "\r", "\n\n", "\u2028", "\u0085", "\u000b", "\u000c", "\u2029"]


def lines(rng, base):
    """Change what lines look like: indentation, markers, order, endings."""
    rows = rng.choice(base).split("\n")
    if len(rows) > 12:
        start = rng.randrange(len(rows) - 12)
        rows = rows[start:start + 12]
    for _ in range(rng.randrange(1, 6)):
        i = rng.randrange(len(rows))
        op = rng.randrange(6)
        if op == 0:
            rows[i] = " " * rng.randrange(7) + rows[i].lstrip(" ")
        elif op == 1:
            rows[i] = rng.choice(MARKERS) + rows[i]
        elif op == 2:
            rows.insert(i, rows[rng.randrange(len(rows))])
        elif op == 3:
            del rows[i]
            if not rows:
                rows = [""]
        elif op == 4:
            rows[i] = "\t" + rows[i]
        else:
            rows[i] = rows[i].rstrip() + rng.choice([" ", "\\", " \\", " //", " /*"])
    newline = rng.choice(NEWLINES)
    if rng.randrange(3) == 0:
        return "".join(row + rng.choice(NEWLINES) for row in rows)
    return newline.join(rows)


WRAPPERS = [
    ("$", "$"), ("$ ", " $"), ("#{", "}"), ("#[", "]"), ("#(", ")"), ("```", "```"), ("```typ\n", "\n```"),
    ("`", "`"), ("*", "*"), ("_", "_"), ("#f(", ")"), ("#f[", "]"), ("#let x = ", ""), ("/*", "*/"), ("// ", ""),
    ("#if x {", "} else {"), ("#for x in ", " {}"), ("#show: ", ""), ("#set f(", ")"), ("#import \"a\": ", ""),
    ("= ", ""), ("- ", ""), ("/ ", ": x"), ("\"", "\""), ("<", ">"), ("@", ""), ("#context ", ""), ("$f(", ")$"),
    ("#(x) => ", ""), ("#let (", ") = x"), ("\ufeff", ""), ("#!", "\n"), ("#x.", ""), ("$x_(", ")^(y)$"),
]


def wrap(rng, base):
    text = rng.choice(base)
    start = rng.randrange(len(text))
    body = text[start:start + rng.randrange(1, 80)]
    for _ in range(rng.randrange(1, 4)):
        opener, closer = rng.choice(WRAPPERS)
        body = opener + body + rng.choice([closer, closer, closer, ""])
    return body


def raw(rng):
    ticks = "`" * rng.choice([1, 1, 2, 3, 3, 3, 4, 5, 6])
    lang = rng.choice(["", "", "rust", "C++", "py ", "é", "_a-b", "1", "typ\n", "\n", " ", "`"])
    rows = [rng.choice(["", " ", "  ", "    ", "\t", " \t"]) + rng.choice(["x", "", "fn main() {}", "`", "``", "é", " ", "```", "\\", "$", "*/"])
            for _ in range(rng.randrange(0, 5))]
    body = rng.choice(NEWLINES + ["", " "]).join(rows)
    close = rng.choice([ticks, ticks, ticks, "", ticks + "`", ticks[1:], " " + ticks, "\n" + ticks, "\n  " + ticks])
    return rng.choice(["", "", "a ", "#", "$", "- ", "#f("]) + ticks + lang + body + close + rng.choice(["", "", " b", "`", ")"])


NUMBER_PARTS = ["0", "1", "9", "12", ".", ".", "e", "E", "+", "-", "x", "b", "o", "0x", "0b", "0o", "f", "F", "g", "_",
                "pt", "mm", "cm", "in", "em", "fr", "deg", "rad", "%", "px", "..", "é", "١"]


def number(rng):
    literal = "".join(rng.choice(NUMBER_PARTS) for _ in range(rng.randrange(1, 7)))
    return rng.choice(["#", "#(", "#f(", "#{", "$", "$x_", "#x.", "#(a: ", ""]) + literal + rng.choice(["", "", ")", "}", "$", " x", ".y", "(z)", "[w]"])


STRING_PARTS = ["a", " ", "\\\"", "\\\\", "\\n", "\\r", "\\t", "\\u{41}", "\\u{}", "\\u{110000}", "\\u{d800}", "\\u{1F600}",
                "\\u{", "\\u", "\\", "\n", "é", "$", "#", "\\x", "\\u{00000041}", "\\u{g}", "\\u{41", "}"]


def string(rng):
    body = "".join(rng.choice(STRING_PARTS) for _ in range(rng.randrange(0, 8)))
    return rng.choice(["#", "#(", "#f(", "$", "$f(", "#import ", "#let x = "]) + "\"" + body + rng.choice(["\"", "\"", "\"", ""]) + rng.choice(["", ")", "$", ": a"])


def case(rng, base):
    kind = rng.randrange(24)
    if kind < 6:
        return mutate(rng, rng.choice(base))
    if kind < 9:
        return soup(rng)
    if kind < 10:
        return nested(rng)
    if kind < 11:
        return mutate(rng, soup(rng) + rng.choice(base)[:80])
    if kind < 14:
        return unicode_soup(rng)
    if kind < 16:
        return splice(rng, base)
    if kind < 19:
        return lines(rng, base)
    if kind < 21:
        return wrap(rng, base)
    if kind < 22:
        return raw(rng)
    if kind < 23:
        return number(rng)
    return string(rng)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("suite", help="directory of Typst files to take snippets from, e.g. tests/suite")
    parser.add_argument("out_dir", help="directory to write the cases to")
    parser.add_argument("count", nargs="?", type=int, default=20000, help="number of cases (default: 20000)")
    parser.add_argument("seed", nargs="?", type=int, default=1, help="seed of the random generator (default: 1)")
    args = parser.parse_args()

    rng = random.Random(args.seed)
    base = snippets(args.suite)
    if not base:
        parser.error("no .typ files with content in " + args.suite)
    os.makedirs(args.out_dir, exist_ok=True)
    for i in range(args.count):
        text = case(rng, base)
        with open(os.path.join(args.out_dir, f"fuzz{i:05}.typ"), "w", encoding="utf-8", newline="") as f:
            f.write(text)


if __name__ == "__main__":
    main()
