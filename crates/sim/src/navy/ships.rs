//! Ships: their routes, their states and their names (SHIP-2, 3).

use super::{ExpeditionState, Landing, ShipState, PERIOD_LAST};
use crate::grid::{self, Point};
use crate::map::state;
use crate::movement::{self, Walker};
use crate::{PlayerId, Rejection, World};

/// The search counter of a ship pushed out of its berth: the recorded 90 is 89
/// in ours' counter (SHIP-2.4, "the counter as an implementation sees it",
/// (iv): it tries in its twelfth update after the one that turns it to
/// searching) (SHIP-2.4a).
const PUSHED_OUT_COUNTER: u32 = 89;

/// The default ship names per tribe, keys 0 to 20 (UI-GAME-4.5 c).
const SHIP_NAMES: usize = 21;

/// Radius explored by a moving ship, and on arriving at an expedition target
/// (SHIP-3.4).
const SAILING_EXPLORE: u32 = 3;

const ARRIVAL_EXPLORE: u32 = 6;

/// The ring of docking places (SHIP-1.2).
pub(super) const DOCK_RING: u32 = 3;

const WAITING_FOR_ORDERS: &str = "Ship waiting for Orders";
/// The rings searched around a spot for its landing field (SHIP-6.1).
const LANDING_RINGS: u32 = 3;
/// Spots this close to the ship's own harbour are skipped (SHIP-6.1).
const OWN_HARBOUR_DISTANCE: u32 = 3;

impl World {
    /// The ship drops its harbour link and the reservation or berth it
    /// holds there.
    pub(super) fn release_links(&mut self, ship: usize) {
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

    /// SHIP-3.1: the fields from `from` (not included) to `to`: the ship's
    /// route search, its read-out drawing from the generator; none to another
    /// sea.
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
    pub(super) fn sail(&mut self, ship: usize, to: Point) -> bool {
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
    /// Q-154).
    fn launch_field(&self, at: Point) -> Point {
        let (width, height) = (self.terrain.width, self.terrain.height);
        (0..=LANDING_RINGS)
            .flat_map(|k| grid::ring(at, k, width, height))
            .find(|&f| self.region_of(f) != 0 && self.terrain.has(f, state::WATER))
            .unwrap_or(at)
    }

    /// SHIP-4.4: a ship that can be called: finished, not on an expedition, not
    /// moving, without a transfer-call link, empty. SHIP-5.3: the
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
    pub(super) fn nearest_free_ship(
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

    /// The ship a transfer of harbour `h` to `destination` calls (SHIP-4.4 'which
    /// ship, exactly', 'which link, exactly').
    pub(crate) fn transfer_ship(
        &self,
        h: usize,
        owner: PlayerId,
        destination: Point,
    ) -> Option<usize> {
        // SHIP-4.4 'which ship, exactly': the ship a transfer of harbour `h` to
        // `destination` calls. The harbour's docking places in their order,
        // skipping one whose sea is none of the destination's docking places'
        // seas; per place the ships of `owner` on its sea that are linked to this
        // harbour (whatever they do) or free and linked to no harbour; the nearest
        // to that place (the first in the ship list on ties); the first place with
        // a candidate decides. SHIP-4.4 'which link, exactly': "linked" is the
        // transfer-call link only; where the ship lies docked does not matter, so
        // a free ship lying idle at another harbour is a candidate, and a sailing
        // ship is never free.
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

    /// A ship is called to a harbour to load (SHIP-4.4 'the call only sets the
    /// two links'): its transfer-call link only (the harbour's side is set by
    /// the pass); its state, route and counter are left alone. An idle ship
    /// acts on it in its own update (SHIP-2.3 4); a searching one counts on to
    /// its try.
    pub(super) fn call_ship(&mut self, ship: usize, harbour: Point) {
        self.ships[ship].vessel.called = Some(harbour);
    }

    /// SHIP-5.3: a ship is called for the expedition of `harbour`: its
    /// expedition-call link only. SHIP-5.3 (5) (SHIP T39): made as the transfer
    /// call, it leaves the ship's state, route and counter alone; a searching
    /// ship counts on to its try, and lying idle at the nearest harbour the
    /// link sends it on (SHIP-2.3 2).
    pub(super) fn call_ship_for_expedition(&mut self, ship: usize, harbour: Point) {
        self.ships[ship].vessel.expedition_call = Some(harbour);
    }

    pub(super) fn update_ship(&mut self, i: usize) {
        if !self.ships[i].vessel.launched {
            // SHIP-2.1 (SHIP T44): on the water field it was started over; a
            // ship made otherwise looks for one.
            let field = match self.ships[i].water {
                Some(water) => water,
                None => self.launch_field(self.ships[i].at),
            };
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
                // SHIP-6.5: when stopped, search at once; SHIP-2.4 (Q-1073):
                // its first try in the second update after this.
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
        // 2 (SHIP-2.3 read whole): the expedition-call link first.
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
        // 5 (SHIP T25): a ship still linked to its harbour (docked there) stays
        // idle; one without a link searches, keeping the counter it holds
        // (SHIP-2.4a: 90 when it was pushed out).
        let v = &mut self.ships[i].vessel;
        if v.harbour.is_none() {
            v.state = ShipState::Search;
        }
    }

    /// SHIP-5.3, a game saved before format 101: the one shared "called" link
    /// of a ship that a harbour's expedition waits for, and which that harbour
    /// has not called to load, was the expedition call.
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

    /// SHIP-2.4a: a ship reserving a docking place at `harbour` for a call or
    /// to unload finds none free on its sea: the first docking place there (in
    /// their order) where a finished, idle, empty ship lies still linked to the
    /// harbour (no cargo, no expedition goods, no expedition, no target, not
    /// called) is freed: that ship's counter is set to the recorded 90 (ours'
    /// 89), its link and berth dropped. A harbour search never pushes out.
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
        // UI-GAME-11.1, 4.5 c: the row names the ship.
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
        // UI-GAME-11.1, 4.5 c: the row names the ship.
        self.ship_message(owner, at, WAITING_FOR_ORDERS, i);
    }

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

    /// The player names its ship `ship` (UI-GAME-4.5 c).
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
}
