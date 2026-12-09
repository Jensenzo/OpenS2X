//! Production: deposits and tree growth, the woodcutter, stonemason and
//! forester (`specs/ECO-outdoor-workers.md`), the workshop cycle
//! (`specs/ECO-worker-cycle.md`) and its input orders
//! (`specs/ECO-requests-dispatch.md` ECO-REQ-4.2, 4.3).
//!
//! Walking over open ground is the free walk of `specs/TRN-free-walk.md`
//! ([`World::free_walk`]), with the fine approach of TRN-FREE-5.
//!
//! This file holds the types of the game state and the plain views of them. The
//! rules are in the files beside it:
//!
//! - `work`: the workers' cycles
//! - `walks`: out to the spot, the fine approach and back
//! - `search`: the searches for targets and planting spots
//! - `deposits`: deposits made, growing, worked at and removed
//! - `fishing`, `ships`: the fisherman's and the shipwright's own rules
//! - `resume`: workers taken over from one of the original's saves

#![warn(missing_docs)]

use crate::grid::Point;
use crate::movement;
use crate::{Target, Tick, World};

mod deposits;
mod fishing;
mod resume;
mod search;
mod ships;
mod walks;
mod work;

/// GFX-ANIM-3.8: the woodcutter's work arms a removal timer on his tree this
/// many ticks after the work's end (60 for the 55-tick work); ECO-OUT-3.5 reads
/// it as the fall's start.
pub const FALL_AFTER_WORK: Tick = 5;
/// ECO-OUT-3.11, in hundredths: a building with no value yet (a type
/// without a product, the forester's hut) gets 0.5 from its first product;
/// each product adds 0.25, up to 1.0. A type with a product has 0.5 from its
/// site's placement (ECO-OUT T26).
pub(crate) const PRODUCTIVITY_FIRST: i32 = 50;
/// ECO-OUT-3.11 (AI-MIL T24): the float32 statistics value: 0.5 to start,
/// +0.25 a product up to 1.0, -0.05 a fall down to 0.
pub(crate) const STAT_FIRST: f32 = 0.5;
pub(crate) const STAT_FALL: f32 = 0.05;

/// Which work cycle a building's worker runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WorkCycle {
    /// None modelled: the worker stays inside.
    #[default]
    None,
    /// ECO-WORK-3, ECO-PROD: inputs to product inside the building.
    Workshop,
    /// A workshop cycle whose worker eats food and takes ore from the ground
    /// (ECO-PROD-2.2, 3.3).
    Mine,
    /// Woodcutter and stonemason (ECO-OUT-3).
    Gatherer,
    /// ECO-OUT-4
    Forester,
    /// Harvest a ripe grain field or sow one (ECO-FOOD-3).
    Farm,
    /// ECO-FOOD-4
    Fisher,
    /// ECO-FOOD-5
    Hunter,
    /// The workshop cycle, then a donkey settler at the door (ECO-FOOD-6).
    DonkeyFarm,
    /// Boats (workshop cycle) or ship work trips (ECO-FOOD-7).
    Shipyard,
}

impl WorkCycle {
    /// ECO-WORK-3.1a: the cycles whose worker works inside the building
    /// (workshop, mine, donkey farm, shipyard).
    pub fn works_inside(self) -> bool {
        matches!(
            self,
            WorkCycle::Workshop | WorkCycle::Mine | WorkCycle::DonkeyFarm | WorkCycle::Shipyard
        )
    }
}

/// A deposit type (`deposits.lua`, ECO-OUT-1.3, 1.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepositKind {
    /// The number its deposits name it by.
    pub id: u32,
    /// The good harvested from it.
    pub good: Option<u32>,
    /// `dp_nextDeposit`: what a stone pile becomes after one stone.
    pub next: Option<u32>,
    /// `dp_setElevationSize` (default 1): lattice steps the fine approach
    /// stops short (TRN-FREE-5.2).
    pub elevation: u32,
    /// ECO-OUT-6.2: ticks from planting until it is ripe (1001 for trees).
    pub grow_ticks: u32,
    /// `dp_setBlocking`: also sets Blocked on its field (ECO-OUT-1.5).
    pub blocking: bool,
    /// `dp_setLifeTime` (ECO-OUT-6.5): ticks it lasts unreserved, if any.
    pub life_time: Option<u32>,
    /// `dp_setNeedForPlantablePattern` (ECO-FOOD-3.3).
    pub needs_plantable: bool,
    /// `dp_setRandomFinePosOffsetState` (default on): a new deposit stands one
    /// lattice step off its field's sample (TRN-FREE-5.4).
    pub random_offset: bool,
}

