# Architecture

## Goals

1. A clean, modifiable codebase that plays like The Settlers II: 10th Anniversary.
2. Game rules isolated in one deterministic crate, so they can be tested, tuned and
   replayed without graphics.
3. Original assets loaded at runtime from the player's own install. Nothing
   copyrighted ships in this repo.

## Two-workspace workflow

| Side | Location | Has access to | Produces |
|---|---|---|---|
| Investigation | a private workspace of its own | the original game: its program and its data | `specs/*.md` in this repo: the rules in plain words, each with the evidence id it rests on |
| Implementation | this repository | specs only | code and tests |

The investigation's raw evidence stays in its own workspace, filed under the
evidence ids the specs cite (`E-mil-002`), and is never committed here.

## Crates and their dependencies

```
   s2-app (bin)            s2-viewer (bin + lib, Bevy 0.20)
      |  \                     /   |
      |   +------> s2-ai <----+    |
      |             |  \           |
      +-----> s2-rules  \          |
      |          |   \   \         |
      +-----> s2-assets \ \        |
      |          |       v v       v
      +--------> s2-sim <----------+
```

Every arrow is a path dependency in a `Cargo.toml`, and nothing points upward.
`s2-ai` depends on `s2-sim`, `s2-rules` and `s2-assets`, the two programs on all
four. `s2-sim` has no dependencies at all. Third-party code and its licences are
in `docs/dependencies.md`.

| Crate | Job | Where to start reading |
|---|---|---|
| `s2-sim` | all game state and rules, the fixed tick, the commands | `src/lib.rs`: which module does what, the order of a tick |
| `s2-assets` | the original's file formats, one module each, with a `load` or `parse` and plain data as the result | `src/lib.rs`, then `s2m/` (maps), `sav/` (saves), `gr2/` (models) |
| `s2-rules` | runs the property scripts in Lua 5.1 into a `RuleSet`, makes the simulation's `Rules` and a new or restored world from it, runs mission scripts | `src/lib.rs`, `src/script.rs`, `src/sim_rules.rs`, `src/setup.rs`, `src/saved/` (the original's saves) |
| `s2-ai` | the computer players: they read the world and return commands | `src/lib.rs` (`AiSystem`), `src/player.rs` |
| `s2-app` | the headless tool: games, state hashes, soak, traces, fidelity | `src/main.rs` |
| `s2-viewer` | the game and the map viewer: 2D and 3D view, menus, interface, sound, films, play harness | `src/lib.rs`, then the table below |

Which rule is in which module: `CONTRIBUTING.md`, "Where is what".

## Who may change what

- The world changes only through `Command`s, at a tick boundary, and through the
  computer players' commands at the end of a tick (`World::step_then`, AI-2.7).
- The computer players read the world. They draw from its generator and take
  object numbers, and change nothing else.
- The viewer reads the world through the view model (`s2_sim::view`) and the
  records the specs describe (`docs/api.md`). It may not name the simulation's
  state machines; `scripts/api-boundary.py` checks that on CI. The exceptions are
  the debug hooks, in the debug mode and the tools only.
- A project built on the program uses the extension points (`docs/extending.md`).

## Determinism

The same map, players, seed and commands give the same state on every run and
every machine.

### What keeps it so

- **No graphics, files or clock in the simulation.** `s2-sim` has no dependencies.
  `crates/sim/clippy.toml` and `crates/ai/clippy.toml` refuse hash maps and sets,
  `Instant`, `SystemTime` and `thread::spawn`. The one exception is `s2_ai::run`
  and the fixture's name table: names for a report, and the time it took, which no
  decision reads.
- **Ordered collections.** State is in `Vec`s and `BTreeMap`s. `sort_unstable` is
  used only where no two elements can tie and still differ.
- **One thread.** The simulation, the rules and the computer players run on one.
  The viewer runs on Bevy's multi-threaded executor, but the systems that step the
  world or submit commands are in one chained set, so their order within a frame
  is fixed.
- **Ticks, not time.** `advance_world` decides from the frame time how many ticks
  run in a frame. The tick a click lands in depends on that; what a tick does
  does not.
- **One toolchain.** `rust-toolchain.toml` pins it, since `state_hash` hashes the
  `Debug` text of the world. Renaming a field, variant or type of the state
  therefore changes the golden hashes.

### Floating point in game logic

- `s2-sim` keeps `f32` values wherever the specs give the original's
  single-precision arithmetic (ECO-TIME-5.1), among them every walker's step
  progress (TRN-MOVE-2), the game clock, site levelling, the distribution weights
  (ECO-DIST) and the attack fractions (MIL-ATK). They are stored as `u32` bits, so
  `state_hash` hashes bits, and only `+ - * /`, comparisons, `trunc`, `floor`,
  `ceil`, `round`, `min`, `max`, `clamp` and `as` casts touch them.
