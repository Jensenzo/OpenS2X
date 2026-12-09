//! Settler requests, ware orders and warehouse dispatch
//! (`specs/ECO-requests-dispatch.md`).

mod messages;
mod orders;
mod settlers;

use crate::float::Bits;
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{PlayerId, World};

/// Ticks between two sends of one warehouse (ECO-REQ-3.6, 3.7).
pub(crate) const SEND_COOLDOWN: u32 = 30;
/// The building timer fires when it has reached this value, then starts again
/// at 0: once every 101 ticks (ECO-REQ-1.4, ECO-FOOD-2.2).
pub(crate) const TIMER_TOP: u32 = 100;
/// Productivity falls by 0.05 (in hundredths) every 600 ticks (ECO-OUT-3.11).
const PRODUCTIVITY_PERIOD: u64 = 600;
const PRODUCTIVITY_DECAY: i32 = 5;
/// Player slots (ECO-REQ-5.2: players 0 to 7).
pub(crate) const PLAYERS: u8 = 8;

/// A warehouse (headquarters, depot, harbour) and its stock (ECO-HQ-2,
/// ECO-REQ-3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Warehouse {
    /// (good, count) in the order the goods first arrived.
    pub stock: Vec<(u32, u32)>,
    /// Ticks until it may send again (ECO-REQ-3.7).
    pub cooldown: u32,
    /// The stop and take-out flags of the goods a flag command has touched, by
    /// good id as a signed 32-bit number (ECO-DIST-1.1).
    pub flags: std::collections::BTreeMap<i32, crate::GoodFlags>,
}

impl Warehouse {
    /// Neither flag is set for `good` (ECO-DIST-1.2).
    pub fn accepts(&self, good: u32) -> bool {
        self.flags
            .get(&(good as i32))
            .is_none_or(|f| !f.stop && !f.out)
    }

    /// The flags of `good` (both off without a record).
    pub fn flags_of(&self, good: u32) -> crate::GoodFlags {
        self.flags.get(&(good as i32)).copied().unwrap_or_default()
    }

    pub fn count(&self, good: u32) -> u32 {
        self.stock
            .iter()
            .filter(|&&(g, _)| g == good)
            .map(|&(_, n)| n)
            .sum()
    }

    pub(crate) fn add(&mut self, good: u32, count: u32) {
        match self.stock.iter_mut().find(|(g, _)| *g == good) {
            Some((_, n)) => *n += count,
            None => self.stock.push((good, count)),
        }
    }

    /// Set the stock of `good` to `count`.
    pub(crate) fn set(&mut self, good: u32, count: u32) {
        match self.stock.iter_mut().find(|(g, _)| *g == good) {
            Some((_, n)) => *n = count,
            None if count > 0 => self.stock.push((good, count)),
            None => {}
        }
    }

    /// Take one of `good`; false if there is none.
    pub(crate) fn take(&mut self, good: u32) -> bool {
        match self.stock.iter_mut().find(|(g, n)| *g == good && *n > 0) {
            Some((_, n)) => {
                *n -= 1;
                true
            }
            None => false,
        }
    }
}

/// A building, by field and serial: tells it from a later building on the
/// same field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    pub at: Point,
    pub serial: u32,
    /// A ware sent to a warehouse only to be stored (ECO-REQ-5.4, 5.5).
    pub storage: bool,
}

/// Who filed a settler request (ECO-REQ-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requester {
    /// A road, by id: its carrier or donkey.
    Road(usize),
    /// A construction site: its leveller or builder.
    Site(Target),
    /// A finished building: its worker.
    Building(Target),
    /// A military building: one soldier of any rank (MIL-SOL-4.3).
    Military(Target),
    /// A harbour: a settler for its stock (SHIP-4.3, 5.2: the builder of an
    /// expedition).
    Harbour(Target),
    /// ECO-SPC-1.1: a geologist or scout ordered to the flag `flag`; each
    /// order has its own number (ECO-SPC-1.2).
    Specialist { flag: Point, order: u32 },
    /// ECO-REQ-2.3a: a request whose link to its requester was cancelled
    /// (MIL-SOL-4.4 step 1). It stays in the queue and is deleted unserved
    /// when its turn comes.
    Unlinked,
}

