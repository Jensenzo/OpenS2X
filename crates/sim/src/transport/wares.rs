//! The life of a ware outside a building: made at a flag, routed, taken off
//! its way and destroyed (TRN-CARRY-5, 7).

use super::{Ware, WareLocation};
use crate::grid::Point;
use crate::{PlayerId, Rejection, Target, World};

impl World {
    /// A new ware of `good` lying at `flag`, going to `destination` for
    /// `target`, joining the flag's list now. The caller has checked the
    /// room.
    pub(crate) fn new_ware_at(
        &mut self,
        good: u32,
        flag: Point,
        destination: Option<Point>,
        target: Option<Target>,
    ) -> usize {
        self.new_ware_joined(good, flag, destination, target, None)
    }

    /// [`World::new_ware_at`] for a ware whose place was granted earlier
    /// with the key `joined` (TRN-CARRY-2.4a); none joins now.
    pub(crate) fn new_ware_joined(
        &mut self,
        good: u32,
        flag: Point,
        destination: Option<Point>,
        target: Option<Target>,
        joined: Option<u64>,
    ) -> usize {
        let joined = joined.unwrap_or_else(|| self.take_join());
        let id = self.wares.len();
        self.wares.push(Some(Ware {
            good,
            destination,
            target,
            location: WareLocation::Flag(flag),
            claimed_by: None,
            recheck: 0,
            wait_score: 0,
            stranded: false,
            next: None,
            joined,
            order: None,
            next_after: None,
            free_place: None,
        }));
        // ECO-REQ-5.4a: a ware made at a flag without a destination is
        // appended to its free-ware list.
        if destination.is_none() {
            self.join_free_list(id);
        }
        self.lay_at_flag(flag, id);
        // TRN-CARRY-5.4: its route is computed as it comes to the flag.
        self.route_ware(id);
        id
    }

    /// TRN-CARRY-5.4, 5.5: the next flag of a ware lying at a flag is
    /// computed (again) over the ware networks; without a way (5.5,
    /// ECO-DIST-1.6) it has none and is stranded. At its destination it
    /// needs none.
    pub(crate) fn route_ware(&mut self, ware: usize) {
        let (next, way) = self.ware_route(ware);
        if let Some(w) = self.wares[ware].as_mut() {
            w.next = next;
            w.stranded = !way;
            // TRN-CARRY-5.4: the fresh search clears the memory.
            w.next_after = None;
            // ECO-DIST-1.6: every computation of the next flag starts the
            // re-check count at 0.
            w.recheck = 0;
        }
    }

    /// ECO-DIST-1.2: the ware's destination building still accepts its good
    /// (a building without flag records accepts all).
    pub(super) fn ware_accepted(&self, w: &Ware) -> bool {
        w.target.is_none_or(|t| {
            !self.warehouses.contains_key(&t.at) || self.warehouse_accepts(t.at, w.good)
        })
    }

    /// TRN-CARRY-5.4, 5.5, ECO-DIST-1.6: the next flag of a ware lying at a
    /// flag toward its destination, and whether it has a way there: the
    /// destination is in the ware network of its flag (TRN-CARRY-5.1a) and
    /// still accepts the good (ECO-DIST-1.2). A ware without a destination,
    /// or lying at it, needs none.
    fn ware_route(&self, ware: usize) -> (Option<Point>, bool) {
        let Some(w) = self.wares[ware].as_ref() else {
            return (None, true);
        };
        let (WareLocation::Flag(at), Some(destination)) = (w.location, w.destination) else {
            return (None, true);
        };
        // TRN-CARRY T59, ECO-REQ T41: one lying at the flag of the building it is
        // bound for (put down there, refused) has no next flag and no way.
        if at == destination {
            return (None, w.target.is_none());
        }
        if !self.ware_accepted(w) {
            return (None, false);
        }
        let next = self
            .flag_at(at)
            .and_then(|player| self.next_flag(player, at, destination));
        (next, next.is_some())
    }

    /// Take a ware lying at a flag out of the world.
    pub(crate) fn remove_ware(&mut self, ware: usize) {
        if let Some(WareLocation::Flag(flag)) = self.wares[ware].as_ref().map(|w| w.location) {
            if let Some(list) = self.flag_wares.get_mut(&flag) {
                list.retain(|&w| w != ware);
            }
            self.ware_left(flag);
        }
        self.wares[ware] = None;
    }

    /// The `DropWare` command: put a new ware at a flag, sent to another flag.
    pub(crate) fn drop_ware(
        &mut self,
        player: PlayerId,
        good: u32,
        at: Point,
        destination: Point,
    ) -> Result<(), Rejection> {
        if !self.terrain.contains(at) || !self.terrain.contains(destination) {
            return Err(Rejection::OutsideMap);
        }
        if self.flag_at(at) != Some(player) || self.flag_at(destination) != Some(player) {
            return Err(Rejection::NotAFlag);
        }
        if !self.priorities.contains_key(&good) {
            return Err(Rejection::UnknownGood);
        }
        if !self.flag_has_room_for(at, Some(destination)) {
            return Err(Rejection::FlagFull);
        }
        // SIM-START-4.2: a ware made.
        self.new_number();
        self.new_ware_at(good, at, Some(destination), None);
        self.made(Some(good), 1);
        Ok(())
    }

    /// TRN-ROAD-6.4: a ware is destroyed, wherever it is. If it was on its
    /// way to fill an order, the order is open again.
    pub(crate) fn destroy_ware(&mut self, ware: usize) {
        let Some(w) = self.wares[ware].clone() else {
            return;
        };
        self.used(w.good, 1);
        match w.location {
            WareLocation::Flag(_) => self.remove_ware(ware),
            WareLocation::Carried(carrier) => {
                if let Some(c) = self.carriers.get_mut(carrier) {
                    if c.ware == Some(ware) {
                        c.ware = None;
                    }
                }
                self.wares[ware] = None;
            }
        }
        self.reopen_order(w.order, w.target, w.good);
    }

    /// ECO-REQ-5.3h: the order a destroyed ware served is open again as it was:
    /// last among the open orders, with its stamp and its place in the order
    /// the orders were made (as 5.3f), no order dropped. Not a new order (its
    /// stamp 0 would put it before every order chosen before). A ware with no
    /// order filed (none of ours) files one anew.
    pub(crate) fn reopen_order(
        &mut self,
        order: Option<crate::Order>,
        target: Option<crate::Target>,
        good: u32,
    ) {
        let Some(target) = target.filter(|t| !t.storage) else {
            return;
        };
        if self.target_building(target).is_none() {
            return;
        }
        match order.filter(|o| o.target.at == target.at) {
            // SHIP-4.1: open again, attached to no harbour.
            Some(o) => self.orders.push(crate::Order { harbour: None, ..o }),
            None => self.order(target.at, good),
        }
    }
}
