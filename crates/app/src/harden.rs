//! `s2-app harden`: the recorded games played again and again, to catch what
//! the golden hashes do not (`docs/test-coverage.md`, "Harder checks").
//!
//! Every game of [`crate::fidelity::ALL_OURS`] (each set-up once, to the
//! longest of its traces) is played alone on one thread first: its fingerprint at
//! every tick (a hash of its snapshot and its computer players' state), the
//! full state hash every 1000 ticks and at the end, and saves at `--saves`
//! ticks drawn with `--seed`. Then, on all threads at once, each game is
//! played again from its start, and each save is loaded as the program loads
//! one and played to the end. Every tick of every run must give the
//! reference's fingerprint. A run that differs names the game, the run and
//! the first tick.
//!
//! The summary lines (one per game: its ticks, a hash of all its
//! fingerprints and the state hashes at the end) are what two builds compare:
//! the Linux and the Windows build print the same lines.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::Mutex;

use s2_ai::mission::MissionGame;
use s2_ai::run::Runner;
use s2_sim::snap::Writer;
use s2_sim::World;

use crate::fidelity::ALL_OURS;
use crate::game::Start;

/// One recorded game: the trace arguments that start it, and its length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    /// The game's name in reports: the map or mission and the computer
    /// players' options.
    pub name: String,
    pub how: How,
    pub ticks: u64,
}

/// How a recorded game starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// A free game of computer players.
    Free(Start),
    /// A campaign mission or tutorial lesson, its script running
    /// (`campaign01`, `tutorial03`).
    Mission(String),
}

/// Every distinct game of the fidelity traces, at the longest length any of
/// its traces has.
pub fn recorded() -> Result<Vec<Recorded>, String> {
    let mut games: Vec<Recorded> = Vec::new();
    for ours in ALL_OURS {
        let game = from_trace_args(ours.args)?;
        match games.iter_mut().find(|g| g.how == game.how) {
            Some(g) => g.ticks = g.ticks.max(game.ticks),
            None => games.push(game),
        }
    }
    Ok(games)
}

/// The game a trace's arguments start, without the trace's own options
/// (`--from`, `--kinds`, `--rows-every`).
pub fn from_trace_args(args: &[&str]) -> Result<Recorded, String> {
    let mut rest: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(&a) = it.next() {
        if matches!(a, "--from" | "--kinds" | "--rows-every" | "--out") {
            it.next();
        } else {
            rest.push(a.to_string());
        }
    }
    let number = |s: &str| s.parse::<u64>().map_err(|_| format!("not a number: {s}"));
    match rest.as_slice() {
        [flag, n, ticks] if flag == "--mission" || flag == "--lesson" => {
            let prefix = if flag == "--mission" {
                "campaign"
            } else {
                "tutorial"
            };
            let name = format!("{prefix}{:02}", number(n)?);
            Ok(Recorded {
                name: name.clone(),
                how: How::Mission(name),
                ticks: number(ticks)?,
            })
        }
        [map, ticks, options @ ..] => {
            let mut start = Start::new(map, s2_sim::rng::SIM_SEED as u64);
            let left = start.options(options)?;
            if !left.is_empty() {
                return Err(format!("unknown trace options {left:?}"));
            }
            Ok(Recorded {
                name: format!("{map} {}", options.join(" ")).trim().to_string(),
                how: How::Free(start),
                ticks: number(ticks)?,
            })
        }
        _ => Err(format!("not a trace's arguments: {args:?}")),
    }
}

/// A fingerprint of the whole changing state, cheap enough for every tick:
/// a hash of the world's snapshot and the computer players' state. The
/// snapshot holds everything a save holds, so two runs with the same
/// fingerprints play the same game.
pub fn fingerprint(world: &World, ai: Option<&s2_ai::AiSystem>) -> u64 {
    let mut w = Writer::new();
    w.raw(&world.snapshot());
    if let Some(ai) = ai {
        ai.put_state(&mut w);
    }
    hash_bytes(&w.bytes)
}

