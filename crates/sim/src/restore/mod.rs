//! A game continued from a saved state (`specs/FMT-savegame.md`), which the
//! assets crate reads and hands over as plain data.
//!
//! [`World::restore`] puts back, by the spec's sections: the buildings, flags,
//! roads, territory and exploration (FMT-SAV-3), the random generator (3.2),
//! the workers and soldiers the buildings name (3.4a), the settlers no list
//! names, going home, and the products in workers' hands (3.5a), the wares with
//! their destinations and orders (3.6), the fights (3.7a, `restore_fights` in
//! `combat/restore.rs`), the ships (3.8), the carriers and donkeys the streets name
//! (3.9) and the players' statistics (3.11).
//!
//! A worker goes on with what he was doing when the game was saved: on his way
//! to his building, walking back to his flag, producing inside, or out at his
//! spot or on the fine approach to it. A site's constructor stands at his site,
//! or goes on with his approach or his running unit. What is only partly read
//! from the save is in Q-257.

mod buildings;
mod roads;
mod settlers;
mod ships;
mod wares;

use crate::float::Bits;
use crate::grid::Point;
use crate::transport::CarrierTask;
use crate::{PlayerId, Tick, World};

/// A number a player can have; a damaged save may hold another.
fn is_player(p: PlayerId) -> bool {
    p.0 < crate::requests::PLAYERS
}

/// A saved building (FMT-SAV-3.4a).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestoredBuilding {
    pub player: PlayerId,
    pub building_type: u32,
    pub at: Point,
    /// A site's remaining work of its frame and main parts (each 1 at the
    /// start, 0 when done); `None` for a finished building.
    pub remaining: Option<[f32; 2]>,
    /// A site's levelling progress, 0 to 1.
    pub levelled: f32,
    /// The materials lying at a site (FMT-SAV-3.4b: what its
    /// work has used is not among them).
    pub delivered: Vec<(u32, u32)>,
    /// The soldiers a military building names, in its order (FMT-SAV-3.4a,
    /// 3.5c).
    pub soldiers: Vec<RestoredSoldier>,
    pub production_on: bool,
    /// A warehouse's stock.
    pub stock: Vec<(u32, u32)>,
    /// The wares a workshop has taken in, its inputs on hand (FMT-SAV-6.5).
    pub held: Vec<(u32, u32)>,
    /// A warehouse's goods with their stop and take-out flags (FMT-SAV-6.4).
    pub good_flags: Vec<(u32, bool, bool)>,
    /// The count of its 101-tick timer (FMT-SAV-6.7, 0 to 100).
    pub timer: Option<u32>,
    /// Its target-search counter (FMT-SAV-6.16, 0 to 100, ECO-OUT-2.1).
    pub search: Option<u32>,
    /// Its productivity value (ECO-OUT-3.11), where the save lists one
    /// (FMT-SAV-6.15).
    pub productivity: Option<f32>,
    /// Whether its territory is applied (TER-2.1), a military building's coin
    /// supply switch (MIL-PROM-3.2) and "move soldiers out" mark (FMT-SAV-6.10,
    /// MIL-SOL-4.6).
    pub territory_applied: Option<bool>,
    pub military_switches: Option<(bool, bool)>,
    /// FMT-SAV-3.4a: the save names a worker of the building (its
    /// `VillageWorkers` list holds a record of the workers list).
    pub worker: bool,
    /// The saved object numbers of the building and of its worker, kept
    /// (FMT-SAV-2.2, SIM-START-4.1).
    pub number: Option<u32>,
    pub worker_number: Option<u32>,
}

/// A soldier of a save (FMT-SAV-3.5c): its rank's profession, its health on the
/// rank's own scale and the counter that heals a point.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RestoredSoldier {
    /// Its saved object number, kept (FMT-SAV-2.2, SIM-START-4.1).
    pub number: Option<u32>,
    pub profession: u32,
    pub health: u32,
    pub healing: u32,
    /// FMT-SAV-3.5a (b2): saved on his way in (state 4), not inside: his
    /// current field and the goal of his step in progress (3.5h).
    pub on_way: Option<(Point, Option<Point>)>,
}

