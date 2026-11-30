//! Ships, harbours and expeditions (`specs/SHIP-ships-expeditions.md`).
//!
//! A finished ship is a [`Vessel`] with a state machine (SHIP-2); a finished
//! harbour is a [`Harbour`] with docking places (SHIP-1), transfer orders
//! (SHIP-4) and an expedition (SHIP-5). Both are updated in
//! [`World::update_navy`], ships first, then harbours (the order between the
//! two is not traced, Q-154).

use crate::float::Bits;
use std::collections::VecDeque;

use crate::grid::{self, Point};
use crate::map::{state, Terrain};
use crate::movement::{self, Walker};
use crate::{PlayerId, Rejection, Requester, SettlerJob, World};

/// SHIP-2.4a (T25): the search counter of a ship pushed out of its berth:
/// the recorded 90 is 89 in ours' counter (SHIP-2.4, "the counter as an
/// implementation sees it", (iv): it tries in its twelfth update after the
/// one that turns it to searching).
const PUSHED_OUT_COUNTER: u32 = 89;

/// SHIP-2.4, SHIP-4, SHIP-5.2: counters run 0 to 100, one event every 101
/// updates.
const PERIOD_LAST: u32 = 100;
/// UI-GAME-4.5 c: the default ship names per tribe, keys 0 to 20.
const SHIP_NAMES: usize = 21;
/// SHIP-3.4: radius explored by a moving ship, and on arriving at an
/// expedition target.
const SAILING_EXPLORE: u32 = 3;
const ARRIVAL_EXPLORE: u32 = 6;
/// SHIP-7.1: the ship must be closer than this to the harbour spot.
const BUILD_DISTANCE: u32 = 5;
/// SHIP-6.1: the rings searched around a spot for its landing field.
const LANDING_RINGS: u32 = 3;
/// SHIP-6.1: spots this close to the ship's own harbour are skipped.
const OWN_HARBOUR_DISTANCE: u32 = 3;
/// SHIP-1.2: the ring of docking places.
const DOCK_RING: u32 = 3;
const WAITING_FOR_ORDERS: &str = "Ship waiting for Orders";

/// SHIP-2.2: what a ship is doing (the binary's names in quotes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipState {
    Idle,
    /// "search"
    Search,
    /// "to harbour"
    ToHarbour,
    /// "docked"
    Docked,
    /// "waiting" for an expedition decision
    Waiting,
    /// "sailing" to an expedition position
    Sailing,
    /// "unloading" (transfer of goods)
    Unloading,
    /// "making room" (move to a free position)
    MakingRoom,
    /// "returning" after a cancelled expedition
    Returning,
}

/// SHIP-4.4: goods aboard for a destination harbour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cargo {
    pub destination: Point,
    /// (good, count); soldiers and other settlers are goods of their
    /// profession.
    pub goods: Vec<(u32, u32)>,
}

/// SHIP-6.1: a landing option: the harbour spot and the field of the ship's
/// sea the ship sails to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    pub spot: Point,
    pub field: Point,
}

/// The state of a finished ship.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vessel {
    /// SHIP-2.1: the state machine has started on a water field.
    pub launched: bool,
    pub state: ShipState,
    /// SHIP-2.4: the search counter, 0 to 100.
    pub counter: u32,
    pub walker: Walker,
    /// The harbour it is linked to (reserved or docked there), by field.
    pub harbour: Option<Point>,
    /// SHIP-4.4: the transfer-call link, the harbour that has called it to
    /// load.
    pub called: Option<Point>,
    /// SHIP-5.3 (T37, E-ship-031): the expedition-call link, a link of its
    /// own: no transfer call tests or clears it.
    pub expedition_call: Option<Point>,
    /// SHIP-2.5, 6.4: the last port position.
    pub port: Option<Point>,
    pub cargo: Vec<Cargo>,
    /// SHIP-6: expedition mode, and what is aboard for it (the harbour's
    /// materials and the builder).
    pub expedition: bool,
    pub aboard: Vec<(u32, u32)>,
    pub target: Option<Landing>,
    /// SHIP-6.1: one option per compass direction.
    pub options: [Option<Landing>; 6],
}

impl Vessel {
    pub fn new(at: Point) -> Self {
        Self {
            launched: false,
            state: ShipState::Idle,
            counter: 0,
            walker: Walker::new(at),
            harbour: None,
            called: None,
            expedition_call: None,
            port: None,
            cargo: Vec::new(),
            expedition: false,
            aboard: Vec::new(),
            target: None,
            options: [None; 6],
        }
    }
}

/// SHIP-1.2, 1.3: a docking place and the ships (by index) that have it
/// reserved or are docked at it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dock {
    pub field: Point,
    pub reserved: Option<usize>,
    pub docked: Option<usize>,
}

/// SHIP-4.1: a good the harbour's island needs from overseas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub good: u32,
    pub count: u32,
    /// The harbour that has been given the transfer order.
    pub supplier: Option<Point>,
    /// SHIP-4.2 (a): the harbours already asked.
    pub asked: Vec<Point>,
}

/// SHIP-4.2: a transfer order: `count` of `good` for the harbour at
/// `destination`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub good: u32,
    pub count: u32,
    pub destination: Point,
}

/// SHIP-5: the harbour side of an expedition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpeditionState {
    Inactive,
    /// SHIP-5.2
    Gathering,
    /// SHIP-5.3
    GettingShip,
    /// SHIP-5.4: the called ship, by index.
    WaitingForShip(usize),
}

/// A finished harbour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harbour {
    pub at: Point,
    pub docks: Vec<Dock>,
    /// SHIP-4: the pass counter, 0 to 100.
    pub counter: u32,
    pub needs: Vec<Need>,
    pub transfers: Vec<Transfer>,
    /// SHIP-4.4: the ship called to load, by index.
    pub called: Option<usize>,
    pub expedition: ExpeditionState,
    pub expedition_counter: u32,
    /// SHIP-5.2: materials set aside, and whether the builder is.
    pub aside: Vec<(u32, u32)>,
    pub builder_aside: bool,
    /// SHIP-4 (T26): finished in this tick; its first update is in the
    /// next, so its passes fall 101, 202, ... ticks after its finishing.
    pub fresh: bool,
}

/// One row of a harbour's expedition page (UI-GAME-8.1, SHIP-5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpeditionGood {
    pub good: u32,
    pub required: u32,
    pub aside: u32,
}

/// Labels the connected regions of the map: water fields that are not
/// DoodadBlocked (the seas, SHIP-3.1) and, apart, the other fields (land
/// continents). Label 0 is blocked water. The landmass tests that the specs
/// tie to the map's stored continents read [`World::continent_of`] instead
/// (FMT-S2M-4.9).
pub(crate) fn compute_regions(terrain: &Terrain) -> Vec<u32> {
    let mut label = vec![0u32; terrain.len()];
    let kind = |f: Point| -> Option<bool> {
        let water = terrain.has(f, state::WATER);
        if water && terrain.has(f, state::DOODAD_BLOCKED) {
            None
        } else {
            Some(water)
        }
    };
    let mut next = 0;
    for start in terrain.fields() {
        if label[terrain.index(start)] != 0 {
            continue;
        }
        let Some(water) = kind(start) else { continue };
        next += 1;
        label[terrain.index(start)] = next;
        let mut queue = VecDeque::from([start]);
        while let Some(f) = queue.pop_front() {
            for n in terrain.neighbours(f).into_iter().flatten() {
                let i = terrain.index(n);
                if label[i] == 0 && kind(n) == Some(water) {
                    label[i] = next;
                    queue.push_back(n);
                }
            }
        }
    }
    label
}

/// The stand-in continent layer of a world made without a map file (tests,
/// fixtures): each region of [`compute_regions`] as its own index, blocked
/// water -1. A game from a map loads the file's layer (FMT-S2M-4.9).
pub(crate) fn continents_from_regions(regions: &[u32]) -> Vec<i32> {
    regions
        .iter()
        .map(|&r| if r == 0 { -1 } else { r as i32 })
        .collect()
}

impl World {
    /// FMT-S2M-4.8, 4.9: the map's continent layer, used as loaded; a layer
    /// of another size than the map is ignored.
    pub fn set_continents(&mut self, continents: Vec<i32>) {
        if continents.len() == self.terrain.len() {
            self.continents = continents;
        }
    }

    /// FMT-S2M-4.8, 4.9: the map's stored continent index of `field`, -1
    /// for none (mountains and other blocked ground, doodad-blocked water);
    /// `None` outside the map. Landmass tests compare indices for equality,
    /// so two -1 fields are on the same landmass.
    pub fn continent_of(&self, field: Point) -> Option<i32> {
        self.terrain
            .contains(field)
            .then(|| self.continents[self.terrain.index(field)])
    }