/// A 64-bit hash of bytes, eight at a time (not FNV's byte at a time: a
/// snapshot is megabytes and this runs every tick).
pub fn hash_bytes(bytes: &[u8]) -> u64 {
    const K: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ bytes.len() as u64;
    let (words, rest) = bytes.as_chunks::<8>();
    for c in words {
        let v = u64::from_le_bytes(*c);
        h = (h ^ v).wrapping_mul(K).rotate_left(29);
    }
    for &b in rest {
        h = (h ^ u64::from(b)).wrapping_mul(K).rotate_left(29);
    }
    h ^ (h >> 32)
}

/// A game being played, free or a mission, behind one interface.
pub enum Play {
    Free(Box<Runner>),
    Mission(Box<MissionGame>),
}

impl Play {
    /// The game at tick 0.
    pub fn begin(how: &How) -> Result<Self, String> {
        match how {
            How::Free(start) => Ok(Play::Free(Box::new(start.begin()?))),
            How::Mission(name) => {
                let dir = crate::game_dir().map_err(|e| e.to_string())?;
                let (rules, _) = s2_rules::load(&dir).map_err(|e| e.to_string())?;
                Ok(Play::Mission(Box::new(MissionGame::start(
                    &dir, &rules, name,
                )?)))
            }
        }
    }

    pub fn world(&self) -> &World {
        match self {
            Play::Free(r) => &r.world,
            Play::Mission(m) => &m.world,
        }
    }

    pub fn ai(&self) -> Option<&s2_ai::AiSystem> {
        match self {
            Play::Free(r) => Some(&r.ai),
            Play::Mission(m) => m.ai.as_ref(),
        }
    }

    pub fn step(&mut self) {
        match self {
            Play::Free(r) => r.step(),
            Play::Mission(m) => {
                m.step();
            }
        }
    }

    pub fn fingerprint(&self) -> u64 {
        fingerprint(self.world(), self.ai())
    }

    /// The full state hashes, world and computer players.
    pub fn state_hashes(&self) -> (u64, u64) {
        (
            self.world().state_hash(),
            self.ai().map_or(0, s2_ai::AiSystem::state_hash),
        )
    }

    /// The bytes of a save of the game, as the program writes it.
    pub fn save(&self, how: &How) -> Vec<u8> {
        match self {
            Play::Free(r) => {
                let slots = match how {
                    How::Free(Start { slots: Some(s), .. }) => s.clone(),
                    _ => s2_ai::every_player(&r.world),
                };
                let map = match how {
                    How::Free(start) => start.map.clone(),
                    How::Mission(name) => name.clone(),
                };
                let header = s2_ai::save::Header {
                    map,
                    tick: r.world.tick(),
                    world_hash: r.world.state_hash(),
                    ai_hash: Some(r.ai.state_hash()),
                    slots,
                    mission: s2_ai::save::SavedMission::default(),
                    mark: s2_ai::save::SaveMark::default(),
                };
                s2_ai::save::write(&header, &r.world, Some(&r.ai))
            }
            Play::Mission(m) => m.save(),
        }
    }

    /// A save of `how`'s game read back as the program reads one.
    pub fn load(how: &How, bytes: &[u8]) -> Result<Self, String> {
        match how {
            How::Free(_) => {
                let (_, runner) = crate::game::load_save_bytes(bytes, "the save")?;
                Ok(Play::Free(Box::new(runner)))
            }
            How::Mission(_) => {
                let dir = crate::game_dir().map_err(|e| e.to_string())?;
                let (rules, _) = s2_rules::load(&dir).map_err(|e| e.to_string())?;
                Ok(Play::Mission(Box::new(MissionGame::load(bytes, &rules)?)))
            }
        }
    }
}

