//! `SettlersSystem`: the six lists of settlers, with the state of each one's
//! work and his movement (FMT-SAV-3.5).

use super::{count_of, cursor, fine, good, id, peek, records, some_id, Failed, SaveGame};
use crate::s2m::{FieldPos, Reader, S2mError};

/// The six settler lists, in their order (FMT-SAV-3.5).
pub const SETTLER_LISTS: [&str; 6] = [
    "workers",
    "constructors",
    "carriers",
    "bulldozers",
    "soldiers",
    "specialists",
];

/// What a settler is doing, as [`SavedSettler::state`] numbers it: the ones a
/// game is rebuilt from (FMT-SAV-3.5a).
pub mod state {
    /// Walking to a warehouse to be taken in.
    pub const GOING_HOME: u32 = 3;
    /// On his way to the building or site his own link names.
    pub const GOING_TO_WORK: u32 = 4;
    /// A constructor at his site.
    pub const AT_SITE: u32 = 32;
    /// A worker's main job: producing inside, or resting, walking out and
    /// working at his spot.
    pub const MAIN_JOB: u32 = 33;
    /// A worker's other job out on the land: a farmer sowing, a shipwright at
    /// his ship.
    pub const OTHER_JOB: u32 = 34;
    /// A worker taking his product out, then walking in and resting.
    pub const BRING_HOME: u32 = 36;
    /// A worker walking back without a product, then resting.
    pub const BACK_AND_REST: u32 = 37;
    /// An idle carrier, on his road or on his way to it.
    pub const CARRIER_IDLE: u32 = 27;
    /// An idle carrier walking back along his road to his idle field.
    pub const CARRIER_BACK: u32 = 28;
    /// A carrier putting his ware down at the flag he carried it to.
    pub const CARRIER_PUT_DOWN: u32 = 31;
}

/// How far a worker's harvest, plant, hunter or ship state has come, and a
/// constructor's work state: its step number (FMT-SAV-3.5a, 3.5b).
pub mod step {
    /// Inside, waiting for a target.
    pub const WAITING: u32 = 7;
    /// On his way out to his building's flag.
    pub const WALKING_OUT: u32 = 8;
    /// On his way from the flag to the target.
    pub const TO_TARGET: u32 = 9;
    /// Working at the target; a constructor in a running unit.
    pub const WORKING: u32 = 10;
    /// A constructor on his approach to the site, no unit started.
    pub const APPROACHING: u32 = 13;
}

