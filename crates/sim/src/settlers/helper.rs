//! A warehouse's helper carries one ware out to the flag and goes back in
//! (ECO-REQ-5.3c).

use super::{CarryOutStep, Settler, SettlerJob};
use crate::grid::Point;
use crate::{Target, World};

/// The ticks a warehouse helper stands after its pick-up (ECO-REQ-5.3c).
const HELPER_STAND_TICKS: u32 = 4;

impl World {
    /// ECO-REQ-5.3c: one tick of a warehouse helper's round (the action
    /// timer counts down before the job logic). False when it has gone in.
    pub(super) fn carry_out(
        &mut self,
        settler: &mut Settler,
        warehouse: Target,
        destination: Option<Point>,
        target: Option<Target>,
        order: Option<crate::Order>,
        step: CarryOutStep,
    ) -> bool {
        let flag = self.flag_of(warehouse.at);
        // ECO-REQ-5.3g: he checks only his warehouse: at the door its flag, on
        // arriving at the flag field and in each tick of the put-down and the
        // pick-up a building on its field; else he goes home at once (no
        // put-down or pick-up actions).
        let gone = match step {
            CarryOutStep::Door { .. } => self.flag_at(flag).is_none(),
            CarryOutStep::Out if !settler.walker.is_walking() => {
                settler.carrying.is_none() || self.building_at(warehouse.at).is_none()
            }
            CarryOutStep::PutDown | CarryOutStep::Pickup => {
                self.building_at(warehouse.at).is_none()
            }
            _ => false,
        };
        if gone {
            self.helper_goes_home(settler, target, order);
            return true;
        }
        let next = match step {
            CarryOutStep::Door { mut score } => {
                // ECO-REQ-5.3c, TRN-CARRY-4.4: the walk waits for the ware's
                // entry check, one per tick from the tick after the helper was
                // made: the first raises the flag's bar (to the score 0), the
                // next admits the ware; a ware leaving the flag between resets
                // the bar and delays it a tick.
                let admitted = settler
                    .carrying
                    .is_none_or(|good| self.flag_bid(flag, good, None, &mut score));
                if !admitted {
                    CarryOutStep::Door { score }
                } else {
                    // TRN-CARRY-2.4a: the admission grants the ware's place.
                    if settler.carrying.is_some() {
                        self.hold_join(settler.number);
                    }
                    // ECO-REQ T35: his walk out starts in the tick the ware is
                    // admitted; there is no fixed wait at the door (usually
                    // t + 2: the bar raised at t + 1, admitted at t + 2).
                    settler.walker = self.walker_leaving(warehouse.at, vec![flag]);
                    CarryOutStep::Out
                }
            }
            CarryOutStep::Admitted if settler.timer > 0 => step,
            CarryOutStep::Admitted => {
                settler.walker = self.walker_leaving(warehouse.at, vec![flag]);
                CarryOutStep::Out
            }
            CarryOutStep::Out if settler.walker.is_walking() => step,
            CarryOutStep::Out => {
                settler.timer = self.settings.drop_ticks;
                CarryOutStep::PutDown
            }
            CarryOutStep::PutDown if settler.timer > 0 => step,
            CarryOutStep::PutDown => {
                // The ware lies at the flag from the end of the put-down.
                let joined = self.drop_held_join(settler.number);
                if let Some(good) = settler.carrying.take() {
                    let target = target.filter(|&t| self.target_building(t).is_some());
                    let destination = target.and(destination);
                    let id = self.new_ware_joined(good, flag, destination, target, joined);
                    // ECO-REQ-5.3f: the served order is filed with its ware.
                    if target.is_some() {
                        self.wares[id].as_mut().expect("live ware").order = order;
                    }
                    // TRN-CARRY-4.3: counted once, as lying from now.
                    self.unreserve(flag);
                }
                settler.timer = self.settings.pickup_ticks;
                CarryOutStep::Pickup
            }
            CarryOutStep::Pickup if settler.timer > 0 => step,
            CarryOutStep::Pickup => {
                settler.timer = HELPER_STAND_TICKS;
                CarryOutStep::Stand
            }
            CarryOutStep::Stand if settler.timer > 0 => step,
            CarryOutStep::Stand => {
                // Back in: onto the building's field, then a walk of its own
                // to the door field (ECO-WORK-3.8b).
                let door = self.door_field(warehouse.at);
                let mut walker = crate::movement::Walker::new(flag);
                if door == warehouse.at {
                    walker.walk([warehouse.at]);
                } else {
                    walker.walk([warehouse.at, door]);
                    walker.pauses = vec![warehouse.at];
                }
                settler.walker = walker;
                CarryOutStep::Back
            }
            CarryOutStep::Back if settler.walker.is_walking() => step,
            CarryOutStep::Back => {
                // ECO-REQ-5.3c, TRN-FREE-6.4c: into a warehouse whose door is
                // its own field (a harbour) the step from the field to the door
                // still takes a tick: on the field in the arrival tick, at the
                // door in the next, gone in the one after.
                if self.door_field(warehouse.at) == warehouse.at {
                    settler.timer = 2;
                }
                CarryOutStep::In
            }
            CarryOutStep::In if settler.timer > 0 => step,
            CarryOutStep::In => {
                if self.target_building(warehouse).is_some() {
                    if let Some(w) = self.warehouses.get_mut(&warehouse.at) {
                        w.add(settler.profession, 1);
                        return false;
                    }
                }
                self.plan_home(settler);
                return true;
            }
        };
        settler.job = SettlerJob::CarryOut {
            warehouse,
            destination,
            target,
            order,
            step: next,
        };
        true
    }

    /// A helper going home destroys the ware in his hands (its order is open
    /// again, as for a destroyed ware) and walks home as any settler whose
    /// building is gone (ECO-REQ-5.3g, TRN-ROAD-6.3, 6.4, TRN-FREE-6).
    fn helper_goes_home(
        &mut self,
        settler: &mut Settler,
        target: Option<Target>,
        order: Option<crate::Order>,
    ) {
        self.drop_held_join(settler.number);
        if let Some(good) = settler.carrying.take() {
            self.used(good, 1);
            // ECO-REQ-5.3h: its order open again as it was.
            self.reopen_order(order, target, good);
        }
        self.plan_home(settler);
    }
}
