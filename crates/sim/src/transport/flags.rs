//! The places for wares at a flag: the load, the bids and reservations, and
//! which ware a carrier takes next (TRN-CARRY-2, 4).

use std::collections::BTreeMap;

use super::{CarrierTask, Entry, WareLocation};
use crate::grid::Point;
use crate::World;

impl World {
    /// The most wares a flag holds (TRN-CARRY-4.1).
    pub fn flag_package_limit(&self) -> usize {
        self.settings.flag_package_limit as usize
    }

    /// Wares lying at the flag plus the places reserved for wares on their way
    /// (TRN-CARRY-4.1, 4.3).
    pub fn flag_load(&self, flag: Point) -> usize {
        self.wares_at(flag).len() + self.flag_reserved.get(&flag).copied().unwrap_or(0) as usize
    }

    /// Whether the flag on `flag` can take ware `ware` (TRN-CARRY-4).
    pub fn flag_has_room(&self, flag: Point, ware: usize) -> bool {
        let destination = self.wares[ware].as_ref().expect("live ware").destination;
        self.flag_has_room_for(flag, destination)
    }

    /// Whether the flag on `flag` can take a ware going to `destination`
    /// (TRN-CARRY-4).
    pub fn flag_has_room_for(&self, flag: Point, destination: Option<Point>) -> bool {
        let next = self
            .flag_at(flag)
            .and_then(|owner| destination.and_then(|d| self.next_flag(owner, flag, d)));
        self.flag_has_room_next(flag, destination.is_some(), next)
    }

    /// TRN-CARRY-4: whether the flag on `flag` can take a ware that goes on
    /// to `next` from there; `destination`: whether the ware has one (with
    /// one and no `next`, it has no route from there).
    fn flag_has_room_next(&self, flag: Point, destination: bool, next: Option<Point>) -> bool {
        if self.flag_at(flag).is_none() {
            return false;
        }
        let load = self.flag_load(flag);
        let limit = self.settings.flag_package_limit as usize;
        if load >= limit {
            return false;
        }
        if load + 1 < limit {
            return true;
        }
        // 4.2: the last place. A ware without a destination takes it freely;
        // any other needs one of the wares there to leave in another
        // direction. One whose destination has no route from here goes to
        // "no flag" (TRN-CARRY T73): any ware there with a next flag does. A road
        // carrier's reserved ware always does; 4.2a: one a worker or helper
        // brings out of its building never does (no next flag until it is
        // put down).
        if !destination {
            return true;
        }
        // The wares there by the next flags they keep (TRN-CARRY-5.4).
        self.carrier_reserved(flag)
            || self.wares_at(flag).iter().any(|&other| {
                let other = self.wares[other].as_ref().expect("live ware");
                other.destination.is_some() && other.next.is_some_and(|n| Some(n) != next)
            })
    }

    /// TRN-CARRY-5.4: the flag the ware takes after the flag `g`, for the
    /// last-place test of 4.2 and the road swap of 3.6: the last answer while
    /// asked from the same `g` with its ware network numbered as then, else
    /// searched with the costs of now and remembered. (Stand-in for `g`'s
    /// ware-network number: the count of the player's ware renumberings, which
    /// changes with it, and with any other.)
    pub(super) fn next_flag_after(&mut self, ware: usize, g: Point) -> Option<Point> {
        let w = self.wares[ware].as_ref()?;
        let destination = w.destination?;
        let owner = self.flag_at(g)?;
        let number = self.route_store.renumberings(owner);
        if let Some((at, n, answer)) = w.next_after {
            if (at, n) == (g, number) {
                return answer;
            }
        }
        let answer = self.next_flag(owner, g, destination);
        self.wares[ware].as_mut()?.next_after = Some((g, number, answer));
        answer
    }

    /// Whether a road carrier holds a reserved place at `flag` (cleared to
    /// bring its ware there, or putting it down), as counted by
    /// `rebuild_reservations` (TRN-CARRY-4.2, 4.3).
    pub(super) fn carrier_reserved(&self, flag: Point) -> bool {
        self.carriers.iter().any(|c| match c.task {
            CarrierTask::Carry {
                to,
                entry: Entry::Reserved,
            } => to == flag,
            // TRN-CARRY T53: also when it claimed an exchange ware as its put-down began,
            // its place having been reserved (`bid`).
            CarrierTask::PutDown {
                at,
                second: false,
                exchange,
                bid,
                ..
            } => at == flag && (exchange.is_none() || bid),
            // TRN-CARRY T40: in its arrival tick, standing on the flag, too.
            CarrierTask::Stop { at, exchange: None } => at == flag,
            // TRN-CARRY T60: standing with the ware a building did not take.
            CarrierTask::Out { flag: at } => at == flag && c.ware.is_some(),
            _ => false,
        })
    }