/// A saved road (FMT-SAV-3.9): its fields from end flag to end flag, and
/// whether its carrier and its donkey place hold a settler (the street's
/// two carrier refs name records of the carriers list).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredRoad {
    pub player: PlayerId,
    pub path: Vec<Point>,
    pub carrier: bool,
    pub donkey: bool,
    /// The saved object numbers of the carrier and the donkey (their own ids,
    /// low 32 bits), kept (FMT-SAV-2.2, SIM-START-4.1).
    pub numbers: [Option<u32>; 2],
    /// FMT-SAV-3.5h (Q-257 a): the field each stands on (its current
    /// field). One carrying a ware goes on from there when it lies on the
    /// road; the others stand on the idle field (Q-257 b to e).
    pub standing: [Option<Point>; 2],
    /// FMT-SAV-6.17a (a): the ticks left of the put-down of one saved on the
    /// flag he carried his ware to, putting it down.
    pub putting_down: [Option<u32>; 2],
}

/// A saved package (FMT-SAV-3.6).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RestoredWare {
    pub player: PlayerId,
    pub good: u32,
    /// Lying on the ground at this flag (`lying` 1).
    pub lying_at: Option<Point>,
    /// In the hands of the carrier (false) or donkey (true) of the road
    /// numbered so in [`Restore::roads`] (`lying` 0), carrying it to `to`.
    pub carried_by: Option<(usize, bool)>,
    /// While lying: the carrier (false) or donkey (true) of the road numbered
    /// so who claimed it and fetches it (FMT-SAV-6.18).
    pub claimed_by: Option<(usize, bool)>,
    /// While carried: the flag it is carried to and holds its place at (its
    /// flag ref; FMT-SAV-6.19: admitted there, no new entry check); none for
    /// one carried with no flag place.
    pub to: Option<Point>,
    /// Its next flag (TRN-CARRY-5).
    pub next: Option<Point>,
    /// The building it goes to (its field) and whether only to be stored
    /// there (a warehouse pair, ECO-REQ-5.4).
    pub destination: Option<(Point, bool)>,
    /// The order it serves: the tick it was filed (ECO-REQ-5.3f).
    pub order_stamp: Option<u64>,
    /// ECO-DIST-1.6, TRN-CARRY-3.2.
    pub recheck: u32,
    pub wait_score: u32,
}

/// A ship of the save still being built (FMT-SAV-3.8, ECO-FOOD-7.3b): its
/// coast field, its water field and the work left on its frame and main
/// parts (1 down to 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestoredShip {
    pub player: PlayerId,
    pub coast: Point,
    pub water: Point,
    pub frame_left: f32,
    pub main_left: f32,
}