/// A request for one settler of `profession` (ECO-REQ-1), of `player`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub player: PlayerId,
    pub requester: Requester,
    pub profession: u32,
    /// SHIP-4.1 (Q-063): the harbour it is attached to (it counts in that
    /// harbour's need of the profession).
    pub harbour: Option<Point>,
}

/// An order for one unit of `good` for the building `target` (ECO-REQ-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub player: PlayerId,
    pub good: u32,
    pub target: Target,
    /// ECO-DIST-3.3b, ECO-REQ-5.3d: the tick it was last chosen; 0 until
    /// then.
    pub stamp: u64,
    /// ECO-REQ-5.3f: its place in the order the orders were made (a served
    /// order keeps it).
    pub made: u64,
    /// SHIP-4.1 (Q-063): the harbour it is attached to (it counts in that
    /// harbour's need of the good) while it is open.
    pub harbour: Option<Point>,
}

/// A message to a player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub tick: u64,
    pub player: PlayerId,
    pub at: Point,
    pub text: &'static str,
    /// Shown until this tick (ECO-REQ-3.8).
    pub until: u64,
    /// The type of the building on the field when the message came (its name
    /// follows the text: "Building constructed (Woodcutter's Hut)")
    /// (UI-GAME-11.1).
    pub building: Option<u32>,
    /// The ship the message names (its index in the world's ship list), whose
    /// name follows the text ("Ship is awaiting orders (Aurora)")
    /// (UI-GAME-11.1, 4.5 c).
    pub ship: Option<u32>,
}

/// UI-GAME-11.2: a message's timer starts at 600 timer units and each tick
/// loses the last frame's time in seconds; the sim takes the fixed 1/60 s
/// a tick the spec allows, so one unit is 60 ticks.
pub(crate) const TIMER_START: u64 = 600;
pub(crate) const TICKS_PER_TIMER_UNIT: u64 = 60;
/// 600 units, 36 000 ticks (ECO-REQ-3.8, UI-GAME-11.2).
pub(crate) const MESSAGE_TICKS: u64 = TIMER_START * TICKS_PER_TIMER_UNIT;

impl World {
    /// The building `target` names, if it still stands.
    pub(crate) fn target_building(&self, target: Target) -> Option<&crate::Building> {
        self.building_at(target.at)
            .filter(|b| b.serial == target.serial)
    }

    /// The flag of the building `target`, if it still stands.
    pub(crate) fn target_flag(&self, target: Target) -> Option<Point> {
        self.target_building(target)?;
        self.terrain.neighbour(target.at, FLAG_DIRECTION)
    }

    /// The target of the building on `at`.
    pub(crate) fn target_of(&self, at: Point) -> Option<Target> {
        self.building_at(at).map(|b| Target {
            at,
            serial: b.serial,
            storage: false,
        })
    }

    /// A ware arrives in the building `target` (TRN-CARRY-3.3), served by
    /// the order `served` filed with it.
    pub(crate) fn hand_over(&mut self, target: Target, good: u32, served: Option<Order>) {
        if self.target_building(target).is_none() {
            // The building went while the carrier walked in; the ware is gone
            // (not specified; ECO-REQ-5.5 sends on only wares lying at a flag).
            self.used(good, 1);
            return;
        }
        // ECO-REQ-5.3f: the served order is open again, last among the open
        // orders with the stamp it was chosen with; then the building drops its
        // open order of the good that was made first (the served one when it is
        // the oldest).
        if let Some(order) = served.filter(|o| o.target.at == target.at && o.good == good) {
            // SHIP-4.1: open again, attached to no harbour.
            self.orders.push(Order {
                harbour: None,
                ..order
            });
            let first = self
                .orders
                .iter()
                .enumerate()
                .filter(|(_, o)| o.target.at == target.at && o.good == good)
                .min_by_key(|(_, o)| o.made)
                .map(|(i, _)| i);
            if let Some(i) = first {
                let dropped = self.orders.remove(i);
                self.detach_orders(&[dropped]);
            }
        }
        // MIL-UPG-2.3: an upgrading building takes what its construction
        // still needs for the site and everything else (coins) as usual.
        if let Some(site) = self
            .sites
            .get_mut(&target.at)
            .filter(|s| !self.upgrades.contains_key(&target.at) || s.still_needed(good) > 0)
        {
            site.receive(good);
        } else if let Some(warehouse) = self.warehouses.get_mut(&target.at) {
            warehouse.add(good, 1);
        } else {
            self.receive_input(target.at, good);
        }
    }