/// The ticks to save at: `count` distinct ticks in `1..ticks`, drawn from
/// `seed`, in order.
pub fn save_ticks(ticks: u64, count: usize, seed: u64) -> Vec<u64> {
    let mut x = seed ^ 0x5DEE_CE66_D1CE_4E5B;
    let mut out = std::collections::BTreeSet::new();
    if ticks < 2 {
        return Vec::new();
    }
    let want = count.min((ticks - 1) as usize);
    while out.len() < want {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        out.insert(1 + x.wrapping_mul(0x2545_F491_4F6C_DD1D) % (ticks - 1));
    }
    out.into_iter().collect()
}

/// What the reference run of one game recorded.
pub struct Reference {
    /// The fingerprint after each tick; index 0 is the game as set up.
    pub prints: Vec<u64>,
    /// The full state hashes every 1000 ticks and at the end.
    pub hashes: BTreeMap<u64, (u64, u64)>,
    /// The saves, by tick.
    pub saves: Vec<(u64, Vec<u8>)>,
    /// The process's resident memory (bytes) every 10 000 ticks, where the
    /// system says it.
    pub memory: Vec<(u64, u64)>,
}

/// Play `game` from its start to its end on this thread, recording.
pub fn reference(game: &Recorded, saves_at: &[u64]) -> Result<Reference, String> {
    let mut play = Play::begin(&game.how)?;
    let mut r = Reference {
        prints: vec![play.fingerprint()],
        hashes: BTreeMap::new(),
        saves: Vec::new(),
        memory: Vec::new(),
    };
    let start = play.world().tick();
    for _ in 0..game.ticks {
        play.step();
        let t = play.world().tick() - start;
        r.prints.push(play.fingerprint());
        if t % 1000 == 0 || t == game.ticks {
            r.hashes.insert(t, play.state_hashes());
        }
        if saves_at.binary_search(&t).is_ok() {
            r.saves.push((t, play.save(&game.how)));
        }
        if t % 10_000 == 0 {
            if let Some(m) = resident_memory() {
                r.memory.push((t, m));
            }
        }
    }
    Ok(r)
}

/// Play `game` from `from` (its start, or a save at a tick) to its end and
/// compare every tick with the reference: `None` when equal, else the first
/// difference.
pub fn replay(game: &Recorded, from: Option<(u64, &[u8])>, r: &Reference) -> Option<String> {
    let begun = match from {
        None => Play::begin(&game.how).map(|p| (0, p)),
        Some((t, bytes)) => Play::load(&game.how, bytes).map(|p| (t, p)),
    };
    let (mut t, mut play) = match begun {
        Ok(x) => x,
        Err(e) => return Some(format!("could not start: {e}")),
    };
    let start = play.world().tick() - t;
    if play.fingerprint() != r.prints[t as usize] {
        return Some(format!("tick {t}: differs as started"));
    }
    while t < game.ticks {
        play.step();
        t = play.world().tick() - start;
        if play.fingerprint() != r.prints[t as usize] {
            return Some(format!("tick {t}: the fingerprint differs"));
        }
        if let Some(&h) = r.hashes.get(&t) {
            if play.state_hashes() != h {
                return Some(format!("tick {t}: the state hash differs"));
            }
        }
    }
    None
}

/// The process's resident memory in bytes (Linux only).
fn resident_memory() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * 4096)
}

/// One game's summary line, the same on every build that plays it the same.
pub fn summary(game: &Recorded, r: &Reference) -> String {
    let all = r
        .prints
        .iter()
        .fold(Vec::with_capacity(r.prints.len() * 8), |mut v, p| {
            v.extend(p.to_le_bytes());
            v
        });
    let (world, ai) = r.hashes.get(&game.ticks).copied().unwrap_or_default();
    format!(
        "{}: {} ticks, prints {:016x}, world {world:016x} ai {ai:016x}",
        game.name,
        game.ticks,
        hash_bytes(&all)
    )
}

/// A run to make on some thread, and what it gives.
type Job<'a, T> = Box<dyn FnOnce() -> T + Send + 'a>;