/// What a save holds that the sim takes over (FMT-SAV-2, 3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Restore {
    pub players: Vec<PlayerId>,
    pub tick: Tick,
    /// The owner of each field (FMT-S2M-4.6), row by row.
    pub owners: Vec<Option<PlayerId>>,
    /// Each field's explored players as bits (FMT-SAV-2.2).
    pub explored: Vec<u8>,
    pub buildings: Vec<RestoredBuilding>,
    pub flags: Vec<(PlayerId, Point)>,
    /// The bars of TRN-CARRY-4.4 of the flags that have one (FMT-SAV-6.19).
    pub flag_bars: Vec<(Point, i64)>,
    pub roads: Vec<RestoredRoad>,
    /// FMT-SAV-3.6, 3.9: the packages: lying at flags in each flag's order,
    /// then those in carriers' hands. One without a destination gets one
    /// from ECO-REQ-5 as any ware without.
    pub wares: Vec<RestoredWare>,
    /// The ships being built (FMT-SAV-3.8).
    pub ships: Vec<RestoredShip>,
    /// The generator's two words, state and seed (FMT-SAV-3.2, SIM-RNG-2.3).
    pub random: Option<[u32; 2]>,
    /// The object counter, `LogicSystem`'s `next_unique_id` (low 32 bits): the
    /// next number a new object takes (FMT-SAV-2.2, SIM-START-4.1).
    pub next_object: Option<u32>,
    /// Per player slot its 8 series and then its 14 series (UI-GAME-8.5: our
    /// series and production counters in their index order), oldest sample
    /// first (FMT-SAV-3.11).
    pub statistics: Vec<(PlayerId, Vec<Vec<u32>>)>,
    /// Per player slot the coins produced and the frags so far (FMT-SAV-3.11,
    /// UI-GAME-8.5a, 8.5e).
    pub totals: Vec<(PlayerId, [u32; 2])>,
    /// The 600-tick productivity decay count (ECO-OUT-3.11) as saved
    /// (FMT-SAV-3.11).
    pub productivity_count: Option<u32>,
    /// A package in the hands of a building's named worker taking his product
    /// out: the building's field and the good (FMT-SAV-3.5a).
    pub products: Vec<(Point, u32)>,
    /// FMT-SAV-3.5a (c): the settlers no building, street or soldier list
    /// names, all going home (state 3).
    pub homeward: Vec<RestoredSettler>,
    /// FMT-SAV-3.8: the finished ships, in the save's order (before the ships
    /// being built, which follow them in the shipped saves).
    pub finished_ships: Vec<RestoredFinishedShip>,
    /// The constructors a site names, on their way to it (state 4) or at it
    /// (32): the site's field and the saved number (FMT-SAV-3.5a e).
    pub builders: Vec<(Point, u32)>,
    /// The named workers on their way to their building (state 4): the
    /// building's field, the worker's current field and the goal of his step in
    /// progress (FMT-SAV-3.5a b, 3.5h).
    pub workers_on_way: Vec<(Point, Point, Option<Point>)>,
    /// FMT-SAV-3.5a (e): the constructors at their site in a running unit (step
    /// 10): the site's field, c (construction positions ordered so far, 1 .. 4:
    /// at or walking to position c - 1 of TRN-FREE-5.5) and r (ticks left of
    /// the current 55-tick step).
    pub builder_units: Vec<(Point, u32, u32)>,
    /// FMT-SAV-3.5a (b): the named workers on the land coming back (job
    /// states 36 and 37, not on their building's field): the building's
    /// field and the worker's current field. One holding his product has it
    /// in [`Restore::products`].
    pub workers_back: Vec<(Point, Point)>,
    /// Those of them still on the fine lattice, walking back to the point of
    /// their field: the building's field, that field and the walk
    /// (FMT-SAV-6.6).
    pub workers_back_fine: Vec<(Point, Point, RestoredFineWalk)>,
    /// FMT-SAV-3.5a (b, Q-257): the named workers producing inside (job state
    /// 33 on their building's field, a work loop running): the building's field
    /// and the ticks left of the work action.
    pub workers_working: Vec<(Point, u32)>,
    /// FMT-SAV-3.5a (b, Q-257): the named workers out on the land in their
    /// job's main state (33, 34), working at their spot or walking their fine
    /// approach to it.
    pub workers_outdoors: Vec<RestoredOutdoor>,
    /// The named workers inside waiting for a target in their job's main state
    /// (FMT-SAV-3.5a b, 33).
    pub workers_waiting: Vec<RestoredWaiting>,
    /// The named workers resting at home after a product brought home (job
    /// state 36 on their building's field, no step under way): the building's
    /// field and the ticks the rest has run (FMT-SAV-3.5b).
    pub workers_resting: Vec<(Point, u32)>,
    /// FMT-SAV-3.5a (e, Q-257): the constructors walking on the fine lattice at
    /// their site: approaching it (step 13) or walking to a construction
    /// position (step 10, r = 55); the site's field, the walk and the work
    /// state's first number (at step 13 the approach's leg, 1 out, 2 back; not
    /// used at step 10).
    pub builder_walks: Vec<(Point, RestoredFineWalk, u32)>,
    /// FMT-SAV-3.7a: the fights in progress, the duels (the save's second
    /// list, in its order) first, then the pairings not yet fighting (its
    /// first list).
    pub fights: Vec<RestoredFight>,
    /// The steps between two fields under way (FMT-SAV-6.17).
    pub steps: Vec<RestoredStep>,
    /// The request queue in its order, with the round-robin cursor
    /// (FMT-SAV-6.8, ECO-REQ-2.2).
    pub requests: Option<(Vec<RestoredRequest>, u32)>,
    /// The counters of the recruiting, enemy distance, allocation and training
    /// updates (FMT-SAV-6.9, MIL-SOL-3 to 5, MIL-PROM-4).
    pub military_counters: Option<[u32; 4]>,
    /// The players' military settings (FMT-SAV-6.11, MIL-SOL-7.1).
    pub military_settings: Vec<(PlayerId, RestoredMilitarySettings)>,
    /// The players' stored route costs (FMT-SAV-3.9).
    pub route_costs: Vec<RestoredRouteCost>,
}