    /// TRN-CARRY-4.4, steps 3 and 4 of the entry check: whether the ware
    /// of `good` bound for `destination` is admitted to the flag now, with
    /// its wait score in `score`. Admitting reserves the place.
    pub(crate) fn flag_bid(
        &mut self,
        flag: Point,
        good: u32,
        destination: Option<Point>,
        score: &mut i64,
    ) -> bool {
        let next = self
            .flag_at(flag)
            .and_then(|owner| destination.and_then(|d| self.next_flag(owner, flag, d)));
        self.flag_bid_next(flag, good, (destination.is_some(), next), score)
    }

    /// [`World::flag_bid`] for a ware that goes on to `next` from `flag`
    /// (`.0`: whether it has a destination).
    pub(super) fn flag_bid_next(
        &mut self,
        flag: Point,
        good: u32,
        next: (bool, Option<Point>),
        score: &mut i64,
    ) -> bool {
        if !self.flag_has_room_next(flag, next.0, next.1) {
            let owner = self.flag_at(flag).expect("a flag");
            *score += (15 - self.rank(owner, good)).max(0);
            return false;
        }
        let bar = self.flag_bar.get(&flag).copied().unwrap_or(-1);
        if *score > bar {
            self.flag_bar.insert(flag, *score);
            false
        } else if *score < bar {
            false
        } else {
            self.flag_bar.remove(&flag);
            *self.flag_reserved.entry(flag).or_default() += 1;
            *score = 0;
            true
        }
    }

    /// ECO-WORK-3.4 / TRN-CARRY-4.3: a worker or helper's place at the
    /// flag, taken at once when nobody is bidding for the flag (no bar).
    /// Otherwise as `flag_bid`.
    pub(crate) fn flag_reserve_direct(&mut self, flag: Point, good: u32, score: &mut i64) -> bool {
        if !self.flag_bar.contains_key(&flag) && self.flag_has_room_for(flag, None) {
            *self.flag_reserved.entry(flag).or_default() += 1;
            return true;
        }
        self.flag_bid(flag, good, None, score)
    }

    /// A reserved place at the flag is used or given up.
    pub(crate) fn unreserve(&mut self, flag: Point) {
        if let Some(n) = self.flag_reserved.get_mut(&flag) {
            *n = n.saturating_sub(1);
        }
    }

    /// TRN-CARRY-4.4: a ware left the flag (picked up or destroyed).
    pub(super) fn ware_left(&mut self, flag: Point) {
        self.flag_bar.remove(&flag);
    }

    /// The reserved places of this tick: carriers cleared to put a ware down
    /// and workers cleared to bring a product out (TRN-CARRY-4.3).
    pub(crate) fn rebuild_reservations(&mut self) {
        let mut reserved: BTreeMap<Point, u32> = BTreeMap::new();
        for c in &mut self.carriers {
            // TRN-ROAD-4.2 (T39): a place kept over a split counts at the old
            // flag through the carry, the arrival tick and the put-down's
            // first action.
            let kept = match c.task {
                CarrierTask::Carry {
                    entry: Entry::Reserved,
                    ..
                }
                | CarrierTask::Stop { exchange: None, .. }
                | CarrierTask::PutDown { second: false, .. } => c.kept_place,
                _ => None,
            };
            c.kept_place = kept;
            if let Some(old) = kept {
                *reserved.entry(old).or_default() += 1;
                continue;
            }
            // TRN-ROAD-4.2 (T39a): cleared into the building before the
            // split, he has no place through the same ticks.
            let placeless = c.placeless
                && matches!(
                    c.task,
                    CarrierTask::Carry {
                        entry: Entry::Reserved,
                        ..
                    } | CarrierTask::Stop { exchange: None, .. }
                        | CarrierTask::PutDown { second: false, .. }
                );
            c.placeless = placeless;
            if placeless {
                continue;
            }
            match c.task {
                CarrierTask::Carry {
                    to,
                    entry: Entry::Reserved,
                } => *reserved.entry(to).or_default() += 1,
                // TRN-CARRY-4.3, 3.7: a reserved place counts through the
                // drop-time action, also when the carrier claimed an exchange
                // ware as it began (that ware still lies at the flag, so the
                // flag counts both).
                CarrierTask::PutDown {
                    at,
                    second: false,
                    exchange,
                    bid,
                    ..
                } if exchange.is_none() || bid => *reserved.entry(at).or_default() += 1,
                // TRN-CARRY-4.3: in its arrival tick, standing on the flag
                // before the put-down, its place still counts.
                CarrierTask::Stop { at, exchange: None } => *reserved.entry(at).or_default() += 1,
                // TRN-CARRY T60: standing with the ware a building did not take, the
                // place taken at its arrival.
                CarrierTask::Out { flag } if c.ware.is_some() => {
                    *reserved.entry(flag).or_default() += 1
                }
                _ => {}
            }
        }
        for flag in self.worker_reservations() {
            *reserved.entry(flag).or_default() += 1;
        }
        self.flag_reserved = reserved;
    }

