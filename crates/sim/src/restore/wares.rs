//! The packages of a save put back: at their flags, in the carriers' hands and
//! claimed by them (FMT-SAV-3.6).

use super::{Restore, RestoreReport, RestoredWare};
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::movement::Walker;
use crate::transport::{CarrierTask, Entry, WareLocation};
use crate::{Order, Tick, World};

impl World {
    /// Puts the saved packages back (FMT-SAV-3.6).
    ///
    /// One lying at a flag lies there again, in the flag's order. One in a
    /// carrier's hands is in the hands of the carrier the save names, who
    /// carries it to its flag: the one it has a place at, else his next flag or
    /// his road's end at the destination. Each keeps its destination, a
    /// warehouse pair's as a ware to be stored, and the order it serves with
    /// the tick that order was filed.
    pub(super) fn restore_wares(
        &mut self,
        saved: &Restore,
        roads: &super::roads::Roads,
        report: &mut RestoreReport,
    ) {
        // The levelled sites then order their material (ECO-REQ-4.1), less what is
        // on its way to them.
        let mut served: Vec<(Point, u32)> = Vec::new();
        let mut claims: Vec<(usize, Point, usize)> = Vec::new();
        for w in &saved.wares {
            let target = w.destination.and_then(|(at, storage)| {
                let mut t = self.target_of(at)?;
                t.storage = storage;
                Some(t)
            });
            let flag_of =
                |world: &World, t: &crate::Target| world.terrain.neighbour(t.at, FLAG_DIRECTION);
            let destination = target.as_ref().and_then(|t| flag_of(self, t));
            let target = target.filter(|_| destination.is_some());
            let order = target
                .filter(|t| !t.storage)
                .and(w.order_stamp)
                .map(|stamp| {
                    let made = self.orders_made;
                    self.orders_made += 1;
                    Order {
                        player: w.player,
                        good: w.good,
                        target: target.expect("checked"),
                        stamp,
                        made,
                        harbour: None,
                    }
                });
            let carrier = w
                .carried_by
                .and_then(|(r, donkey)| roads.carriers.get(r)?[usize::from(donkey)])
                .filter(|&c| self.carriers[c].ware.is_none());
            let id = match (w.lying_at, carrier) {
                (Some(flag), _) => {
                    if self.flag_at(flag) != Some(w.player) || !self.flag_has_room_for(flag, None) {
                        report.wares_skipped += 1;
                        continue;
                    }
                    let id = self.new_ware_at(w.good, flag, destination, target);
                    report.wares += 1;
                    let claim = w
                        .claimed_by
                        .and_then(|(r, donkey)| roads.carriers.get(r)?[usize::from(donkey)]);
                    claims.extend(claim.map(|c| (id, flag, c)));
                    id
                }
                (None, Some(c)) => {
                    let at = (roads.standing.get(&c), roads.putting.get(&c).copied());
                    match self.hand_ware(c, w, at, destination, target) {
                        Some(id) => {
                            report.wares_carried += 1;
                            id
                        }
                        None => {
                            report.wares_skipped += 1;
                            continue;
                        }
                    }
                }
                (None, None) => {
                    report.wares_skipped += 1;
                    continue;
                }
            };
            let ware = self.wares[id].as_mut().expect("live ware");
            // TRN-CARRY-5.4: lying, its saved next flag (else the one just
            // computed); carried, it is computed again at the flag.
            if let (Some(next), Some(_), Some(_)) = (w.next, destination, w.lying_at) {
                ware.next = Some(next);
            }
            ware.recheck = w.recheck;
            ware.wait_score = i64::from(w.wait_score);
            if destination.is_some() {
                report.wares_with_destination += 1;
            }
            if let Some(order) = order {
                ware.order = Some(order);
                served.push((order.target.at, order.good));
                report.orders_served += 1;
            }
        }
        for (ware, flag, c) in claims {
            if self.claim_again(c, ware, flag, roads.standing.get(&c)) {
                report.wares_claimed += 1;
            }
        }
        for &(flag, bar) in &saved.flag_bars {
            if self.terrain.contains(flag) && self.flag_at(flag).is_some() {
                self.flag_bar.insert(flag, bar);
            }
        }
        // ECO-REQ-4.1: a levelled site orders every unit once now. The wares
        // on their way serve orders already: each takes the place of one
        // open order its building filed (a site's now, a workshop's when its
        // worker was seated, ECO-PROD-6.1); a building that files later counts
        // them (ECO-PROD-6.4).
        let levelled: Vec<Point> = self
            .sites
            .iter()
            .filter(|(_, site)| site.levelled() && !site.orders_filed)
            .map(|(&at, _)| at)
            .collect();
        for at in levelled {
            self.file_site_orders(at);
        }
        for (at, good) in served {
            self.cancel_orders(at, good, 1);
        }
    }

