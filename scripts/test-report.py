#!/usr/bin/env python3
"""What a test run tested (docs/test-coverage.md, "Skipped tests").

cargo's harness counts a test that returns early without the game's files
as passed. Such a test reports itself through `s2_assets::skip_test!`, which
appends `<binary>\t<test>\t<reason>` to the file named by `S2_SKIP_LOG`.
This script reads cargo's output and that file and prints the run's numbers
with the skipped tests taken out of the passed ones:

  scripts/test-report.py TEST_LOG SKIP_LOG [--summary FILE] [--refuse REASON]...
  scripts/test-report.py --self-test

--summary appends the report as Markdown to FILE (CI: $GITHUB_STEP_SUMMARY).
--refuse fails (exit 1) when a test was skipped for a reason containing
REASON: the weekly data job refuses "S2_GAME_DIR is not set".
"""

import os
import re
import sys
import tempfile
from collections import Counter

RESULT = re.compile(
    r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out"
)
ANSI = re.compile(r"\x1b\[[0-9;]*m")


def totals(log_text):
    passed = failed = ignored = 0
    for line in log_text.splitlines():
        m = RESULT.search(ANSI.sub("", line))
        if m:
            passed += int(m.group(1))
            failed += int(m.group(2))
            ignored += int(m.group(3))
    return passed, failed, ignored


def skips(skip_text):
    """The skipped tests, once each: {(binary, test): reason}."""
    found = {}
    for line in skip_text.splitlines():
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        binary, test, reason = parts
        found.setdefault((binary, test), reason)
    return found


def report(log_text, skip_text):
    passed, failed, ignored = totals(log_text)
    skipped = skips(skip_text)
    tested = passed - len(skipped)
    lines = [
        f"**Tests:** {tested} passed, {len(skipped)} skipped (passed without testing: "
        f"no game data, saves or program here), {failed} failed, {ignored} ignored",
        "",
    ]
    if skipped:
        lines.append("| Skipped because | Tests |")
        lines.append("|---|---|")
        for reason, n in sorted(Counter(skipped.values()).items(), key=lambda kv: (-kv[1], kv[0])):
            lines.append(f"| {reason} | {n} |")
        lines.append("")
    return "\n".join(lines), tested, len(skipped), skipped


def main(argv):
    if argv[1:] == ["--self-test"]:
        return self_test()
    args = argv[1:]
    summary = None
    refuse = []
    rest = []
    i = 0
    while i < len(args):
        if args[i] == "--summary":
            summary = args[i + 1]
            i += 2
        elif args[i] == "--refuse":
            refuse.append(args[i + 1])
            i += 2
        else:
            rest.append(args[i])
            i += 1
    if len(rest) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    log_text = (
        open(rest[0], encoding="utf-8", errors="replace").read() if os.path.exists(rest[0]) else ""
    )
    skip_text = open(rest[1], encoding="utf-8").read() if os.path.exists(rest[1]) else ""
    text, tested, n_skipped, skipped = report(log_text, skip_text)
    print(text)
    for (binary, test), reason in sorted(skipped.items()):
        print(f"skipped: {binary} {test}: {reason}")
    if os.environ.get("GITHUB_ACTIONS"):
        print(f"::notice title=Tests::{tested} passed, {n_skipped} skipped (see the job summary)")
    if summary:
        with open(summary, "a", encoding="utf-8") as f:
            f.write(text + "\n")
    refused = [k for k, r in skipped.items() if any(x in r for x in refuse)]
    if refused:
        print(f"{len(refused)} tests skipped for a reason this run refuses ({', '.join(refuse)})")
        return 1
    return 0


def self_test():
    log = "\n".join(
        [
            "     Running unittests src/lib.rs (target/debug/deps/s2_rules-0a1b)",
            "\x1b[32mtest result: ok\x1b[0m. 10 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 1.00s",
            "test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s",
            "test result: FAILED. 3 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.10s",
        ]
    )
    skip = "\n".join(
        [
            "start\tstarts_at_the_hq\tS2_GAME_DIR is not set",
            "start\tstarts_at_the_hq\tS2_GAME_DIR is not set",  # a helper called twice
            "real_game\tplays\tS2_GAME_DIR is not set",
            "savegame\treads\tS2_SAVES_DIR is not set",
            "a broken line",
        ]
    )
    assert totals(log) == (18, 1, 3), totals(log)
    text, tested, n, _ = report(log, skip)
    assert (tested, n) == (15, 3), (tested, n)
    assert "15 passed, 3 skipped" in text, text
    assert "| S2_GAME_DIR is not set | 2 |" in text, text
    with tempfile.TemporaryDirectory() as d:
        lp, sp = os.path.join(d, "log"), os.path.join(d, "skip")
        open(lp, "w").write(log)
        open(sp, "w").write(skip)
        assert main(["x", lp, sp]) == 0
        assert main(["x", lp, sp, "--refuse", "S2_GAME_DIR"]) == 1
        assert main(["x", lp, os.path.join(d, "none")]) == 0
    print("test-report.py: self-test passed")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
