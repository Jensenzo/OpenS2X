//! Carriers and ware transport (`specs/TRN-carriers-transport.md`).
//!
//! This file holds the types of the game state and the plain views of them. The
//! rules are in the files beside it:
//!
//! - `carrier`: a carrier's work, tick by tick
//! - `flags`: the places at a flag and which ware a carrier takes
//! - `routes`: the route searches over the roads
//! - `wares`: wares made, routed, dropped and destroyed
//! - `road_changes`: carriers of roads that are made, removed or split
//! - `road_swap`: two carriers blocking each other at a full flag

#![warn(missing_docs)]

use crate::float::Bits;
use std::collections::BTreeMap;

use crate::grid::Point;
use crate::movement::Walker;
use crate::{PlayerId, Road, Target, Tick, World};

mod carrier;
mod flags;
mod road_changes;
mod road_swap;
mod routes;
mod wares;

pub(crate) use routes::{CostsTo, RouteTopology, WareReach};

/// An idle carrier on its idle field looks for work every this many ticks,
/// phased by its number (TRN-CARRY-2.1).
const IDLE_LOOK_PERIOD: u64 = 20;
/// A carrier waiting for room checks again every this many ticks
/// (TRN-CARRY-3.2).
const ROOM_RETRY_PERIOD: u64 = 10;
/// TRN-CARRY-3.2, 3.6: and in those checks tries a road swap every this many.
const ROAD_SWAP_PERIOD: u64 = 200;
/// The priority that stands for "no ware" (TRN-CARRY-2.5).
const NO_WARE_PRIORITY: i64 = 100;
/// A road's traffic period ends when its tick count passes this
/// (TRN-CARRY-6.1).
const TRAFFIC_PERIOD: u32 = 6000;
/// A road asks for a donkey when its average traffic exceeds this
/// (TRN-CARRY-6.2).
const DONKEY_THRESHOLD: f32 = 130.0;

/// A ware in the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ware {
    /// The kind of ware.
    pub good: u32,
    /// The flag it is going to; `None` until ECO-REQ-5 gives it one.
    pub destination: Option<Point>,
    /// The building at `destination` that takes it (ECO-REQ-5). `None` for a
    /// debug ware sent to a bare flag.
    pub target: Option<Target>,
    /// Where it is.
    pub location: WareLocation,
    /// The carrier that claimed it (TRN-CARRY-2.6).
    pub claimed_by: Option<usize>,
    /// Re-checks counted since its route was last computed (ECO-DIST-1.6).
    pub recheck: u32,
    /// Grows by `15 - priority` with each refused entry check (TRN-CARRY-4.4).
    pub wait_score: i64,
    /// TRN-CARRY-5.5, ECO-REQ-5.7: lying at a flag, it found no next flag
    /// toward its destination when its route was last computed (on
    /// arriving at the flag, or by the re-check of ECO-DIST-1.6).
    pub stranded: bool,
    /// TRN-CARRY-5.4, ECO-DIST-1.6: lying at a flag, its next flag as last
    /// computed (on arriving there, on getting a destination, by a re-check
    /// that found it no longer valid); kept while the costs change.
    pub next: Option<Point>,
    /// Its key in the list of the flag it lies at or is admitted to: wares join
    /// in the order their places are granted (TRN-CARRY-2.4a).
    pub joined: u64,
    /// The order it serves, filed with it until it is delivered (ECO-REQ-5.3f).
    pub order: Option<crate::Order>,
    /// TRN-CARRY-5.4: the last answer for the flag it takes after a flag G
    /// other than its own next flag: (G, the network number then, the answer).
    pub next_after: Option<(Point, u32, Option<Point>)>,
    /// ECO-REQ-5.4a: its place in its player's free-ware list of its good,
    /// while it is on it (appended when put down at a flag without a
    /// destination, or when the order holding it is dropped while it lies
    /// at a flag; off when 5.3 (a) gives it an order). Places only grow, so
    /// the list's order is the order of the places.
    pub free_place: Option<u64>,
}

/// Where a ware is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WareLocation {
    /// Lying at the flag on this field.
    Flag(Point),
    /// Held by this carrier.
    Carried(usize),
}