/// Run `jobs` on up to `threads` threads at once.
fn on_threads<T: Send>(threads: usize, jobs: Vec<Job<'_, T>>) -> Vec<T> {
    let queue = Mutex::new(jobs.into_iter().enumerate().collect::<Vec<_>>());
    let results = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| loop {
                let Some((i, job)) = queue.lock().expect("queue").pop() else {
                    break;
                };
                let out = job();
                results.lock().expect("results").push((i, out));
            });
        }
    });
    let mut results = results.into_inner().expect("results");
    results.sort_by_key(|(i, _)| *i);
    results.into_iter().map(|(_, r)| r).collect()
}

/// The options of `s2-app harden`.
#[derive(Debug, Clone)]
pub struct Options {
    /// Only the games whose name contains one of these.
    pub only: Vec<String>,
    /// Play every game to this tick instead of its traces' length.
    pub to: Option<u64>,
    pub saves: usize,
    pub seed: u64,
    pub threads: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            only: Vec::new(),
            to: None,
            saves: 20,
            seed: 1,
            threads: std::thread::available_parallelism().map_or(4, usize::from),
        }
    }
}

fn options(args: &[String]) -> Result<Options, String> {
    let mut o = Options::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} wants a value"));
        let number = |s: &String| s.parse::<u64>().map_err(|_| format!("not a number: {s}"));
        match a.as_str() {
            "--only" => o.only.push(value()?.clone()),
            "--to" => o.to = Some(number(value()?)?),
            "--saves" => o.saves = number(value()?)? as usize,
            "--seed" => o.seed = number(value()?)?,
            "--threads" => o.threads = number(value()?)?.max(1) as usize,
            "--list" => o.only.push("\n".into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(o)
}

/// `s2-app harden [--only NAME]... [--to TICK] [--saves N] [--seed S]
/// [--threads N] [--list]`.
pub fn run(args: &[String]) -> ExitCode {
    match harden(args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("harden: {e}");
            ExitCode::from(2)
        }
    }
}