/// A stored route cost of a save (FMT-SAV-3.9): the player, the network kind
/// (0 all roads, 1 the ware network, 2 the land network; TRN-CARRY-5.3a), the
/// two flags and the cost (`None`: no route).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredRouteCost {
    pub player: PlayerId,
    pub kind: u8,
    pub from: Point,
    pub to: Point,
    pub cost: Option<u32>,
}

/// FMT-SAV-6.8: an open request for a settler of `profession`; without a
/// requester it is deleted on its turn (ECO-REQ-2.3a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredRequest {
    pub profession: u32,
    pub requester: Option<RestoredRequester>,
}

/// Who asks: the building or site on a field, or the road numbered so in
/// [`Restore::roads`] (FMT-SAV-6.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoredRequester {
    Building(Point),
    Road(usize),
}

/// A player's military settings: the recruit count, the allocation factors
/// (near, medium, far), the attack strength, the intercepting factor and the
/// defense type (FMT-SAV-6.11, MIL-SOL-7.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestoredMilitarySettings {
    pub recruit_count: u32,
    pub allocation: [f32; 3],
    pub attack: f32,
    pub defenders: f32,
    pub prefer_strong: bool,
}

/// FMT-SAV-6.17, 3.5h: a settler's step between two fields under way: his
/// saved number, the step's start and goal (`Movement Rough`'s first two
/// cursors), its progress (0 to 1) and progress per tick, and the fields
/// after the goal when he is on a free walk (`Movement Path Base`).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredStep {
    pub number: u32,
    pub from: Point,
    pub to: Point,
    pub progress: f32,
    pub rate: f32,
    pub rest: Vec<Point>,
    /// An idle carrier walking back along his road to his idle field
    /// (FMT-SAV-6.17a c).
    pub carrier_back: bool,
    /// An idle carrier, on his road or on his way to it (FMT-SAV-6.17a b).
    pub carrier_idle: bool,
}

/// FMT-SAV-3.7a, 3.5c: one fight of the save in progress (a `Military
/// Fighters` record with its soldiers' links). Its soldiers are among their
/// home buildings' soldiers (3.4a), named by their saved numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredFight {
    /// The attacking soldier, his home building and his field (3.5h).
    pub attacker: u32,
    pub attacker_home: Point,
    pub attacker_at: Point,
    /// His closing fine cursor (3.5h): the lattice sample he stands on
    /// (MIL-ATK-6.1a: off his waiting field's point once he stepped).
    pub attacker_sample: Option<Point>,
    /// The common part's state number (3.5a): 18 attack, 20 wait.
    pub attacker_state: u32,
    /// The building attacked.
    pub target: Point,
    /// The round counter, as saved (MIL-ATK-6.2).
    pub counter: u32,
    /// The attacker's waiting field (MIL-ATK-4.3).
    pub field: Option<Point>,
    /// A hit pending from the last round (MIL-ATK-6.3).
    pub hit: bool,
    /// The save's second list: the two are fighting.
    pub fighting: bool,
    /// The opponent, once paired.
    pub opponent: Option<RestoredOpponent>,
}

/// FMT-SAV-3.7a, 3.5c: a fight's opponent: his saved number, his home
/// building, his field (3.5h) and whether he came out as an interceptor
/// (the save's third list, MIL-ATK-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredOpponent {
    pub number: u32,
    pub home: Point,
    pub at: Point,
    pub intercept: bool,
}

/// FMT-SAV-3.5a (b, Q-257): a named worker out on the land in his job's main
/// state: his building's field, the field his walk out ended on (where his fine
/// approach starts; `Movement Rough`'s current field), the field of what he
/// works at (the rough walk's target), the saved state (33 the main work state,
/// 34 the farm's sowing) and either the ticks left of his work action or his
/// fine walk to the spot.
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredOutdoor {
    pub at: Point,
    pub field: Point,
    pub spot: Point,
    pub state: u32,
    pub left: Option<u32>,
    pub walk: Option<RestoredFineWalk>,
    /// On the rough part of his walk out (no fine walk, no work action): that
    /// walk, `field` the field its running step started from (FMT-SAV-3.5a b).
    pub rough: Option<RestoredRoughWalk>,
    /// A hunter's animal (the building's reserved target), as its index in the
    /// map's animal list (FMT-SAV-3.5a b).
    pub animal: Option<usize>,
    /// FMT-SAV-3.5a (b): a farmer going out to harvest (harvest step 8): the
    /// walk out's leg, 1 the door step from the door field onto the farm's
    /// field, 0 the walk to the farm's flag; `rough` is that leg's walk
    /// (`field` its running step's start) and `spot` the farm's reserved
    /// target, the grain he harvests after it.
    pub leg: Option<u32>,
}