/// A settler: its owner and own id (FMT-SAV-3.5).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedSettler {
    /// The list's `u32`: the owner's player index, for every kind (FMT-SAV-3.5).
    pub owner: u32,
    pub id: u64,
    /// FMT-SAV-3.5a: the profession id, a good id of `Jobs.lua`; a soldier's
    /// rank (3.5c).
    pub profession: u32,
    /// The carried ware of a carrier (FMT-SAV-3.5d).
    pub carried: Option<u32>,
    /// A soldier's `SettlersLivePoints` (FMT-SAV-3.5c).
    pub live_points: Option<LivePoints>,
    /// A soldier's links and the steps of his fight objects (FMT-SAV-3.5c,
    /// 3.7a).
    pub soldier: Option<SavedSoldier>,
    /// Where it stands and its step (FMT-SAV-3.5h).
    pub movement: SavedMovement,
    /// FMT-SAV-3.5a (Q-257): its `SettlersAnimation`.
    pub animation: SavedAnimation,
    /// FMT-SAV-3.5a: the current state number, one of [`state`] or
    /// another (33 to 38 are a worker's job states).
    pub state: u32,
    /// The `ref` after the animation: the package it has claimed or carries
    /// (FMT-SAV-3.5a).
    pub package: Option<u64>,
    /// FMT-SAV-3.5b, 3.5e: a worker's building (his first `ref`), a
    /// constructor's or bulldozer's site (its `ref`).
    pub home: Option<u64>,
    /// FMT-SAV-3.5a (e): a constructor's work state: c, the construction
    /// positions ordered so far in the running unit; r, the ticks left of the
    /// 55-tick step; and the step (13 approaching, 10 working).
    pub site_work: Option<[u32; 3]>,
    /// FMT-SAV-3.5a (e): the work state's first `u32`: while he approaches the
    /// site (step 13) the approach's leg, 1 on the way out to the far point, 2
    /// on the way back to the flag field's sample (a working constructor keeps
    /// 2).
    pub site_leg: Option<u32>,
    /// FMT-SAV-3.5a (b), 3.5b: a worker's hunter state (the last of the
    /// twelve): the walk to the animal's step (0 the free walk to its walk
    /// goal, 1 the lattice walk to it), the wait's countdown and the hunt step
    /// (7 waiting inside, 8 walking out, 9 walking to the animal, 10 working at
    /// it).
    pub hunt: Option<SavedHunt>,
    /// FMT-SAV-3.5a (b), 3.5b: a worker's harvest state (the second of the
    /// twelve; the farmer's harvest step): the walk out's leg (1 the door step
    /// onto the farm's field, 0 the walk to the flag), the wait's countdown and
    /// the step (7 waiting inside for a target, 8 walking out, 9 walking to the
    /// target, 10 working).
    pub harvest: Option<SavedHunt>,
    /// FMT-SAV-3.5a (c), TRN-FREE-6.4 step 4: the going-home record's wander
    /// failure count, the `u32` before the record's own step (the third of the
    /// common part's 4 x `u32`; 15 .. 22 for the beaten player of the 2023
    /// sample, 0 for a settler not wandering).
    pub home_failures: u32,
    /// A worker's bring-home state's second `u32`, the ticks the rest after a
    /// product brought home has run (FMT-SAV-3.5b).
    pub rest_count: Option<u32>,
    /// A worker's flag-and-rest state's second `u32`, the ticks the rest after
    /// a trip without a product has run (FMT-SAV-6.13).
    pub trip_rest_count: Option<u32>,
    /// FMT-SAV-6.2: a worker's plant state: the countdown left and the step
    /// (7 waiting inside for his next spot search).
    pub plant: Option<(f32, u32)>,
    /// FMT-SAV-6.12: a shipwright's ship-mode state: the work step's
    /// countdown and the step (10 working at the ship).
    pub ship_mode: Option<(u32, u32)>,
}

/// FMT-SAV-3.5c: a soldier's four links and the steps of the fight objects it
/// carries: the walk to the target (22 done), the attack object (27, 27 in a
/// duel; 14, 27 walking to a new waiting field; 0, 0 not yet paired), the
/// defend object (27, 27 defending at the door), the walk out and the return (0
/// in the samples); `defending` is the `bool` after the defended building's
/// `ref`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SavedSoldier {
    pub home: Option<u64>,
    pub attack_target: Option<u64>,
    pub opponent: Option<u64>,
    pub defended: Option<u64>,
    pub defending: bool,
    pub walk_to_target: u32,
    pub attack: [u32; 2],
    pub defend: [u32; 2],
    pub walk_out: [u32; 2],
    pub back: [u32; 2],
}

/// FMT-SAV-3.5a (Q-257): a settler's animation record: the ticks left of the
/// running request (down by 1 a tick), the total of the last request (kept
/// after it ends) and its code (0 none, 2 put down, 3 pick up, 4 / 5 / 6 work
/// loops 0 / 1 / 2, 7 hit).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SavedAnimation {
    pub left: f32,
    pub total: f32,
    pub code: u32,
}

impl SavedAnimation {
    /// The ticks left of a put-down that runs: its count of ticks left goes
    /// below 0 in the last of them (FMT-SAV-6.17a a).
    pub fn put_down_left(&self) -> Option<u32> {
        (self.code == 2 && self.left > 0.0).then(|| self.left.ceil() as u32)
    }

    /// No animation runs.
    pub fn is_none(&self) -> bool {
        self.code == 0
    }

    /// The ticks left of the work loop (0 or 1) that runs, if one does and has
    /// at least a tick left.
    pub fn work_left(&self) -> Option<u32> {
        let left = self.left.round();
        (matches!(self.code, 4 | 5) && left >= 1.0).then_some(left as u32)
    }
}

/// FMT-SAV-3.5a (b): a worker's hunter state; the harvest state has the same
/// fields, its first `u32` the walk out's leg in `walk_step`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedHunt {
    pub walk_step: u32,
    pub countdown: f32,
    pub step: u32,
}