/// Which roads a route search goes over and what a road costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Search {
    /// A settler's walk (TRN-FREE-6.1): road lengths, land roads only.
    Walk,
    /// A walk to a field of a road (TRN-FREE-6.1) and a carrier's carry walk
    /// (TRN-CARRY-3.5a): as `Walk`, but the road the walker is assigned to
    /// (this id) costs 1.
    OwnWalk(usize),
    /// A boat carrier's walk (TRN-CARRY-5.1): as `OwnWalk` over every road and
    /// waterway, the all-roads network.
    BoatWalk(usize),
    /// A settler request's warehouse (ECO-REQ-3.2): every road, each its
    /// length L (TRN-CARRY-5.3: the 3L and 4L only in the ware network;
    /// ECO-REQ T18).
    Settler,
    /// A ware's route (TRN-CARRY-5.1, 5.1a): ware costs, only the roads
    /// with a carrier or donkey assigned (the ware networks).
    Ware,
    /// The computer player's list of route flags (AI-CON-8.3 c): as `Ware`
    /// without the 3L of a road whose carrier is busy (TRN-CARRY-5.3).
    WareList,
}

impl Search {
    fn uses(self, road: &Road) -> bool {
        match self {
            Search::Walk | Search::OwnWalk(_) => !road.water,
            Search::Settler | Search::BoatWalk(_) => true,
            Search::Ware | Search::WareList => road.carrier.is_some() || road.donkey.is_some(),
        }
    }
}

/// How far the entry check of TRN-CARRY-3.2 has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// Not settled: the answer was no (or has not been asked). With `stop`
    /// the carrier stops at the next field it reaches and checks only every
    /// 10th tick from there.
    Open {
        /// Whether the carrier stops at the next field.
        stop: bool,
    },
    /// Settled: the ware goes into the building at the flag.
    Building,
    /// Settled: exchange with this ware at the flag, claimed for the carrier.
    Exchange(usize),
    /// Settled: a place at the flag is reserved for the ware.
    Reserved,
}

/// What a carrier is doing.
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierTask {
    /// No work: on the idle field or walking to it.
    Idle,
    /// Walking to the flag of a claimed ware.
    Fetch {
        /// The claimed ware.
        ware: usize,
        /// The flag it lies at.
        flag: Point,
    },
    /// Picking a ware up at a flag (TRN-CARRY-3.1): the drop-time action, then
    /// the pickup-time action, each ending in tick `ends`.
    PickUp {
        /// The ware it picks up.
        ware: usize,
        /// The tick the action under way ends in.
        ends: Tick,
        /// Whether the second action runs.
        second: bool,
    },
    /// Carrying its ware to the flag `to`, making the entry check for it
    /// (TRN-CARRY-3.2).
    Carry {
        /// The flag it carries to.
        to: Point,
        /// The answer of the entry check there so far.
        entry: Entry,
    },
    /// Putting its ware down at `at` (TRN-CARRY-3.3): drop time, then pickup
    /// time. With `exchange` it takes that ware in the same two actions
    /// (TRN-CARRY-3.7). `bid`: its ware's place at the flag was granted
    /// (reserved, 3.2 step 4), its exchange ware, if any, claimed only when
    /// the put-down began.
    PutDown {
        /// The flag it puts the ware down at.
        at: Point,
        /// The tick the action under way ends in.
        ends: Tick,
        /// Whether the second action runs.
        second: bool,
        /// The ware it takes in the same actions.
        exchange: Option<usize>,
        /// Whether its own ware's place was granted by a bid.
        bid: bool,
    },
    /// TRN-CARRY-1.4: out of its warehouse with `stand` (it stands one
    /// tick on the flag it comes out to, ECO-WORK-3.8d), then on its way
    /// over the roads to its road's flag, or with the walk on (TRN-CARRY T24) to its
    /// idle field, `flag`; then idle.
    Arrive {
        /// The flag or idle field it walks to.
        flag: Point,
        /// Whether it still has to stand a tick on the flag it came out to.
        stand: bool,
    },
    /// Walking into the building at the flag `flag` to hand its ware over, then
    /// (`back`) out to the flag again (TRN-CARRY-3.3).
    Deliver {
        /// The building's flag.
        flag: Point,
        /// Whether it is on the way out again.
        back: bool,
    },
    /// TRN-CARRY-3.3, 3.3a: in the building at the flag `flag`, standing
    /// with its ware: in the tick its walk in ended and, with `waits`, in
    /// the next; then the building receives the ware and the walk out is
    /// ordered.
    Inside {
        /// The building's flag.
        flag: Point,
        /// Whether it stands for one more tick.
        waits: bool,
    },
    /// Its road was removed (TRN-CARRY-7.1): it walks home as a settler and
    /// this record stays only to keep the carrier numbers.
    Retired,
    /// ECO-WORK-3.8d, TRN-CARRY-3.3a: standing one tick on the flag `flag`
    /// (out of the building it delivered to, or after a put-down without an
    /// exchange ware); then it acts as after a put-down.
    Out {
        /// The flag it stands on.
        flag: Point,
    },
    /// TRN-CARRY-3.3a: the carrying walk ended at `at`: it stands this tick,
    /// then puts its ware down (taking `exchange` in the same actions).
    Stop {
        /// The flag it arrived at.
        at: Point,
        /// The ware it takes back, if it claimed one.
        exchange: Option<usize>,
    },
}

