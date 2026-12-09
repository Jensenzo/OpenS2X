//! Damaged maps started as a game: reading the map, setting up its players,
//! making the world and playing its computer players may refuse the map,
//! but never panic or hang. The decoders' fuzzer (`crates/assets/tests/fuzz.rs`)
//! stops at the map's structure; this one goes on with every map that still
//! reads into the game itself, which is where damaged values (a terrain
//! pattern, a start position, a resource or an object out of range) are
//! used.
//!
//! Each seed is a map file of the install, unwrapped, plus our own test map
//! (`tests/fixtures/content-test`). The damage is mostly in place (bits
//! flipped, values set to edges), so most copies still read and reach the
//! game. Needs the install's rules (`S2_GAME_DIR`), in release mode:
//! `cargo test --release -p s2-ai --test map_fuzz -- --ignored --nocapture`
//! (`FUZZ_ROUNDS`, default 30 copies per map; `FUZZ_SECONDS` goes round the
//! maps until that time is up). A panic's input is written to
//! `target/fuzz-failures/`; an input that runs longer than a minute is a
//! hang, written out, and ends the run (`s2_assets::fuzzing`).

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use s2_assets::fuzzing::{failures_dir, Budget, Watchdog};
use s2_assets::{rc00, s2m, GameDir, GameDirError};

/// xorshift64*: the fuzzer's own seeded random numbers.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// One damaged copy: one to sixteen damages, nearly all in place so the
/// copy still reads.
fn mutate(seed: &[u8], rng: &mut Rng) -> Vec<u8> {
    let mut d = seed.to_vec();
    for _ in 0..1 + rng.below(16) {
        let at = rng.below(d.len());
        match rng.below(10) {
            0..=2 => d[at] ^= 1 << rng.below(8),
            3 | 4 => d[at] = [0, 1, 0x7f, 0x80, 0xfe, 0xff][rng.below(6)],
            5 | 6 if d.len() - at > 4 => {
                let v: u32 =
                    [u32::MAX, 0x7fff_ffff, 0x8000_0000, 0, 255, 256, 0x0001_0000][rng.below(7)];
                d[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
            // A stretch of a layer copied elsewhere: values that make sense
            // in one place, not in another.
            7 if d.len() > 512 => {
                let from = rng.below(d.len() - 256);
                let to = rng.below(d.len() - 256);
                let piece = d[from..from + 256].to_vec();
                d[to..to + 256].copy_from_slice(&piece);
            }
            8 => d.truncate(at.max(d.len() * 9 / 10)),
            _ => d[at] = rng.next() as u8,
        }
    }
    d
}

/// The place of the last panic caught.
static LAST_PANIC: Mutex<String> = Mutex::new(String::new());

/// The seed maps: the install's free game maps and our test map, unwrapped.
fn seeds(dir: &GameDir) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<PathBuf> = Vec::new();
    let free = dir.root().join("data/maps/freeGameMaps");
    if let Ok(entries) = std::fs::read_dir(&free) {
        files.extend(
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("s2m"))),
        );
    }
    files.sort();
    files.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/content-test/data/maps/own/Test_Meadow.s2m"),
    );
    files
        .iter()
        .filter_map(|p| {
            let data = std::fs::read(p).ok()?;
            let shown = p.display().to_string();
            let plain = if rc00::is_wrapped(&data) {
                rc00::decode(&shown, &data).ok()?
            } else {
                data
            };
            let name = p.file_stem()?.to_string_lossy().into_owned();
            Some((name, plain))
        })
        .collect()
}

/// A damaged map as a fixture: the install's maps are not ours to commit,
/// so a failing input is kept as the seed's name, its length and the bytes
/// that differ from the seed (the damage only changes bytes in place or cuts
/// the end). Lines: `seed NAME`, `length N`, then `OFFSET HEX` per changed
/// byte.
fn patch_of(name: &str, seed: &[u8], input: &[u8]) -> String {
    let mut text = format!("seed {name}\nlength {}\n", input.len());
    for (i, (a, b)) in seed.iter().zip(input).enumerate() {
        if a != b {
            text += &format!("{i} {b:02x}\n");
        }
    }
    text
}

/// The input a [`patch_of`] text describes, from its seed.
fn apply(patch: &str, seeds: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut lines = patch.lines();
    let name = lines
        .next()
        .and_then(|l| l.strip_prefix("seed "))
        .ok_or("no seed line")?;
    let length: usize = lines
        .next()
        .and_then(|l| l.strip_prefix("length "))
        .and_then(|n| n.parse().ok())
        .ok_or("no length line")?;
    let (_, seed) = seeds
        .iter()
        .find(|(n, _)| n == name)
        .ok_or(format!("no seed map {name}"))?;
    let mut d = seed.clone();
    d.truncate(length);
    for line in lines {
        let (at, byte) = line.split_once(' ').ok_or(format!("bad line {line}"))?;
        let at: usize = at.parse().map_err(|_| format!("bad offset {line}"))?;
        let byte = u8::from_str_radix(byte, 16).map_err(|_| format!("bad byte {line}"))?;
        *d.get_mut(at)
            .ok_or(format!("offset past the end: {line}"))? = byte;
    }
    Ok(d)
}

/// The folder of the damaged maps that once failed.
fn regressions_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fuzz/maps")
}

/// What became of one damaged map.
enum Outcome {
    Refused,
    Played,
}

/// Read the map, set up its game, make the world, give every player a
/// computer player and play 30 ticks.
fn start(data: &[u8], rules: &s2_rules::RuleSet, sim: &s2_sim::Rules) -> Outcome {
    let Ok(map) = s2m::parse(data) else {
        return Outcome::Refused;
    };
    let setup = s2_rules::game_setup(&map, rules, 1);
    let mut world = s2_sim::World::new_game(1, map.terrain(), sim.clone(), &setup);
    let mut ai = s2_ai::AiSystem::new(s2_ai::AiConfig::new(rules, sim), &world);
    let slots = s2_ai::every_player(&world);
    ai.activate_all(&mut world, &slots);
    for _ in 0..30 {
        ai.step(&mut world);
    }
    Outcome::Played
}