/// FMT-SAV-3.5h (Q-257 a): a settler's place: its current field (the
/// closing field cursor), `Movement Rough`'s four cursors (the step's start
/// and goal fields, the current field, the walk's target), the step's
/// progress (-1 when no step runs, else 0 to 1), the walk's stop-short count
/// and its free path.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedMovement {
    pub field: Option<FieldPos>,
    pub rough: [Option<FieldPos>; 4],
    pub progress: f32,
    /// FMT-SAV-3.5h: the `u32` after the interpolator, the walk's stop-short
    /// count k of TRN-FREE-4.2 (1 for a worker walking out to his object's
    /// field, 2 on the hunter's lattice walk, else 0).
    pub stop_short: u32,
    /// FMT-SAV-3.5h `Path`'s kind: 1 a free path, 2 a street path, 0 none.
    pub path_kind: u32,
    /// FMT-SAV-3.5a (b): the free path's fields while its `Movement Path Base`
    /// is active, from the walk's target back to its start (empty otherwise),
    /// and the index of the field the running step goes to (the one after it in
    /// the list is where the step started).
    pub free_path: Vec<FieldPos>,
    pub free_index: u32,
    /// FMT-SAV-3.5a (b, Q-257): the fine flag: set while the settler is on the
    /// fine lattice (his field then follows the fine cursor).
    pub fine_on: bool,
    /// The four fine cursors (height samples), as the rough ones: the step's
    /// start, its goal, the current point and the walk's target.
    pub fine: [Option<(u32, u32)>; 4],
    /// `Movement Fine Path`: the walk's points from the target back to the
    /// start, and the index of the point the running step goes to.
    pub fine_path: Vec<(u32, u32)>,
    pub fine_index: u32,
    /// The closing fine cursor: where the settler stands.
    pub fine_at: Option<(u32, u32)>,
    /// The interpolator's progress per tick (0.09 on the fine lattice).
    pub per_tick: f32,
}

/// `SettlersLivePoints`: health on the rank's own scale, 1 up to its maximum,
/// and the counter that heals a point (FMT-SAV-3.5c).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LivePoints {
    pub health: f32,
    pub healing: u32,
}

/// `SettlersSystem` and its six lists (FMT-SAV-3.5).
pub(super) fn settlers(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("SettlersSystem", 0)?;
    r.bool()?;
    for (list, what) in save.settlers.iter_mut().zip(SETTLER_RECORDS) {
        records(r, what, list, |r| {
            let owner = r.u32()?;
            settler(r, owner)
        })?;
    }
    Ok(())
}

/// A record of each settler list, as a problem names it.
const SETTLER_RECORDS: [&str; 6] = [
    "worker",
    "constructor",
    "carrier",
    "bulldozer",
    "soldier",
    "specialist",
];

/// The class of the settler object, by its marker (FMT-SAV-3.5).
const SETTLER_CLASSES: [&str; 6] = [
    "SettlersWorker",
    "SettlersConstructor",
    "SettlersCarrier",
    "SettlersBulldozer",
    "SettlersSoldier",
    "SettlersSpecialist",
];

/// One settler: the part of its class, then the part every class has
/// (FMT-SAV-3.5b to 3.5f, 3.5a).
fn settler(r: &mut Reader, owner: u32) -> Result<SavedSettler, S2mError> {
    let offset = r.pos;
    let class = peek(r, &SETTLER_CLASSES).ok_or(S2mError::WrongSection {
        offset,
        expected: "a settler class",
    })?;
    let mut s = SavedSettler {
        owner,
        ..SavedSettler::default()
    };
    match class {
        "SettlersWorker" => worker(r, &mut s)?,
        "SettlersConstructor" => constructor(r, &mut s)?,
        "SettlersCarrier" => carrier(r, &mut s)?,
        "SettlersBulldozer" => bulldozer(r, &mut s)?,
        "SettlersSoldier" => soldier(r, &mut s)?,
        _ => specialist(r)?,
    }
    common_part(r, &mut s)?;
    Ok(s)
}

/// `count` values the game is not rebuilt from.
fn skip(r: &mut Reader, count: usize) -> Result<(), S2mError> {
    for _ in 0..count {
        r.u32()?;
    }
    Ok(())
}