/// TRN-CARRY-5.3a: the stored route costs of the networks, per player, by flag pair in either order; "no route" is stored too. A
/// pair asked before gives its stored value; otherwise the cheapest ware
/// route is searched as the roads are now (TRN-CARRY-5.3) and stored. A
/// player's store is emptied only by a renumbering of its ware networks
/// (SIM-START-4.3 b, c), one made by a computer player's command at once,
/// inside its think (TRN-CARRY T68). Users: the ware order matching (ECO-REQ-5.3) and
/// the computer player's route optimizer (AI-CON-8.3 b, c), to which the
/// world lends it ([`World::step_then`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RouteStore {
    ware: BTreeMap<PlayerId, BTreeMap<(Point, Point), Option<u32>>>,
    /// The player's ware renumberings so far (SIM-START-4.3 b, c).
    renumberings: BTreeMap<PlayerId, u32>,
    /// Kind 2, the land network: what the settler requests (ECO-REQ-3.2) and
    /// the settlers going home (TRN-FREE-6.4) ask. Each road costs its length
    /// L.
    land: BTreeMap<PlayerId, BTreeMap<(Point, Point), Option<u32>>>,
    /// Kind 0, all roads and waterways: the same for a boat carrier.
    all_roads: BTreeMap<PlayerId, BTreeMap<(Point, Point), Option<u32>>>,
}

/// The stores a think emptied itself: the player, its count of ware
/// renumberings then and the costs asked since ([`RouteStore::set_aside`]).
type Aside = Vec<(PlayerId, u32, Option<BTreeMap<(Point, Point), Option<u32>>>)>;

