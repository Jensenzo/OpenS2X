# Contributing to OpenS2X

Thank you for wanting to help. This page says what helps most, the one rule
everyone has to keep, how patches reach the program, and how to build and
test it.

## What helps most

1. **A bug report with steps and a save.** What you did, what happened, what
   you expected, and the version (the download's name, or the commit). A
   save from just before the problem helps most: OpenS2X's saves are in
   `Documents\S2\saves` (`.s2save`); zip it and drag it into the issue.
   [Report a bug](https://github.com/Jensenzo/OpenS2X/issues/new?template=bug.yml).
2. **A difference from the original**, with a screenshot of each program at
   the same place: OpenS2X's (F12 saves one, into a `screens` folder) and
   the original's. Say what differs and where (the map, or a save of either
   program). The aim is the
   original exactly, so even small differences in timing, colour or a
   window's layout count.
   [Report a difference](https://github.com/Jensenzo/OpenS2X/issues/new?template=differs.yml).
3. **A question** about playing, building or the code:
   [ask it](https://github.com/Jensenzo/OpenS2X/issues/new?template=question.yml).

Please search the open issues first, and keep one problem per issue.

## The clean-room rule

OpenS2X is written from specifications of the original's behaviour, in our
own words ([`specs/`](specs/)), never from its code. The same holds for
everything you send, in issues as in patches:

- **No decompiled or disassembled code** of the original, no pseudocode made
  from it, no addresses or names from inside its program.
- **No game files**: no maps, models, textures, sounds, texts or scripts from
  the game, and no files made from them. Screenshots of the original to show
  a difference are fine.
- **No code from GPL-licensed reimplementations** (Return to the Roots,
  OpenSettlers and others): OpenS2X is Apache-2.0 and may not take their
  code. Ideas are fine; say where they came from, and they are checked
  against the original before anything is built on them.

A rule that is missing or unclear in the specs becomes a question in
[`specs/OPEN_QUESTIONS.md`](specs/OPEN_QUESTIONS.md), not a guess in the code.

## Patches and pull requests

This repository is a **release mirror**: development happens in the
maintainer's working repository, and each release lands here as one commit.
So pull requests cannot be merged here, but they are welcome as a way to
send a patch. An accepted patch is applied in the working repository with
your name in the commit (as its author, or with a `Co-authored-by` line),
and it appears here with the next release. The pull request is then closed
with a note saying which release has it.

Before you send one:

- Keep it small and about one thing; say which spec rule it implements or
  which issue it fixes.
- Follow [`docs/STYLE.md`](docs/STYLE.md), the house style.
- Every rule the code implements names its spec id at the end of a comment
  that says what it does, and every test names the rules it checks
  (`// spec: TRN-ROAD-6.6`).
- The simulation (`crates/sim`) stays deterministic: no wall-clock time, no
  unseeded random numbers, no I/O. Floating point in the game state only as
  the original's single-precision values, stored as bits through
  `s2_sim::float::Bits` and touched only by `+ - * /`, comparisons,
  `trunc`/`floor`/`ceil`/`round`, `min`/`max`/`clamp` and casts (no `sin`,
  `sqrt`, `powf`, `exp`; docs/architecture.md, "Floating point in game
  logic").
- `cargo fmt`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace` pass.
- A change that should not alter the game leaves the golden state hashes and
  pictures as they are. One that does names the spec rule that makes them
  change ([`docs/test-coverage.md`](docs/test-coverage.md)).

## Where is what

Find the rule first, then the code. Every game rule has an id such as
`TRN-CARRY-2.4`, and the code that follows it names the id, so this finds both:

```bash
grep -rn "TRN-CARRY-2.4" specs crates
```

The id's first part is its spec. `sim/` and the like stand for `crates/sim/src/`.

| Rules | Spec | Mainly in |
|---|---|---|
| `ECO-PLACE` | `ECO-building-placement.md` | `sim/placement.rs` |
| `ECO-CAT` | `ECO-buildings-catalog.md` | `rules/sim_rules.rs` |
| `ECO-HQ` | `ECO-warehouse-construction.md` | `sim/construction.rs`, `sim/territory.rs` |
| `ECO-REQ`, `ECO-PROF` | `ECO-requests-dispatch.md`, `ECO-professions.md` | `sim/requests/`, `sim/settlers/` |
| `ECO-DIST` | `ECO-distribution.md` | `sim/distribution.rs` |
| `ECO-WORK`, `ECO-OUT` | `ECO-worker-cycle.md`, `ECO-outdoor-workers.md` | `sim/production/` |
| `ECO-PROD` | `ECO-production-chains.md` | `sim/workshop.rs` |
| `ECO-FOOD` | `ECO-food-mining.md` | `sim/production/`, `sim/hunting.rs` |
| `ECO-SPC` | `ECO-specialists.md` | `sim/specialists.rs` |
| `ECO-TIME` | `ECO-time-units.md` | `sim/float.rs`, `viewer/game/mod.rs` |
| `TRN-CARRY` | `TRN-carriers-transport.md` | `sim/transport/` |
| `TRN-ROAD` | `TRN-roads-flags.md` | `sim/roads.rs`, `sim/route.rs` |
| `TRN-MOVE`, `TRN-FREE` | `TRN-settler-movement.md`, `TRN-free-walk.md` | `sim/movement.rs`, `sim/settlers/` |
| `MIL-SOL`, `MIL-PROM`, `MIL-UPG` | `MIL-soldiers.md`, `MIL-coins-promotion.md`, `MIL-building-upgrade.md` | `sim/military.rs`, `sim/upgrade.rs` |
| `MIL-ATK`, `MIL-CON` | `MIL-attack-combat.md`, `MIL-conquest.md` | `sim/combat/`, `sim/conquest.rs` |
| `SHIP` | `SHIP-ships-expeditions.md` | `sim/navy/` |
| `TER`, `MAP-GRID` | `TER-territory.md`, `MAP-grid-geometry.md` | `sim/territory.rs`, `sim/grid.rs` |
| `SIM-START`, `SIM-RNG` | `SIM-game-start.md`, `SIM-RNG.md` | `sim/roads.rs`, `sim/transport/`, `sim/rng.rs` |
| `CAM` | `CAM-campaign-missions.md` | `sim/mission.rs`, `rules/mission.rs`, `viewer/menus/campaign/` |
| `LUA-PROP` | `LUA-properties-api.md` | `rules/script.rs`, `rules/model.rs` |
| `AI`, `AI-CON`, `AI-MIL`, `AI-MISC` | `AI-overview.md` and `AI-*.md` | `ai/player.rs`, `ai/needs.rs`, `ai/sites.rs`, `ai/roads.rs`, `ai/military.rs`, `ai/ships.rs` |
| `FMT`, `FMT-RC`, `FMT-S2M`, `FMT-SAV` | `FMT-*.md` | `assets/rc00.rs`, `assets/s2m/`, `assets/sav/`; a save taken into the game: `rules/saved/`, `sim/restore/` |
| `GFX-GR2`, `GFX-PAT` | `GFX-granny-format.md`, `GFX-terrain-patterns.md` | `assets/gr2/`, `assets/terrain_patterns.rs` |
| `GFX-ANIM`, `GFX-OBJ` | `GFX-animations.md`, `GFX-objects.md` | `viewer/animation/`, `viewer/world/`, `viewer/render/models3d/` |
| `GFX-VIEW`, `GFX-WATER` | `GFX-world-view.md`, `GFX-water.md` | `viewer/render/` |
| `UI-GAME` | `UI-ingame.md` | `viewer/ui/` |
| `UI-MENU`, `UI-SETUP`, `SET` | `UI-menus.md`, `UI-game-setup.md`, `SET-settings.md` | `viewer/menus/`, `assets/cfg.rs` |
| `SND` | `SND-sound-music.md` | `viewer/audio/` |
| `TRACE`, `TOOL` | `TOOL-trace.md`, `TOOL-capture.md` | `app/trace.rs`, `app/fidelity.rs` |

What else runs in a tick, and in which order: the top of `crates/sim/src/lib.rs`.
The viewer's directories: [`docs/architecture.md`](docs/architecture.md).
Our own save format is `sim/snap/` and `ai/save/` ([`docs/snapshot.md`](docs/snapshot.md),
"How a save is written"). What a project built on the engine can change is
`viewer/extend/` ([`docs/extending.md`](docs/extending.md)).

Many of the game's numbers are not in this repository: building costs,
production times and the like come from the install's property scripts, which
`rules/` runs at the start; `rules/sim_rules.rs` turns them into the
simulation's units. The numbers written in the code are those the specs give.

The specs use three kinds of number beside the rule ids. `T37` is a test case in
the spec's own table, so it is only unique together with the spec (`TRN-CARRY
T37`). `Q-256` is an open or answered question in `specs/OPEN_QUESTIONS.md`.
`E-trn-053` is a piece of evidence in the investigation's private records; it says
that the rule was seen, and cannot be looked up here.

### An example: how a carrier chooses his ware

1. **The rule.** The table leads to `specs/TRN-carriers-transport.md`.
   TRN-CARRY-2.4 says that the ready ware with the smallest priority number wins,
   and the one listed first among equals. TRN-CARRY-2.5 chooses between the road's
   two ends.
2. **The code.** `grep -rn "TRN-CARRY-2.4" crates/sim/src` finds `best_ware` in
   `transport/flags.rs` and `choose_work` for 2.5 in `transport/carrier.rs`.
3. **The test.** The same search finds `first_listed_wins_among_equals` in
   `transport/tests.rs`. Change it first, or add one beside it with a tag
   (`// spec: TRN-CARRY-2.4`), and see it fail. Then change `best_ware`.
   `cargo test -p s2-sim transport` runs the module's tests.
4. **The whole game.** `scripts/golden.sh` now reports other state hashes, since
   every game with a busy flag plays on differently. If the rule was meant to
   change, `scripts/golden.sh --bless` writes them again, and the commit names the
   rule. If it was not, the change is wrong.
   [`docs/test-coverage.md`](docs/test-coverage.md) has the rest of the checks.

A rule that should differ from the original's belongs in a project built on
OpenS2X, through [`docs/extending.md`](docs/extending.md), not in this code.

## Building and testing

The [README's "Build from source"](README.md#build-from-source) has the
prerequisites and commands. In short:

```bash
cargo test --workspace                 # tests that need the game skip without S2_GAME_DIR
export S2_GAME_DIR=/path/to/your/game  # the folder that contains data/
cargo test --workspace                 # now with the game's files
python3 scripts/spec-coverage.py --check
python3 scripts/style-check.py
python3 scripts/public-check.py .
```

The tests that compare with recordings of the original need those recordings,
which are not published; they skip with a line saying so. Where to find each
kind of document: [`docs/index.md`](docs/index.md). The architecture and its
rules: [`docs/architecture.md`](docs/architecture.md).

## Conduct

Be kind and stay on the subject: [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md).
A security problem goes to a private report, not an issue:
[`SECURITY.md`](SECURITY.md).