/// `SettlersWorker`: his building, then his twelve states, in this order, of
/// which those are kept that he can be saved in the middle of (FMT-SAV-3.5b).
fn worker(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("SettlersWorker", 1)?;
    s.home = some_id(r)?;
    id(r)?;
    enter_building_state(r)?;
    s.harvest = Some(harvest_state(r)?);
    fisher_state(r)?;
    s.rest_count = Some(bring_home_state(r)?);
    shipyard_carry_state(r)?;
    s.trip_rest_count = Some(flag_and_rest_state(r)?);
    s.plant = Some(plant_state(r)?);
    produce_flag_state(r)?;
    unnamed_state(r)?;
    catapult_shot_state(r)?;
    s.ship_mode = Some(ship_mode_state(r)?);
    s.hunt = Some(hunter_state(r)?);
    Ok(())
}

fn enter_building_state(r: &mut Reader) -> Result<(), S2mError> {
    skip(r, 2)
}

/// The leg of the walk out, the countdown and the harvest step
/// (FMT-SAV-3.5a b).
fn harvest_state(r: &mut Reader) -> Result<SavedHunt, S2mError> {
    let leg = r.u32()?;
    r.u32()?;
    Ok(SavedHunt {
        walk_step: leg,
        countdown: r.f32()?,
        step: r.u32()?,
    })
}

fn fisher_state(r: &mut Reader) -> Result<(), S2mError> {
    cursor(r)?;
    skip(r, 2)
}

/// Its second value, the ticks the rest has run.
fn bring_home_state(r: &mut Reader) -> Result<u32, S2mError> {
    r.u32()?;
    let rest = r.u32()?;
    skip(r, 4)?;
    good(r)?;
    skip(r, 2)?;
    Ok(rest)
}

fn shipyard_carry_state(r: &mut Reader) -> Result<(), S2mError> {
    skip(r, 6)?;
    good(r)?;
    skip(r, 1)
}

/// The ticks the rest has run (FMT-SAV-6.13).
fn flag_and_rest_state(r: &mut Reader) -> Result<u32, S2mError> {
    skip(r, 2)?;
    let rest = r.u32()?;
    skip(r, 2)?;
    Ok(rest)
}

/// The countdown and the step (FMT-SAV-6.2).
fn plant_state(r: &mut Reader) -> Result<(f32, u32), S2mError> {
    let countdown = r.f32()?;
    cursor(r)?;
    skip(r, 2)?;
    Ok((countdown, r.u32()?))
}

fn produce_flag_state(r: &mut Reader) -> Result<(), S2mError> {
    r.bool()?;
    Ok(())
}

/// The one of the twelve whose job the spec does not name.
fn unnamed_state(r: &mut Reader) -> Result<(), S2mError> {
    skip(r, 1)
}

fn catapult_shot_state(r: &mut Reader) -> Result<(), S2mError> {
    skip(r, 1)
}

/// The countdown of the work step, and the step (FMT-SAV-6.12).
fn ship_mode_state(r: &mut Reader) -> Result<(u32, u32), S2mError> {
    skip(r, 3)?;
    let countdown = r.u32()?;
    r.f32()?;
    Ok((countdown, r.u32()?))
}

/// The step of the walk to the animal, the countdown and the hunt step; the
/// step of the walk out before them is not kept (FMT-SAV-3.5a b).
fn hunter_state(r: &mut Reader) -> Result<SavedHunt, S2mError> {
    r.u32()?;
    Ok(SavedHunt {
        walk_step: r.u32()?,
        countdown: r.f32()?,
        step: r.u32()?,
    })
}

/// `SettlersConstructor`: his work state and his site (FMT-SAV-3.5e).
fn constructor(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("SettlersConstructor", 0)?;
    r.u32()?;
    s.site_leg = Some(r.u32()?);
    let ordered = r.u32()?;
    let left = r.u32()?;
    r.f32()?;
    let work_step = r.u32()?;
    s.site_work = Some([ordered, left, work_step]);
    s.home = some_id(r)?;
    Ok(())
}

/// `SettlersCarrier`: the ware he carries (FMT-SAV-3.5d).
fn carrier(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("SettlersCarrier", 0)?;
    skip(r, 7)?;
    s.carried = good(r)?;
    r.bool()?;
    id(r)?;
    Ok(())
}

/// `SettlersBulldozer`: his site (FMT-SAV-3.5e).
fn bulldozer(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("SettlersBulldozer", 0)?;
    skip(r, 2)?;
    s.home = some_id(r)?;
    Ok(())
}

