#!/usr/bin/env python3
"""The comment marks docs/STYLE.md bans, and the functions allowed past the
size limits, which may only become fewer.

Counts each mark in the comments of every Rust file under crates/, and each
`#[expect(clippy::too_many_lines)]` or `too_many_arguments` in the code, and
compares it with the ceiling in LIMITS. More than the ceiling fails. Fewer
passes and says which ceiling to lower; lower it in the same commit.

  scripts/style-check.py               the counts against their ceilings
  scripts/style-check.py --list MARK   every place of one mark
  scripts/style-check.py --self-test   the comment reader on made-up code
"""

import glob
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")

# The mark's name, what it looks like, and how many are left.
MARKS = {
    # Not the digits behind a decimal point (9.171199e-07).
    "commit-hash": r"(?<!\.)\b(?=[0-9a-f]*[a-f])(?=[0-9a-f]*[0-9])[0-9a-f]{7,10}\b",
    "date": r"\b20\d\d-\d\d-\d\d\b",
    "history": r"\b(?:corrected|answered)\b",
    "evidence-id": r"\bE-[a-z]+-\d{3}\b",
    # F1 to F12 are keys.
    "finding-id": r"\bF(?:1[3-9]|[2-9]\d|\d{3})\b",
    "hook-id": r"\b(?:W\d{2,3}[a-z]?|S2N-\d+)\b",
    # Allowed only with the word "stand-in" in the same comment block.
    "question-id": r"\bQ-\d+\b",
    # A spec's test case (T37) with no spec before it in the line: allowed
    # after a rule (TRN-CARRY-2.4 ... T37), a spec code (TRN-CARRY T37) or a
    # spec file's name. Not after a point: the sound spec numbers its cases
    # per section (8.T1).
    "case-number": r"(?<![\w.])T[1-9]\d{0,2}[a-z]?\b",
}
# What names the spec of a case number earlier in the same line.
NAMED = re.compile(r"\b[A-Z]{2,5}(?:-[A-Z][A-Z0-9]*)*(?:-\d|\s+T)|`[^`]*\.md`")
LIMITS = {
    "commit-hash": 0,
    "date": 2,
    "history": 1,
    "evidence-id": 0,
    "finding-id": 0,
    "hook-id": 0,
    "question-id": 190,
    "case-number": 0,
    "long-function": 87,
    "many-arguments": 39,
}

# A function's exception from a size limit (docs/STYLE.md, "Lints and
# formatting"): the lint's name inside an `expect` attribute.
EXPECT = re.compile(r"#\[expect\(([^\]]*)\)\]")
EXCEPTIONS = {
    "long-function": "clippy::too_many_lines",
    "many-arguments": "clippy::too_many_arguments",
}

# What the reader below has to step over: strings and characters, so that a
# "//" inside one is not taken for a comment.
TOKEN = re.compile(
    r"""(?P<line>//[^\n]*)
      | (?P<block>/\*.*?\*/)
      | \bb?r(?P<hashes>\#*)".*?"(?P=hashes)
      | "(?:\\.|[^"\\])*"
      | '(?:\\[^\n]+?|[^'\\\n])'
    """,
    re.S | re.X,
)


def comment_blocks(text):
    """The comments as lists of (line number, text); the line comments on
    lines that follow each other are one block."""
    blocks, last = [], None
    for m in TOKEN.finditer(text):
        if not (m["line"] or m["block"]):
            continue
        first = text.count("\n", 0, m.start()) + 1
        lines = list(enumerate(m[0].split("\n"), first))
        if m["line"] and last == first - 1:
            blocks[-1] += lines
        else:
            blocks.append(lines)
        last = lines[-1][0] if m["line"] else None
    return blocks


def places(text):
    """(mark, line number, what was found) for every mark in the comments."""
    for block in comment_blocks(text):
        stand_in = any("stand-in" in line.lower() for _, line in block)
        # T0 and T1 are also the two textures of a blend, never a case.
        textures = any(re.search(r"\bT0\b", line) for _, line in block)
        for n, line in block:
            for mark, pattern in MARKS.items():
                if mark == "question-id" and stand_in:
                    continue
                if mark == "case-number" and textures:
                    continue
                for m in re.finditer(pattern, line):
                    if mark == "case-number" and NAMED.search(line[: m.start() + 1]):
                        continue
                    yield mark, n, m[0]


def exceptions(text):
    """(name, line number, lint) for every size exception in the code."""
    for m in EXPECT.finditer(text):
        n = text.count("\n", 0, m.start()) + 1
        for name, lint in EXCEPTIONS.items():
            if lint in m[1]:
                yield name, n, lint


def self_test():
    # In two parts, so that the public check does not take it for a finding.
    finding = "F" "55"
    code = (
        'let url = "http://a 2026-01-02"; // seen 2026-01-03\n'
        "let quote = '\"'; // corrected in 03543ac\n"
        f'let raw = r#"// {finding} " "#;\n'
        f"fn f<'a>(x: &'a str) {{}} // {finding}, W30d (E-trn-053)\n"
        "\n"
        "// Stand-in: the delay is not known\n"
        "// (Q-12).\n"
        "\n"
        "// Q-13 /* not a block */\n"
        "// The case T7, TRN-CARRY T8, T9; TRN-CARRY-2.4 (T10), 8.T1.\n"
    )
    got = [(mark, n, what) for mark, n, what in places(code)]
    want = [
        ("date", 1, "2026-01-03"),
        ("commit-hash", 2, "03543ac"),
        ("history", 2, "corrected"),
        ("evidence-id", 4, "E-trn-053"),
        ("finding-id", 4, finding),
        ("hook-id", 4, "W30d"),
        ("question-id", 9, "Q-13"),
        ("case-number", 10, "T7"),
    ]
    if got != want:
        sys.exit(f"self-test failed:\n got {got}\nwant {want}")
    code = (
        "#[expect(clippy::too_many_lines)]\n"
        "fn a() {}\n"
        "#[expect(clippy::too_many_arguments, clippy::too_many_lines)]\n"
        "fn b() {}\n"
    )
    got = list(exceptions(code))
    want = [
        ("long-function", 1, "clippy::too_many_lines"),
        ("long-function", 3, "clippy::too_many_lines"),
        ("many-arguments", 3, "clippy::too_many_arguments"),
    ]
    if got != want:
        sys.exit(f"self-test failed:\n got {got}\nwant {want}")
    print("self-test passed")


def main():
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    found = {mark: [] for mark in LIMITS}
    for path in sorted(glob.glob(os.path.join(ROOT, "crates", "**", "*.rs"), recursive=True)):
        with open(path, encoding="utf-8") as f:
            text = f.read()
        for mark, n, what in [*places(text), *exceptions(text)]:
            found[mark].append(f"{os.path.relpath(path, ROOT)}:{n}: {what}")
    if len(sys.argv) == 3 and sys.argv[1] == "--list" and sys.argv[2] in LIMITS:
        print("\n".join(found[sys.argv[2]]))
        return
    if len(sys.argv) > 1:
        sys.exit(__doc__)
    worse = False
    for mark, limit in LIMITS.items():
        count = len(found[mark])
        note = ""
        if count > limit:
            worse = True
            note = f"  {count - limit} too many: see docs/STYLE.md and --list {mark}"
        elif count < limit:
            note = f"  lower its ceiling in LIMITS to {count}"
        print(f"{mark:14} {count:5} of {limit:5}{note}")
    if worse:
        sys.exit(1)


if __name__ == "__main__":
    main()