/// A named worker inside his building in his job's main state (33), waiting for
/// a target (FMT-SAV-3.5a b, 3.5b).
///
/// It holds the building's field, the countdown left of the wait (ECO-OUT-3.2)
/// and the field of the building's reserved deposit (3.4b 1), if it has one.
/// The countdown stands in the harvest state when that is at step 7 (farmer,
/// woodcutter, stonemason) and in the hunter state when that is at step 7 (the
/// hunter's wait for an animal).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredWaiting {
    // Both states keep their counters between uses. The building's cycle says
    // which is running: the harvest state for the farm, the woodcutter and the
    // quarry, the hunter state for the hunter's hut.
    pub at: Point,
    /// The field he stands on with no step under way: the building's own or its
    /// door field (FMT-SAV-6.3).
    pub field: Option<Point>,
    /// The saved job state: 33 the main one, 34 the farm's sowing.
    pub state: u32,
    /// The countdown left of the plant state at step 7 (FMT-SAV-6.2).
    pub plant: Option<u32>,
    pub harvest: Option<u32>,
    pub hunt: Option<u32>,
    pub target: Option<Point>,
}

/// FMT-SAV-3.5a (b), 3.5h: the rough (field by field) part of a walk out, from
/// its free path: the fields from the walk's target back to its start, the
/// index of the field the running step goes to (the one after it is where the
/// step started), the step's progress and progress per tick, and the walk's
/// stop-short count k (TRN-FREE-4.2: it ends k fields before the target).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredRoughWalk {
    pub path: Vec<Point>,
    pub index: u32,
    pub progress: f32,
    pub rate: f32,
    pub stop_short: u32,
}

/// FMT-SAV-3.5h, 3.5a: a walk on the fine lattice: its points from the target
/// back to the start (`Movement Fine Path`), the index of the point the running
/// step goes to, the step's progress and its progress per tick (the
/// interpolator).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredFineWalk {
    pub path: Vec<Point>,
    pub index: u32,
    pub progress: f32,
    pub rate: f32,
}

impl RestoredFineWalk {
    /// The walk's start (the last point of the list) and the steps of
    /// [`Self::line`] done before the running one (which goes from the point
    /// after the goal in the list to the goal): `None` for a list too short
    /// or an index outside it.
    pub(crate) fn start_and_done(&self) -> Option<(Point, u32)> {
        let n = self.path.len();
        let i = self.index as usize;
        if n < 2 || i + 1 >= n {
            return None;
        }
        Some((self.path[n - 1], (n - 2 - i) as u32))
    }

    /// The walk's points after the start, in walking order.
    pub(crate) fn line(&self) -> Vec<Point> {
        self.path.iter().rev().skip(1).copied().collect()
    }
}

/// A finished ship of a save (FMT-SAV-3.8): its player, the coast field it was
/// built from, its water field, its state number (SHIP-2: 0 idle .. 8
/// returning), search counter, expedition goods store, expedition flag, last
/// port position and the harbours it is docked at or sent to.
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredFinishedShip {
    pub player: PlayerId,
    pub coast: Point,
    pub water: Point,
    pub state: u32,
    pub counter: u32,
    pub store: Vec<(u32, u32)>,
    pub expedition: bool,
    pub port: Option<Point>,
    pub harbour: Option<Point>,
    pub called: Option<Point>,
}

/// A settler of a save on its way home (FMT-SAV-3.5a c): its owner,
/// profession, current field and saved number, and its wander failure count
/// (TRN-FREE-6.4 step 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoredSettler {
    pub player: PlayerId,
    pub profession: u32,
    pub field: Point,
    pub number: u32,
    pub failures: u32,
}

