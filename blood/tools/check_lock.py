#!/usr/bin/env python3
"""Check that the oracle builds against the dependency versions Typst uses.

Usage: check_lock.py <oracle/Cargo.lock> <workspace Cargo.lock>

The oracle is a workspace of its own, so it has its own lock file. The port's
Unicode tables are generated from the crates that lock file pins, and are only
the tables of the Rust lexer if Typst's lock file pins the same versions.
"""
import re
import sys

PACKAGE = re.compile(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "([^"]+)"')


def versions(path):
    found = {}
    with open(path, encoding="utf-8") as f:
        for name, version in PACKAGE.findall(f.read()):
            found.setdefault(name, set()).add(version)
    return found


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    oracle, workspace = versions(sys.argv[1]), versions(sys.argv[2])
    if not oracle or not workspace:
        sys.exit("error: no packages found in a lock file")
    stale = []
    for name, pinned in sorted(oracle.items()):
        if name == "typst-blood-oracle":
            continue
        for version in sorted(pinned - workspace.get(name, set())):
            wanted = ", ".join(sorted(workspace.get(name, []))) or "not a dependency"
            stale.append("  %s %s (Typst: %s)" % (name, version, wanted))
    if stale:
        sys.exit("error: %s pins versions Typst does not use:\n%s" % (sys.argv[1], "\n".join(stale)))
    print("the oracle's %d dependencies are at Typst's versions" % (len(oracle) - 1))


if __name__ == "__main__":
    main()
