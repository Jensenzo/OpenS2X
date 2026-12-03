#!/usr/bin/env python3
"""The changelog for people outside (docs/releasing.md, "The changelog").

CHANGELOG.md is written by hand, one short section per release, newest
first: a heading `## OpenS2X X.Y.Z (YYYY-MM-DD)`, then any of the
subsections "What is new", "Fixed" and "For projects built on OpenS2X:
breaking changes". The release notes on GitHub are the release's section
with a two-line preface.

  scripts/changelog.py --check X.Y.Z [--file F]   exit 1 unless the changelog
                                                  has the release's section
  scripts/changelog.py --notes X.Y.Z [--file F]   print the release notes

--check also wants every breaking change of the release (docs/breaking.txt,
--breaking F) in the section's "breaking changes" part: the first two names
in backticks of each line must be named there. `--check unreleased X.Y.Z`
checks the section "Unreleased" against the next version's lines.
"""

import argparse
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")

PREFACE = (
    "OpenS2X is an open-source engine for *The Settlers II: 10th Anniversary*, written from "
    "scratch in Rust. It is not affiliated with Ubisoft. It needs your own, legally obtained "
    "copy of the game (sold on GOG; tested with build 11757) and contains no files from it.\n"
    "\n"
    "**To play on Windows:** download `OpenS2X-{version}-windows-x64.zip`, unzip it, run "
    "`OpenS2X.exe` and choose the folder of your game that contains `data`. See the "
    "[README](https://github.com/Jensenzo/OpenS2X#readme) and `PLAYING.md` in the archive."
)


def section(text, version):
    """The body of the release's section (without its heading), or None."""
    heading = re.compile(r"^## OpenS2X " + re.escape(version) + r" \(\d{4}-\d\d-\d\d\)\s*$", re.M)
    m = heading.search(text)
    if not m:
        return None
    rest = text[m.end():]
    nxt = re.search(r"^## ", rest, re.M)
    body = rest[: nxt.start()] if nxt else rest
    return body.strip("\n")


def breaking(path, version):
    """The lines of docs/breaking.txt for the version, without it; a line
    "none: ..." says there is no breaking change."""
    lines = []
    for line in open(path, encoding="utf-8"):
        v, sep, what = line.partition(" | ")
        if sep and v.strip() == version and not what.startswith("none:"):
            lines.append(what.strip())
    return lines


def unnamed(body, lines):
    """Those of `lines` the section's breaking part does not name."""
    m = re.search(r"^### For projects built on OpenS2X: breaking changes\s*$", body, re.M)
    part = body[m.end():].split("\n### ")[0] if m else ""
    missing = []
    for line in lines:
        names = []
        for code in re.findall(r"`([^`]+)`", line):
            name = re.split(r"::|\.", re.match(r"[\w:.]*", code).group())[-1]
            if name and name not in names:
                names.append(name)
        if not names or not all(re.search(rf"\b{re.escape(n)}\b", part) for n in names[:2]):
            missing.append(line)
    return missing


def main():
    ap = argparse.ArgumentParser()
    group = ap.add_mutually_exclusive_group(required=True)
    group.add_argument("--check", metavar="X.Y.Z", nargs="+")
    group.add_argument("--notes", metavar="X.Y.Z")
    ap.add_argument("--file", default=os.path.join(ROOT, "CHANGELOG.md"))
    ap.add_argument("--breaking", default=os.path.join(ROOT, "docs", "breaking.txt"))
    a = ap.parse_args()
    version = a.check[-1] if a.check else a.notes
    text = open(a.file, encoding="utf-8").read()
    if a.check and a.check[0] == "unreleased":
        m = re.search(r"^## Unreleased\s*$(.*?)(?=^## )", text, re.M | re.S)
        body = m and m.group(1)
    else:
        body = section(text, version)
    if not body:
        print(f"{a.file} has no section '## OpenS2X {version} (YYYY-MM-DD)': write it first",
              file=sys.stderr)
        return 1
    if a.check:
        missing = unnamed(body, breaking(a.breaking, version))
        for line in missing:
            print(f"{a.file}: the breaking changes of {version} do not name: {line[:160]}",
                  file=sys.stderr)
        if missing:
            return 1
    if a.notes:
        print(PREFACE.format(version=version))
        print()
        print(body)
    return 0


if __name__ == "__main__":
    sys.exit(main())