    /// FMT-S2M-4.9: the positions of the land continent object of `index`
    /// (its field cursors, the harbour spots); none for a water continent
    /// or an index without an object.
    pub fn land_spots(&self, index: i32) -> &[Point] {
        self.land_spots.get(&index).map_or(&[], Vec::as_slice)
    }

    /// SHIP-1.1, 6.1: the harbour spots the map marks on its land
    /// continents, in map order (row by row).
    pub fn set_harbour_spots(&mut self, mut spots: Vec<Point>) {
        spots.retain(|&s| self.terrain.contains(s));
        spots.sort_by_key(|&s| self.terrain.index(s));
        spots.dedup();
        self.harbour_spots = spots;
    }

    pub fn harbour_spots(&self) -> &[Point] {
        &self.harbour_spots
    }

    pub fn harbours(&self) -> &[Harbour] {
        &self.harbours
    }

    /// DEBUG ONLY, not a game rule: a finished ship of `owner` on the water
    /// field `at`, for scenarios and tests of other crates. Its index in
    /// [`World::ships`].
    pub fn debug_add_ship(&mut self, owner: PlayerId, at: Point) -> usize {
        self.ships.push(crate::Ship {
            owner,
            at,
            water: None,
            frame_work: 0,
            main_work: 0,
            step_amount: None,
            name: None,
            vessel: Vessel::new(at),
        });
        self.ships.len() - 1
    }

    /// DEBUG ONLY, not a game rule: ship `index` is launched where it
    /// stands (SHIP-2.1), for tests of other crates.
    pub fn debug_launch_ship(&mut self, index: usize) {
        if let Some(s) = self.ships.get_mut(index) {
            s.vessel.launched = true;
        }
    }

    pub fn harbour_at(&self, at: Point) -> Option<&Harbour> {
        self.harbours.iter().find(|h| h.at == at)
    }

    /// The region (sea or continent) a field is in; 0 for blocked water.
    pub fn region_of(&self, field: Point) -> u32 {
        self.regions[self.terrain.index(field)]
    }