- Every store goes through `s2_sim::float::Bits::bits`, which gives every NaN the
  same bits: a NaN's sign and payload differ between processors, and a rule value
  of 0 can make one. `crates/sim/clippy.toml` refuses `f32::to_bits`.
- Rust never contracts these operations into fused multiply-adds and uses SSE on
  x86-64, so they give the same bits on every IEEE-754 target. No transcendental
  function (`sin`, `powf`, `exp` and the like) is used in `s2-sim`.
- `s2-ai` scores sites and targets in `f32` with the same basic operations, and
  breaks ties by the field.
- `s2-rules` turns the scripts' Lua numbers (`f64`) into the simulation's values
  once, when it loads them.

### Determinism checks

- `s2-app hash MAP TICKS [--seed S] [--every N]` prints, every N ticks, the
  world's full hash, the computer players' (`AiSystem::state_hash`) and the
  world's per part (`World::state_hashes`: rng, settlers, wares, buildings, flags,
  roads, players, land), so a difference shows its tick and its part.
- `tests/golden/hash/*.txt` holds such lines for three maps of the install and
  four synthetic games that need no install (`s2_ai::fixture`).
  `crates/app/tests/golden.rs` makes them again, and `scripts/golden.sh` compares
  the Windows build with the Linux one. `docs/test-coverage.md` says which runs
  where and how an intended change is accepted.
- `s2-app fidelity` compares whole games with recordings of the original
  (`docs/fidelity.md`).
- `s2-app replay` plays a game again from its replay file, and a snapshot
  continues hash for hash from any tick (`docs/snapshot.md`).

## The viewer

`crates/viewer/src`, one directory per job:

| Directory | Job | Main parts |
|---|---|---|
| `app/` | the program: command-line options and usage, the Bevy app with its plugins and system order, the game folder | `mod.rs` (`run`, the start's steps), `options.rs`, `systems.rs` (the systems' order) |
| `game/` | the running game: the viewer's state, the game clock and the step of the world with its computer players, loading a map or save | `mod.rs`, `load.rs`, `names.rs` |
| `input/` | the 2D view's hover and camera keys, the 2D/3D switch, the debug mode's keyboard editing | `mod.rs`, `edit.rs` |
| `render/` | drawing: the 3D view (`view3d/`: materials, scene build, camera and picking, overlays, objects, movers, building animations), terrain, models (`models3d/`), textures, colours, world geometry (`world3d/`), the 2D map view (`scene.rs`, `view2d.rs`, `terrain.rs`), the ship window's view, shaders | |
| `world/` | scene building: what the 3D view draws from the simulation (`scene3d/`: objects, movers, streets), decorations, roads, ware stacks, carried items, ships | |
| `animation/` | clips, poses and skinning, which clip a settler plays, object animations | |
| `ui/` | the in-game interface (`game/`: context dialogs, building windows, global dialogs, HUD), widgets, drawing of the UI, the debug panels (`economy.rs`, `military.rs`, `info.rs`) | |
| `menus/` | main menu and setup pages (`menu/`), campaign and tutorial (`campaign/`: book, end screens, tutorial), the settings file | |
| `extend/` | the extension points a project built on the program uses (`docs/extending.md`) | `mod.rs` (`Extensions`) |
| `audio/` | sound playback and sound definitions | |
| `films/` | the films and subtitles | |
| `tools/` | the play harness (`play/`, its scripts in `play/scripts/`), colour probe, model view, screenshots and `--compare`, the `--scene` set-ups | |

The viewer is one crate. Splitting it would make the state its parts share
(`Viewer`, the model library, the interface's state) a public API between them;
the directories already separate the jobs without that cost.

## Known weak spots

- Some functions are far over the size `docs/STYLE.md` sets, among them the
  carrier's and the settlers' state machines. They carry
  `#[expect(clippy::too_many_lines)]`.
- Every state type has public fields, for `s2-ai` and the rules crate. Any caller
  can break what the rules keep true, and a change inside `s2-sim` reaches the
  computer players.
- `Command::DebugSupplySite` and the `debug_` functions are beside the real
  commands. They are named clearly, but a network layer would have to filter them.
- The state hash covers the rules as well as the state and is slow for use in
  every tick.
- Tests that need the original's rules or maps skip without `S2_GAME_DIR`
  (`docs/test-coverage.md`, "Skipped tests").
