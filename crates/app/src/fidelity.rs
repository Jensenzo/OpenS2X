//! `s2-app fidelity`: how close our game is to the original's recordings
//! (`docs/fidelity.md`). It makes our traces from the program as it is
//! (`tests/traces/README.md`; they are not committed), then `trace-diff` runs
//! on them against the original's (`specs/traces/`), and the side tables of
//! the dense recordings (object counter, wares at flags, warehouse stores)
//! are compared with rows of ours. The ratchet (`tests/fidelity/ratchet.toml`)
//! holds, per pair and subsystem, the first differing tick of the last commit
//! that wrote it: a tick moving earlier is a regression, one moving later is
//! written into the ratchet in the same commit; a difference as such fails
//! nothing.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use crate::trace::{diff, open, DiffOptions, DiffReport};

/// One of our traces: its file name in the traces directory and the
/// `s2-app trace` arguments that make it (`tests/traces/README.md`).
pub struct Ours {
    pub file: &'static str,
    pub args: &'static [&'static str],
}

/// Our trace of the default game (S, B and G rows, trace ticks 0 to
/// 40 000, the range of R4): player 1 the computer of the default slot strength
/// 0, profile 1 (Weak; UI-SETUP-2.5).
pub const OURS: Ours = Ours {
    file: "MP_2P_Storm_Coast-default-40000.csv.gz",
    args: &["MP_2P_Storm_Coast", "40000", "--ai", "1=1", "--from", "0"],
};
/// Our generator rows of the same game, trace ticks 0 to 150 000.
pub const OURS_GENERATOR: Ours = Ours {
    file: "MP_2P_Storm_Coast-default-generator-150000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "150000",
        "--ai",
        "1=1",
        "--from",
        "0",
        "--kinds",
        "G",
    ],
};
/// Our trace of the one-player game (slot 1 closed, no computer player; S,
/// B and G rows, trace ticks 0 to 30 000).
pub const OURS_1P: Ours = Ours {
    file: "MP_2P_Storm_Coast-1p-30000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "30000",
        "--ai",
        "none",
        "--closed",
        "1",
        "--from",
        "0",
    ],
};
/// Our trace of the default game with player 1 a computer player of
/// profile 3 (Strong) instead (S, B and G rows, trace ticks 0 to 20 000).
pub const OURS_HARD: Ours = Ours {
    file: "MP_2P_Storm_Coast-hard-20000.csv.gz",
    args: &["MP_2P_Storm_Coast", "20000", "--ai", "1=3", "--from", "0"],
};
/// Our trace of the Hard game to 150 000 for the original's long
/// recording (R3): S and B rows every 10th trace tick, G rows every tick.
pub const OURS_HARD_150000: Ours = Ours {
    file: "MP_2P_Storm_Coast-hard-150000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "150000",
        "--ai",
        "1=3",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// Our trace of the catapult game (MP_6P_the_others, players 1 to 5 computer
/// players of profile 3, Strong) for the original's recording: S and B rows
/// every 10th trace tick, G rows every tick.
pub const OURS_OTHERS: Ours = Ours {
    file: "MP_6P_the_others-hard-50000.csv.gz",
    args: &[
        "MP_6P_the_others",
        "50000",
        "--ai",
        "1=3,2=3,3=3,4=3,5=3",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// Our trace of the africans game (MP_2P_Storm_Coast, player 1 a Strong
/// computer player of the africans), for the original's recording: S and B rows
/// every 10th trace tick, G rows every tick.
pub const OURS_AFRICANS: Ours = Ours {
    file: "MP_2P_Storm_Coast-africans-20000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "20000",
        "--ai",
        "1=3",
        "--tribes",
        "0,1",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// The chinese game (player 1 a Strong computer player of the chinese), for the
/// original's recording, as the africans'.
pub const OURS_CHINESE: Ours = Ours {
    file: "MP_2P_Storm_Coast-chinese-20000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "20000",
        "--ai",
        "1=3",
        "--tribes",
        "0,2",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// Paradise Island (MP_6P_Paradise_Island, players 1 to 5 Strong computer
/// players; ships and expeditions between players), for the original's
/// recording: S and B rows every 10th trace tick, G rows every tick.
pub const OURS_PARADISE: Ours = Ours {
    file: "MP_6P_Paradise_Island-hard-90000.csv.gz",
    args: &[
        "MP_6P_Paradise_Island",
        "90000",
        "--ai",
        "1=3,2=3,3=3,4=3,5=3",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// The four-player game (MP_4P_Fight, players 1 and 2 computer players of
/// profile 2, Normal, player 3 of profile 3, Strong), for the original's
/// recording: S and B rows every 10th trace tick, G rows every tick.
pub const OURS_FIGHT4: Ours = Ours {
    file: "MP_4P_Fight-nnh-100000.csv.gz",
    args: &[
        "MP_4P_Fight",
        "100000",
        "--ai",
        "1=2,2=2,3=3",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// The war (MP_4P_Fight, players 1 to 3 Hard) as it was played in the
/// original's recording.
pub const OURS_WAR: Ours = Ours {
    file: "MP_4P_Fight-nhh-40000.csv.gz",
    args: &[
        "MP_4P_Fight",
        "40000",
        "--ai",
        "1=3,2=3,3=3",
        "--from",
        "0",
        "--rows-every",
        "10",
    ],
};
/// Campaign mission 1 as the campaign menu starts it, its script running
/// (`s2-app trace --mission 1`), for the original's recording: every row of
/// every trace tick to 15 000.
pub const OURS_MISSION1: Ours = Ours {
    file: "campaign01-15000.csv.gz",
    args: &["--mission", "1", "15000", "--from", "0"],
};
/// Tutorial lesson 1 as the tutorial menu starts it (`s2-app trace --lesson
/// 1`), for the original's recording: every row of every trace tick to 10 000.
pub const OURS_LESSON1: Ours = Ours {
    file: "tutorial01-10000.csv.gz",
    args: &["--lesson", "1", "10000", "--from", "0"],
};
/// Tutorial lessons 3 and 4 as the tutorial menu starts them, for the
/// original's recordings: every row of every trace tick to 20 000.
pub const OURS_LESSON3: Ours = Ours {
    file: "tutorial03-20000.csv.gz",
    args: &["--lesson", "3", "20000", "--from", "0"],
};
pub const OURS_LESSON4: Ours = Ours {
    file: "tutorial04-20000.csv.gz",
    args: &["--lesson", "4", "20000", "--from", "0"],
};
/// Campaign mission 5 as the campaign menu starts it, for the original's
/// recording: every row of every trace tick to 30 000.
pub const OURS_MISSION5: Ours = Ours {
    file: "campaign05-30000.csv.gz",
    args: &["--mission", "5", "30000", "--from", "0"],
};
/// MP_4P_Fight with players 1 to 3 Strong and the start resources Low, for
/// the original's recording (there with the victory condition "destroy all
/// enemies", which our trace does not set): every row of every trace tick
/// to 30 000.
pub const OURS_KEYHOLE_LOW: Ours = Ours {
    file: "MP_4P_Fight-hhh-low-30000.csv.gz",
    args: &[
        "MP_4P_Fight",
        "30000",
        "--ai",
        "1=3,2=3,3=3",
        "--resources",
        "0",
        "--from",
        "0",
    ],
};
/// MP_4P_Close_Frontier with player 1 Strong of the africans, player 2
/// Strong of the chinese, player 3 Normal, the start resources High, for the
/// original's recording: every row of every trace tick to 30 000.
pub const OURS_FRONTIER_HIGH: Ours = Ours {
    file: "MP_4P_Close_Frontier-hhn-high-30000.csv.gz",
    args: &[
        "MP_4P_Close_Frontier",
        "30000",
        "--ai",
        "1=3,2=3,3=2",
        "--tribes",
        "0,1,2,0",
        "--resources",
        "2",
        "--from",
        "0",
    ],
};
/// Our object counter, wares at flags and warehouse stores of the default
/// game, for the original's side tables of its dense recordings to 6000
/// (`specs/traces/README.md`): every trace tick to 6003, the tables' end.
pub const OURS_TABLES: Ours = Ours {
    file: "MP_2P_Storm_Coast-default-tables-6003.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "6003",
        "--ai",
        "1=1",
        "--from",
        "0",
        "--kinds",
        "OFW",
    ],
};
/// Our object counter and wares at flags of the default game to 20 000, for
/// the side tables of the dense recording to 20 000.
pub const OURS_TABLES_20000: Ours = Ours {
    file: "MP_2P_Storm_Coast-default-tables-20000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "20000",
        "--ai",
        "1=1",
        "--from",
        "0",
        "--kinds",
        "OF",
    ],
};
/// The same of the Hard game, for the side tables of its dense recording.
pub const OURS_HARD_TABLES: Ours = Ours {
    file: "MP_2P_Storm_Coast-hard-tables-20000.csv.gz",
    args: &[
        "MP_2P_Storm_Coast",
        "20000",
        "--ai",
        "1=3",
        "--from",
        "0",
        "--kinds",
        "OF",
    ],
};
/// Every trace of ours the pairs and tables read.
pub const ALL_OURS: [&Ours; 21] = [
    &OURS,
    &OURS_GENERATOR,
    &OURS_1P,
    &OURS_HARD,
    &OURS_HARD_150000,
    &OURS_OTHERS,
    &OURS_AFRICANS,
    &OURS_CHINESE,
    &OURS_PARADISE,
    &OURS_FIGHT4,
    &OURS_WAR,
    &OURS_MISSION1,
    &OURS_LESSON1,
    &OURS_LESSON3,
    &OURS_LESSON4,
    &OURS_MISSION5,
    &OURS_KEYHOLE_LOW,
    &OURS_FRONTIER_HIGH,
    &OURS_TABLES,
    &OURS_TABLES_20000,
    &OURS_HARD_TABLES,
];
/// Where `s2-app fidelity` leaves our traces, under the repository.
pub const TRACES: &str = "target/traces";

/// The original's recording of the default game (`specs/traces/README.md`).
pub const ORIGINAL: &str = "specs/traces/original.s2trace.gz";
pub const ORIGINAL_GENERATOR: &str = "specs/traces/original-generator.s2trace.gz";
/// The original's dense recording of the same game: every row of every trace
/// tick to 6000. Its generator file holds the same G rows, so the main file
/// alone is compared.
pub const ORIGINAL_DENSE: &str = "specs/traces/original-dense-6000.s2trace.gz";
/// The original's dense recording to 20 000: every 10th trace tick to 5490,
/// then every tick 5500 to 20 000.
pub const ORIGINAL_DENSE_20000: &str = "specs/traces/original-dense-20000.s2trace.gz";
/// The original's recording of the default game to 40 000 (R4): every 10th
/// trace tick to 19 990, every tick 20 000 to 32 000, then every 10th to 40
/// 000.
pub const ORIGINAL_DENSE_40000: &str = "specs/traces/original-dense-40000.s2trace.gz";
/// The original's dense recording of the Hard game: player 1 a computer player
/// of strength 2, profile 3 (Strong), otherwise as the dense recording, the
/// same ticks.
pub const ORIGINAL_HARD: &str = "specs/traces/original-hard-dense-20000.s2trace.gz";
/// The original's long recording of the Hard game (R3): S, B and G rows every
/// 10th trace tick to 40 000, then every 100th to 150 000; and its G rows of
/// every tick.
pub const ORIGINAL_HARD_150000: &str = "specs/traces/original-hard-150000.s2trace.gz";
pub const ORIGINAL_HARD_150000_GENERATOR: &str =
    "specs/traces/original-hard-150000-generator.s2trace.gz";
/// The original's recording of the catapult game: S, B and G rows every 10th
/// trace tick to 50 000 (some snapshots a tick off the tenth), and its G rows
/// of every tick.
pub const ORIGINAL_OTHERS: &str = "specs/traces/original-others-50000.s2trace.gz";
pub const ORIGINAL_OTHERS_GENERATOR: &str =
    "specs/traces/original-others-50000-generator.s2trace.gz";
/// The africans game and the chinese game: S, B and G rows every 10th trace
/// tick to 20 000, and their G rows of every tick.
pub const ORIGINAL_AFRICANS: &str = "specs/traces/original-africans-20000.s2trace.gz";
pub const ORIGINAL_AFRICANS_GENERATOR: &str =
    "specs/traces/original-africans-20000-generator.s2trace.gz";
pub const ORIGINAL_CHINESE: &str = "specs/traces/original-chinese-20000.s2trace.gz";
pub const ORIGINAL_CHINESE_GENERATOR: &str =
    "specs/traces/original-chinese-20000-generator.s2trace.gz";
/// Paradise Island: S, B and G rows every 10th trace tick to 40 000 and every
/// 100th to 90 000, and its G rows of every tick.
pub const ORIGINAL_PARADISE: &str = "specs/traces/original-paradise-90000.s2trace.gz";
pub const ORIGINAL_PARADISE_GENERATOR: &str =
    "specs/traces/original-paradise-90000-generator.s2trace.gz";
/// The four-player game (MP_4P_Fight, players 1 and 2 Normal, 3 Hard): S, B and
/// G rows every 10th trace tick to 100 000, and its G rows of every tick.
pub const ORIGINAL_FIGHT4: &str = "specs/traces/original-fight4-100000.s2trace.gz";
pub const ORIGINAL_FIGHT4_GENERATOR: &str =
    "specs/traces/original-fight4-100000-generator.s2trace.gz";
/// The war (MP_4P_Fight, players 1 to 3 Hard): S, B and G rows to 40 000, and
/// its G rows of every tick.
pub const ORIGINAL_WAR: &str = "specs/traces/original-fight-40000.s2trace.gz";
pub const ORIGINAL_WAR_GENERATOR: &str = "specs/traces/original-fight-40000-generator.s2trace.gz";
/// Campaign mission 1 (the idle human): S, B and G rows of every trace tick to
/// 3000, then every 10th to 15 000; and its G rows of every tick.
pub const ORIGINAL_MISSION1: &str = "specs/traces/original-mission1-15000.s2trace.gz";
pub const ORIGINAL_MISSION1_GENERATOR: &str =
    "specs/traces/original-mission1-15000-generator.s2trace.gz";
/// Tutorial lesson 1 (the idle human): S, B and G rows of every trace tick to
/// 10 000, and its G rows of every tick.
pub const ORIGINAL_LESSON1: &str = "specs/traces/original-lesson1-10000.s2trace.gz";
pub const ORIGINAL_LESSON1_GENERATOR: &str =
    "specs/traces/original-lesson1-10000-generator.s2trace.gz";
/// Tutorial lessons 3 and 4 (the idle human): S, B and G rows of every trace
/// tick to 3000, then every 10th to 20 000; and their G rows of every tick.
pub const ORIGINAL_LESSON3: &str = "specs/traces/original-lesson3-20000.s2trace.gz";
pub const ORIGINAL_LESSON3_GENERATOR: &str =
    "specs/traces/original-lesson3-20000-generator.s2trace.gz";
pub const ORIGINAL_LESSON4: &str = "specs/traces/original-lesson4-20000.s2trace.gz";
pub const ORIGINAL_LESSON4_GENERATOR: &str =
    "specs/traces/original-lesson4-20000-generator.s2trace.gz";
/// Campaign mission 5, MP_4P_Fight with the start resources Low, and
/// MP_4P_Close_Frontier with the start resources High (the idle human): S, B
/// and G rows of every trace tick to 3000, then every 10th to 30 000; and
/// their G rows of every tick.
pub const ORIGINAL_MISSION5: &str = "specs/traces/original-mission5-30000.s2trace.gz";
pub const ORIGINAL_MISSION5_GENERATOR: &str =
    "specs/traces/original-mission5-30000-generator.s2trace.gz";
pub const ORIGINAL_KEYHOLE_LOW: &str = "specs/traces/original-keyhole-low-30000.s2trace.gz";
pub const ORIGINAL_KEYHOLE_LOW_GENERATOR: &str =
    "specs/traces/original-keyhole-low-30000-generator.s2trace.gz";
pub const ORIGINAL_FRONTIER_HIGH: &str = "specs/traces/original-frontier-high-30000.s2trace.gz";
pub const ORIGINAL_FRONTIER_HIGH_GENERATOR: &str =
    "specs/traces/original-frontier-high-30000-generator.s2trace.gz";
/// The settler column the R3 pair leaves out: its recorder shows some
/// settlers' animation a tick late as well (carrier 90357 standing at 5290,
/// walking in the Hard recording and in ours), a view lag; without it the two
/// recordings agree on every common tick.
pub const HARD_150000_WITHOUT: &str = "animation";
/// The settler column the first pair leaves out: the first recording's recorder
/// shows some settlers' animation a tick late (TRACE-4.4: carriers at 1762, the
/// stonecutter at 3444), a view lag, not a difference of the games.
pub const FIRST_PAIR_WITHOUT: &str = "animation";
/// The original's recordings of the one-player game (TRC-14).
pub const ORIGINAL_1P: &str = "specs/traces/original-1p.s2trace.gz";
pub const ORIGINAL_1P_GENERATOR: &str = "specs/traces/original-1p-generator.s2trace.gz";

/// Makes `which` of our traces in `dir` from the game data (`S2_GAME_DIR`),
/// one thread per trace: the program is deterministic, so they are the same
/// bytes every time for the same code (TOOL-trace TRACE-4.6).
pub fn make(dir: &Path, which: &[&Ours]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::thread::scope(|s| {
        let made: Vec<_> = which
            .iter()
            .map(|ours| {
                s.spawn(move || {
                    let mut args: Vec<String> = ours.args.iter().map(|a| a.to_string()).collect();
                    args.push("--out".into());
                    args.push(dir.join(ours.file).to_string_lossy().into_owned());
                    crate::trace::write(&args).map_err(|e| format!("{}: {e}", ours.file))
                })
            })
            .collect();
        // The scope joins any thread left after an error.
        made.into_iter()
            .try_for_each(|h| h.join().expect("a trace thread"))
    })
}

/// How a pair's rows are compared. Every way matches settlers by place, from
/// trace tick 1 (tick 0 is the original's world half set up, TRACE-3.8), on
/// the ticks both traces hold, without `clip_time`, which the original's
/// traces leave empty (`specs/traces/README.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// With the settlers' animation; a clip the recorder's view switched a
    /// tick late is its lag, not a difference (TOOL-trace TRACE-4.4).
    Animation,
    /// Without the animation column: the recorders of these recordings show
    /// some settlers' animation a tick late beyond what `Animation` allows
    /// (`FIRST_PAIR_WITHOUT`, `HARD_150000_WITHOUT`).
    NoAnimation,
    /// As `NoAnimation`, and a fine position one thousandth off ours pairs
    /// up: the recording's float32 progress, its last digit (TOOL-trace
    /// TRACE-3.4).
    Converted,
    /// The generator rows alone.
    Generator,
}

/// What a pair adds to the record block of `docs/fidelity.md` (the keys the
/// README's chart and `scripts/metrics.py` read).
#[derive(Debug, Clone, Copy)]
enum Record {
    /// The first differing tick, of the settlers and of the buildings.
    Firsts(&'static str),
    /// Those and the generator's measures.
    FirstsAndGenerator(&'static str),
    /// The generator's first differing tick, matching and compared ticks.
    Generator(&'static str),
    /// The first differing tick alone, under this key.
    First(&'static str),
}

/// One pair: our trace against the original's recording.
pub struct Pair {
    /// Its section in the ratchet.
    pub name: &'static str,
    pub ours: &'static Ours,
    pub original: &'static str,
    pub way: Way,
    record: Record,
    /// Compared on every push; the others nightly (their traces take longest
    /// to make, `docs/fidelity.md`, "The ratchet").
    pub fast: bool,
}

/// Every pair, in the order `s2-app fidelity` prints them (`scripts/metrics.py`
/// reads them in this order).
pub const PAIRS: [Pair; 36] = [
    pair(
        "default",
        &OURS,
        ORIGINAL,
        Way::NoAnimation,
        Record::Firsts(""),
        true,
    ),
    pair(
        "default-generator",
        &OURS_GENERATOR,
        ORIGINAL_GENERATOR,
        Way::Generator,
        Record::Generator(""),
        false,
    ),
    pair(
        "one-player",
        &OURS_1P,
        ORIGINAL_1P,
        Way::Animation,
        Record::First("one-player-first-differing-tick"),
        true,
    ),
    pair(
        "one-player-generator",
        &OURS_1P,
        ORIGINAL_1P_GENERATOR,
        Way::Generator,
        Record::Generator("one-player-"),
        true,
    ),
    pair(
        "dense-6000",
        &OURS,
        ORIGINAL_DENSE,
        Way::Animation,
        Record::FirstsAndGenerator("dense-"),
        true,
    ),
    pair(
        "dense-20000",
        &OURS,
        ORIGINAL_DENSE_20000,
        Way::Animation,
        Record::FirstsAndGenerator("dense-20000-"),
        true,
    ),
    pair(
        "dense-40000",
        &OURS,
        ORIGINAL_DENSE_40000,
        Way::NoAnimation,
        Record::FirstsAndGenerator("dense-40000-"),
        true,
    ),
    pair(
        "hard-20000",
        &OURS_HARD,
        ORIGINAL_HARD,
        Way::Animation,
        Record::FirstsAndGenerator("hard-20000-"),
        true,
    ),
    pair(
        "hard-150000",
        &OURS_HARD_150000,
        ORIGINAL_HARD_150000,
        Way::NoAnimation,
        Record::Firsts("hard-150000-"),
        false,
    ),
    pair(
        "hard-150000-generator",
        &OURS_HARD_150000,
        ORIGINAL_HARD_150000_GENERATOR,
        Way::Generator,
        Record::Generator("hard-150000-"),
        false,
    ),
    pair(
        "others-50000",
        &OURS_OTHERS,
        ORIGINAL_OTHERS,
        Way::Converted,
        Record::Firsts("others-50000-"),
        false,
    ),
    pair(
        "others-50000-generator",
        &OURS_OTHERS,
        ORIGINAL_OTHERS_GENERATOR,
        Way::Generator,
        Record::Generator("others-50000-"),
        false,
    ),
    pair(
        "africans-20000",
        &OURS_AFRICANS,
        ORIGINAL_AFRICANS,
        Way::Converted,
        Record::Firsts("africans-20000-"),
        true,
    ),
    pair(
        "africans-20000-generator",
        &OURS_AFRICANS,
        ORIGINAL_AFRICANS_GENERATOR,
        Way::Generator,
        Record::Generator("africans-20000-"),
        true,
    ),
    pair(
        "chinese-20000",
        &OURS_CHINESE,
        ORIGINAL_CHINESE,
        Way::Converted,
        Record::Firsts("chinese-20000-"),
        true,
    ),
    pair(
        "chinese-20000-generator",
        &OURS_CHINESE,
        ORIGINAL_CHINESE_GENERATOR,
        Way::Generator,
        Record::Generator("chinese-20000-"),
        true,
    ),
    pair(
        "paradise-90000",
        &OURS_PARADISE,
        ORIGINAL_PARADISE,
        Way::Converted,
        Record::Firsts("paradise-90000-"),
        false,
    ),
    pair(
        "paradise-90000-generator",
        &OURS_PARADISE,
        ORIGINAL_PARADISE_GENERATOR,
        Way::Generator,
        Record::Generator("paradise-90000-"),
        false,
    ),
    pair(
        "fight4-100000",
        &OURS_FIGHT4,
        ORIGINAL_FIGHT4,
        Way::Converted,
        Record::Firsts("fight4-100000-"),
        false,
    ),
    pair(
        "fight4-100000-generator",
        &OURS_FIGHT4,
        ORIGINAL_FIGHT4_GENERATOR,
        Way::Generator,
        Record::Generator("fight4-100000-"),
        false,
    ),
    pair(
        "war-40000",
        &OURS_WAR,
        ORIGINAL_WAR,
        Way::Converted,
        Record::Firsts("war-40000-"),
        true,
    ),
    pair(
        "war-40000-generator",
        &OURS_WAR,
        ORIGINAL_WAR_GENERATOR,
        Way::Generator,
        Record::Generator("war-40000-"),
        true,
    ),
    pair(
        "mission1-15000",
        &OURS_MISSION1,
        ORIGINAL_MISSION1,
        Way::Converted,
        Record::Firsts("mission1-15000-"),
        true,
    ),
    pair(
        "mission1-15000-generator",
        &OURS_MISSION1,
        ORIGINAL_MISSION1_GENERATOR,
        Way::Generator,
        Record::Generator("mission1-15000-"),
        true,
    ),
    pair(
        "lesson1-10000",
        &OURS_LESSON1,
        ORIGINAL_LESSON1,
        Way::Converted,
        Record::Firsts("lesson1-10000-"),
        true,
    ),
    pair(
        "lesson1-10000-generator",
        &OURS_LESSON1,
        ORIGINAL_LESSON1_GENERATOR,
        Way::Generator,
        Record::Generator("lesson1-10000-"),
        true,
    ),
    pair(
        "lesson3-20000",
        &OURS_LESSON3,
        ORIGINAL_LESSON3,
        Way::Converted,
        Record::Firsts("lesson3-20000-"),
        true,
    ),
    pair(
        "lesson3-20000-generator",
        &OURS_LESSON3,
        ORIGINAL_LESSON3_GENERATOR,
        Way::Generator,
        Record::Generator("lesson3-20000-"),
        true,
    ),
    pair(
        "lesson4-20000",
        &OURS_LESSON4,
        ORIGINAL_LESSON4,
        Way::Converted,
        Record::Firsts("lesson4-20000-"),
        true,
    ),
    pair(
        "lesson4-20000-generator",
        &OURS_LESSON4,
        ORIGINAL_LESSON4_GENERATOR,
        Way::Generator,
        Record::Generator("lesson4-20000-"),
        true,
    ),
    pair(
        "mission5-30000",
        &OURS_MISSION5,
        ORIGINAL_MISSION5,
        Way::Converted,
        Record::Firsts("mission5-30000-"),
        false,
    ),
    pair(
        "mission5-30000-generator",
        &OURS_MISSION5,
        ORIGINAL_MISSION5_GENERATOR,
        Way::Generator,
        Record::Generator("mission5-30000-"),
        false,
    ),
    pair(
        "keyhole-low-30000",
        &OURS_KEYHOLE_LOW,
        ORIGINAL_KEYHOLE_LOW,
        Way::Converted,
        Record::Firsts("keyhole-low-30000-"),
        false,
    ),
    pair(
        "keyhole-low-30000-generator",
        &OURS_KEYHOLE_LOW,
        ORIGINAL_KEYHOLE_LOW_GENERATOR,
        Way::Generator,
        Record::Generator("keyhole-low-30000-"),
        false,
    ),
    pair(
        "frontier-high-30000",
        &OURS_FRONTIER_HIGH,
        ORIGINAL_FRONTIER_HIGH,
        Way::Converted,
        Record::Firsts("frontier-high-30000-"),
        false,
    ),
    pair(
        "frontier-high-30000-generator",
        &OURS_FRONTIER_HIGH,
        ORIGINAL_FRONTIER_HIGH_GENERATOR,
        Way::Generator,
        Record::Generator("frontier-high-30000-"),
        false,
    ),
];

const fn pair(
    name: &'static str,
    ours: &'static Ours,
    original: &'static str,
    way: Way,
    record: Record,
    fast: bool,
) -> Pair {
    Pair {
        name,
        ours,
        original,
        way,
        record,
        fast,
    }
}

/// The original's side tables (`specs/traces/README.md`): what the main
/// recordings do not hold, compared with rows of a trace of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The object counter after each tick (the `counter` table's `next_id`
    /// against our `O` rows): every object, record and number the game takes.
    Objects,
    /// The wares lying at flags, counted per owner and good (the `wares`
    /// table's rows with `lying` 1 against our `F` rows).
    Wares,
    /// Every warehouse's store summed per owner and good, the settlers kept
    /// there counted as goods (the `stocks` table's building `stock_b` rows,
    /// each building's owner from the `goodflags` table, against our `W`
    /// rows).
    Stocks,
}

impl Kind {
    /// Its name in the ratchet.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Objects => "objects",
            Kind::Wares => "wares",
            Kind::Stocks => "stocks",
        }
    }
}

/// One side table compared with a trace of ours; its result goes into the
/// ratchet under the pair of the same recorded game.
pub struct Table {
    pub pair: &'static str,
    pub kind: Kind,
    pub ours: &'static Ours,
    pub table: &'static str,
    /// The table of the same recording whose rows say which ticks the
    /// recording holds: the ware table has no row in a tick without a ware.
    pub ticks: &'static str,
    /// The table naming each warehouse's owner (`Kind::Stocks`).
    pub owners: Option<&'static str>,
}

/// Every side table compared. The dense recording to 6000 was made several
/// times (`specs/traces/README.md`): the counter table comes from one run,
/// the ware and stock tables from another, whose ticks the stock table
/// gives; the runs agree on every common tick.
pub const TABLES: [Table; 7] = [
    Table {
        pair: "dense-6000",
        kind: Kind::Objects,
        ours: &OURS_TABLES,
        table: "specs/traces/original-dense-6000-counter.csv.gz",
        ticks: "specs/traces/original-dense-6000-counter.csv.gz",
        owners: None,
    },
    Table {
        pair: "dense-6000",
        kind: Kind::Wares,
        ours: &OURS_TABLES,
        table: "specs/traces/original-dense-6000-wares.csv.gz",
        ticks: "specs/traces/original-dense-6000-stocks.csv.gz",
        owners: None,
    },
    Table {
        pair: "dense-6000",
        kind: Kind::Stocks,
        ours: &OURS_TABLES,
        table: "specs/traces/original-dense-6000-stocks.csv.gz",
        ticks: "specs/traces/original-dense-6000-stocks.csv.gz",
        owners: Some("specs/traces/original-dense-6000-goodflags.csv.gz"),
    },
    Table {
        pair: "dense-20000",
        kind: Kind::Objects,
        ours: &OURS_TABLES_20000,
        table: "specs/traces/original-dense-20000-counter.csv.gz",
        ticks: "specs/traces/original-dense-20000-counter.csv.gz",
        owners: None,
    },
    Table {
        pair: "dense-20000",
        kind: Kind::Wares,
        ours: &OURS_TABLES_20000,
        table: "specs/traces/original-dense-20000-wares.csv.gz",
        ticks: "specs/traces/original-dense-20000-counter.csv.gz",
        owners: None,
    },
    Table {
        pair: "hard-20000",
        kind: Kind::Objects,
        ours: &OURS_HARD_TABLES,
        table: "specs/traces/original-hard-dense-20000-counter.csv.gz",
        ticks: "specs/traces/original-hard-dense-20000-counter.csv.gz",
        owners: None,
    },
    Table {
        pair: "hard-20000",
        kind: Kind::Wares,
        ours: &OURS_HARD_TABLES,
        table: "specs/traces/original-hard-dense-20000-wares.csv.gz",
        ticks: "specs/traces/original-hard-dense-20000-counter.csv.gz",
        owners: None,
    },
];

/// The traces of ours that `pairs` and `tables` read, each once.
pub fn ours_of(pairs: &[&Pair], tables: &[&Table]) -> Vec<&'static Ours> {
    let mut out: Vec<&'static Ours> = Vec::new();
    for ours in pairs
        .iter()
        .map(|p| p.ours)
        .chain(tables.iter().map(|t| t.ours))
    {
        if !out.iter().any(|o| o.file == ours.file) {
            out.push(ours);
        }
    }
    out
}

/// `pairs` split into those whose recording is under `root` and those whose
/// recording is not: some recordings are kept only in the working copy that
/// made them, not in the repository, and a checkout without them compares
/// the other pairs.
pub fn present<'a>(root: &Path, pairs: &[&'a Pair]) -> (Vec<&'a Pair>, Vec<&'a Pair>) {
    pairs.iter().partition(|p| root.join(p.original).is_file())
}

/// The settler types of the soldiers, private to general (ECO-PROF-1.1): the
/// settlers' rows of these types are the ratchet's `soldiers`.
pub const SOLDIERS: [&str; 5] = ["15e86843", "ba0e7f83", "466c6c23", "906014f3", "559ddea3"];

/// The subsystems of the ratchet, in the order written.
pub const SUBSYSTEMS: [&str; 7] = [
    "settlers",
    "soldiers",
    "buildings",
    "generator",
    "objects",
    "wares",
    "stocks",
];

/// One result of the ratchet: the first differing tick (`None`: every
/// compared tick equal) and how many ticks were compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub first: Option<u64>,
    pub ticks: u64,
}

/// The ratchet's results by pair and subsystem.
pub type Results = BTreeMap<(&'static str, &'static str), Outcome>;

/// The options of `way` (see `Way`).
fn options_of(way: Way) -> DiffOptions {
    let mut options = DiffOptions {
        by_place: true,
        common_ticks: true,
        from: 1,
        view_lag: true,
        ..DiffOptions::default()
    };
    options.settler_columns.retain(|&c| c != "clip_time");
    match way {
        Way::Animation => {}
        Way::NoAnimation => options.settler_columns.retain(|&c| c != FIRST_PAIR_WITHOUT),
        Way::Converted => {
            options
                .settler_columns
                .retain(|&c| c != HARD_150000_WITHOUT);
            options.fine_slack = 1;
        }
        Way::Generator => options.kinds = "G".into(),
    }
    options
}

/// The subsystems of one pair's report.
fn subsystems_of(pair: &Pair, report: &DiffReport, out: &mut Results) {
    // A subsystem's first differing tick, and the ticks both traces hold.
    let ticks = report.ticks;
    let group = |keep: &dyn Fn(&str) -> bool| -> Option<Outcome> {
        let tallies: Vec<_> = report
            .tallies
            .iter()
            .filter(|(k, _)| keep(k))
            .map(|(_, t)| t)
            .collect();
        (!tallies.is_empty()).then(|| Outcome {
            first: tallies.iter().filter_map(|t| t.first).min(),
            ticks,
        })
    };
    let is_settler = |k: &str| k != "buildings" && k != "generator";
    let mut put = |name: &'static str, r: Option<Outcome>| {
        if let Some(r) = r {
            out.insert((pair.name, name), r);
        }
    };
    if pair.way != Way::Generator {
        put("settlers", group(&is_settler));
        put("soldiers", group(&|k| SOLDIERS.contains(&k)));
        put("buildings", group(&|k| k == "buildings"));
    }
    put("generator", group(&|k| k == "generator"));
}

/// The record block's keys of one pair's report (`Record`).
fn record_of(pair: &Pair, report: &DiffReport, m: &mut Measures) {
    let key = |prefix: &str, name: &str| -> &'static str {
        KEYS.iter()
            .find(|k| **k == format!("{prefix}{name}"))
            .expect("a key")
    };
    let firsts = |prefix: &str, m: &mut Measures| {
        if let Some(t) = report.first_tick {
            m.insert(key(prefix, "first-differing-tick"), t);
        }
        let settlers = report
            .tallies
            .iter()
            .filter(|(k, _)| *k != "buildings" && *k != "generator")
            .filter_map(|(_, t)| t.first)
            .min();
        if let Some(t) = settlers {
            m.insert(key(prefix, "settlers-first-differing-tick"), t);
        }
        if let Some(t) = report.tallies.get("buildings").and_then(|t| t.first) {
            m.insert(key(prefix, "buildings-first-differing-tick"), t);
        }
    };
    let generator = |prefix: &str, m: &mut Measures| {
        let g = report.tallies.get("generator").cloned().unwrap_or_default();
        if let Some(t) = g.first {
            m.insert(key(prefix, "generator-first-differing-tick"), t);
        }
        m.insert(
            key(prefix, "generator-matching-ticks"),
            g.compared - g.differing,
        );
        m.insert(key(prefix, "generator-compared-ticks"), g.compared);
    };
    match pair.record {
        Record::Firsts(prefix) => firsts(prefix, m),
        Record::FirstsAndGenerator(prefix) => {
            firsts(prefix, m);
            generator(prefix, m);
        }
        Record::Generator(prefix) => generator(prefix, m),
        Record::First(name) => {
            if let Some(t) = report.first_tick {
                m.insert(key("", name), t);
            }
        }
    }
}

/// What `measure` gives: the record block's measures, the comparisons of the
/// pairs (in `PAIRS` order) and the ratchet's results.
pub struct Measured {
    pub measures: Measures,
    pub comparisons: Vec<Comparison>,
    pub results: Results,
}

/// The comparisons of `pairs` and `tables`: our traces in `traces` (made by
/// `make`) against the original's under `root` (the repository), one thread
/// per comparison.
pub fn measure(
    root: &Path,
    traces: &Path,
    pairs: &[&Pair],
    tables: &[&Table],
) -> Result<Measured, String> {
    let (reports, table_results) = std::thread::scope(|s| {
        let reports: Vec<_> = pairs
            .iter()
            .map(|p| {
                s.spawn(move || {
                    let (pa, pb) = (traces.join(p.ours.file), root.join(p.original));
                    let (pa, pb) = (pa.to_string_lossy(), pb.to_string_lossy());
                    diff(open(&pa)?, open(&pb)?, (&pa, &pb), &options_of(p.way))
                })
            })
            .collect();
        let tables: Vec<_> = tables
            .iter()
            .map(|t| s.spawn(move || compare_table(root, traces, t)))
            .collect();
        let reports: Result<Vec<DiffReport>, String> = reports
            .into_iter()
            .map(|h| h.join().expect("a comparison thread"))
            .collect();
        let tables: Result<Vec<Outcome>, String> = tables
            .into_iter()
            .map(|h| h.join().expect("a table thread"))
            .collect();
        (reports, tables)
    });
    let (reports, table_results) = (reports?, table_results?);
    let mut measured = Measured {
        measures: Measures::new(),
        comparisons: Vec::new(),
        results: Results::new(),
    };
    // Our traces by their path in the repository when they lie in it.
    let name = |p: &Pair| {
        let ours = traces.join(p.ours.file);
        let ours = ours
            .strip_prefix(root)
            .unwrap_or(&ours)
            .display()
            .to_string();
        format!("{ours} against {}", p.original)
    };
    for (p, report) in pairs.iter().zip(reports) {
        record_of(p, &report, &mut measured.measures);
        subsystems_of(p, &report, &mut measured.results);
        let without = match p.way {
            Way::NoAnimation => Some(FIRST_PAIR_WITHOUT),
            Way::Converted => Some(HARD_150000_WITHOUT),
            Way::Animation | Way::Generator => None,
        };
        measured.comparisons.push((name(p), without, report));
    }
    for (t, r) in tables.iter().zip(table_results) {
        measured.results.insert((t.pair, t.kind.name()), r);
    }
    Ok(measured)
}
/// The fidelity record's keys, in the order written.
pub const KEYS: [&str; 118] = [
    "first-differing-tick",
    "settlers-first-differing-tick",
    "buildings-first-differing-tick",
    "generator-first-differing-tick",
    "generator-matching-ticks",
    "generator-compared-ticks",
    "one-player-first-differing-tick",
    "one-player-generator-first-differing-tick",
    "one-player-generator-matching-ticks",
    "one-player-generator-compared-ticks",
    "dense-first-differing-tick",
    "dense-settlers-first-differing-tick",
    "dense-buildings-first-differing-tick",
    "dense-generator-first-differing-tick",
    "dense-generator-matching-ticks",
    "dense-generator-compared-ticks",
    "dense-20000-first-differing-tick",
    "dense-20000-settlers-first-differing-tick",
    "dense-20000-buildings-first-differing-tick",
    "dense-20000-generator-first-differing-tick",
    "dense-20000-generator-matching-ticks",
    "dense-20000-generator-compared-ticks",
    "dense-40000-first-differing-tick",
    "dense-40000-settlers-first-differing-tick",
    "dense-40000-buildings-first-differing-tick",
    "dense-40000-generator-first-differing-tick",
    "dense-40000-generator-matching-ticks",
    "dense-40000-generator-compared-ticks",
    "hard-20000-first-differing-tick",
    "hard-20000-settlers-first-differing-tick",
    "hard-20000-buildings-first-differing-tick",
    "hard-20000-generator-first-differing-tick",
    "hard-20000-generator-matching-ticks",
    "hard-20000-generator-compared-ticks",
    "hard-150000-first-differing-tick",
    "hard-150000-settlers-first-differing-tick",
    "hard-150000-buildings-first-differing-tick",
    "hard-150000-generator-first-differing-tick",
    "hard-150000-generator-matching-ticks",
    "hard-150000-generator-compared-ticks",
    "others-50000-first-differing-tick",
    "others-50000-settlers-first-differing-tick",
    "others-50000-buildings-first-differing-tick",
    "others-50000-generator-first-differing-tick",
    "others-50000-generator-matching-ticks",
    "others-50000-generator-compared-ticks",
    "africans-20000-first-differing-tick",
    "africans-20000-settlers-first-differing-tick",
    "africans-20000-buildings-first-differing-tick",
    "africans-20000-generator-first-differing-tick",
    "africans-20000-generator-matching-ticks",
    "africans-20000-generator-compared-ticks",
    "chinese-20000-first-differing-tick",
    "chinese-20000-settlers-first-differing-tick",
    "chinese-20000-buildings-first-differing-tick",
    "chinese-20000-generator-first-differing-tick",
    "chinese-20000-generator-matching-ticks",
    "chinese-20000-generator-compared-ticks",
    "paradise-90000-first-differing-tick",
    "paradise-90000-settlers-first-differing-tick",
    "paradise-90000-buildings-first-differing-tick",
    "paradise-90000-generator-first-differing-tick",
    "paradise-90000-generator-matching-ticks",
    "paradise-90000-generator-compared-ticks",
    "fight4-100000-first-differing-tick",
    "fight4-100000-settlers-first-differing-tick",
    "fight4-100000-buildings-first-differing-tick",
    "fight4-100000-generator-first-differing-tick",
    "fight4-100000-generator-matching-ticks",
    "fight4-100000-generator-compared-ticks",
    "war-40000-first-differing-tick",
    "war-40000-settlers-first-differing-tick",
    "war-40000-buildings-first-differing-tick",
    "war-40000-generator-first-differing-tick",
    "war-40000-generator-matching-ticks",
    "war-40000-generator-compared-ticks",
    "mission1-15000-first-differing-tick",
    "mission1-15000-settlers-first-differing-tick",
    "mission1-15000-buildings-first-differing-tick",
    "mission1-15000-generator-first-differing-tick",
    "mission1-15000-generator-matching-ticks",
    "mission1-15000-generator-compared-ticks",
    "lesson1-10000-first-differing-tick",
    "lesson1-10000-settlers-first-differing-tick",
    "lesson1-10000-buildings-first-differing-tick",
    "lesson1-10000-generator-first-differing-tick",
    "lesson1-10000-generator-matching-ticks",
    "lesson1-10000-generator-compared-ticks",
    "lesson3-20000-first-differing-tick",
    "lesson3-20000-settlers-first-differing-tick",
    "lesson3-20000-buildings-first-differing-tick",
    "lesson3-20000-generator-first-differing-tick",
    "lesson3-20000-generator-matching-ticks",
    "lesson3-20000-generator-compared-ticks",
    "lesson4-20000-first-differing-tick",
    "lesson4-20000-settlers-first-differing-tick",
    "lesson4-20000-buildings-first-differing-tick",
    "lesson4-20000-generator-first-differing-tick",
    "lesson4-20000-generator-matching-ticks",
    "lesson4-20000-generator-compared-ticks",
    "mission5-30000-first-differing-tick",
    "mission5-30000-settlers-first-differing-tick",
    "mission5-30000-buildings-first-differing-tick",
    "mission5-30000-generator-first-differing-tick",
    "mission5-30000-generator-matching-ticks",
    "mission5-30000-generator-compared-ticks",
    "keyhole-low-30000-first-differing-tick",
    "keyhole-low-30000-settlers-first-differing-tick",
    "keyhole-low-30000-buildings-first-differing-tick",
    "keyhole-low-30000-generator-first-differing-tick",
    "keyhole-low-30000-generator-matching-ticks",
    "keyhole-low-30000-generator-compared-ticks",
    "frontier-high-30000-first-differing-tick",
    "frontier-high-30000-settlers-first-differing-tick",
    "frontier-high-30000-buildings-first-differing-tick",
    "frontier-high-30000-generator-first-differing-tick",
    "frontier-high-30000-generator-matching-ticks",
    "frontier-high-30000-generator-compared-ticks",
];

/// The measures, by key. A first differing tick is absent when nothing
/// differed.
pub type Measures = BTreeMap<&'static str, u64>;

/// One comparison: the pair's name ("ours against the original's"), the
/// settler column it leaves out besides `clip_time` (if any), the report.
pub type Comparison = (String, Option<&'static str>, DiffReport);

/// The record block as `docs/fidelity.md` holds it.
pub fn record_text(m: &Measures) -> String {
    let mut out = String::from("```fidelity\n");
    for key in KEYS {
        match m.get(key) {
            Some(v) => out += &format!("{key} = {v}\n"),
            None => out += &format!("{key} = none\n"),
        }
    }
    out + "```\n"
}

/// The record in `docs/fidelity.md`: the block fenced as `fidelity`. Lines
/// may end in `\r\n` (a Windows checkout).
pub fn read_record(text: &str) -> Result<Measures, String> {
    let text = &text.replace("\r\n", "\n");
    let start = text.find("```fidelity\n").ok_or("no ```fidelity block")? + "```fidelity\n".len();
    let end = start
        + text[start..]
            .find("```")
            .ok_or("unclosed ```fidelity block")?;
    let mut m = Measures::new();
    for line in text[start..end].lines() {
        let (key, value) = line
            .split_once(" = ")
            .ok_or(format!("not key = value: {line}"))?;
        let key = KEYS
            .iter()
            .find(|&&k| k == key)
            .ok_or(format!("unknown key {key}"))?;
        if value != "none" {
            m.insert(
                key,
                value.parse().map_err(|_| format!("{line}: not a number"))?,
            );
        }
    }
    Ok(m)
}

/// The regressions of `now` against `recorded`: a first differing tick
/// earlier than recorded (none recorded is "never differs").
pub fn regressions(recorded: &Measures, now: &Measures) -> Vec<String> {
    KEYS.iter()
        .filter(|k| k.ends_with("first-differing-tick"))
        .filter_map(|&k| {
            let never = u64::MAX;
            let (was, is) = (
                recorded.get(k).copied().unwrap_or(never),
                now.get(k).copied().unwrap_or(never),
            );
            let show = |v: u64| {
                if v == never {
                    "none".to_string()
                } else {
                    v.to_string()
                }
            };
            (is < was).then(|| format!("{k}: {}, recorded {}", show(is), show(was)))
        })
        .collect()
}

/// `text` with its record block replaced by `m`'s.
pub fn with_record(text: &str, m: &Measures) -> Result<String, String> {
    let text = &text.replace("\r\n", "\n");
    let start = text.find("```fidelity\n").ok_or("no ```fidelity block")?;
    let body = start + "```fidelity\n".len();
    let end = body
        + text[body..]
            .find("```\n")
            .ok_or("unclosed ```fidelity block")?
        + 4;
    Ok(format!(
        "{}{}{}",
        &text[..start],
        record_text(m),
        &text[end..]
    ))
}

/// Per trace tick, the keyed values of a table: (owner, good) or the object
/// counter's one key.
type ByTick = BTreeMap<u64, BTreeMap<(i64, String), i64>>;

/// The lines of a CSV table or trace (gzip read as it is), header left out.
fn lines_of(path: &Path) -> Result<Vec<String>, String> {
    use std::io::BufRead;
    let name = path.to_string_lossy();
    open(&name)?
        .lines()
        .map(|l| l.map_err(|e| format!("{name}: {e}")))
        .filter(|l| l.as_ref().map_or(true, |l| !l.starts_with('#')))
        .skip(1)
        .collect()
}

/// A number of a table's field.
fn number(field: Option<&&str>, path: &Path) -> Result<i64, String> {
    field
        .and_then(|f| f.parse().ok())
        .ok_or_else(|| format!("{}: not a number: {field:?}", path.display()))
}

/// Our rows of `kind` (`O`, `F`, `W`; `docs/trace-format.md`) by trace tick:
/// the key (player, good) or (0, "") for the object counter, the value the
/// `state` column. Every tick of the trace is present, a tick without such
/// rows as an empty map.
fn ours_by_tick(path: &Path, kind: &str) -> Result<ByTick, String> {
    let mut out = ByTick::new();
    for line in lines_of(path)? {
        let v: Vec<&str> = line.split(',').collect();
        let tick = number(v.get(1), path)? as u64;
        let at = out.entry(tick).or_default();
        if v.first() != Some(&kind) {
            continue;
        }
        let key = if kind == "O" {
            (0, String::new())
        } else {
            (number(v.get(2), path)?, v.get(3).unwrap_or(&"").to_string())
        };
        at.insert(key, number(v.get(11), path)?);
    }
    Ok(out)
}

/// One side table against our trace (`Table`): the first trace tick from 1
/// on whose values differ, among the ticks the recording holds. A table's
/// `tick` is the original's counter, the trace tick less one (TOOL-trace
/// TRACE-4.5).
fn compare_table(root: &Path, traces: &Path, t: &Table) -> Result<Outcome, String> {
    let ours_letter = match t.kind {
        Kind::Objects => "O",
        Kind::Wares => "F",
        Kind::Stocks => "W",
    };
    let ours = ours_by_tick(&traces.join(t.ours.file), ours_letter)?;
    let table = root.join(t.table);
    let trace_tick = |v: &[&str], path: &Path| -> Result<Option<u64>, String> {
        let counter = number(v.first(), path)?;
        Ok(u64::try_from(counter).ok().map(|c| c + 1))
    };
    let mut held = std::collections::BTreeSet::new();
    let ticks = root.join(t.ticks);
    for line in lines_of(&ticks)? {
        let v: Vec<&str> = line.split(',').collect();
        if let Some(tick) = trace_tick(&v, &ticks)? {
            held.insert(tick);
        }
    }
    // The owner of each warehouse, by its object number.
    let mut owners = BTreeMap::new();
    if let Some(file) = t.owners {
        let path = root.join(file);
        for line in lines_of(&path)? {
            let v: Vec<&str> = line.split(',').collect();
            owners.insert(number(v.get(1), &path)?, number(v.get(2), &path)?);
        }
    }
    let mut theirs = ByTick::new();
    for line in lines_of(&table)? {
        let v: Vec<&str> = line.split(',').collect();
        let Some(tick) = trace_tick(&v, &table)? else {
            continue;
        };
        let at = theirs.entry(tick).or_default();
        match t.kind {
            // tick, snap, next_id, ...: the last snapshot of the tick.
            Kind::Objects => {
                at.insert((0, String::new()), number(v.get(2), &table)?);
            }
            // tick, id, owner, good, lying, ...
            Kind::Wares => {
                if v.get(4) == Some(&"1") {
                    let key = (number(v.get(2), &table)?, v[3].to_string());
                    *at.entry(key).or_default() += 1;
                }
            }
            // tick, holder, id, stock, good, amount
            Kind::Stocks => {
                if v.get(1) == Some(&"building") && v.get(3) == Some(&"stock_b") {
                    if let Some(&owner) = owners.get(&number(v.get(2), &table)?) {
                        *at.entry((owner, v[4].to_string())).or_default() +=
                            number(v.get(5), &table)?;
                    }
                }
            }
        }
    }
    let empty = BTreeMap::new();
    let mut outcome = Outcome {
        first: None,
        ticks: 0,
    };
    for tick in held.into_iter().filter(|&t| t >= 1) {
        let Some(mine) = ours.get(&tick) else {
            continue;
        };
        outcome.ticks += 1;
        let mut recorded = theirs.get(&tick).unwrap_or(&empty).clone();
        recorded.retain(|_, v| *v != 0);
        if outcome.first.is_none() && *mine != recorded {
            outcome.first = Some(tick);
        }
    }
    Ok(outcome)
}

/// Where the ratchet lies, under the repository.
pub const RATCHET: &str = "tests/fidelity/ratchet.toml";

/// The ratchet's file: per pair a section, per subsystem its first
/// differing tick or `"equal"` (every compared tick equal).
pub fn ratchet_text(results: &Results) -> String {
    let mut out = String::from(
        "# The fidelity ratchet (docs/fidelity.md, \"The ratchet\"): per pair of our\n\
         # trace and the original's recording, per subsystem, the first trace tick\n\
         # that differs, or \"equal\" when every compared tick is equal. Written by\n\
         # `s2-app fidelity --record`; no number may move earlier, and a number\n\
         # that moves later is written here in the same commit.\n",
    );
    for p in &PAIRS {
        let mine: Vec<_> = SUBSYSTEMS
            .iter()
            .filter_map(|s| results.get(&(p.name, *s)).map(|r| (*s, r)))
            .collect();
        if mine.is_empty() {
            continue;
        }
        out += &format!("\n[{}]\n", p.name);
        for (s, r) in mine {
            match r.first {
                Some(t) => out += &format!("{s} = {t}\n"),
                None => out += &format!("{s} = \"equal\"\n"),
            }
        }
    }
    out
}

/// The ratchet as written: by (pair, subsystem), the first differing tick
/// (`None`: equal). Lines may end in `\r\n` (a Windows checkout).
pub fn read_ratchet(text: &str) -> Result<BTreeMap<(String, String), Option<u64>>, String> {
    let mut out = BTreeMap::new();
    let mut section: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            if !PAIRS.iter().any(|p| p.name == name) {
                return Err(format!("unknown pair [{name}]"));
            }
            section = Some(name.to_string());
            continue;
        }
        let (key, value) = line
            .split_once(" = ")
            .ok_or(format!("not key = value: {line}"))?;
        if !SUBSYSTEMS.contains(&key) {
            return Err(format!("unknown subsystem {key}"));
        }
        let pair = section
            .clone()
            .ok_or(format!("{line}: before any [pair]"))?;
        let first = match value {
            "\"equal\"" => None,
            v => Some(v.parse().map_err(|_| format!("{line}: not a number"))?),
        };
        out.insert((pair, key.to_string()), first);
    }
    Ok(out)
}

