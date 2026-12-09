# The house style

How code in this repository is written. New code follows this page. Older code
is brought up to it when it is touched, or in a commit of its own that changes
nothing else. Where this page is silent, the
[Rust API guidelines](https://rust-lang.github.io/api-guidelines/) decide.

## Comments

A comment says why the code is as it is, where the code cannot say it itself. It
is written in whole sentences and describes the rule as it is now. The sentence
comes first and the rule it follows comes last:

```rust
// Strictly smaller: among wares of equal priority the one listed first at the
// flag wins (TRN-CARRY-2.4).
```

Say who "he" and what "it" is. A reader should not need the spec open to
follow the sentence, only to check it.

Never in a comment: a date, "corrected" or "answered", a commit hash, an evidence
id (`E-trn-053`), or the number of a play-test finding, a hook, a task or a step
of some plan. Git keeps the history and the specs keep the evidence. A question
number (`Q-256`) stands only in the comment of a stand-in, with the word
"stand-in" beside it (`docs/stand-ins.md`).

`scripts/style-check.py` counts these marks and CI refuses more of them than
there are today. After removing some, lower the ceiling in the script.

## Naming a rule

Game behaviour comes from `specs/` and nowhere else. `docs/fidelity.md` says how
close the program is to the original; it is never the source of a rule.

- A rule is cited in one form, whole: `TRN-CARRY-2.4`. Not `2.4` alone and not
  `CARRY-2.4`.
- A test case of a spec is cited with its spec: `TRN-CARRY T37`. In program code
  only where no numbered rule says the same. Within one line the spec is named
  once: `TRN-CARRY T37, T38` and `TRN-CARRY-2.4 (T37)`. `scripts/style-check.py`
  counts a case number with no spec before it in its line.
- Every test names what it checks in its tag, `// spec: TRN-CARRY-2.4`, or says
  `// spec: none (what it checks)` (`scripts/spec-coverage.py`).

## Documentation

Every public item has a doc comment. Its first line says in one sentence what the
item is, with no rule id in front. The rule follows in brackets at the end.

Measured examples and object numbers belong in the test or the spec. A doc comment
of more than about eight lines is a design note: move it to the module's doc or to
`docs/`. Every module begins with a `//!` doc that says what it owns.

Links to other items must resolve (`cargo doc --workspace --no-deps`, on CI).
Write a private item as plain code, not as a link.

## Names

- A name says what the thing is or does: `best_ware`, `road_length`.
- A test is named for the behaviour it checks, such as
  `first_listed_wins_among_equals`. The case number is in the
  `// spec:` tag.
- No bare number where the thing has a name: a direction, a button, a job's state
  in a save.
- Do not rename a field, variant or type that is part of the game state. The
  state hashes are made from the names, and `tests/saves/format.txt` records the
  module each state type is in. Improve the doc comment instead.

## Size and layout

- A function has up to about 60 lines; 100 is the limit. A file has up to about
  1,000 lines without its tests.
- A state machine is a short `match` that calls one function per state.
- A module that outgrows its file becomes a directory: `thing/mod.rs` holds the
  types and the entry points, files beside it are named for their part, and the
  tests are in `thing/tests.rs`.
- Imports are at the top of the file. A path in the code is at most
  `module::item`. `use super::*` is for test modules.
- A `static` holds only what is set once at the start, and its doc says who sets
  it. Game state is never in one.

## Lints and formatting

`cargo fmt` with `rustfmt.toml`, and
`cargo clippy --workspace --all-targets -- -D warnings`. The settings are in
`Cargo.toml` (`[workspace.lints]`) and, for what the simulation and the computer
players must not use, in their `clippy.toml`.

A function that has to break a limit carries `#[expect(clippy::too_many_lines)]`
or the like, never `allow`: an `expect` becomes an error once it is no longer
needed. Do not add one to new code to get it past the check.
`scripts/style-check.py` counts the `too_many_lines` and `too_many_arguments`
exceptions, and their number may only go down.

## Commits

One kind of change per commit. Moving code and changing code are separate. The
message says in plain sentences what changed and why. A commit that changes a
golden file names the spec rule behind it (`docs/test-coverage.md`).