/// Where a deposit is in its life (ECO-OUT-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepositState {
    /// Created by a forester, not growing yet (ECO-OUT-4.5).
    Sapling,
    /// Growing, ripe from tick `ripe_at` on (ECO-OUT-6.2).
    Growing {
        /// The tick it is ripe from.
        ripe_at: Tick,
    },
    /// ECO-OUT-6.4: being removed since tick `since` (its counter is 20
    /// - (gone_at - t) at the end of tick t); gone in tick `gone_at`.
    Removing {
        /// The tick the removal began in.
        since: Tick,
        /// The tick it is gone in.
        gone_at: Tick,
    },
}

/// A worker's place on the height lattice (TRN-FREE-5), see
/// [`World::fine_position`].
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FinePosition {
    /// The sample last reached.
    pub at: Point,
    /// The sample walked toward.
    pub next: Option<Point>,
    /// The bits of the step's float32 progress (TRN-MOVE-2.1, 2.5).
    pub progress_bits: u32,
    /// The lattice direction faced: of the step, else toward the object.
    pub facing: Option<u8>,
}

impl FinePosition {
    /// The step's progress, 0 to 1.
    pub fn progress(&self) -> f32 {
        f32::from_bits(self.progress_bits)
    }

    /// The step's progress in millionths.
    pub fn progress_millionths(&self) -> u32 {
        (f64::from(self.progress()) * f64::from(crate::movement::ONE)) as u32
    }
}

/// A tree, stone pile or other deposit on a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deposit {
    /// Its kind, a [`DepositKind::id`].
    pub kind: u32,
    /// Its exact position, a sample of the height lattice (TRN-FREE-5.1).
    pub position: Point,
    /// Whether it grows or is being removed.
    pub state: DepositState,
    /// The building it is reserved for (ECO-OUT-2.6).
    pub reserved_by: Option<Target>,
    /// Ticks of life left while it is not reserved (ECO-OUT-6.5).
    pub life_left: Option<u32>,
}

impl Deposit {
    /// Fully grown and not being removed (ECO-OUT-1.3).
    pub fn ripe(&self, now: Tick) -> bool {
        matches!(self.state, DepositState::Growing { ripe_at } if now >= ripe_at)
    }
}

/// What the forester needs to know about a field's terrain (ECO-OUT-4.3,
/// 4.5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ground {
    /// Neither mining ground nor harbour ground.
    pub plantable: bool,
    /// `pa_setForPlanting`: where grain may be sown (ECO-OUT-4.3).
    pub for_planting: bool,
    /// `pa_setTreeType`: 0 to 3, or none.
    pub tree_type: Option<u8>,
}