/// What the ratchet says of `results`: the regressions (a first differing
/// tick earlier than written, or a subsystem not written) and the
/// improvements (later than written), each as a line.
pub fn check_ratchet(
    written: &BTreeMap<(String, String), Option<u64>>,
    results: &Results,
) -> (Vec<String>, Vec<String>) {
    let show = |v: Option<u64>| v.map_or("equal".to_string(), |t| t.to_string());
    let (mut worse, mut better) = (Vec::new(), Vec::new());
    for (&(pair, subsystem), r) in results {
        let at = format!("[{pair}] {subsystem}");
        let Some(&was) = written.get(&(pair.to_string(), subsystem.to_string())) else {
            worse.push(format!("{at}: {}, not in the ratchet", show(r.first)));
            continue;
        };
        // Equal is later than any tick.
        let rank = |v: Option<u64>| v.unwrap_or(u64::MAX);
        if rank(r.first) < rank(was) {
            worse.push(format!(
                "{at}: {}, the ratchet {}",
                show(r.first),
                show(was)
            ));
        } else if rank(r.first) > rank(was) {
            better.push(format!(
                "{at}: {}, the ratchet {}",
                show(r.first),
                show(was)
            ));
        }
    }
    (worse, better)
}

/// `s2-app fidelity [--root DIR] [--traces DIR] [--fast] [--record]
/// [--make-only]`: make our traces (in `--traces`, by default
/// `target/traces` under the root), compare them with the original's
/// recordings and check the ratchet (`tests/fidelity/ratchet.toml`). With
/// `--fast` only the pairs compared on every push; with `--record` (every
/// pair) the results are written into the ratchet and the record block of
/// `docs/fidelity.md`; with `--make-only` the traces are made and nothing is
/// compared (the Windows build's traces against the Linux build's).
#[expect(clippy::too_many_lines)]
pub fn run(args: &[String]) -> ExitCode {
    let mut root = std::path::PathBuf::from(".");
    let mut traces = None;
    let (mut record, mut fast, mut make_only) = (false, false, false);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--root" if it.len() > 0 => root = it.next().expect("checked").into(),
            "--traces" if it.len() > 0 => {
                traces = Some(std::path::PathBuf::from(it.next().expect("checked")))
            }
            "--record" => record = true,
            "--fast" => fast = true,
            "--make-only" => make_only = true,
            _ => {
                eprintln!("fidelity: unknown argument {arg}");
                return ExitCode::from(2);
            }
        }
    }
    if record && fast {
        eprintln!("fidelity: --record measures every pair, not with --fast");
        return ExitCode::from(2);
    }
    let pairs: Vec<&Pair> = PAIRS.iter().filter(|p| p.fast || !fast).collect();
    let (pairs, absent) = present(&root, &pairs);
    for p in &absent {
        println!("{}: not compared, the recording is not here", p.original);
    }
    if record && !absent.is_empty() {
        eprintln!("fidelity: --record measures every pair, and a recording is not here");
        return ExitCode::from(2);
    }
    let tables: Vec<&Table> = TABLES
        .iter()
        .filter(|t| pairs.iter().any(|p| p.name == t.pair))
        .collect();
    let traces = traces.unwrap_or_else(|| root.join(TRACES));
    eprintln!("fidelity: making our traces in {}", traces.display());
    let ours = if fast {
        ours_of(&pairs, &tables)
    } else {
        ALL_OURS.to_vec()
    };
    if let Err(e) = make(&traces, &ours) {
        eprintln!("fidelity: {e}");
        return ExitCode::from(2);
    }
    if make_only {
        for o in &ours {
            println!("{}", o.file);
        }
        return ExitCode::SUCCESS;
    }
    let measured = match measure(&root, &traces, &pairs, &tables) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("fidelity: {e}");
            return ExitCode::from(2);
        }
    };
    for (name, without, report) in &measured.comparisons {
        println!("{name}:");
        println!("  {}", report.first.as_deref().unwrap_or("the same"));
        if let Some(column) = without {
            println!("  without: {column}");
        }
    }
    let (mut ticks, mut subsystems) = (0, 0);
    for (&(pair, subsystem), r) in &measured.results {
        let first = r.first.map_or("equal".to_string(), |t| t.to_string());
        println!("ratchet [{pair}] {subsystem} = {first} ({} ticks)", r.ticks);
        ticks += r.ticks;
        subsystems += 1;
    }
    println!(
        "ratchet: {} pairs, {} tables, {subsystems} subsystems, {ticks} ticks compared",
        pairs.len(),
        tables.len()
    );
    // The record block holds every pair's measures: printed when every pair
    // was measured.
    if !fast && absent.is_empty() {
        print!("{}", record_text(&measured.measures));
    }
    let ratchet_path = root.join(RATCHET);
    let doc = root.join("docs/fidelity.md");
    if record {
        let written = std::fs::write(&ratchet_path, ratchet_text(&measured.results))
            .map_err(|e| format!("{}: {e}", ratchet_path.display()))
            .and_then(|()| {
                std::fs::read_to_string(&doc)
                    .map_err(|e| e.to_string())
                    .and_then(|t| with_record(&t, &measured.measures))
                    .and_then(|t| std::fs::write(&doc, t).map_err(|e| e.to_string()))
            });
        return match written {
            Ok(()) => {
                println!("{RATCHET} and docs/fidelity.md: written");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("fidelity: {e}");
                ExitCode::from(2)
            }
        };
    }
    let written = std::fs::read_to_string(&ratchet_path)
        .map_err(|e| format!("{}: {e}", ratchet_path.display()))
        .and_then(|t| read_ratchet(&t));
    let written = match written {
        Ok(w) => w,
        Err(e) => {
            eprintln!("fidelity: {e}");
            return ExitCode::from(2);
        }
    };
    let (worse, better) = check_ratchet(&written, &measured.results);
    for r in &worse {
        println!("regression: {r}");
    }
    for r in &better {
        println!("later: {r}");
    }
    if !better.is_empty() {
        println!(
            "{RATCHET}: a first difference moved later; write it in this commit (s2-app fidelity --record)"
        );
    }
    // The record block in docs/fidelity.md, which the README's chart reads.
    if !fast && absent.is_empty() {
        let recorded = std::fs::read_to_string(&doc)
            .map_err(|e| e.to_string())
            .and_then(|t| read_record(&t));
        match recorded {
            Ok(recorded) if recorded == measured.measures => {
                println!("docs/fidelity.md: the same");
            }
            Ok(recorded) => {
                for r in regressions(&recorded, &measured.measures) {
                    println!("regression: docs/fidelity.md {r}");
                }
                println!("docs/fidelity.md: differs (s2-app fidelity --record writes it)");
            }
            Err(e) => {
                eprintln!("docs/fidelity.md: {e}");
                return ExitCode::from(2);
            }
        }
    }
    if worse.is_empty() && better.is_empty() {
        println!("{RATCHET}: holds");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Our traces are made from the game data first: about 700 000 ticks of
    // game, a few minutes in a release build and far longer in a debug one,
    // so a debug build leaves it out (`cargo test --release -p s2-app
    // fidelity`; CI runs `s2-app fidelity`, which checks the same).
    // spec: SIM-RNG-2.5, TOOL-trace TRACE-4.3, 4.4, 4.5, 4.6, 4.7 (the original's traces and side tables against ours, made by the program as it is; fails when a first differing tick moves earlier than the ratchet, or later without the ratchet written)
    #[test]
    #[cfg_attr(debug_assertions, ignore = "a debug build is too slow")]
    fn the_ratchet_holds() {
        if std::env::var_os("S2_GAME_DIR").is_none() {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            return;
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let traces = std::env::temp_dir().join(format!("s2-fidelity-{}", std::process::id()));
        let all: Vec<&Pair> = PAIRS.iter().collect();
        let (pairs, _) = present(&root, &all);
        let tables: Vec<&Table> = TABLES
            .iter()
            .filter(|t| pairs.iter().any(|p| p.name == t.pair))
            .collect();
        make(&traces, &ours_of(&pairs, &tables)).expect("our traces");
        let measured = measure(&root, &traces, &pairs, &tables);
        std::fs::remove_dir_all(&traces).ok();
        let measured = measured.expect("the traces");
        print!("{}", ratchet_text(&measured.results));
        let text = std::fs::read_to_string(root.join(RATCHET)).expect("the ratchet");
        let written = read_ratchet(&text).expect("the ratchet");
        let (worse, better) = check_ratchet(&written, &measured.results);
        assert!(
            worse.is_empty(),
            "a first differing tick moved earlier: {}",
            worse.join("; ")
        );
        assert!(
            better.is_empty(),
            "a first differing tick moved later; write the ratchet (s2-app fidelity --record): {}",
            better.join("; ")
        );
        let text =
            std::fs::read_to_string(root.join("docs/fidelity.md")).expect("docs/fidelity.md");
        let recorded = read_record(&text).expect("the record");
        assert_eq!(
            regressions(&recorded, &measured.measures),
            Vec::<String>::new()
        );
    }

    // spec: none (the fidelity record's own format)
    #[test]
    fn the_record_round_trips() {
        let mut m = Measures::new();
        m.insert("first-differing-tick", 7);
        m.insert("generator-matching-ticks", 2);
        let text = format!("text before\n\n{}\ntext after\n", record_text(&m));
        assert_eq!(read_record(&text), Ok(m.clone()));
        assert_eq!(read_record(&text.replace('\n', "\r\n")), Ok(m.clone()));
        let mut later = m.clone();
        later.insert("first-differing-tick", 9);
        let rewritten = with_record(&text, &later).unwrap();
        assert_eq!(read_record(&rewritten), Ok(later));
        assert!(rewritten.starts_with("text before\n\n```fidelity\n"));
        assert!(rewritten.ends_with("```\n\ntext after\n"));
        let mut earlier = m.clone();
        earlier.insert("first-differing-tick", 6);
        assert_eq!(regressions(&m, &earlier).len(), 1);
        assert!(regressions(&earlier, &m).is_empty());
        // Recorded as never differing, now differing: a regression.
        let mut none = m.clone();
        none.remove("first-differing-tick");
        assert_eq!(regressions(&none, &m).len(), 1);
    }

    // spec: none (the ratchet's own format and rule, docs/fidelity.md)
    #[test]
    fn the_ratchet_round_trips_and_moves_one_way() {
        let mut results = Results::new();
        let at = |first, ticks| Outcome { first, ticks };
        results.insert(("default", "settlers"), at(None, 40_000));
        results.insert(("default", "generator"), at(Some(300), 40_000));
        results.insert(("dense-6000", "stocks"), at(Some(101), 5944));
        let text = ratchet_text(&results);
        assert!(text.contains("\n[default]\nsettlers = \"equal\"\ngenerator = 300\n"));
        let written = read_ratchet(&text.replace('\n', "\r\n")).unwrap();
        assert_eq!(written.len(), 3);
        assert_eq!(check_ratchet(&written, &results), (vec![], vec![]));
        // Earlier: a regression; later or equal where a tick was: better.
        let mut moved = results.clone();
        moved.insert(("default", "generator"), at(Some(299), 40_000));
        moved.insert(("dense-6000", "stocks"), at(None, 5944));
        let (worse, better) = check_ratchet(&written, &moved);
        assert_eq!(worse, vec!["[default] generator: 299, the ratchet 300"]);
        assert_eq!(better, vec!["[dense-6000] stocks: equal, the ratchet 101"]);
        // Equal before, differing now: a regression; a new subsystem too.
        let mut new = results.clone();
        new.insert(("default", "settlers"), at(Some(40_000), 40_000));
        new.insert(("default", "soldiers"), at(None, 40_000));
        let (worse, _) = check_ratchet(&written, &new);
        assert_eq!(worse.len(), 2);
        assert!(read_ratchet("[nowhere]\nsettlers = 1\n").is_err());
        assert!(read_ratchet("[default]\nweather = 1\n").is_err());
    }

    // Every key of the record block is written by exactly one pair, in the
    // order scripts/metrics.py reads them; every trace of ours is read.
    // spec: none (the fidelity record's own format)
    #[test]
    fn every_record_key_has_its_pair() {
        let report = DiffReport {
            first_tick: Some(5),
            tallies: [
                (
                    "7bff15ce".to_string(),
                    crate::trace::Tally {
                        first: Some(5),
                        ..Default::default()
                    },
                ),
                (
                    "buildings".to_string(),
                    crate::trace::Tally {
                        first: Some(6),
                        ..Default::default()
                    },
                ),
                (
                    "generator".to_string(),
                    crate::trace::Tally {
                        first: Some(7),
                        compared: 9,
                        ..Default::default()
                    },
                ),
            ]
            .into(),
            ..DiffReport::default()
        };
        let mut seen: Vec<&&str> = Vec::new();
        for p in &PAIRS {
            let mut m = Measures::new();
            record_of(p, &report, &mut m);
            assert!(!m.is_empty(), "{}", p.name);
            seen.extend(KEYS.iter().filter(|k| m.contains_key(*k)));
        }
        assert_eq!(seen, KEYS.iter().collect::<Vec<_>>());
        let all = ours_of(
            &PAIRS.iter().collect::<Vec<_>>(),
            &TABLES.iter().collect::<Vec<_>>(),
        );
        let files = |o: &[&Ours]| o.iter().map(|o| o.file).collect::<Vec<_>>();
        assert_eq!(files(&all), files(&ALL_OURS));
    }

    // TOOL-trace TRACE-4.3, 4.5: a side table's tick is the original's
    // counter, one less than the trace tick; the first tick whose values
    // differ counts, among the ticks the recording holds.
    // spec: TOOL-trace TRACE-4.3, TOOL-trace TRACE-4.5, TOOL-trace TRACE-4.7
    #[test]
    fn a_side_table_is_compared_by_trace_tick() {
        let dir = std::env::temp_dir().join(format!("s2-fidelity-table-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("specs")).unwrap();
        let header = "kind,tick,id,type,x,y,fine_x,fine_y,animation,clip_time,job,state,progress";
        let ours = format!(
            "# s2-trace 1\n{header}\nO,0,objects,,,,,,,,,90186,\nO,1,objects,,,,,,,,,90187,\n\
             F,1,1,c5c945a3,,,,,,,,2,\nO,2,objects,,,,,,,,,90188,\nO,3,objects,,,,,,,,,90190,\n"
        );
        std::fs::write(dir.join("ours.csv"), ours).unwrap();
        std::fs::write(
            dir.join("specs/counter.csv"),
            "tick,snap,next_id\n-1,0,0\n0,1,90187\n1,2,90188\n2,3,90189\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("specs/wares.csv"),
            "tick,id,owner,good,lying\n0,90208,1,c5c945a3,1\n0,90209,1,c5c945a3,1\n0,90210,0,c5c945a3,0\n",
        )
        .unwrap();
        const OURS_T: Ours = Ours {
            file: "ours.csv",
            args: &[],
        };
        let table = |kind, table| Table {
            pair: "dense-6000",
            kind,
            ours: &OURS_T,
            table,
            ticks: "specs/counter.csv",
            owners: None,
        };
        let objects = compare_table(&dir, &dir, &table(Kind::Objects, "specs/counter.csv"));
        let wares = compare_table(&dir, &dir, &table(Kind::Wares, "specs/wares.csv"));
        std::fs::remove_dir_all(&dir).ok();
        // Trace ticks 1 to 3; 3 differs (90190 against 90189).
        assert_eq!(
            objects,
            Ok(Outcome {
                first: Some(3),
                ticks: 3
            })
        );
        // Tick 1 equal (two wares of player 1 lying), tick 2 (none recorded, none of ours) equal too.
        assert_eq!(
            wares,
            Ok(Outcome {
                first: None,
                ticks: 3
            })
        );
    }
}