/// `SettlersSoldier`: his links, the steps of his fight objects and his health
/// (FMT-SAV-3.5c).
fn soldier(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("SettlersSoldier", 3)?;
    skip(r, 2)?;
    let home = some_id(r)?;
    let attack_target = some_id(r)?;
    let opponent = some_id(r)?;
    r.u32()?;
    s.soldier = Some(SavedSoldier {
        home,
        attack_target,
        opponent,
        walk_to_target: r.u32()?,
        attack: [r.u32()?, r.u32()?],
        defend: [r.u32()?, r.u32()?],
        walk_out: [r.u32()?, r.u32()?],
        back: [r.u32()?, r.u32()?],
        defended: some_id(r)?,
        defending: r.bool()?,
    });
    r.marker("SettlersLivePoints", 0)?;
    s.live_points = Some(LivePoints {
        health: r.f32()?,
        healing: r.u32()?,
    });
    Ok(())
}

/// `SettlersSpecialist` (FMT-SAV-3.5f).
fn specialist(r: &mut Reader) -> Result<(), S2mError> {
    r.marker("SettlersSpecialist", 0)?;
    cursor(r)?;
    r.u32()?;
    id(r)?;
    Ok(())
}

/// `Settlers Settler`, the part every class has: the movement, the animation,
/// the package, the profession, the state and the going-home record
/// (FMT-SAV-3.5a).
fn common_part(r: &mut Reader, s: &mut SavedSettler) -> Result<(), S2mError> {
    r.marker("Settlers Settler", 0)?;
    s.id = id(r)?;
    s.movement = movement(r)?;
    r.marker("SettlersAnimation", 1)?;
    s.animation = SavedAnimation {
        left: r.f32()?,
        total: r.f32()?,
        code: r.u32()?,
    };
    s.package = some_id(r)?;
    s.profession = r.u32()?;
    s.state = r.u32()?;
    // The tail of the going-home record: the wander step's counter, the wander
    // failure count, the record's own step.
    skip(r, 2)?;
    s.home_failures = r.u32()?;
    skip(r, 2)?;
    id(r)?;
    Ok(())
}

/// FMT-SAV-3.5h `Movement Path Base` (v1): while active, its fields (from
/// the target back to the start) and the index of the running step's goal.
pub(super) fn path_base(r: &mut Reader) -> Result<Option<(Vec<FieldPos>, u32)>, S2mError> {
    r.marker("Movement Path Base", 1)?;
    if !r.bool()? {
        return Ok(None);
    }
    let fields = count_of(r, cursor)?.into_iter().flatten().collect();
    r.bool()?;
    let index = r.u32()?;
    r.bool()?;
    Ok(Some((fields, index)))
}

/// FMT-SAV-3.5h `MovementMovement` (v1).
fn movement(r: &mut Reader) -> Result<SavedMovement, S2mError> {
    let mut m = SavedMovement {
        progress: -1.0,
        ..Default::default()
    };
    r.marker("MovementMovement", 1)?;
    r.marker("Movement Rough", 0)?;
    r.bool()?;
    for rough in &mut m.rough {
        *rough = cursor(r)?;
    }
    r.marker("Path", 0)?;
    m.path_kind = r.u32()?;
    cursor(r)?;
    r.marker("Movement Free Path", 0)?;
    r.bool()?;
    if let Some((fields, index)) = path_base(r)? {
        (m.free_path, m.free_index) = (fields, index);
    }
    r.marker("Movement Street Path", 0)?;
    r.bool()?;
    r.bool()?;
    r.bool()?;
    r.u32()?;
    cursor(r)?;
    count_of(r, cursor)?;
    id(r)?;
    r.bool()?;
    r.bool()?;
    // Without marker.
    m.fine_on = r.bool()?;
    for fine_cursor in &mut m.fine {
        *fine_cursor = fine(r)?;
    }
    r.marker("Movement Fine Path", 0)?;
    r.bool()?;
    m.fine_path = count_of(r, fine)?.into_iter().flatten().collect();
    r.bool()?;
    m.fine_index = r.u32()?;
    if peek(r, &["Movement Interpolator"]).is_some() {
        r.marker("Movement Interpolator", 0)?;
        m.progress = r.f32()?;
        r.f32()?;
        m.per_tick = r.f32()?;
    }
    m.stop_short = r.u32()?;
    m.fine_at = fine(r)?;
    r.bool()?;
    m.field = cursor(r)?;
    Ok(m)
}
