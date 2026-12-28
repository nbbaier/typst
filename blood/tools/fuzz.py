#!/usr/bin/env python3
"""Generate adversarial parser inputs for the differential test.

Usage: fuzz.py <typst-tests-suite-dir> <out-dir> [count] [seed]

Writes one `.typ` file per case: mutated snippets of the Typst test suite,
random token soup, deeply nested input and Unicode edge cases (in all three
modes, as the differential test parses every case as markup, code and math). The output is
deterministic for a given seed.
"""
import os
import random
import sys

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


def main():
    suite, out_dir = sys.argv[1], sys.argv[2]
    count = int(sys.argv[3]) if len(sys.argv) > 3 else 20000
    rng = random.Random(int(sys.argv[4]) if len(sys.argv) > 4 else 1)
    base = snippets(suite)
    os.makedirs(out_dir, exist_ok=True)
    for i in range(count):
        kind = rng.randrange(13)
        if kind >= 10:
            text = unicode_soup(rng)
        elif kind < 5:
            text = mutate(rng, rng.choice(base))
        elif kind < 8:
            text = soup(rng)
        elif kind < 9:
            text = nested(rng)
        else:
            text = mutate(rng, soup(rng) + rng.choice(base)[:80])
        with open(os.path.join(out_dir, f"fuzz{i:05}.typ"), "w", encoding="utf-8", newline="") as f:
            f.write(text)


if __name__ == "__main__":
    main()