    /// The best ware at `flag` ready for `road`, and its priority
    /// (TRN-CARRY-2.3, 2.4).
    pub(super) fn best_ware(&self, road: usize, flag: Point) -> Option<(usize, i64)> {
        let r = self.roads[road].as_ref().expect("live road");
        let other = if r.path[0] == flag {
            *r.path.last().expect("road ends")
        } else {
            r.path[0]
        };
        let mut best: Option<(usize, i64)> = None;
        for &id in self.wares_at(flag) {
            let ware = self.wares[id].as_ref().expect("live ware");
            // TRN-CARRY-2.4, ECO-DIST-4.3: the owner's transport rank.
            let priority = self.rank(r.owner, ware.good);
            // Strictly smaller: the first listed wins among equals. A ware
            // that cannot win is not routed.
            if best.is_some_and(|(_, p)| priority >= p) {
                continue;
            }
            // TRN-CARRY-5.4: by the next flag it keeps.
            let ready =
                ware.claimed_by.is_none() && ware.destination.is_some() && ware.next == Some(other);
            if ready {
                best = Some((id, priority));
            }
        }
        best
    }

    /// The field of the building at `flag` that takes `ware`, if the ware
    /// is for it and the building still stands (TRN-CARRY-3.3).
    pub(crate) fn delivers_here(&self, ware: usize, flag: Point) -> Option<Point> {
        let w = self.wares[ware].as_ref().expect("live ware");
        let target = w.target?;
        // TRN-CARRY-3.3: and the building takes the good (a warehouse without
        // stop or out on it, ECO-DIST-1.1).
        (w.destination == Some(flag)
            && self.target_flag(target) == Some(flag)
            && self.warehouse_accepts(target.at, w.good))
        .then_some(target.at)
    }

    /// The ware `ware` lies at `flag`, claimed by `carrier`.
    pub(super) fn claimed_at(&self, ware: usize, carrier: usize, flag: Point) -> bool {
        self.wares[ware].as_ref().is_some_and(|w| {
            w.claimed_by == Some(carrier) && w.location == WareLocation::Flag(flag)
        })
    }

    /// The ware is appended to its player's free-ware list of its good, unless
    /// it is on it (ECO-REQ-5.4a).
    pub(crate) fn join_free_list(&mut self, ware: usize) {
        let place = self.next_free;
        if let Some(w) = self.wares[ware].as_mut().filter(|w| w.free_place.is_none()) {
            w.free_place = Some(place);
            self.next_free += 1;
        }
    }

    /// The key of a ware joining a flag's list now (TRN-CARRY-2.4a).
    pub(crate) fn take_join(&mut self) -> u64 {
        let key = self.next_join;
        self.next_join += 1;
        key
    }

    /// The place of the ware in the hand of the settler `number` is granted: it
    /// joins the flag's list now (TRN-CARRY-2.4a).
    pub(crate) fn hold_join(&mut self, number: u32) {
        let key = self.take_join();
        self.held_joins.insert(number, key);
    }

    /// The settler `number` no longer holds a ware with a granted place.
    pub(crate) fn drop_held_join(&mut self, number: u32) -> Option<u64> {
        self.held_joins.remove(&number)
    }

    /// The ware lies at `flag`, in the flag's list after every ware that joined
    /// before it (TRN-CARRY-2.4a).
    pub(super) fn lay_at_flag(&mut self, flag: Point, ware: usize) {
        let key = self.wares[ware].as_ref().expect("live ware").joined;
        let wares = &self.wares;
        let list = self.flag_wares.entry(flag).or_default();
        let at = list.partition_point(|&w| wares[w].as_ref().is_some_and(|w| w.joined <= key));
        list.insert(at, ware);
    }

    /// A carrier or donkey unlinked from the road `path` sets the bars of both
    /// its end flags back to -1 (TRN-CARRY-4.4).
    pub(super) fn reset_end_bars(&mut self, path: &[Point]) {
        if let (Some(first), Some(last)) = (path.first(), path.last()) {
            self.flag_bar.remove(first);
            self.flag_bar.remove(last);
        }
    }
}
