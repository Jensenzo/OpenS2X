//! Our own saves on damaged input (`docs/snapshot.md`, "The checks"): a
//! save that is damaged on the disk or made by hand is refused with a
//! reason, or, when it still decodes and hangs together, plays 50 ticks of
//! its computer players. Never a panic. A seeded mutation fuzzer beside the
//! decoders' one (`crates/assets/tests/fuzz.rs`): every fixture of
//! `tests/saves` (each supported format) is damaged many times over and
//! loaded with `s2_ai::save::read_as` inside `catch_unwind` (from save
//! format 3 with its checksum made to fit again, as a hand-made save's
//! would be).
//!
//! `cargo test -p s2-ai --test save_fuzz` runs a few rounds per fixture (also
//! on CI); `FUZZ_ROUNDS=2000 cargo test --release -p s2-ai --test save_fuzz`
//! runs more, and `FUZZ_SECONDS=900` goes round the fixtures for 15 minutes.
//! An input that runs longer than a minute is a hang: it is written out and
//! the run ends (`s2_assets::fuzzing`). A failure names the place of the panic and writes the input
//! that caused it to `target/fuzz-failures/`.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use s2_ai::save::{read_as, read_header, EXTENSION};
use s2_sim::snap::Reader;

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

/// One damaged copy of `seed`, its header (the first `keep` bytes) left
/// whole so the game itself is read: one to four damages of random kinds.
fn mutate(seed: &[u8], keep: usize, rng: &mut Rng) -> Vec<u8> {
    let mut d = seed.to_vec();
    for _ in 0..1 + rng.below(4) {
        let at = keep + rng.below(d.len() - keep);
        match rng.below(8) {
            0 => d[at] ^= 1 << rng.below(8),
            1 => d[at] = [0, 1, 0x7f, 0x80, 0xff][rng.below(5)],
            // A varint's run made long or ended early.
            2 => d[at] |= 0x80,
            3 => d[at] &= 0x7f,
            4 if d.len() - at > 4 => {
                let v: u32 = [u32::MAX, 0x7fff_ffff, 0x8000_0000, 0, 0x0010_0000][rng.below(5)];
                d[at..at + 4].copy_from_slice(&v.to_le_bytes());
            }
            5 => {
                let end = (at + 1 + rng.below(8)).min(d.len());
                d.drain(at..end);
            }
            6 => {
                let n = 1 + rng.below(8);
                d.splice(at..at, std::iter::repeat_n(rng.next() as u8, n));
            }
            _ => d[at] = rng.next() as u8,
        }
    }
    d
}

/// The place of the last panic caught.
static LAST_PANIC: Mutex<String> = Mutex::new(String::new());

fn fixtures() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/saves");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("tests/saves")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == EXTENSION))
        .collect();
    files.sort();
    files
}

// spec: none (our own save format, docs/snapshot.md "The checks": a damaged save is refused or plays on, never a panic)
#[test]
fn a_damaged_save_is_refused_or_plays_never_panics() {
    // FUZZ_SECONDS goes round the fixtures until the time is up.
    let budget = s2_assets::fuzzing::Budget::from_env(40);
    let rounds = if budget.timed() { 40 } else { budget.rounds };
    let dog = s2_assets::fuzzing::Watchdog::start(std::time::Duration::from_secs(60));
    let files = fixtures();
    assert!(files.len() > 30, "the fixtures of every format");
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|l| l.to_string()).unwrap_or_default();
        *LAST_PANIC.lock().unwrap() = format!("{place}: {info}");
    }));
    let mut failures = Vec::new();
    let (mut played, mut refused) = (0, 0);
    let mut pass = 0u64;
    'passes: loop {
        for (n, path) in files.iter().enumerate() {
            let bytes = std::fs::read(path).expect("the fixture");
            let mut r = Reader::new(&bytes);
            let header = read_header(&mut r).expect("its header");
            // The world's own magic: everything before it is the save's header.
            let keep = bytes
                .windows(8)
                .position(|w| w == b"s2-snap\0")
                .expect("the world");
            let name = header.map.strip_prefix("fixture:").expect("a fixture");
            let config = s2_ai::fixture::named(name, 1)
                .expect("the fixture's game")
                .1;
            let mut rng = Rng(0x5eed_0000 + n as u64 + (pass << 32));
            // From save format 3 the file ends with its checksum: damaged and
            // given a checksum that fits again (as a hand-made save would be),
            // so the game's own checks are what refuses it.
            let checked = bytes[8] >= 3;
            let body = if checked {
                &bytes[..bytes.len() - 4]
            } else {
                &bytes[..]
            };
            for round in 0..rounds {
                if budget.over() {
                    break 'passes;
                }
                let mut damaged = mutate(body, keep, &mut rng);
                if checked {
                    let sum = s2_ai::save::crc32(&damaged);
                    damaged.extend_from_slice(&sum.to_le_bytes());
                }
                let stem = path.file_stem().unwrap().to_string_lossy();
                dog.feed(&format!("{stem}-pass{pass}-round{round}"), &damaged);
                let result = catch_unwind(AssertUnwindSafe(|| {
                    let new_ai = |w: &s2_sim::World| Some(s2_ai::AiSystem::new(config.clone(), w));
                    match read_as(&damaged, &header.mark, &config.sim, new_ai) {
                        Ok(loaded) => {
                            let mut world = loaded.world;
                            let mut ai = loaded.ai.expect("its computer players");
                            for _ in 0..50 {
                                ai.step(&mut world);
                            }
                            true
                        }
                        Err(_) => false,
                    }
                }));
                match result {
                    Ok(true) => played += 1,
                    Ok(false) => refused += 1,
                    Err(_) => {
                        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
                            .join("../../target/fuzz-failures");
                        let _ = std::fs::create_dir_all(&dir);
                        let out = dir.join(format!("{stem}-pass{pass}-round{round}.{EXTENSION}"));
                        let _ = std::fs::write(&out, &damaged);
                        failures.push(format!(
                            "{} round {round}: {} ({})",
                            path.display(),
                            LAST_PANIC.lock().unwrap(),
                            out.display()
                        ));
                    }
                }
            }
        }
        pass += 1;
        if !budget.timed() || !failures.is_empty() {
            break;
        }
    }
    let _ = std::panic::take_hook();
    eprintln!("{played} damaged saves played 50 ticks, {refused} refused, {pass} passes");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(played > 0 && refused > 0, "both kinds of damage");
}

// Every damaged save that once panicked (`tests/fixtures/fuzz/saves`, each a
// damaged copy of a fixture of `tests/saves`) is refused or plays 50 ticks.
// spec: none (our own save format, docs/snapshot.md "The checks": a damaged save is refused or plays on, never a panic)
#[test]
fn damaged_saves_that_once_failed_are_refused_or_play() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/fuzz/saves");
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .expect("tests/fixtures/fuzz/saves")
        .flatten()
        .map(|e| e.path())
        .collect();
    files.sort();
    assert!(!files.is_empty());
    for path in files {
        let bytes = std::fs::read(&path).expect("the save");
        let header = read_header(&mut Reader::new(&bytes)).expect("its header");
        let name = header.map.strip_prefix("fixture:").expect("a fixture");
        let config = s2_ai::fixture::named(name, 1).expect("the game").1;
        let new_ai = |w: &s2_sim::World| Some(s2_ai::AiSystem::new(config.clone(), w));
        if let Ok(loaded) = read_as(&bytes, &header.mark, &config.sim, new_ai) {
            let (mut world, mut ai) = (loaded.world, loaded.ai.expect("its computer players"));
            for _ in 0..50 {
                ai.step(&mut world);
            }
        }
    }
}