    /// The player's finished warehouses in order of creation.
    pub(crate) fn warehouses_of(&self, player: PlayerId) -> Vec<Point> {
        let mut found: Vec<(u32, Point)> = self
            .warehouses
            .keys()
            .filter_map(|&at| {
                let b = self.building_at(at)?;
                (b.owner == player && !b.under_construction).then_some((b.serial, at))
            })
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, at)| at).collect()
    }

    pub(crate) fn flag_of(&self, at: Point) -> Point {
        self.terrain
            .neighbour(at, FLAG_DIRECTION)
            .expect("a building has a flag")
    }

    /// ECO-REQ-3.2: among `candidates` (in order of creation), the warehouse
    /// connected to `destination` with the lowest stored route cost
    /// (TRN-CARRY-5.3a) from it to the warehouse's flag; ties go to the
    /// first. A settler walks land roads only, the land network (kind 2); a
    /// boat carrier (`boat`; TRN-CARRY-5.1) the all-roads network.
    pub(crate) fn nearest_warehouse(
        &mut self,
        player: PlayerId,
        candidates: Vec<Point>,
        destination: Point,
        boat: bool,
    ) -> Option<(Point, u32)> {
        let mut best: Option<(Point, u32)> = None;
        for at in candidates {
            let flag = self.flag_of(at);
            let Some(cost) = self.stored_walk_cost(player, boat, destination, flag) else {
                continue;
            };
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((at, cost));
            }
        }
        best
    }

    /// ECO-REQ-5.3: H, the warehouse in D's ware network (`network`, the
    /// costs towards D's flag `destination`) with `good` in stock and the
    /// lowest stored ware route cost from D's flag to its flag
    /// (TRN-CARRY-5.3a), the first in the player's list on a tie; with
    /// waterways it must also be reachable over land (as
    /// [`World::nearest_warehouse`]).
    pub(crate) fn stocked_warehouse(
        &mut self,
        player: PlayerId,
        candidates: Vec<Point>,
        good: u32,
        destination: Point,
        network: &crate::transport::CostsTo,
    ) -> Option<(Point, u32)> {
        let waterways = self
            .roads
            .iter()
            .flatten()
            .any(|r| r.owner == player && r.water);
        let mut best: Option<(Point, u32)> = None;
        for at in candidates {
            let warehouse_flag = self.flag_of(at);
            if self.spare_for_others(at, good) == 0 || network.from(warehouse_flag).is_none() {
                continue;
            }
            let Some(cost) = self.stored_ware_cost(player, destination, warehouse_flag) else {
                continue;
            };
            if waterways
                && self
                    .road_walk(player, warehouse_flag, destination)
                    .is_none()
            {
                continue;
            }
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((at, cost));
            }
        }
        best
    }

    /// One tick of the buildings of all players in one pass, then the one
    /// request queue (ECO-REQ-0.1).
    pub(crate) fn update_players(&mut self, ruins_before: usize) {
        // The set of buildings does not change while they are updated (only
        // commands add or remove them, and removals are skipped below). The
        // game's one building list is in creation order: by object number.
        let mut buildings: Vec<(u32, Point)> = self
            .building_index
            .iter()
            .filter_map(|&index| self.buildings[index as usize].as_ref())
            .map(|b| (b.serial, b.at))
            .collect();
        buildings.sort_unstable();
        self.update_buildings(buildings.into_iter().map(|(_, at)| at).collect());
        // MIL-CON-4.1a, ECO-REQ-0.2: the ruins burn down after the buildings,
        // before the request queue and the settlers.
        self.burn_ruins(ruins_before);
        self.process_requests();
    }

    fn update_buildings(&mut self, fields: Vec<Point>) {
        for at in fields {
            // An earlier building's update may have removed this one.
            let Some(owner) = self.building_at(at).map(|b| b.owner) else {
                continue;
            };
            // MIL-UPG-2.4: an upgrade whose construction is done changes the
            // type once no builder is linked to it.
            if !self.sites.contains_key(&at) && !self.builder_links.contains_key(&at) {
                if let Some(to) = self.upgrades.remove(&at) {
                    self.change_building_type(at, to);
                }
            }
            if self.sites.contains_key(&at) {
                self.update_site(at);
                // MIL-UPG-3.1: an upgrading building goes on as it was.
                if self.upgrades.contains_key(&at) && self.building_at(at).is_some() {
                    self.update_finished(at);
                }
            } else {
                self.update_finished(at);
                // SHIP-4.3: a harbour's own update follows.
                self.update_harbour_at(at);
            }
            // TER-6.2: right after its own update a building not on its
            // owner's inner land is removed.
            if self.building_at(at).is_some() && !self.is_inner_land(owner, at) {
                // TRN-FREE-6.4a: before the settlers' part, so its workers go
                // home from this tick.
                self.remove_with_remains_as(at, true);
            }
        }
    }

    /// A finished building: the warehouse cooldown (ECO-REQ-3.7) and the
    /// 101-tick timer (ECO-REQ-1.4).
    fn update_finished(&mut self, at: Point) {
        if let Some(warehouse) = self.warehouses.get_mut(&at) {
            warehouse.cooldown = warehouse.cooldown.saturating_sub(1);
        }
        // ECO-FOOD-5.1, ECO-OUT-2.1: the 51-tick search counter.
        self.update_search(at);
        // MIL-SOL, MIL-PROM, TER-2.1
        self.update_military_building(at);
        let index = self.terrain.index(at);
        let building = self.buildings[index].as_mut().expect("a building");
        // ECO-OUT-3.11: every 600 ticks productivity falls by 0.05; the count
        // is the tick plus a loaded original save's phase (FMT-SAV-3.11).
        if (self.tick + self.productivity_phase).is_multiple_of(PRODUCTIVITY_PERIOD)
            && building.productivity >= 0
        {
            building.productivity = (building.productivity - PRODUCTIVITY_DECAY).max(0);
            // AI-MIL T24: the float32 value, the same fall in float32.
            let value = f32::from_bits(building.productivity_bits);
            building.productivity_bits = (value - crate::production::STAT_FALL).max(0.0).bits();
        }
        if building.timer < TIMER_TOP {
            building.timer += 1;
            return;
        }
        building.timer = 0;
        self.request_worker(at);
        self.timer_fired(at);
        self.spawn_helper(at);
    }

    /// The player's open settler requests, in queue order.
    pub fn requests(&self, player: PlayerId) -> Vec<Request> {
        self.queue
            .iter()
            .filter(|r| r.player == player)
            .copied()
            .collect()
    }

    /// The one queue of all players and where it goes on next (ECO-REQ-2.1,
    /// 2.2).
    pub fn request_queue(&self) -> (&[Request], usize) {
        (&self.queue, self.queue_cursor)
    }

    /// Open ware orders, in filing order.
    pub fn orders(&self) -> &[Order] {
        &self.orders
    }

    /// Messages to the players, oldest first.
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }

    /// The warehouse on `at`.
    pub fn warehouse(&self, at: Point) -> Option<&Warehouse> {
        self.warehouses.get(&at)
    }
}

#[cfg(test)]
pub(crate) mod tests;