/// What [`World::restore`] took over and what it left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub buildings: usize,
    pub sites: usize,
    pub warehouses: usize,
    pub flags: usize,
    pub roads: usize,
    /// Buildings of a type the rules do not know, of no player, off the
    /// map or on a taken field.
    pub buildings_skipped: usize,
    /// Roads without a flag at both ends, over a taken field, or whose
    /// fields are not a walk of neighbours on the map.
    pub roads_skipped: usize,
    /// Workers seated in their buildings, soldiers present in theirs,
    /// carriers and donkeys on their roads.
    pub workers: usize,
    pub soldiers: usize,
    pub carriers: usize,
    pub donkeys: usize,
    /// Wares put down at their flags; in carriers' hands; with a
    /// destination; serving an order; those whose flag or carrier is not
    /// there (or the flag full).
    pub wares: usize,
    pub wares_carried: usize,
    /// Lying wares claimed by a carrier on his way to them (FMT-SAV-6.18).
    pub wares_claimed: usize,
    pub wares_with_destination: usize,
    pub orders_served: usize,
    pub wares_skipped: usize,
    /// Ships being built.
    pub ships: usize,
    /// FMT-SAV-3.5a: products in their workers' hands (T10), settlers sent
    /// home (FMT-SAV T11).
    pub products: usize,
    pub homeward: usize,
    /// Finished ships on the water (FMT-SAV-3.8).
    pub finished_ships: usize,
    /// Constructors at their sites (FMT-SAV-3.5a e).
    pub builders: usize,
    /// Named workers walking to their buildings (FMT-SAV-3.5a b).
    pub workers_on_way: usize,
    /// Builders going on with their running unit (FMT-SAV-3.5a e).
    pub builder_units: usize,
    /// Workers on the land walking back to their flag (FMT-SAV-3.5a b).
    pub workers_back: usize,
    /// Named workers who go on with their work action (FMT-SAV-3.5a b).
    pub workers_working: usize,
    /// Named workers out at their spot going on with their work action, and
    /// those going on with their fine approach to it (FMT-SAV-3.5a b).
    pub workers_at_spot: usize,
    pub workers_approaching: usize,
    /// Named workers going on with the rough part of their walk out
    /// (FMT-SAV-3.5a b).
    pub workers_walking_out: usize,
    /// FMT-SAV-3.5a (e): constructors going on with their fine walk (the
    /// approach, or a walk to a construction position).
    pub builder_walks: usize,
    /// Named workers inside going on with their wait for a target from the
    /// saved countdown (FMT-SAV-3.5a b).
    pub workers_waiting: usize,
    /// Named workers going on with their rest (FMT-SAV-3.5b).
    pub workers_resting: usize,
    /// Settlers going on with the step they were saved in (FMT-SAV-6.17).
    pub steps: usize,
    /// The open settler requests taken over (FMT-SAV-6.8).
    pub requests: usize,
    /// FMT-SAV-3.7a: the fights going on, and those left out (a soldier,
    /// his building or the target not there).
    pub fights: usize,
    pub fights_skipped: usize,
}

impl World {
    /// Rebuild a saved game on this world (made from the save's map part,
    /// with no headquarters placed).
    /// What does not fit (a player out of range, a field off the map, a
    /// road that is not a walk of neighbours) is left out, so a damaged
    /// save never stops the game.
    ///
    /// The order of the steps is part of the rule: each takes object numbers
    /// and looks at what the ones before it have put back.
    pub fn restore(&mut self, saved: &Restore) -> RestoreReport {
        let mut report = RestoreReport::default();
        // The saved buildings, workers, soldiers and carriers keep their
        // numbers; what this rebuild makes besides (roads, flags' entries,
        // network renumberings) takes numbers from the saved counter on
        // (FMT-SAV-2.2, SIM-START-4.1).
        if let Some(n) = saved.next_object {
            self.next_object = n;
        }
        self.restore_players(saved);
        // The flags first: a building then finds its own and takes one
        // number only (its saved one).
        self.restore_flags(saved, &mut report);
        let buildings = self.restore_buildings(saved, &mut report);
        self.restore_military(saved);
        let roads = self.restore_roads(saved, &mut report);
        self.restore_land(saved);
        self.restore_clock(saved);
        self.restore_wares(saved, &roads, &mut report);
        self.restore_finished_ships(saved, &mut report);
        self.restore_ships_being_built(saved, &mut report);
        self.restore_workers_on_way(buildings.on_way, &mut report);
        self.restore_soldiers_on_way(buildings.soldiers_on_way);
        self.restore_products(saved, &mut report);
        self.restore_workers_inside(saved, &mut report);
        self.restore_workers_outdoors(saved, &mut report);
        self.restore_workers_back(saved, &mut report);
        self.restore_builders(saved, &buildings.site_work, &mut report);
        self.restore_fights(&saved.fights, &mut report);
        self.restore_homeward(saved, &mut report);
        self.restore_requests(saved, &roads.numbers, &mut report);
        self.restore_steps(saved, &mut report);
        self.restore_statistics_and_counts(saved);
        // The costs the save stored are not searched again; last, after every
        // renumbering the rebuild made. A pair the save holds twice keeps its
        // first cost (FMT-SAV-3.9).
        let mut taken = std::collections::BTreeSet::new();
        for c in &saved.route_costs {
            let pair = (c.player, c.kind, c.from.min(c.to), c.from.max(c.to));
            if self.players.contains(&c.player) && taken.insert(pair) {
                self.route_store
                    .preset(c.player, c.kind, c.from, c.to, c.cost);
            }
        }
        // The generator goes on where the save left it (FMT-SAV-3.2,
        // SIM-RNG-2.3).
        if let Some([state, seed]) = saved.random {
            self.rng.restore(state, seed);
        }
        self.recompute_all_placement();
        report
    }