/// A worker's step in its cycle.
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// Starting the cycle (ECO-OUT-3.1, 4.1; ECO-WORK-3.10).
    Begin,
    /// ECO-WORK-3.1
    WaitInputs,
    /// Production switched off: standing inside in a state of his own
    /// (ECO-WORK-3.1b).
    Off,
    /// The work action (ECO-WORK-3.2).
    Working,
    /// Drop time, then pickup time (ECO-WORK-3.3).
    Take {
        /// Whether the second action runs.
        second: bool,
    },
    /// ECO-WORK-3.4: inside with the product, waiting for its place at the
    /// flag; `score` is its wait score (TRN-CARRY-4.4).
    WaitRoom {
        /// The ware's wait score.
        score: i64,
    },
    /// ECO-OUT-3.2: inside, counting down to the next check for a reserved
    /// target (woodcutter, stonemason, a farm's harvest, the hunter).
    WaitTarget {
        /// Ticks to the next check.
        countdown: u32,
    },
    /// ECO-OUT-4.2: inside, counting down to the next spot search
    /// (forester, a farm's sowing).
    WaitSpot {
        /// Ticks to the next search.
        countdown: u32,
    },
    /// The fisherman could not start a trip and tries again in the ticks of his
    /// own 100-tick grid (ECO-FOOD-1.3).
    FishRetry,
    /// The shipwright's counter to the ship check (ECO-FOOD-7.3).
    WaitShip {
        /// Ticks to the check.
        countdown: u32,
    },
    /// ECO-FOOD-7.4: at the ship on `spot`, putting the plank down: phase 0 the
    /// drop, 1 the pick-up motion, 2 standing; then the work step (`AtSpot`).
    AtShip {
        /// The ship's field.
        spot: Point,
        /// The step of putting the plank down.
        phase: u8,
    },
    /// The tick after a donkey was bred (ECO-FOOD-6.2).
    Donkey,
    /// ECO-FOOD-4.1a: the fisher's trip has started, `spot` chosen; he stands,
    /// and his walk out is ordered in the next tick.
    OutNext {
        /// The field he fishes from.
        spot: Point,
    },
    /// Walking out to the flag, on to `spot` if there is one.
    Out {
        /// Where he goes on to; none with a product for the flag.
        spot: Option<Point>,
    },
    /// Walking to the last field before `spot` (ECO-OUT-3.4, 4.6).
    ToSpot {
        /// The field of what he works at.
        spot: Point,
    },
    /// The fine approach to the object on `spot` (TRN-FREE-5).
    Approach {
        /// The field of what he works at.
        spot: Point,
        /// TRN-FREE-5.3: the walk along the approach's samples, each step's
        /// rate from the heights when it starts (None: a game of format 91 or
        /// older, or one restored from the original's save, timed from its
        /// order).
        walk: Option<movement::LatticeWalk>,
    },
    /// The work or planting action at `spot` (ECO-OUT-3.5, 4.7).
    AtSpot {
        /// The field of what he works at.
        spot: Point,
    },
    /// ECO-OUT-3.7: taking the log or stone; `stand` is the height sample
    /// the worker took it at, the end of his fine approach (TRN-FREE-5),
    /// if he made one.
    TakeWare {
        /// Whether the second action runs.
        second: bool,
        /// The height sample he stands on.
        stand: Option<Point>,
    },
    /// ECO-OUT-3.8: standing after the take when his walk to the target ended
    /// on the flag (the target next to it), before the walk back; 3.8a: until
    /// his ware is admitted at the flag. `score` is the ware's wait score for
    /// the flag (TRN-CARRY-4.4); its place is granted once he holds a join for
    /// it (TRN-CARRY-2.4a).
    StandBack {
        /// The height sample he stands on.
        stand: Option<Point>,
        /// The ware's wait score.
        score: i64,
    },
    /// TRN-FREE-5.6: the fine walk back along the lattice from `stand` to
    /// the point of his field (where his walk out stopped).
    Return {
        /// The height sample the walk began at.
        stand: Point,
        /// The ware's wait score.
        score: i64,
        /// TRN-FREE-5.3: as `Approach`'s.
        walk: Option<movement::LatticeWalk>,
    },
    /// On his field, the walk of one step to the flag waits until his ware is
    /// admitted there (ECO-OUT-3.8a).
    WaitBack {
        /// The ware's wait score.
        score: i64,
    },
    /// ECO-OUT-3.8, 4.8: walking back to the flag; carrying a ware not yet
    /// admitted he asks in every tick and does not step onto the flag
    /// (3.8a).
    Back {
        /// The ware's wait score.
        score: i64,
    },
    /// One tick after arriving at the flag (ECO-WORK-3.6).
    AtFlag,
    /// Standing at the flag with the product, waiting for a place there.
    WaitFlag,
    /// Drop time (then the ware lies there), pickup time (ECO-WORK-3.6).
    PutDown {
        /// Whether the second action runs.
        second: bool,
    },
    /// Walking from the flag into the building.
    In,
    /// ECO-WORK-3.8
    StepIn,
    /// ECO-WORK-3.9
    Rest,
}

impl World {
    /// The deposit on `field`.
    pub fn deposit(&self, field: Point) -> Option<&Deposit> {
        self.deposits.get(&field)
    }

    /// All deposits by field.
    pub fn deposits(&self) -> impl Iterator<Item = (Point, &Deposit)> {
        self.deposits.iter().map(|(&f, d)| (f, d))
    }

    /// The kind of deposit with the number `id`.
    pub fn deposit_kind(&self, id: u32) -> Option<&DepositKind> {
        self.deposit_kinds.get(&id)
    }

    /// Goes up whenever a deposit appears, changes kind or disappears, and
    /// whenever a sign (ECO-SPC-3.2) appears or goes.
    pub fn deposit_version(&self) -> u64 {
        self.deposit_version
    }

    /// The input stock of a workshop (ECO-REQ-4.2).
    pub fn inputs(&self, at: Point) -> &[(u32, u32)] {
        self.inputs.get(&at).map(Vec::as_slice).unwrap_or_default()
    }

    /// The deposit the building on `at` has reserved (ECO-OUT-2.6).
    pub fn reserved_target(&self, at: Point) -> Option<Point> {
        self.targets.get(&at).copied()
    }

    /// Open orders of `good` for the building on `at`.
    pub(crate) fn open_orders(&self, at: Point, good: u32) -> u32 {
        self.orders
            .iter()
            .filter(|o| o.target.at == at && o.good == good)
            .count() as u32
    }

    /// A ware for a workshop's stock.
    pub(crate) fn receive_input(&mut self, at: Point, good: u32) {
        add(self.inputs.entry(at).or_default(), good, 1);
    }
}

fn add(list: &mut Vec<(u32, u32)>, good: u32, n: u32) {
    match list.iter_mut().find(|(g, _)| *g == good) {
        Some((_, c)) => *c += n,
        None => list.push((good, n)),
    }
}

#[cfg(test)]
mod tests;