    /// FMT-SAV-3.6: a package in the hands of carrier `c`, which carries it
    /// on from where it stands (its saved field `at` on its road, FMT-SAV-3.5h,
    /// else its idle field; TRN-CARRY-3.5a: its road's walk) to the flag it
    /// holds its place at; with none, to its next flag, else to its road's
    /// end at the destination. The ware's index, or none when no such flag
    /// is reached.
    fn hand_ware(
        &mut self,
        c: usize,
        w: &RestoredWare,
        (at, putting): (Option<&Point>, Option<u32>),
        destination: Option<Point>,
        target: Option<crate::Target>,
    ) -> Option<usize> {
        let road = self.roads[self.carriers[c].road].as_ref()?;
        let ends = [road.path[0], *road.path.last().expect("road ends")];
        let goal =
            w.to.or(w.next)
                .or_else(|| destination.filter(|d| ends.contains(d)))?;
        if self.flag_at(goal) != Some(w.player) {
            return None;
        }
        // FMT-SAV-6.17a (a): saved on the goal flag putting the ware down, he
        // stands there and the put-down goes on.
        let putting = putting.filter(|_| at == Some(&goal));
        // Q-257 a: from its saved field, unless it stands at the goal
        // already (it is handed in there by the flag's own rules instead).
        if let Some(&at) = at.filter(|&&at| at != goal || putting.is_some()) {
            self.carriers[c].walker = Walker::new(at);
        }
        let walk = match putting {
            Some(_) => Vec::new(),
            None => self.carry_walk_again(c, w.player, goal)?,
        };
        let id = self.new_ware_at(w.good, goal, destination, target);
        if let Some(list) = self.flag_wares.get_mut(&goal) {
            list.retain(|&x| x != id);
        }
        let ware = self.wares[id].as_mut().expect("live ware");
        ware.location = WareLocation::Carried(c);
        ware.claimed_by = Some(c);
        ware.free_place = None;
        // FMT-SAV-6.19: the flag's list has it: admitted, its place reserved. (A
        // ware for the building at that flag is in no list, TRN-CARRY-3.3.)
        let entry = if w.to.is_some() && self.delivers_here(id, goal).is_none() {
            Entry::Reserved
        } else {
            Entry::Open { stop: false }
        };
        let ends = self.tick + Tick::from(putting.unwrap_or(1)) - 1;
        let carrier = &mut self.carriers[c];
        carrier.ware = Some(id);
        carrier.walker.walk(walk);
        carrier.task = match (putting, entry) {
            (Some(_), Entry::Reserved | Entry::Open { .. }) => CarrierTask::PutDown {
                at: goal,
                ends,
                second: false,
                exchange: None,
                bid: entry == Entry::Reserved,
            },
            _ => CarrierTask::Carry { to: goal, entry },
        };
        Some(id)
    }

    /// FMT-SAV-6.18: the ware lying at `flag` is claimed again by carrier `c` of
    /// a road of that flag: with empty hands he goes on fetching it from the
    /// field he stood on (`at`), with a ware for that flag he exchanges them
    /// there (TRN-CARRY-3.7). False, and nothing changed, for any other.
    fn claim_again(&mut self, c: usize, ware: usize, flag: Point, at: Option<&Point>) -> bool {
        let Some(road) = self.roads[self.carriers[c].road].as_ref() else {
            return false;
        };
        if road.path.first() != Some(&flag) && road.path.last() != Some(&flag) {
            return false;
        }
        match self.carriers[c].task {
            CarrierTask::Idle => {
                if let Some(&at) = at {
                    self.carriers[c].walker = Walker::new(at);
                }
                self.start_fetch(c, ware, flag, self.tick);
            }
            CarrierTask::Carry { to, .. } if to == flag => {
                self.wares[ware].as_mut().expect("live ware").claimed_by = Some(c);
                let entry = Entry::Exchange(ware);
                self.carriers[c].task = CarrierTask::Carry { to, entry };
            }
            _ => return false,
        }
        true
    }
}