impl RouteStore {
    /// The stored ware route cost from the flag `from` to the flag `to` of
    /// `player`, searched in `world` and stored when not asked before; a
    /// flag to itself costs 0.
    pub fn ware_cost(
        &mut self,
        world: &World,
        player: PlayerId,
        from: Point,
        to: Point,
    ) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        let key = (from.min(to), from.max(to));
        *self
            .ware
            .entry(player)
            .or_default()
            .entry(key)
            .or_insert_with(|| world.route_cost(player, from, to))
    }

    /// As [`RouteStore::ware_cost`], of the land network, or of the all-roads
    /// network (`boat`).
    pub(crate) fn walk_cost(
        &mut self,
        world: &World,
        player: PlayerId,
        boat: bool,
        from: Point,
        to: Point,
    ) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        let (kind, search) = if boat {
            (&mut self.all_roads, Search::Settler)
        } else {
            (&mut self.land, Search::Walk)
        };
        let key = (from.min(to), from.max(to));
        *kind
            .entry(player)
            .or_default()
            .entry(key)
            .or_insert_with(|| {
                world
                    .cheapest(player, search, from, Some(to))
                    .get(to)
                    .map(|step| step.cost)
            })
    }

    /// A cost stored before a load, of network `kind` (0 all roads, 1 ware,
    /// 2 land): it stands over one asked while the game was rebuilt
    /// (FMT-SAV-3.9).
    pub(crate) fn preset(
        &mut self,
        player: PlayerId,
        kind: u8,
        a: Point,
        b: Point,
        cost: Option<u32>,
    ) {
        let store = match kind {
            0 => &mut self.all_roads,
            1 => &mut self.ware,
            2 => &mut self.land,
            _ => return,
        };
        if a != b {
            store
                .entry(player)
                .or_default()
                .insert((a.min(b), a.max(b)), cost);
        }
    }

    /// SIM-START-4.3 a, c: a land renumbering empties the player's store.
    pub(crate) fn empty_land(&mut self, player: PlayerId) {
        self.land.remove(&player);
    }

    /// SIM-START-4.3 a, c: so does one of the all-roads network.
    pub(crate) fn empty_all_roads(&mut self, player: PlayerId) {
        self.all_roads.remove(&player);
    }

    /// SIM-START-4.3 b, c: a ware renumbering empties the player's store.
    pub(crate) fn empty_ware(&mut self, player: PlayerId) {
        self.ware.remove(&player);
        *self.renumberings.entry(player).or_default() += 1;
    }

    /// TRN-CARRY T68: a computer player's command, in effect in its think's view from
    /// the counts `before` to `after`, renumbered ware networks: the stores of their
    /// players, lent to the think, are emptied here and now, so that a
    /// question asked later in the think is searched afresh and stays
    /// stored when the world takes the commands ([`World::step_then`]).
    pub fn follow(&mut self, before: &BTreeMap<PlayerId, u32>, after: &World) {
        for (&player, &count) in &after.route_store.renumberings {
            for _ in before.get(&player).copied().unwrap_or(0)..count {
                self.empty_ware(player);
            }
        }
    }

    /// TRN-CARRY T68: the world is about to take the think's commands: the stores the
    /// think emptied itself, with how often, are set aside, and their
    /// counts are again those of `before` the think.
    pub(crate) fn set_aside(&mut self, before: &BTreeMap<PlayerId, u32>) -> Aside {
        let counts = std::mem::replace(&mut self.renumberings, before.clone());
        counts
            .into_iter()
            .filter(|(player, count)| before.get(player).copied().unwrap_or(0) < *count)
            .map(|(player, count)| (player, count, self.ware.remove(&player)))
            .collect()
    }

    /// TRN-CARRY T68: the commands are in effect: a player whose ware networks were
    /// renumbered by them as often as in the think keeps the costs asked
    /// since.
    pub(crate) fn put_back(&mut self, aside: Aside) {
        for (player, count, ware) in aside {
            if self.renumberings(player) == count {
                if let Some(ware) = ware {
                    self.ware.entry(player).or_default().extend(ware);
                }
            }
        }
    }

    /// The stored ware route cost between the flags `a` and `b` of
    /// `player` if it was asked since the store was last emptied, without
    /// asking it (`None`: not stored).
    pub fn stored(&self, player: PlayerId, a: Point, b: Point) -> Option<Option<u32>> {
        let key = (a.min(b), a.max(b));
        self.ware.get(&player)?.get(&key).copied()
    }

    /// The player's ware renumberings so far.
    pub(crate) fn renumberings(&self, player: PlayerId) -> u32 {
        self.renumberings.get(&player).copied().unwrap_or(0)
    }
}

