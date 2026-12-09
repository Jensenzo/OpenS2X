# scripts

Each script says at its top what it does and how to call it. They fall into
four groups.

## Checks of the code (any machine, CI runs most of them)

| Script | What it checks |
|---|---|
| `style-check.py` | the comment marks and size exceptions `docs/STYLE.md` counts |
| `spec-coverage.py` | that every test and harness step names its spec rules |
| `api-boundary.py` | that the viewer uses the simulation's public API only |
| `public-check.py` | that nothing private is in the public copy |
| `test-report.py` | what a test run skipped for lack of the game's files |
| `golden.sh` | the golden state hashes, Linux and Windows builds |
| `fidelity-windows.sh` | the Windows build's traces against the Linux build's |
| `save-format.sh` | records the snapshot format after a change (`docs/snapshot.md`) |
| `soak-nightly.sh` | computer players on every map for 200 000 ticks |

## Runs on this PC's screen (Windows from WSL)

These start the Windows viewer and need a desktop nobody uses. Each goes
through the guards below.

| Script | What it runs |
|---|---|
| `play-test.sh` | the play harness (`crates/viewer/tests/play.rs`) |
| `golden-images.sh` | the golden pictures, compared pixel by pixel |
| `frame-bench.sh` | the frame-time benchmark on a late game |
| `long-play.sh` | thirty minutes of play from tick 0, every frame timed |
| `look-compare.sh` | the original's pictures beside ours |
| `view-map.sh` | a map in a native window |

The guards and their helpers, sourced or called by the runs above:
`run-desk.sh` (one guarded desktop run), `input-guard.sh`,
`recording-guard.sh`, `player-files-guard.sh`, `plain-game.sh`,
`windows-copy.sh`, `own-input.sh`, and the PowerShell readers
`idle-watch.ps1`, `desk-cpu.ps1`, `display-hold.ps1`, `pc-load.ps1`,
`licence-events.ps1`, `pointer-probe.ps1`.

## Releases

`release.sh` (`docs/maintaining.md`), `dist.sh`, `public-export.sh`,
`changelog.py`, `zip-readme.py`, `third-party-licenses.py`, `metrics.sh` and
`metrics.py`, `fidelity-chart.py`, `progress-log.py`, `install-local.sh`.

## Test data of our own

`make-test-figure.py`, `make-test-glb.py`, `make-test-objects.py` and
`make-test-trees.py` write the small models in `tests/models` from numbers;
`convert-films.sh` converts the player's own films (`docs/video.md`).