    /// SHIP-4.1 (Q-063): a requester of `good` is attached to the harbour
    /// on `harbour`: one more in its need entry of the good (made on its
    /// first requester).
    pub(crate) fn attach_need(&mut self, harbour: Point, good: u32) {
        let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) else {
            return;
        };
        match h.needs.iter_mut().find(|n| n.good == good) {
            Some(n) => n.count += 1,
            None => h.needs.push(Need {
                good,
                count: 1,
                supplier: None,
                asked: Vec::new(),
            }),
        }
    }

    /// SHIP-4.1 (Q-063): a requester of `good` is detached from the harbour
    /// on `harbour`: one fewer at once; the entry goes with its last
    /// requester (the original also waits for the goods under way, its
    /// second count: medium; ours keeps no such count).
    pub(crate) fn detach_need(&mut self, harbour: Point, good: u32) {
        let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) else {
            return;
        };
        if let Some(n) = h.needs.iter_mut().find(|n| n.good == good) {
            n.count = n.count.saturating_sub(1);
        }
        h.needs.retain(|n| n.count > 0);
    }

    /// SHIP-4.1 (Q-063): the harbour a request of `player` for `good` is
    /// attached to: among the player's finished harbours whose flag is
    /// reachable over the roads from the requester's flag (`costs`, the
    /// routes towards it), which accept the good (their stock settings) and
    /// have a docking place on a sea where the player has a finished ship,
    /// the one with the lowest route cost; on equal cost the first in the
    /// harbour list. None: the request stays unattached.
    pub(crate) fn harbour_for(
        &self,
        player: PlayerId,
        good: u32,
        costs: &crate::transport::CostsTo,
    ) -> Option<Point> {
        let seas: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.owner == player && s.finished())
            .map(|s| self.region_of(s.vessel.walker.at))
            .filter(|&sea| sea != 0)
            .collect();
        if seas.is_empty() {
            return None;
        }
        let mut best: Option<(Point, u32)> = None;
        for h in &self.harbours {
            if self.harbour_owner(h.at) != Some(player)
                || !self.warehouse_accepts(h.at, good)
                || !h
                    .docks
                    .iter()
                    .any(|d| seas.contains(&self.region_of(d.field)))
            {
                continue;
            }
            let Some(cost) = costs.from(self.flag_of(h.at)) else {
                continue;
            };
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((h.at, cost));
            }
        }
        best.map(|(at, _)| at)
    }

    /// SHIP-4.1 (corrected 2026-11-21 eve, T24): the harbour a ware order of
    /// `player` for `good` is attached to: the harbours passing the tests of
    /// [`World::harbour_for`] (reachability by `costs`, the routes towards
    /// the order's flag), each then asked, once and in the harbour list's
    /// order, the stored ware route cost (TRN-CARRY-5.3a) from the flag
    /// `from` of the matching's representative order (ECO-REQ-5.3d) to its
    /// flag; the lowest wins, on equal cost the first.
    pub(crate) fn harbour_for_stored(
        &mut self,
        player: PlayerId,
        good: u32,
        costs: &crate::transport::CostsTo,
        from: Point,
    ) -> Option<Point> {
        let seas: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.owner == player && s.finished())
            .map(|s| self.region_of(s.vessel.walker.at))
            .filter(|&sea| sea != 0)
            .collect();
        if seas.is_empty() {
            return None;
        }
        let candidates: Vec<Point> = self
            .harbours
            .iter()
            .filter(|h| {
                self.harbour_owner(h.at) == Some(player)
                    && self.warehouse_accepts(h.at, good)
                    && h.docks
                        .iter()
                        .any(|d| seas.contains(&self.region_of(d.field)))
                    && costs.from(self.flag_of(h.at)).is_some()
            })
            .map(|h| h.at)
            .collect();
        let mut best: Option<(Point, u32)> = None;
        for at in candidates {
            let to = self.flag_of(at);
            let Some(cost) = self.stored_ware_cost(player, from, to) else {
                continue;
            };
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((at, cost));
            }
        }
        best.map(|(at, _)| at)
    }

    /// SHIP-4.1 (Q-063): whether the player has a harbour (only then can a
    /// request be attached).
    pub(crate) fn has_harbour(&self, player: PlayerId) -> bool {
        self.harbours
            .iter()
            .any(|h| self.harbour_owner(h.at) == Some(player))
    }

    // ---- Harbours (SHIP-1) ----

    /// SHIP-1.2, 1.4: a harbour is finished: it is a warehouse and makes
    /// its docking places once.
    pub(crate) fn make_harbour(&mut self, at: Point) {
        if self.harbours.iter().any(|h| h.at == at) {
            return;
        }
        self.warehouses.entry(at).or_default();
        let (width, height) = (self.terrain.width, self.terrain.height);
        let mut docks = Vec::new();
        for field in grid::ring(at, DOCK_RING, width, height) {
            let usable = self.terrain.has(field, state::WATER)
                && !self
                    .terrain
                    .has(field, state::DOODAD_BLOCKED | state::LANDING_POSITION)
                && !self
                    .terrain
                    .neighbours(field)
                    .into_iter()
                    .flatten()
                    .any(|n| self.terrain.has(n, state::LANDING_POSITION));
            if usable {
                self.set_bits(field, state::LANDING_POSITION, true);
                docks.push(Dock {
                    field,
                    reserved: None,
                    docked: None,
                });
            }
        }
        self.harbours.push(Harbour {
            at,
            docks,
            counter: 0,
            needs: Vec::new(),
            transfers: Vec::new(),
            called: None,
            expedition: ExpeditionState::Inactive,
            expedition_counter: 0,
            aside: Vec::new(),
            builder_aside: false,
            fresh: true,
        });
    }

    /// The building on `at` is gone (SHIP-4.8, T29): its harbour record
    /// ends with its needs, transfers, docking places and expedition (the
    /// goods set aside are lost); ships linked to it read the link gone and
    /// search by their own rules (2.3 to 2.6), their counters kept. Its
    /// cargo entries aboard ships are dropped: a stand-in until Q-1089.
    pub(crate) fn harbour_removed(&mut self, at: Point) {
        let Some(index) = self.harbours.iter().position(|h| h.at == at) else {
            return;
        };
        // SHIP-4.1 (Q-063 end, 4): every ware order and settler request
        // attached to it is detached at once, and its need list goes with
        // it; they may attach elsewhere at their next turn.
        for o in self.orders.iter_mut().filter(|o| o.harbour == Some(at)) {
            o.harbour = None;
        }
        for r in self.queue.iter_mut().filter(|r| r.harbour == Some(at)) {
            r.harbour = None;
        }
        let gone = self.harbours.remove(index);
        // What is lost here leaves the ware ledger as used up (SHIP-4.8 2:
        // the goods set aside; the cargo entries dropped, the stand-in until
        // Q-1089), as the stock lost with the building does.
        let mut lost: Vec<(u32, u32)> = gone.aside.clone();
        for ship in &mut self.ships {
            let v = &mut ship.vessel;
            if v.harbour == Some(at) {
                v.harbour = None;
            }
            if v.called == Some(at) {
                v.called = None;
            }
            if v.expedition_call == Some(at) {
                v.expedition_call = None;
            }
            v.cargo.retain(|c| {
                let keep = c.destination != at;
                if !keep {
                    lost.extend_from_slice(&c.goods);
                }
                keep
            });
        }
        for (good, n) in lost {
            self.used(good, n);
        }
        for h in &mut self.harbours {
            h.transfers.retain(|t| t.destination != at);
            for need in &mut h.needs {
                if need.supplier == Some(at) {
                    need.supplier = None;
                }
            }
        }
    }

    /// SHIP-1.3: the harbour has a docking place that is neither reserved
    /// nor occupied and lies on the same sea as `field`.
    fn reachable_by_sea(&self, harbour: Point, field: Point) -> bool {
        let sea = self.region_of(field);
        sea != 0
            && self.harbour_at(harbour).is_some_and(|h| {
                h.docks.iter().any(|d| {
                    d.reserved.is_none() && d.docked.is_none() && self.region_of(d.field) == sea
                })
            })
    }

    /// Reserve the first free docking place of `harbour` on the ship's
    /// sea (which of several is not traced, Q-154); its field.
    fn reserve_dock(&mut self, harbour: Point, ship: usize) -> Option<Point> {
        let sea = self.region_of(self.ships[ship].vessel.walker.at);
        let regions = &self.regions;
        let terrain = &self.terrain;
        let h = self.harbours.iter_mut().find(|h| h.at == harbour)?;
        let dock = h.docks.iter_mut().find(|d| {
            d.reserved.is_none() && d.docked.is_none() && regions[terrain.index(d.field)] == sea
        })?;
        dock.reserved = Some(ship);
        Some(dock.field)
    }

    /// The ship drops its harbour link and the reservation or berth it
    /// holds there.
    fn release_links(&mut self, ship: usize) {
        if let Some(at) = self.ships[ship].vessel.harbour.take() {
            if let Some(h) = self.harbours.iter_mut().find(|h| h.at == at) {
                for d in &mut h.docks {
                    if d.reserved == Some(ship) {
                        d.reserved = None;
                    }
                    if d.docked == Some(ship) {
                        d.docked = None;
                    }
                }
            }
        }
    }

    /// The harbour the ship is docked at.
    fn docked_at(&self, ship: usize) -> Option<Point> {
        let at = self.ships[ship].vessel.harbour?;
        self.harbour_at(at)?
            .docks
            .iter()
            .any(|d| d.docked == Some(ship))
            .then_some(at)
    }

    // ---- Ships (SHIP-2, 3) ----

    /// SHIP-3.1 (T13): the fields from `from` (not included) to `to`: the
    /// ship's route search, its read-out drawing from the generator; none
    /// to another sea.
    fn sea_route(&mut self, from: Point, to: Point) -> Option<Vec<Point>> {
        if from == to {
            return Some(Vec::new());
        }
        let sea = self.region_of(from);
        if sea == 0 || self.region_of(to) != sea {
            return None;
        }
        movement::ship_walk(&self.terrain, &mut self.rng, from, to).map(|r| r.fields)
    }

    /// Start the ship sailing to `to`; false if there is no way.
    /// SHIP-3.1: the ship starts a route to `to`. SHIP-2.7: every route
    /// start clears its last port position (one to its own field too).
    fn sail(&mut self, ship: usize, to: Point) -> bool {
        self.ships[ship].vessel.port = None;
        let from = self.ships[ship].vessel.walker.at;
        match self.sea_route(from, to) {
            Some(path) => {
                self.ships[ship].vessel.walker.walk(path);
                true
            }
            None => false,
        }
    }

    /// SHIP-2.1: a finished ship starts at a water field next to where it
    /// was built (the field it was built on is a Coast field of the land,
    /// Q-130, Q-154).
    fn launch_field(&self, at: Point) -> Point {
        let (width, height) = (self.terrain.width, self.terrain.height);
        (0..=LANDING_RINGS)
            .flat_map(|k| grid::ring(at, k, width, height))
            .find(|&f| self.region_of(f) != 0 && self.terrain.has(f, state::WATER))
            .unwrap_or(at)
    }

    /// SHIP-4.4: a ship that can be called: finished, not on an expedition,
    /// not moving, without a transfer-call link, empty. SHIP-5.3 (T37): the
    /// expedition-call link is not tested, by either call.
    fn ship_is_free(&self, i: usize) -> bool {
        let s = &self.ships[i];
        let v = &s.vessel;
        s.finished()
            && v.launched
            && !v.expedition
            && v.aboard.is_empty()
            && !v.walker.is_walking()
            && v.called.is_none()
            && v.cargo.is_empty()
            && matches!(
                v.state,
                ShipState::Idle | ShipState::Search | ShipState::Docked
            )
    }

    /// The nearest free ship of `owner` accepted by `fits` (straight-line
    /// distance to `to`, the first in the ship list on ties).
    fn nearest_free_ship(
        &self,
        owner: PlayerId,
        to: Point,
        fits: impl Fn(&World, usize) -> bool,
    ) -> Option<usize> {
        let mut best: Option<(u32, usize)> = None;
        for i in 0..self.ships.len() {
            if self.ships[i].owner != owner || !self.ship_is_free(i) || !fits(self, i) {
                continue;
            }
            let d = grid::distance(self.ships[i].vessel.walker.at, to);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, i));
            }
        }
        best.map(|(_, i)| i)
    }

    /// SHIP-4.4 'which ship, exactly' (T32): the ship a transfer of harbour
    /// `h` to `destination` calls. The harbour's docking places in their
    /// order, skipping one whose sea is none of the destination's docking
    /// places' seas; per place the ships of `owner` on its sea that are
    /// linked to this harbour (whatever they do) or free and linked to no
    /// harbour; the nearest to that place (the first in the ship list on
    /// ties); the first place with a candidate decides. SHIP-4.4 'which
    /// link, exactly' (T34): "linked" is the transfer-call link only; where
    /// the ship lies docked does not matter, so a free ship lying idle at
    /// another harbour is a candidate, and a sailing ship is never free.
    pub(crate) fn transfer_ship(
        &self,
        h: usize,
        owner: PlayerId,
        destination: Point,
    ) -> Option<usize> {
        let at = self.harbours[h].at;
        let seas: Vec<u32> = self
            .harbour_at(destination)
            .map(|d| d.docks.iter().map(|x| self.region_of(x.field)).collect())
            .unwrap_or_default();
        for dock in self.harbours[h].docks.iter().map(|d| d.field) {
            let sea = self.region_of(dock);
            if sea == 0 || !seas.contains(&sea) {
                continue;
            }
            let mut best: Option<(u32, usize)> = None;
            for i in 0..self.ships.len() {
                let s = &self.ships[i];
                if s.owner != owner || self.region_of(s.vessel.walker.at) != sea {
                    continue;
                }
                let linked = s.finished() && s.vessel.called == Some(at);
                let free = self.ship_is_free(i);
                if !linked && !free {
                    continue;
                }
                let d = grid::distance(s.vessel.walker.at, dock);
                if best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, i));
                }
            }
            if let Some((_, i)) = best {
                return Some(i);
            }
        }
        None
    }

    /// A ship is called to a harbour to load (SHIP-4.4): it leaves what it
    /// was doing.
    fn call_ship(&mut self, ship: usize, harbour: Point) {
        let v = &mut self.ships[ship].vessel;
        v.called = Some(harbour);
        v.state = ShipState::Idle;
    }

    /// SHIP-5.3 (T37): a ship is called for the expedition of `harbour`:
    /// its expedition-call link only.
    fn call_ship_for_expedition(&mut self, ship: usize, harbour: Point) {
        let v = &mut self.ships[ship].vessel;
        v.expedition_call = Some(harbour);
        v.state = ShipState::Idle;
    }

    pub(crate) fn update_navy(&mut self) {
        for i in 0..self.ships.len() {
            if self.ships[i].finished() {
                self.update_ship(i);
            }
        }
        // SHIP-4 the passes' ticks (T26): a harbour finished in this tick
        // has its first update in the next one. Its update itself is part
        // of its building's (SHIP-4.3, T28: [`Self::update_harbour_at`]).
        for h in &mut self.harbours {
            h.fresh = false;
        }
    }

    /// SHIP-4.3 "when the pass runs within the tick" (T28): the harbour's
    /// update (its expedition step and the 101-tick pass) is its building's
    /// own update in the buildings' part of the tick, before the request
    /// queue and the transport jobs.
    pub(crate) fn update_harbour_at(&mut self, at: Point) {
        if let Some(h) = self.harbours.iter().position(|h| h.at == at) {
            self.update_harbour(h);
        }
    }

    fn update_ship(&mut self, i: usize) {
        if !self.ships[i].vessel.launched {
            // SHIP-2.1
            let field = self.launch_field(self.ships[i].at);
            let v = &mut self.ships[i].vessel;
            v.walker = Walker::new(field);
            v.launched = true;
            v.state = ShipState::Idle;
        }
        // Movement first, so that the update in which a ship arrives sees
        // it stopped.
        if self.ships[i].vessel.walker.is_walking() {
            let speed = self.ship_rules.speed;
            self.ships[i]
                .vessel
                .walker
                .advance(&self.terrain, speed, |_| true);
            let at = self.ships[i].vessel.walker.at;
            let owner = self.ships[i].owner;
            // SHIP-3.4
            if !self.explored(owner, at) {
                self.explore(owner, at, SAILING_EXPLORE);
            }
        }
        match self.ships[i].vessel.state {
            ShipState::Idle => self.ship_idle(i),
            ShipState::Search => self.ship_search(i),
            ShipState::ToHarbour => self.ship_to_harbour(i),
            ShipState::Docked => {
                // SHIP-2.6
                let v = &mut self.ships[i].vessel;
                if v.harbour.is_some() {
                    v.state = ShipState::Idle;
                } else {
                    v.state = ShipState::Search;
                    v.counter = 0;
                }
            }
            ShipState::Waiting => {
                // SHIP-6.3
                let v = &mut self.ships[i].vessel;
                if let Some(target) = v.target {
                    v.state = ShipState::Sailing;
                    self.sail(i, target.field);
                } else if !v.expedition {
                    v.state = ShipState::Returning;
                }
            }
            ShipState::Sailing => self.ship_sailing(i),
            ShipState::Unloading => self.ship_unloading(i),
            ShipState::MakingRoom => {
                if !self.ships[i].vessel.walker.is_walking() {
                    let v = &mut self.ships[i].vessel;
                    v.state = ShipState::Search;
                    v.counter = 0;
                }
            }
            ShipState::Returning => {
                // SHIP-6.5: when stopped, search at once; SHIP-2.4 (T21,
                // Q-1073): its first try in the second update after this.
                if !self.ships[i].vessel.walker.is_walking() {
                    let v = &mut self.ships[i].vessel;
                    v.state = ShipState::Search;
                    v.counter = PERIOD_LAST - 1;
                }
            }
        }
    }

    /// SHIP-2.3
    fn ship_idle(&mut self, i: usize) {
        // 1: cargo aboard
        if !self.ships[i].vessel.cargo.is_empty() {
            self.ships[i].vessel.state = ShipState::Unloading;
            return;
        }
        // 2 (SHIP-2.3 read whole, T37): the expedition-call link first.
        if let Some(harbour) = self.ships[i].vessel.expedition_call {
            if self.docked_at(i) == Some(harbour) || self.answer_call(i, harbour) {
                return;
            }
            // The harbour cannot be reached: the call is void.
            self.ships[i].vessel.expedition_call = None;
            if let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) {
                if h.expedition == ExpeditionState::WaitingForShip(i) {
                    h.expedition = ExpeditionState::GettingShip;
                    h.expedition_counter = 0;
                }
            }
        }
        // 3: an expedition without a target
        if self.ships[i].vessel.expedition && self.ships[i].vessel.target.is_none() {
            self.start_waiting(i);
            return;
        }
        // 4: the transfer-call link
        if let Some(harbour) = self.ships[i].vessel.called {
            // Docked there: waiting for the harbour to load it (SHIP-4.4).
            if self.docked_at(i) == Some(harbour) || self.answer_call(i, harbour) {
                return;
            }
            // The harbour cannot be reached: the call is void.
            self.ships[i].vessel.called = None;
            if let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) {
                if h.called == Some(i) {
                    h.called = None;
                }
            }
        }
        // 4: expedition goods of a cancelled expedition, docked
        if !self.ships[i].vessel.aboard.is_empty() {
            if let Some(harbour) = self.docked_at(i) {
                let goods = std::mem::take(&mut self.ships[i].vessel.aboard);
                if let Some(w) = self.warehouses.get_mut(&harbour) {
                    for (good, count) in goods {
                        w.add(good, count);
                    }
                }
            }
        }
        // 5 (corrected 2026-11-21 eve, T25, Q-1074): a ship still linked
        // to its harbour (docked there) stays idle; one without a link
        // searches, keeping the counter it holds (SHIP-2.4a: 90 when it was
        // pushed out).
        let v = &mut self.ships[i].vessel;
        if v.harbour.is_none() {
            v.state = ShipState::Search;
        }
    }

    /// SHIP-5.3 (T37), a game saved before format 101: the one shared
    /// "called" link of a ship that a harbour's expedition waits for, and
    /// which that harbour has not called to load, was the expedition call.
    pub(crate) fn expedition_calls_from_the_shared_link(&mut self) {
        for h in 0..self.harbours.len() {
            let ExpeditionState::WaitingForShip(i) = self.harbours[h].expedition else {
                continue;
            };
            let at = self.harbours[h].at;
            if self.harbours[h].called == Some(i) {
                continue;
            }
            if let Some(v) = self.ships.get_mut(i).map(|s| &mut s.vessel) {
                if v.called == Some(at) {
                    v.called = None;
                    v.expedition_call = Some(at);
                }
            }
        }
    }

    /// SHIP-2.3 (2), (4): a called ship not docked at `harbour` reserves a
    /// place there and goes to harbour; false when it cannot reach it.
    fn answer_call(&mut self, i: usize, harbour: Point) -> bool {
        self.release_links(i);
        let at = self.ships[i].vessel.walker.at;
        // SHIP-2.4a: with no place free, an idle ship lying there makes
        // room.
        self.push_out_idle(harbour, i);
        if self.reachable_by_sea(harbour, at) {
            if let Some(dock) = self.reserve_dock(harbour, i) {
                if self.sail(i, dock) {
                    let v = &mut self.ships[i].vessel;
                    v.harbour = Some(harbour);
                    v.state = ShipState::ToHarbour;
                    return true;
                }
                self.release_dock_reservation(harbour, i);
            }
        }
        false
    }

    /// SHIP-2.4a (T25): a ship reserving a docking place at `harbour` for a
    /// call or to unload finds none free on its sea: the first docking place
    /// there (in their order) where a finished, idle, empty ship lies still
    /// linked to the harbour (no cargo, no expedition goods, no expedition,
    /// no target, not called) is freed: that ship's counter is set to the
    /// recorded 90 (ours' 89), its link and berth dropped. A harbour search
    /// never pushes out.
    fn push_out_idle(&mut self, harbour: Point, ship: usize) {
        let sea = self.region_of(self.ships[ship].vessel.walker.at);
        if sea == 0 || self.reachable_by_sea(harbour, self.ships[ship].vessel.walker.at) {
            return;
        }
        let Some(h) = self.harbour_at(harbour) else {
            return;
        };
        let lying = h
            .docks
            .iter()
            .filter(|d| self.region_of(d.field) == sea)
            .filter_map(|d| d.docked)
            .find(|&j| {
                let s = &self.ships[j];
                let v = &s.vessel;
                j != ship
                    && s.finished()
                    && v.state == ShipState::Idle
                    && v.harbour == Some(harbour)
                    && v.cargo.is_empty()
                    && v.aboard.is_empty()
                    && !v.expedition
                    && v.target.is_none()
                    && v.called.is_none()
                    && v.expedition_call.is_none()
            });
        if let Some(j) = lying {
            self.release_links(j);
            self.ships[j].vessel.counter = PUSHED_OUT_COUNTER;
        }
    }

    fn release_dock_reservation(&mut self, harbour: Point, ship: usize) {
        if let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) {
            for d in &mut h.docks {
                if d.reserved == Some(ship) {
                    d.reserved = None;
                }
            }
        }
    }

    /// SHIP-2.4
    fn ship_search(&mut self, i: usize) {
        if self.ships[i].vessel.counter < PERIOD_LAST {
            self.ships[i].vessel.counter += 1;
            return;
        }
        self.ships[i].vessel.counter = 0;
        self.release_links(i);
        let owner = self.ships[i].owner;
        let at = self.ships[i].vessel.walker.at;
        let mut best: Option<(u32, Point)> = None;
        for h in &self.harbours {
            let mine = self.building_at(h.at).is_some_and(|b| b.owner == owner);
            if !mine || !self.reachable_by_sea(h.at, at) {
                continue;
            }
            let d = grid::distance(at, h.at);
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, h.at));
            }
        }
        if let Some((_, harbour)) = best {
            if let Some(dock) = self.reserve_dock(harbour, i) {
                if self.sail(i, dock) {
                    let v = &mut self.ships[i].vessel;
                    v.harbour = Some(harbour);
                    v.state = ShipState::ToHarbour;
                } else {
                    self.release_dock_reservation(harbour, i);
                }
                return;
            }
        }
        // SHIP-3.3: making room
        if self.terrain.has(at, state::LANDING_POSITION) {
            let (width, height) = (self.terrain.width, self.terrain.height);
            let free: Vec<Point> = grid::ring(at, 1, width, height)
                .into_iter()
                .filter(|&f| {
                    self.terrain.has(f, state::WATER)
                        && !self.terrain.has(f, state::LANDING_POSITION)
                        && self.region_of(f) == self.region_of(at)
                })
                .collect();
            if !free.is_empty() {
                let k = (u64::from(self.rng.draw()) % 6) as usize;
                let to = free[(k + 1).min(free.len()) - 1];
                if to != at && self.sail(i, to) {
                    self.ships[i].vessel.state = ShipState::MakingRoom;
                }
            }
        }
    }

    /// SHIP-2.5
    fn ship_to_harbour(&mut self, i: usize) {
        if self.ships[i].vessel.walker.is_walking() {
            return;
        }
        let Some(at) = self.ships[i].vessel.harbour else {
            self.ships[i].vessel.state = ShipState::Idle;
            return;
        };
        let field = self.ships[i].vessel.walker.at;
        let docked = self
            .harbours
            .iter_mut()
            .find(|h| h.at == at)
            .and_then(|h| {
                h.docks
                    .iter_mut()
                    .find(|d| d.reserved == Some(i) && d.field == field)
            })
            .map(|d| {
                d.reserved = None;
                d.docked = Some(i);
            })
            .is_some();
        let v = &mut self.ships[i].vessel;
        if docked {
            // SHIP-2.5, 2.7: the harbour building's own field, not the
            // docking place's water field.
            v.port = Some(at);
            v.state = ShipState::Docked;
        } else {
            v.harbour = None;
            v.state = ShipState::Idle;
        }
    }

    /// SHIP-4.6
    fn ship_unloading(&mut self, i: usize) {
        if self.ships[i].vessel.walker.is_walking() {
            return;
        }
        let Some(first) = self.ships[i].vessel.cargo.first().cloned() else {
            self.ships[i].vessel.state = ShipState::Idle;
            return;
        };
        let destination = first.destination;
        if self.docked_at(i) == Some(destination) {
            self.ships[i].vessel.cargo.remove(0);
            if let Some(w) = self.warehouses.get_mut(&destination) {
                for &(good, count) in &first.goods {
                    w.add(good, count);
                }
            } else {
                for &(good, count) in &first.goods {
                    self.used(good, count);
                }
            }
            // SHIP-4.6: the requests waiting are told by the goods being
            // there: the next ware order pass serves them from the harbour's
            // stock, which detaches them (SHIP-4.1, Q-063 end (1)).
            return;
        }
        self.release_links(i);
        let at = self.ships[i].vessel.walker.at;
        // SHIP-2.4a: with no place free, an idle ship lying there makes room.
        self.push_out_idle(destination, i);
        if self.harbour_at(destination).is_some() && self.reachable_by_sea(destination, at) {
            if let Some(dock) = self.reserve_dock(destination, i) {
                if self.sail(i, dock) {
                    let v = &mut self.ships[i].vessel;
                    v.harbour = Some(destination);
                    v.state = ShipState::ToHarbour;
                    return;
                }
                self.release_dock_reservation(destination, i);
            }
        }
        // The destination cannot be reached: the entry is lost (Q-066), and
        // its goods leave the ware ledger as used up.
        let lost = self.ships[i].vessel.cargo.remove(0);
        for (good, count) in lost.goods {
            self.used(good, count);
        }
    }

    /// SHIP-6.1, 2.3 case 2: the ship starts waiting for orders.
    fn start_waiting(&mut self, i: usize) {
        let owner = self.ships[i].owner;
        let at = self.ships[i].vessel.walker.at;
        self.ships[i].vessel.options = self.landing_options(i);
        self.ships[i].vessel.state = ShipState::Waiting;
        // UI-GAME-11.1, 4.5 c (E-trace-030): the row names the ship.
        self.ship_message(owner, at, WAITING_FOR_ORDERS, i);
    }

    /// SHIP-6.1
    pub(crate) fn landing_options(&self, ship: usize) -> [Option<Landing>; 6] {
        let v = &self.ships[ship].vessel;
        let owner = self.ships[ship].owner;
        let at = v.walker.at;
        let sea = self.region_of(at);
        let (width, height) = (self.terrain.width, self.terrain.height);
        let mut options: [Option<(u32, Landing)>; 6] = [None; 6];
        // The spots of the last port position's land continent (SHIP-2.7);
        // none without one.
        let own = v.port.map(|p| self.continent_spots(p)).unwrap_or_default();
        for &spot in &self.harbour_spots {
            if own.contains(&spot) && grid::distance(at, spot) <= OWN_HARBOUR_DISTANCE {
                continue;
            }
            if !self.harbour_site_for(owner, spot) {
                continue;
            }
            let Some(field) = (1..=LANDING_RINGS)
                .flat_map(|k| grid::ring(spot, k, width, height))
                .find(|&f| sea != 0 && self.region_of(f) == sea)
            else {
                continue;
            };
            let direction = usize::from(movement::direction_toward(at, spot));
            let distance = grid::distance(at, spot);
            // The nearest wins; on equal distance the later spot.
            if options[direction].is_none_or(|(d, _)| distance <= d) {
                options[direction] = Some((distance, Landing { spot, field }));
            }
        }
        options.map(|o| o.map(|(_, landing)| landing))
    }

    /// SHIP-6.4
    fn ship_sailing(&mut self, i: usize) {
        if self.ships[i].vessel.walker.is_walking() {
            return;
        }
        let owner = self.ships[i].owner;
        let at = self.ships[i].vessel.walker.at;
        // SHIP-2.7: the first land neighbour of the stop field; none when
        // no neighbour qualifies (ring 1 only).
        let port = self.first_land_neighbour(at);
        let v = &mut self.ships[i].vessel;
        v.port = port;
        v.target = None;
        self.ships[i].vessel.options = self.landing_options(i);
        self.explore(owner, at, ARRIVAL_EXPLORE);
        self.ships[i].vessel.state = ShipState::Waiting;
        // UI-GAME-11.1, 4.5 c (E-trace-030): the row names the ship.
        self.ship_message(owner, at, WAITING_FOR_ORDERS, i);
    }

    // ---- Harbours (SHIP-4, 5) ----

    fn update_harbour(&mut self, h: usize) {
        // SHIP-4 the passes' ticks (T26): no update in the finishing tick.
        if self.harbours[h].fresh {
            return;
        }
        self.expedition_step(h);
        if self.harbours[h].counter < PERIOD_LAST {
            self.harbours[h].counter += 1;
            return;
        }
        self.harbours[h].counter = 0;
        self.harbour_pass(h);
    }

    fn harbour_owner(&self, at: Point) -> Option<PlayerId> {
        self.building_at(at).map(|b| b.owner)
    }

    /// SHIP-5.2 (T14, Q-297): the harbour's served orders of `good` not yet
    /// delivered: the wares on their way to it for an order (not storage
    /// trips, which are no order of it), in a warehouse helper's hands too.
    pub(crate) fn on_the_way(&self, at: Point, good: u32) -> u32 {
        let ordered = |t: &Option<crate::Target>| t.is_some_and(|t| t.at == at && !t.storage);
        let wares = self
            .wares()
            .filter(|(_, w)| w.good == good && ordered(&w.target))
            .count();
        let helpers = self
            .settlers()
            .filter(|(_, s)| {
                s.carrying == Some(good)
                    && matches!(&s.job, SettlerJob::CarryOut { target, .. } if ordered(target))
            })
            .count();
        (wares + helpers) as u32
    }

    /// Wares on their way to the building on `at`.
    fn wares_inbound(&self, at: Point, good: u32) -> u32 {
        self.wares()
            .filter(|(_, w)| w.good == good && w.target.is_some_and(|t| t.at == at))
            .count() as u32
    }

    /// SHIP-4.2 (c): the harbour can supply `good`.
    fn can_supply(&self, supplier: Point, good: u32) -> bool {
        let Some(w) = self.warehouses.get(&supplier) else {
            return false;
        };
        if !w.accepts(good) {
            return false;
        }
        if w.count(good) > 0 {
            return true;
        }
        let Some(owner) = self.harbour_owner(supplier) else {
            return false;
        };
        let network = self.route_costs_from(owner, self.flag_of(supplier));
        self.warehouses_of(owner).into_iter().any(|at| {
            self.warehouses[&at].count(good) > 0
                && (at == supplier || network.contains_key(&self.flag_of(at)))
        })
    }

    /// SHIP-4: one pass of a harbour, in the order 4.2, 4.3, 4.4.
    fn harbour_pass(&mut self, h: usize) {
        self.ask_for_needs(h);
        self.gather_transfers(h);
        self.load_ships(h);
    }

    /// SHIP-4.2
    fn ask_for_needs(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        // SHIP-4.2 a good the asking harbour holds (T26): the need is
        // skipped in the pass, neither checked nor asked.
        let held = |w: &World, good: u32| w.warehouses.get(&at).is_some_and(|s| s.count(good) > 0);
        // A need whose supplier can no longer supply it is cancelled.
        for n in 0..self.harbours[h].needs.len() {
            let need = self.harbours[h].needs[n].clone();
            if held(self, need.good) {
                continue;
            }
            if let Some(supplier) = need.supplier {
                // Goods the supplier has ordered into itself for the
                // transfer count as supply (Q-154).
                let gathering = self.open_orders(supplier, need.good)
                    + self.wares_inbound(supplier, need.good)
                    > 0;
                if !gathering && !self.can_supply(supplier, need.good) {
                    if let Some(s) = self.harbours.iter_mut().find(|x| x.at == supplier) {
                        s.transfers
                            .retain(|t| !(t.destination == at && t.good == need.good));
                    }
                    self.harbours[h].needs[n].supplier = None;
                }
            }
        }
        for n in 0..self.harbours[h].needs.len() {
            let need = self.harbours[h].needs[n].clone();
            if need.supplier.is_some() || held(self, need.good) {
                continue;
            }
            let chosen = (0..self.harbours.len()).find(|&o| {
                let other = &self.harbours[o];
                other.at != at
                    && self.harbour_owner(other.at) == Some(owner)
                    && !need.asked.contains(&other.at)
                    && !other.needs.iter().any(|x| x.good == need.good)
                    && self.can_supply(other.at, need.good)
            });
            if let Some(o) = chosen {
                let supplier = self.harbours[o].at;
                self.harbours[o].transfers.push(Transfer {
                    good: need.good,
                    count: need.count,
                    destination: at,
                });
                let entry = &mut self.harbours[h].needs[n];
                entry.asked.push(supplier);
                entry.supplier = Some(supplier);
            }
        }
    }

    /// SHIP-4.3: order the shortfall into the supplying harbour.
    fn gather_transfers(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        // SHIP-4.3 "what an order wants" (T28): the destination's need for
        // the good as it counts at this pass, not the order's count.
        let mut wanted: Vec<(u32, u32)> = Vec::new();
        for t in &self.harbours[h].transfers {
            let count = self.destination_need(t.destination, t.good);
            match wanted.iter_mut().find(|(g, _)| *g == t.good) {
                Some((_, n)) => *n += count,
                None => wanted.push((t.good, count)),
            }
        }
        for (good, count) in wanted {
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
            let target = self.target_of(at).expect("a harbour");
            let settler = self
                .goods
                .get(&good)
                .is_some_and(|g| g.kind == crate::GoodKind::Settler);
            // SHIP-4.3 'what is "already on the way"' (T30, Q-1084): the
            // open orders and the ordered wares on their way (in a helper's
            // hands too), SHIP-5.2's count; a ware on a storage trip here
            // does not count.
            // SHIP-4.3 'already on the way', settlers (T31): the open
            // requests of the job plus the settlers of the job walking here;
            // soldiers of the five ranks summed. One request per missing one.
            let coming = if settler {
                self.settlers_coming(owner, target, good)
            } else {
                self.open_orders(at, good) + self.on_the_way(at, good)
            };
            let missing = count.saturating_sub(stock + coming);
            if settler {
                for _ in 0..missing {
                    self.file_request(owner, Requester::Harbour(target), good);
                }
            } else {
                for _ in 0..missing {
                    self.order(at, good);
                }
            }
        }
    }

    /// SHIP-4.3 'already on the way', settlers (T31): the harbour
    /// `target`'s open requests of the job `good` and the settlers of that job
    /// sent to it and walking there (a builder who left as a builder for it,
    /// SHIP-5.2a, or one turned home to it); a soldier rank counts every rank.
    fn settlers_coming(&self, owner: PlayerId, target: crate::Target, good: u32) -> u32 {
        let soldier = self.soldier_rank(good).is_some();
        let same_job = |p: u32| p == good || (soldier && self.soldier_rank(p).is_some());
        let requests = self.open_requests_of(owner, Requester::Harbour(target), same_job);
        let walking = self
            .settlers()
            .filter(|(_, s)| {
                s.player == owner
                    && same_job(s.profession)
                    && match &s.job {
                        SettlerJob::Home { target: t } => *t == target,
                        SettlerJob::ToSite { target: t, .. } => *t == target,
                        _ => false,
                    }
            })
            .count() as u32;
        requests + walking
    }

    /// SHIP-4.3, 4.4: the need of the harbour at `destination` for `good` as
    /// it counts now (0 without an entry).
    fn destination_need(&self, destination: Point, good: u32) -> u32 {
        self.harbours
            .iter()
            .find(|x| x.at == destination)
            .and_then(|x| x.needs.iter().find(|e| e.good == good))
            .map_or(0, |e| e.count)
    }

    /// ECO-REQ-5.3 "a harbour as H" (T45): what the warehouse on `at` can
    /// spare of `good` for other users. A harbour: min(A, max(0, A + B -
    /// N)), A its stock, B the wares on their way to it, N the sum over its
    /// transfer orders for the good of each destination's need now
    /// (SHIP-4.3). Any other warehouse: its stock.
    pub(crate) fn spare_for_others(&self, at: Point, good: u32) -> u32 {
        let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
        let Some(h) = self.harbours.iter().find(|h| h.at == at) else {
            return stock;
        };
        let owed: u32 = h
            .transfers
            .iter()
            .filter(|t| t.good == good)
            .map(|t| self.destination_need(t.destination, good))
            .sum();
        // min(A, A + B - 0) is A and min(0, ...) is 0 whatever B is: the
        // search over every ware for B only when it can change the answer.
        if owed == 0 || stock == 0 {
            return stock;
        }
        let coming = self.wares_inbound(at, good);
        stock.min((stock + coming).saturating_sub(owed))
    }

    /// SHIP-4.4, 4.5
    fn load_ships(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        let limit = self.ship_rules.stock_limit as usize;
        let mut loaded = false;
        let mut served = false;
        for n in 0..self.harbours[h].transfers.len() {
            let Some(t) = self.harbours[h].transfers.get(n).cloned() else {
                break;
            };
            // SHIP-4.4 corrections (T26): only while the order is not yet
            // shipped (no ship carries its good for the destination).
            let shipped = self.ships.iter().any(|x| {
                x.vessel.cargo.iter().any(|c| {
                    c.destination == t.destination && c.goods.iter().any(|g| g.0 == t.good)
                })
            });
            if shipped {
                continue;
            }
            // SHIP-4.4 corrections (T26): "ready" is at least one in stock.
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(t.good));
            let ready = stock > 0;
            if self.harbours[h].called.is_none() && ready {
                if let Some(ship) = self.transfer_ship(h, owner, t.destination) {
                    if self.ships[ship].vessel.called == Some(at)
                        || self.docked_at(ship) == Some(at)
                    {
                        // SHIP-4.4 'which ship' (T32), 'which link' (T34): a
                        // ship already called here, or lying docked here, is
                        // only marked called; it keeps lying or sailing here.
                        self.ships[ship].vessel.called = Some(at);
                    } else {
                        // A free ship lying elsewhere (at another harbour
                        // too, T34) is sent off.
                        self.call_ship(ship, at);
                    }
                    self.harbours[h].called = Some(ship);
                    // SHIP-4.4 corrections (T26): a call ends the pass.
                    return;
                }
            }
            if let Some(ship) = self.harbours[h].called {
                if self.docked_at(ship) == Some(at)
                    && self.ships[ship].vessel.cargo.len() < limit
                    && ready
                {
                    // SHIP-4.4 corrections (T26): as many as the
                    // destination's need counts now, at most the stock.
                    let need = self.destination_need(t.destination, t.good);
                    let count = need.min(stock);
                    if count > 0 {
                        let w = self.warehouses.get_mut(&at).expect("a warehouse");
                        for _ in 0..count {
                            w.take(t.good);
                        }
                        self.ships[ship].vessel.cargo.push(Cargo {
                            destination: t.destination,
                            goods: vec![(t.good, count)],
                        });
                        served = true;
                        loaded = true;
                    }
                    // The order keeps what is not aboard yet; with no need
                    // left it goes (its slot is reused below).
                    let left = if need == 0 {
                        0
                    } else {
                        t.count.saturating_sub(count)
                    };
                    self.harbours[h].transfers[n].count = left;
                }
            }
        }
        self.harbours[h].transfers.retain(|t| t.count > 0);
        // SHIP-4.5: the ship is released to sail when it is here and
        // something was loaded or nothing could be served.
        if let Some(ship) = self.harbours[h].called {
            if self.docked_at(ship) == Some(at) && (loaded || !served) {
                self.harbours[h].called = None;
                let v = &mut self.ships[ship].vessel;
                v.called = None;
                v.state = ShipState::Idle;
            }
        }
    }

    // ---- Expeditions (SHIP-5) ----

    /// SHIP-5.1: the harbour on `at` starts preparing an expedition.
    pub(crate) fn expedition_start(
        &mut self,
        player: PlayerId,
        at: Point,
    ) -> Result<(), Rejection> {
        if !self.terrain.contains(at) {
            return Err(Rejection::OutsideMap);
        }
        if self.harbour_owner(at) != Some(player) {
            return Err(Rejection::NotAHarbour);
        }
        let h = self
            .harbours
            .iter_mut()
            .find(|h| h.at == at)
            .ok_or(Rejection::NotAHarbour)?;
        if h.expedition == ExpeditionState::Inactive {
            h.expedition = ExpeditionState::Gathering;
            h.expedition_counter = 0;
        }
        Ok(())
    }

    fn expedition_step(&mut self, h: usize) {
        match self.harbours[h].expedition {
            ExpeditionState::Inactive => {}
            ExpeditionState::Gathering | ExpeditionState::GettingShip => {
                if self.harbours[h].expedition_counter < PERIOD_LAST {
                    self.harbours[h].expedition_counter += 1;
                    return;
                }
                self.harbours[h].expedition_counter = 0;
                if self.harbours[h].expedition == ExpeditionState::Gathering {
                    self.gather_expedition(h);
                } else {
                    self.get_ship(h);
                }
            }
            ExpeditionState::WaitingForShip(ship) => {
                // SHIP-5.4
                if self.docked_at(ship) == Some(self.harbours[h].at) {
                    self.transfer_to_ship(h, ship);
                }
            }
        }
    }

    /// SHIP-5.2
    /// SHIP-5.2: the materials an expedition at the harbour on `at` takes: its
    /// own building cost, frame list then main list.
    fn expedition_materials(&self, at: Point) -> Vec<(u32, u32)> {
        let mut required: Vec<(u32, u32)> = Vec::new();
        let Some(building) = self.building_at(at) else {
            return required;
        };
        let kind = &self.building_types[&building.building_type];
        for &(good, count) in kind.frame_costs.iter().chain(&kind.costs) {
            match required.iter_mut().find(|(g, _)| *g == good) {
                Some((_, n)) => *n += count,
                None => required.push((good, count)),
            }
        }
        required
    }

    /// UI-GAME-8.1, SHIP-5.2: what the harbour's expedition page lists: the
    /// materials and the builder an expedition takes, with what is set aside so
    /// far. Empty where no harbour is.
    pub fn expedition_goods(&self, at: Point) -> Vec<ExpeditionGood> {
        let Some(harbour) = self.harbour_at(at) else {
            return Vec::new();
        };
        let mut goods: Vec<ExpeditionGood> = self
            .expedition_materials(at)
            .into_iter()
            .map(|(good, required)| ExpeditionGood {
                good,
                required,
                aside: harbour
                    .aside
                    .iter()
                    .find(|(g, _)| *g == good)
                    .map_or(0, |&(_, n)| n),
            })
            .collect();
        if let Some(builder) = self.roles.builder {
            goods.push(ExpeditionGood {
                good: builder,
                required: 1,
                aside: u32::from(harbour.builder_aside),
            });
        }
        goods
    }

    pub(crate) fn gather_expedition(&mut self, h: usize) {
        let at = self.harbours[h].at;
        if self.building_at(at).is_none() {
            return;
        }
        let required = self.expedition_materials(at);
        let mut nothing_missing = true;
        for (good, count) in required {
            let have = self.harbours[h]
                .aside
                .iter()
                .find(|(g, _)| *g == good)
                .map_or(0, |&(_, n)| n);
            let mut missing = count.saturating_sub(have);
            if missing == 0 {
                continue;
            }
            // SHIP-5.2a 'no material was missing in this pass' (T33): fewer
            // set aside than needed at the step's start is missing, even when
            // this pass sets the rest aside from the stock.
            nothing_missing = false;
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
            let take = missing.min(stock);
            if take > 0 {
                let w = self.warehouses.get_mut(&at).expect("a warehouse");
                for _ in 0..take {
                    w.take(good);
                }
                let aside = &mut self.harbours[h].aside;
                match aside.iter_mut().find(|(g, _)| *g == good) {
                    Some((_, n)) => *n += take,
                    None => aside.push((good, take)),
                }
                missing -= take;
            }
            // The orders of the good are made to equal what is still
            // missing. T14: all its orders count, the served ones not yet
            // delivered too (a helper's ware included); only open ones are
            // cancelled.
            let open = self.open_orders(at, good);
            let orders = open + self.on_the_way(at, good);
            if orders < missing {
                for _ in orders..missing {
                    self.order(at, good);
                }
            } else if orders > missing {
                self.cancel_orders(at, good, (orders - missing).min(open));
            }
        }
        // SHIP-5.2a (E-ship-023): the builder step, in order.
        // 1. A builder set aside in an earlier pass: with nothing missing in
        //    this pass, Getting ship.
        if self.harbours[h].builder_aside {
            if nothing_missing {
                self.harbours[h].expedition = ExpeditionState::GettingShip;
                self.harbours[h].expedition_counter = 0;
            }
            return;
        }
        let (Some(builder), Some(owner)) = (self.roles.builder, self.harbour_owner(at)) else {
            return;
        };
        let target = self.target_of(at).expect("a harbour");
        let in_stock = self
            .warehouses
            .get(&at)
            .is_some_and(|w| w.count(builder) > 0);
        if in_stock {
            // 2. One from the stock is set aside and the harbour's first open
            //    builder request is cancelled; Getting ship waits for the
            //    next pass.
            self.warehouses
                .get_mut(&at)
                .expect("a warehouse")
                .take(builder);
            self.harbours[h].builder_aside = true;
            self.cancel_first_request(owner, Requester::Harbour(target), builder);
        } else {
            // 3. A request only with none open (`request` files none then).
            self.request(owner, Requester::Harbour(target), builder);
        }
    }

    /// SHIP-5.3
    pub(crate) fn get_ship(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        let docks: Vec<Point> = self.harbours[h].docks.iter().map(|d| d.field).collect();
        for dock in docks {
            let sea = self.region_of(dock);
            let ship = self.nearest_free_ship(owner, at, |w, i| {
                w.region_of(w.ships[i].vessel.walker.at) == sea
            });
            if let Some(ship) = ship {
                self.call_ship_for_expedition(ship, at);
                self.harbours[h].expedition = ExpeditionState::WaitingForShip(ship);
                return;
            }
        }
    }

    /// SHIP-5.5
    pub(crate) fn transfer_to_ship(&mut self, h: usize, ship: usize) {
        let mut goods = std::mem::take(&mut self.harbours[h].aside);
        if self.harbours[h].builder_aside {
            if let Some(builder) = self.roles.builder {
                goods.push((builder, 1));
            }
        }
        self.harbours[h].builder_aside = false;
        self.harbours[h].expedition = ExpeditionState::Inactive;
        self.harbours[h].expedition_counter = 0;
        self.release_links(ship);
        let v = &mut self.ships[ship].vessel;
        v.aboard = goods;
        v.expedition = true;
        // SHIP-5.3 (T37): only the expedition link; a transfer call stays.
        v.expedition_call = None;
        v.target = None;
        v.state = ShipState::Idle;
    }

    // ---- Names (UI-GAME-4.5 c) ----

    /// UI-GAME-4.5 c: the owner's ship-name counter at the creation of ship
    /// `i`: 0 for a player's first ship, 1 more for each later one, back to
    /// 0 after 20 (ships stay in the list, so it is the number of the
    /// owner's earlier ships modulo 21). The default name is the language
    /// text of `<Tribe>ShipName<k>`.
    pub fn ship_name_index(&self, i: usize) -> Option<u32> {
        let owner = self.ships.get(i)?.owner;
        let earlier = self.ships[..i].iter().filter(|s| s.owner == owner).count();
        Some((earlier % SHIP_NAMES) as u32)
    }

    /// UI-GAME-4.5 c: the player names its ship `ship`.
    pub(crate) fn name_ship(
        &mut self,
        player: PlayerId,
        ship: u32,
        name: String,
    ) -> Result<(), Rejection> {
        let s = self
            .ships
            .get_mut(ship as usize)
            .filter(|s| s.owner == player)
            .ok_or(Rejection::NoSuchShip)?;
        s.name = Some(name);
        Ok(())
    }

    // ---- The voyage (SHIP-6, 7) ----

    fn expedition_ship(&self, player: PlayerId, ship: u32) -> Result<usize, Rejection> {
        let i = ship as usize;
        let s = self.ships.get(i).ok_or(Rejection::NoSuchShip)?;
        if s.owner != player || !s.finished() {
            return Err(Rejection::NoSuchShip);
        }
        Ok(i)
    }

    /// SHIP-6.2: command "go" in direction `direction`.
    pub(crate) fn expedition_go(
        &mut self,
        player: PlayerId,
        ship: u32,
        direction: u8,
    ) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &mut self.ships[i].vessel;
        if !v.expedition || v.target.is_some() {
            return Err(Rejection::NotOnExpedition);
        }
        let option = v
            .options
            .get(usize::from(direction))
            .ok_or(Rejection::NoSuchDirection)?;
        v.target = *option;
        Ok(())
    }

    /// SHIP-6.5: cancel the expedition.
    pub(crate) fn expedition_stop(&mut self, player: PlayerId, ship: u32) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &mut self.ships[i].vessel;
        if !v.expedition {
            return Err(Rejection::NotOnExpedition);
        }
        v.expedition = false;
        v.target = None;
        v.options = [None; 6];
        if matches!(v.state, ShipState::Waiting | ShipState::Sailing) {
            v.state = ShipState::Returning;
        }
        Ok(())
    }

    /// SHIP-7.1: among the harbour spots of the land continent of the
    /// ship's last port position (SHIP-2.7), the one nearest to the ship's
    /// own field (a strictly smaller distance wins, so the first in the
    /// continent's list on equal distance), if a harbour can be built
    /// there for the player.
    fn founding_spot(&self, i: usize) -> Option<Point> {
        let v = &self.ships[i].vessel;
        let port = v.port?;
        let ship_at = v.walker.at;
        let spot = self
            .continent_spots(port)
            .into_iter()
            .min_by_key(|&s| grid::distance(ship_at, s))?;
        self.harbour_site_for(self.ships[i].owner, spot)
            .then_some(spot)
    }

    /// SHIP-7.1: the harbour spots of the land continent `field` is on, in
    /// the continent's own order (FMT-S2M-4.9: its object's positions, by
    /// the stored continent index). A world made without a map file has no
    /// continent objects: there the spots of `field`'s computed region
    /// stand in, in map order.
    fn continent_spots(&self, field: Point) -> Vec<Point> {
        if self.land_spots.is_empty() {
            let region = self.region_of(field);
            return self
                .harbour_spots
                .iter()
                .copied()
                .filter(|&s| self.region_of(s) == region)
                .collect();
        }
        self.continent_of(field)
            .map(|c| self.land_spots(c).to_vec())
            .unwrap_or_default()
    }

    /// SHIP-2.7: whether `field` belongs to a land continent: its stored
    /// continent index has a land continent object (FMT-S2M-4.9). In a
    /// world made without a map file, its computed region is land.
    pub(crate) fn on_land_continent(&self, field: Point) -> bool {
        if self.land_spots.is_empty() {
            return self.region_of(field) != 0 && !self.terrain.has(field, state::WATER);
        }
        self.continent_of(field)
            .is_some_and(|c| self.land_spots.contains_key(&c))
    }

    /// SHIP-2.7: the first land neighbour of `field`: its six neighbours
    /// in the order of directions 4, 5, 0, 1, 2, 3 (ring 1 from its start
    /// field), the first inside the map that is not Water and lies on a
    /// land continent; none when none of the six does.
    pub(crate) fn first_land_neighbour(&self, field: Point) -> Option<Point> {
        [4u8, 5, 0, 1, 2, 3]
            .into_iter()
            .filter_map(|d| self.terrain.neighbour(field, d))
            .find(|&n| !self.terrain.has(n, state::WATER) && self.on_land_continent(n))
    }

    /// SHIP-7.1: the spot a founding by the player's ship `ship` would take
    /// now (whether it is near enough or not).
    pub fn founding_spot_of(&self, ship: usize) -> Option<Point> {
        (ship < self.ships.len())
            .then(|| self.founding_spot(ship))
            .flatten()
    }

    /// SHIP-7, UI-GAME-4.5 (f): whether `Command::ExpeditionBuildHarbor`
    /// would be accepted for the player's ship `ship` now (its window then
    /// shows the button).
    pub fn can_found_harbour(&self, player: PlayerId, ship: usize) -> bool {
        let Ok(i) = self.expedition_ship(player, ship as u32) else {
            return false;
        };
        let v = &self.ships[i].vessel;
        if !v.expedition || v.walker.is_walking() {
            return false;
        }
        self.founding_spot(i)
            .is_some_and(|spot| grid::distance(v.walker.at, spot) < BUILD_DISTANCE)
    }

    /// SHIP-7: found a harbour; `records` numbers right after the site's
    /// own (SIM-START-4.4 b, T16: a computer player's records of it).
    pub(crate) fn expedition_build_harbour(
        &mut self,
        player: PlayerId,
        ship: u32,
        records: u32,
    ) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &self.ships[i].vessel;
        if !v.expedition || v.walker.is_walking() {
            return Err(Rejection::NotOnExpedition);
        }
        let ship_at = v.walker.at;
        let spot = self.founding_spot(i).ok_or(Rejection::NoHarbourSpot)?;
        if grid::distance(ship_at, spot) >= BUILD_DISTANCE {
            return Err(Rejection::NoHarbourSpot);
        }
        let kind = self
            .building_types
            .values()
            .find(|t| t.size == crate::BuildingSize::Harbor)
            .map(|t| (t.id, t.size))
            .ok_or(Rejection::UnknownBuildingType)?;
        let aboard = std::mem::take(&mut self.ships[i].vessel.aboard);
        // The site first, then its claim (TER-2.4).
        let new_flag = self.new_flag_of(spot);
        let mut touched = self.put_building_numbered(player, kind.0, kind.1, spot, true, records);
        // ECO-HQ-4.8a: the site's field takes the mean height around it;
        // 4.8b: then a new flag's height ring.
        touched.extend(self.level_site_height(spot));
        if let Some(flag) = new_flag {
            touched.extend(self.flag_height_ring(flag));
        }
        self.start_construction(spot);
        // SHIP-7.2 (T22, E-ship-012): the founded site is levelled from its
        // creation, whatever the ground: no leveller.
        if let Some(site) = self.sites.get_mut(&spot) {
            let needed = site.levelling_needed;
            site.levelling_needed = false;
            site.levelling_bits = crate::construction::LEVELLING_DONE.bits();
            if needed {
                self.clear_decorations(spot);
            }
        }
        self.claim_landing(spot);
        // SHIP-7.2: the materials aboard become the site's delivered
        // material, so its orders are cancelled; the builder is on the site.
        let builder = self.roles.builder;
        // SIM-START-4.2, 4.4 (f'): settlers travel as counts of the ship's
        // store; the builder aboard is made at the founding, after the
        // harbour site's own numbers, and takes one settler number.
        let number = aboard
            .iter()
            .any(|&(good, _)| Some(good) == builder)
            .then(|| self.new_number());
        let mut delivered: Vec<(u32, u32)> = Vec::new();
        let mut walks_out = None;
        if let Some(site) = self.sites.get_mut(&spot) {
            for &(good, count) in &aboard {
                if Some(good) == builder {
                    // SHIP-7.2 (T22, Q-1075): made on the site's field, he
                    // walks to its flag as a builder coming to his site.
                    if site.builder.is_none() && !site.builder_on_way {
                        site.builder_on_way = true;
                        walks_out = number;
                    }
                    continue;
                }
                let n = count.min(site.still_needed(good));
                if n > 0 {
                    crate::construction::add(&mut site.delivered, good, n);
                    crate::construction::add(&mut site.on_site, good, n);
                    delivered.push((good, n));
                }
            }
        }
        for (good, n) in delivered {
            self.cancel_orders(spot, good, n);
        }
        if let (Some(number), Some(profession), Some(target)) =
            (walks_out, builder, self.target_of(spot))
        {
            // SHIP-7.2 (T22): a plain one-field walk to the flag at progress
            // 0 now; Q-1075 (E-ship-014): a road walk ordered off the roads,
            // so he stands one tick on the flag before his walk ends there.
            let flag = self.flag_of(spot);
            let mut walker = crate::movement::Walker::new(spot);
            walker.walk([flag]);
            walker.road_to = Some(flag);
            self.add_settler(crate::Settler {
                number,
                player,
                profession,
                list: crate::SettlerList::Constructors,
                walker,
                job: crate::SettlerJob::ToSite {
                    target,
                    builder: true,
                },
                timer: crate::settlers::OFF_ROADS,
                carrying: None,
            });
        }
        self.changed(&touched);
        // T20 (E-ship-011): only the expedition changes; the ship keeps its
        // state (waiting) and turns to returning in its next update.
        let v = &mut self.ships[i].vessel;
        v.expedition = false;
        v.target = None;
        v.options = [None; 6];
        Ok(())
    }
}