/// The settler working a road.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carrier {
    /// The number that phases its checks, the low 32 bits of the settler's
    /// object number (TRN-CARRY-2.1, SIM-START-4.2).
    pub number: u32,
    /// The road it works on.
    pub road: usize,
    /// The road's second place (TRN-CARRY-1.2).
    pub donkey: bool,
    /// Where it is and where it walks.
    pub walker: Walker,
    /// The ware in its hands.
    pub ware: Option<usize>,
    /// What it is doing.
    pub task: CarrierTask,
    /// ECO-TIME-1.5: sent out by the buildings' part of this tick; the
    /// original sends road carriers in the transport part, after the settlers'
    /// movement, so it first moves in the next tick.
    pub fresh: bool,
    /// Released, the exchange ware it stays bound to while it walks home
    /// (TRN-ROAD-6.3).
    pub bound: Option<usize>,
    /// Cleared at a flag before his road was split with the new flag ahead:
    /// that old flag, where his place keeps counting until his put-down at
    /// the new flag (TRN-ROAD-4.2, T39).
    pub kept_place: Option<Point>,
    /// Cleared into the building at his far flag before his road was split
    /// with the new flag ahead: he carries on to the new flag cleared, and no
    /// place counts for him anywhere until his put-down there (TRN-ROAD-4.2,
    /// TRN-ROAD T39a).
    pub placeless: bool,
    /// A ware at his old far flag claimed for his way back (the exchange)
    /// when his road was split with the new flag ahead: he keeps the claim
    /// while he walks on and loses it in the tick he arrives at the new flag
    /// (TRN-ROAD-4.2, TRN-ROAD T39b).
    pub split_claim: Option<usize>,
    /// TRN-FREE-2.8: a road walk of his could not start (he was sent home
    /// from a road he could not reach, 6.3): his next free walk crosses every
    /// field. The end of a free walk clears it.
    pub anywhere: bool,
}

/// A road's traffic count and donkey request (TRN-CARRY-6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Traffic {
    /// Ticks of the current period so far.
    pub ticks: u32,
    /// Wares delivered or put down this period (TRN-CARRY-3.4).
    pub transport_count: u32,
    /// TRN-CARRY-6.1: the average traffic, a float32 (its bits).
    pub average_bits: u32,
    /// Whether the road asks for a donkey.
    pub donkey_requested: bool,
}

impl Traffic {
    /// The average traffic, not rounded (TRN-CARRY-6.1).
    pub fn average(&self) -> f32 {
        f32::from_bits(self.average_bits)
    }

    /// One tick of the road's traffic clock (TRN-CARRY-6.1, 6.2).
    pub fn tick(&mut self, length: u32) {
        self.ticks += 1;
        if self.ticks > TRAFFIC_PERIOD {
            // TRN-CARRY T52: ((L x count) as a float32 + average) x 0.5, kept as a
            // float32, so halves accumulate.
            let traffic = (length * self.transport_count) as f32;
            let average = (traffic + self.average()) * 0.5;
            self.average_bits = average.bits();
            self.ticks = 0;
            self.transport_count = 0;
            if average > DONKEY_THRESHOLD {
                self.donkey_requested = true;
            }
        }
    }
}

/// A road's idle field is entry `floor(n / 2)` of its fields (TRN-CARRY-1.3).
pub fn idle_field(path: &[Point]) -> Point {
    path[path.len() / 2]
}

/// The fields after `from` up to and including `to`, along `path`.
pub(crate) fn along(path: &[Point], from: Point, to: Point) -> Vec<Point> {
    let i = path
        .iter()
        .position(|&f| f == from)
        .expect("field on the road");
    let j = path
        .iter()
        .position(|&f| f == to)
        .expect("field on the road");
    if i <= j {
        path[i + 1..=j].to_vec()
    } else {
        path[j..i].iter().rev().copied().collect()
    }
}

impl World {
    /// Wares lying at the flag on `field`, in the order they were put down.
    pub fn wares_at(&self, field: Point) -> &[usize] {
        self.flag_wares
            .get(&field)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    /// The ware `id`, while it exists.
    pub fn ware(&self, id: usize) -> Option<&Ware> {
        self.wares.get(id)?.as_ref()
    }

    /// All wares with their ids.
    pub fn wares(&self) -> impl Iterator<Item = (usize, &Ware)> {
        self.wares
            .iter()
            .enumerate()
            .filter_map(|(id, ware)| ware.as_ref().map(|w| (id, w)))
    }

    /// Every carrier and donkey, the retired ones too.
    pub fn carriers(&self) -> &[Carrier] {
        &self.carriers
    }

    /// One tick of every road's traffic clock (TRN-CARRY-6).
    pub(crate) fn update_traffic(&mut self) {
        for road in self.roads.iter_mut().flatten() {
            road.traffic.tick(road.length);
        }
    }
}

// The snapshot (docs/snapshot.md) of the types whose fields are private
// to this module.
crate::snap_struct!(RouteStore {
    ware,
    renumberings,
    land @ 107 = BTreeMap::new(),
    all_roads @ 107 = BTreeMap::new()
});

#[cfg(test)]
mod tests;