// spec: none (a damaged map is refused or plays, never a panic or a hang)
#[test]
#[ignore = "the long run on the install's maps, in release mode"]
fn a_damaged_map_is_refused_or_plays_never_panics() {
    let dir = match GameDir::from_env() {
        Ok(dir) => dir,
        Err(GameDirError::NotSet) => {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let (rules, _) = s2_rules::load(&dir).expect("the install's rules");
    let sim = rules.sim_rules().expect("the simulation's rules");
    let seeds = seeds(&dir);
    assert!(seeds.len() > 5, "the install's maps");
    let budget = Budget::from_env(30);
    let rounds = if budget.timed() { 30 } else { budget.rounds };
    let dog = Watchdog::start(std::time::Duration::from_secs(60));
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|l| l.to_string()).unwrap_or_default();
        *LAST_PANIC.lock().unwrap() = format!("{place}: {info}");
    }));
    let mut rng = Rng(0x0a11_5eed);
    let (mut played, mut refused, mut pass) = (0u64, 0u64, 0u64);
    let mut failures = Vec::new();
    'passes: loop {
        for (name, seed) in &seeds {
            for round in 0..rounds {
                if budget.over() {
                    break 'passes;
                }
                let input = mutate(seed, &mut rng);
                let label = format!("{name}-pass{pass}-round{round}");
                dog.feed(&label, &input);
                match catch_unwind(AssertUnwindSafe(|| start(&input, &rules, &sim))) {
                    Ok(Outcome::Played) => played += 1,
                    Ok(Outcome::Refused) => refused += 1,
                    Err(_) => {
                        let out = failures_dir();
                        let _ = std::fs::create_dir_all(&out);
                        let file = out.join(format!("{label}.txt"));
                        let _ = std::fs::write(&file, patch_of(name, seed, &input));
                        failures.push(format!(
                            "{label}: {} ({})",
                            LAST_PANIC.lock().unwrap(),
                            file.display()
                        ));
                    }
                }
            }
        }
        pass += 1;
        if !budget.timed() || failures.len() >= 10 {
            break;
        }
    }
    let _ = std::panic::take_hook();
    eprintln!(
        "{} maps, {pass} passes: {played} damaged maps played 30 ticks, {refused} refused",
        seeds.len()
    );
    assert!(failures.is_empty(), "panics:\n{}", failures.join("\n"));
    assert!(played > 0, "some damaged maps still start");
}

// Every damaged map that once panicked or hung (`tests/fixtures/fuzz/maps`)
// is refused or plays.
// spec: none (a damaged map is refused or plays, never a panic or a hang)
#[test]
fn damaged_maps_that_once_failed_are_refused_or_play() {
    let dir = match GameDir::from_env() {
        Ok(dir) => dir,
        Err(GameDirError::NotSet) => {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let (rules, _) = s2_rules::load(&dir).expect("the install's rules");
    let sim = rules.sim_rules().expect("the simulation's rules");
    let seeds = seeds(&dir);
    let mut files: Vec<PathBuf> = std::fs::read_dir(regressions_dir())
        .expect("tests/fixtures/fuzz/maps")
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    assert!(!files.is_empty());
    let dog = Watchdog::start(std::time::Duration::from_secs(60));
    for file in files {
        let patch = std::fs::read_to_string(&file).expect("the patch");
        let input = apply(&patch, &seeds).expect("the patch applies");
        dog.feed(&file.display().to_string(), &input);
        start(&input, &rules, &sim);
    }
}

// spec: none (a tool: one failing input of the run above, step by step)
#[test]
#[ignore = "a tool: FUZZ_INPUT names a map the fuzzer wrote, FUZZ_SEED its seed map"]
fn one_damaged_map() {
    let Some(file) = std::env::var_os("FUZZ_INPUT") else {
        s2_assets::skip_test!("a tool: FUZZ_INPUT names no input");
        return;
    };
    let dir = GameDir::from_env().expect("the install (S2_GAME_DIR)");
    let (rules, _) = s2_rules::load(&dir).expect("the install's rules");
    let sim = rules.sim_rules().expect("the simulation's rules");
    let seeds = seeds(&dir);
    let raw = std::fs::read(&file).expect("the input");
    let data = match std::str::from_utf8(&raw) {
        Ok(patch) if patch.starts_with("seed ") => apply(patch, &seeds).expect("the patch"),
        _ => raw,
    };
    // With FUZZ_SEED, the patch that makes this input from that seed map.
    if let Ok(name) = std::env::var("FUZZ_SEED") {
        let (_, seed) = seeds.iter().find(|(n, _)| *n == name).expect("the seed");
        print!("{}", patch_of(&name, seed, &data));
        return;
    }
    let map = s2m::parse(&data).expect("the map reads");
    eprintln!("read: {} x {}", map.info.width, map.info.height);
    let setup = s2_rules::game_setup(&map, &rules, 1);
    eprintln!("set up: {} players", setup.players.len());
    let mut world = s2_sim::World::new_game(1, map.terrain(), sim.clone(), &setup);
    eprintln!("world made");
    let mut ai = s2_ai::AiSystem::new(s2_ai::AiConfig::new(&rules, &sim), &world);
    let slots = s2_ai::every_player(&world);
    ai.activate_all(&mut world, &slots);
    eprintln!("computer players on");
    for t in 0..30 {
        ai.step(&mut world);
        eprintln!("tick {t}");
    }
}