    /// The players the save has, each once.
    fn restore_players(&mut self, saved: &Restore) {
        self.players.clear();
        for &p in &saved.players {
            if is_player(p) && !self.players.contains(&p) {
                self.players.push(p);
            }
        }
    }

    fn restore_flags(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for &(player, at) in &saved.flags {
            if is_player(player) && self.terrain.contains(at) && self.flag_at(at).is_none() {
                self.put_flag(player, at);
                report.flags += 1;
            }
        }
    }

    /// The owner of each field and who has explored it.
    fn restore_land(&mut self, saved: &Restore) {
        if saved.owners.len() == self.owners.len() {
            self.owners = saved
                .owners
                .iter()
                .map(|&o| o.filter(|&p| is_player(p)))
                .collect();
        }
        if saved.explored.len() == self.explored.len() {
            for (mine, &bits) in self.explored.iter_mut().zip(&saved.explored) {
                *mine |= bits;
            }
        }
    }

    /// The tick the game goes on with, the game's seconds at it, and the ticks
    /// growing trees and fields have left.
    fn restore_clock(&mut self, saved: &Restore) {
        // The saved counter is the last tick the original ran; the next is the
        // one after it (FMT-SAV-6.1).
        self.tick = saved.tick + 1;
        // The tick clock gains 0.1 a tick as a float32, so the game's seconds at
        // this tick are that sum, rounding included (ECO-FOOD-5.11b).
        let mut clock = 0.0f32;
        for _ in 0..self.tick {
            // Once the step is lost to rounding the sum stays: a damaged save's
            // enormous tick must not stop the game here.
            let next = clock + 0.1;
            if next == clock {
                break;
            }
            clock = next;
        }
        self.game_time = clock.bits();
        // The map part gives each growing tree or field the ticks it has left;
        // they count from the load (FMT-SAV-6.14).
        for deposit in self.deposits.values_mut() {
            if let crate::DepositState::Growing { ripe_at } = &mut deposit.state {
                if *ripe_at > 0 {
                    *ripe_at += self.tick;
                }
            }
        }
    }

    /// Whoever was saved on a step goes on with it, at its progress and rate,
    /// when his walk starts with that step (FMT-SAV-6.17). An idle carrier stands
    /// on his idle field, unless he was walking back to it along his road.
    fn restore_steps(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for step in &saved.steps {
            if step.carrier_back && self.restore_walk_back(step) {
                report.steps += 1;
                continue;
            }
            if step.carrier_idle && self.restore_step_onto_road(step) {
                report.steps += 1;
                continue;
            }
            let carrier = self
                .carriers
                .iter_mut()
                .find(|c| c.number == step.number && c.task != CarrierTask::Retired)
                .map(|c| &mut c.walker);
            let settlers = self.settlers.iter_mut().flatten();
            let walker = carrier.or_else(|| {
                settlers
                    .filter(|s| s.number == step.number)
                    .map(|s| &mut s.walker)
                    .next()
            });
            if walker.is_some_and(|w| w.resume_step(step.from, step.to, step.progress, step.rate)) {
                report.steps += 1;
            }
        }
    }