fn harden(args: &[String]) -> Result<bool, String> {
    let o = options(args)?;
    let mut games = recorded()?;
    let all = games.clone();
    if o.only.iter().any(|s| s == "\n") {
        for g in &games {
            println!("{}: {} ticks", g.name, g.ticks);
        }
        return Ok(true);
    }
    // A name given whole picks that game alone, else every game whose name
    // contains it.
    if !o.only.is_empty() {
        games.retain(|g| {
            o.only.iter().any(|s| {
                g.name == *s || (!all.iter().any(|a| a.name == *s) && g.name.contains(s.as_str()))
            })
        });
    }
    if let Some(to) = o.to {
        for g in &mut games {
            g.ticks = to;
        }
    }
    let clock = std::time::Instant::now();
    let mut ok = true;
    // One thread: each game's reference, one game at a time.
    let mut refs = Vec::new();
    for g in &games {
        let at = save_ticks(g.ticks, o.saves, o.seed ^ hash_bytes(g.name.as_bytes()));
        let r = reference(g, &at)?;
        eprintln!(
            "{}: reference, {} ticks, {} saves, {:.0} s",
            g.name,
            g.ticks,
            r.saves.len(),
            clock.elapsed().as_secs_f64()
        );
        for (t, m) in &r.memory {
            eprintln!("  memory at {t}: {} MB", m / 1_000_000);
        }
        // Printed as soon as it is known, so a run stopped early still has
        // the lines of the games it finished.
        println!("{}", summary(g, &r));
        refs.push(r);
    }
    // All threads at once: every game again, and every save played on.
    let mut jobs: Vec<Job<'_, (String, Option<String>)>> = Vec::new();
    for (g, r) in games.iter().zip(&refs) {
        jobs.push(Box::new(move || {
            (
                format!("{}: again on many threads", g.name),
                replay(g, None, r),
            )
        }));
        for (t, bytes) in &r.saves {
            jobs.push(Box::new(move || {
                (
                    format!("{}: saved at {t}, loaded", g.name),
                    replay(g, Some((*t, bytes)), r),
                )
            }));
        }
    }
    let count = jobs.len();
    for (what, result) in on_threads(o.threads, jobs) {
        if let Some(e) = result {
            println!("{what}: {e}");
            ok = false;
        }
    }
    eprintln!(
        "{count} runs on {} threads, {:.0} s in all",
        o.threads,
        clock.elapsed().as_secs_f64()
    );
    println!(
        "harden: {}",
        if ok {
            "every run the same at every tick"
        } else {
            "runs differ"
        }
    );
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str, ticks: u64) -> Recorded {
        Recorded {
            name: name.into(),
            how: How::Free(Start::new(name, 1)),
            ticks,
        }
    }

    // spec: none (the recorded games are the fidelity traces' set-ups)
    #[test]
    fn every_trace_names_a_game() {
        let games = recorded().expect("the trace arguments read");
        assert!(games.len() >= 10, "{games:?}");
        let hard = games
            .iter()
            .find(|g| g.name == "MP_2P_Storm_Coast --ai 1=3")
            .expect("the Hard game");
        assert_eq!(hard.ticks, 150_000);
        assert!(games
            .iter()
            .any(|g| g.how == How::Mission("tutorial04".into())));
    }

    // spec: none (the saves' ticks are seeded and distinct)
    #[test]
    fn save_ticks_are_distinct_and_seeded() {
        let a = save_ticks(1000, 20, 7);
        assert_eq!(a.len(), 20);
        assert!(a.windows(2).all(|w| w[0] < w[1]) && a[0] >= 1 && a[19] < 1000);
        assert_eq!(a, save_ticks(1000, 20, 7));
        assert_ne!(a, save_ticks(1000, 20, 8));
        assert_eq!(save_ticks(5, 20, 1), vec![1, 2, 3, 4]);
    }

    /// The seeds of the property test: seed 0 on every push; with
    /// `HARDEN_SEEDS` that many from `HARDEN_FIRST_SEED` (the nightly run).
    fn seeds() -> std::ops::Range<u64> {
        let number = |name: &str| std::env::var(name).ok().and_then(|s| s.parse().ok());
        let first = number("HARDEN_FIRST_SEED").unwrap_or(0);
        first..first + number("HARDEN_SEEDS").unwrap_or(1)
    }

    // A game saved at any tick and loaded plays on exactly as the game never
    // saved: its fingerprint and state hashes at every later tick are the
    // uninterrupted run's. On the synthetic economies, so it runs anywhere;
    // `s2-app harden` does the same on the recorded games.
    // spec: none (saving and loading keep the game; docs/snapshot.md)
    #[test]
    fn a_save_at_any_tick_plays_on_as_never_saved() {
        for seed in seeds() {
            for game in [
                fixture("fixture:town2", 1500),
                fixture("fixture:town4", 1000),
            ] {
                let at = save_ticks(game.ticks, 20, seed);
                let r = reference(&game, &at).expect("the fixture plays");
                assert_eq!(r.saves.len(), 20);
                for (t, bytes) in &r.saves {
                    assert_eq!(
                        replay(&game, Some((*t, bytes)), &r),
                        None,
                        "{} seed {seed} saved at {t}",
                        game.name
                    );
                }
            }
        }
    }

    // The same game played on several threads at once gives the same
    // fingerprint at every tick as on one: no state is shared between games.
    // spec: none (determinism, docs/architecture.md)
    #[test]
    fn games_on_many_threads_play_as_on_one() {
        let game = fixture("fixture:town4", 600);
        let r = reference(&game, &[]).expect("the fixture plays");
        let jobs: Vec<Job<'_, Option<String>>> = (0..4)
            .map(|_| Box::new(|| replay(&game, None, &r)) as Box<_>)
            .collect();
        for result in on_threads(4, jobs) {
            assert_eq!(result, None);
        }
    }
}