    /// FMT-SAV-6.17a (c): an idle carrier saved on a step between two fields of
    /// his own road, walking back to his idle field, goes on with that step and
    /// then along the road to the idle field. False, and nothing changed, for a
    /// step that does not lead along his road towards the idle field.
    fn restore_walk_back(&mut self, step: &RestoredStep) -> bool {
        let Some(c) = self
            .carriers
            .iter()
            .position(|c| c.number == step.number && c.task == CarrierTask::Idle)
        else {
            return false;
        };
        let Some(road) = self.roads[self.carriers[c].road].as_ref() else {
            return false;
        };
        let idle = crate::transport::idle_field(&road.path);
        if !road.path.contains(&step.from) || !road.path.contains(&step.to) || step.from == idle {
            return false;
        }
        let mut walker = crate::movement::Walker::new(step.from);
        walker.walk(crate::transport::along(&road.path, step.from, idle));
        if !walker.resume_step(step.from, step.to, step.progress, step.rate) {
            return false;
        }
        self.carriers[c].walker = walker;
        true
    }

    /// FMT-SAV-6.17a (b): an idle carrier saved on a step from a field off his
    /// road onto one of its two flags goes on with that step and, on the flag,
    /// looks for work there first, as one out of a warehouse (TRN-CARRY-2.2,
    /// TRN-CARRY T37); then he walks to his idle field. False, and nothing changed, for
    /// any other step.
    fn restore_step_onto_road(&mut self, step: &RestoredStep) -> bool {
        let Some(c) = self
            .carriers
            .iter()
            .position(|c| c.number == step.number && c.task == CarrierTask::Idle)
        else {
            return false;
        };
        let Some(road) = self.roads[self.carriers[c].road].as_ref() else {
            return false;
        };
        let ends = [road.path[0], *road.path.last().expect("road ends")];
        if !ends.contains(&step.to) || road.path.contains(&step.from) {
            return false;
        }
        let mut walker = crate::movement::Walker::new(step.from);
        walker.walk([step.to]);
        if !walker.resume_step(step.from, step.to, step.progress, step.rate) {
            return false;
        }
        let carrier = &mut self.carriers[c];
        carrier.walker = walker;
        // As one out of a warehouse, with its tick standing on the flag
        // (ECO-WORK-3.8d).
        carrier.task = CarrierTask::Arrive {
            flag: step.to,
            stand: true,
        };
        true
    }

    /// The players' statistics go on from the saved series, the coins and frags
    /// from the saved totals, and so does the productivity decay count
    /// (FMT-SAV-3.11).
    fn restore_statistics_and_counts(&mut self, saved: &Restore) {
        for (player, series) in &saved.statistics {
            if self.players.contains(player) {
                self.restore_statistics(*player, series);
            }
        }
        for &(player, [coins, frags]) in &saved.totals {
            if let Some(stats) = self.statistics.get_mut(&player) {
                stats.coins = coins;
                stats.frags = frags;
            }
        }
        // The decay count reaches 600, the next decay, in the (600 - count)th tick
        // after the load. The sampling count is not saved and starts at 0 in the
        // first tick after the load (UI-GAME-8.5a).
        let at = self.tick;
        if let Some(count) = saved.productivity_count {
            let count = u64::from(count % 600);
            self.productivity_phase = (count + 1 + 600 - at % 600) % 600;
        }
        self.sample_phase = (crate::statistics::SAMPLE_TICKS
            - at % crate::statistics::SAMPLE_TICKS)
            % crate::statistics::SAMPLE_TICKS;
    }

    /// The military counters and the players' settings (FMT-SAV-6.9, 6.11).
    fn restore_military(&mut self, saved: &Restore) {
        if let Some(counters) = saved.military_counters {
            self.military_timers = crate::military::Timers::restored(counters);
        }
        for (player, m) in &saved.military_settings {
            let sound = m.allocation.iter().chain([&m.attack, &m.defenders]);
            if self.players.contains(player) && sound.into_iter().all(|f| f.is_finite()) {
                let settings = crate::MilitarySettings::restored(m);
                self.military_settings.insert(*player, settings);
            }
        }
    }

    /// Runs `make`, which takes one object number, so that it takes `number`, a
    /// saved object's own; the counter goes on as before. Without a saved number
    /// it takes the counter's next (FMT-SAV-2.2, SIM-START-4.1).
    fn numbered<R>(&mut self, number: Option<u32>, make: impl FnOnce(&mut World) -> R) -> R {
        let Some(n) = number else {
            return make(self);
        };
        let counter = self.next_object;
        self.next_object = n;
        let made = make(self);
        debug_assert!(self.next_object <= n.wrapping_add(1), "one number taken");
        self.next_object = counter;
        made
    }
}
