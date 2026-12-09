//! The carrier of a removed road, from the removal until he walks home
//! (TRN-CARRY-7.1a, 7.1b).

use super::{ReleasedStep, Settler, SettlerJob};
use crate::grid::Point;
use crate::World;

/// TRN-CARRY-7.1a: a released carrier stands in the tick its step ends
/// (A) and in A + 1; its way home is ordered in A + 2.
pub(crate) const RELEASED_STAND_TICKS: u32 = 2;

impl World {
    /// One update of a released carrier, its movement already advanced in this
    /// tick (TRN-CARRY-7.1a).
    pub(super) fn released_carrier(
        &mut self,
        settler: &mut Settler,
        carrier: usize,
        step: ReleasedStep,
    ) {
        let next = match step {
            ReleasedStep::Unnoticed { walking, .. } => {
                // TRN-ROAD-6.3: noticing, a ware in its hands is destroyed
                // and one it had claimed is let go.
                self.let_go(carrier);
                // TRN-CARRY T34, T49: the walk it is on is completed at its rate, every
                // step of it, not only the step in progress, but it ends on the
                // first field it reaches that is a flag or no longer a road
                // field (the roads as they are now).
                let stops = |f: Point| self.flag_at(f).is_some() || self.road_at(f).is_none();
                let walker = &mut settler.walker;
                walker.pauses.clear();
                walker.held = false;
                // TRN-CARRY T61: a step that ended in this update (its next step begun
                // with the excess) has its field tested first; a flag or no
                // road field ends the walk there.
                let just_reached = walking
                    && walker.next.is_some()
                    && walker.progress() < f32::from_bits(walker.rate_bits);
                if just_reached && stops(walker.at) {
                    walker.next = None;
                    walker.path.clear();
                    walker.progress_bits = 0;
                    walker.road_to = None;
                } else {
                    walker.end_at_next(stops);
                }
                if walker.next.is_some() {
                    ReleasedStep::Finishing
                } else {
                    walker.path.clear();
                    // Its step ended in this update (R), or it stood: it
                    // stands in R, R + 1 and R + 2 (TRN-CARRY T45, T61: a step ending
                    // in the notice update counts as standing).
                    settler.timer = RELEASED_STAND_TICKS + 1;
                    ReleasedStep::Standing
                }
            }
            ReleasedStep::Finishing if settler.walker.is_walking() => step,
            ReleasedStep::Finishing => {
                // TRN-CARRY T48: a walk finished after the notice tick is the walking
                // case, whatever the road (A, A + 1).
                settler.timer = RELEASED_STAND_TICKS;
                ReleasedStep::Standing
            }
            ReleasedStep::Standing if settler.timer > 0 => step,
            ReleasedStep::Standing => {
                // TRN-FREE-6.4, TRN-CARRY-7.1b: the three tries, all in this
                // tick. 1: from a flag or road on its field, over the roads
                // as they now are; inside a building no road walk starts (6.5
                // a), so 2 decides. TRN-CARRY-7.1a: a failed road try goes on
                // to 2 and 3 in this tick.
                let at = settler.walker.at;
                let on_roads = self.flag_at(at).is_some() || self.road_at(at).is_some();
                if on_roads && self.home_found(settler, None) {
                    return;
                }
                // 2: the warehouse chosen from the field south-east, else 3:
                // the nearest on the landmass; reached by a free walk to its
                // network flag nearest to the settler (the removed road's
                // fields are not walked as a road).
                let flag = self
                    .home_flag_south_east(settler)
                    .or_else(|| self.home_network_flag(settler));
                // TRN-FREE-2.8: a carrier sent home because his road walk
                // could not start crosses every field on this walk.
                let anywhere = self.carriers.get(carrier).is_some_and(|c| c.anywhere);
                match flag.and_then(|to| self.free_walk_marked(at, to, 0, anywhere)) {
                    Some(walk) => {
                        settler.walker.walk(walk);
                        ReleasedStep::ToFlag
                    }
                    // Every try failed (the retries of TRN-FREE-6.4 step 4
                    // are not timed): it dies.
                    None => {
                        self.plan_home_via(settler, None);
                        return;
                    }
                }
            }
            ReleasedStep::ToFlag if settler.walker.is_walking() => step,
            ReleasedStep::ToFlag => {
                // TRN-FREE-2.8: the end of a free walk clears the mark.
                if let Some(c) = self.carriers.get_mut(carrier) {
                    c.anywhere = false;
                }
                // At the walk's end the warehouse north-west of the flag takes
                // him in, else he chooses again from the flag, in this tick
                // (TRN-FREE-6.4). The way in is ordered in the arrival tick,
                // with no standing tick on the flag (TRN-CARRY-7.1b), as in
                // `LeavingStep::ToFlag`.
                //
                // All three tries are made, also when the flag was removed
                // while he walked: his field then holds nothing, and tries 2
                // and 3 give a new free walk at progress 0. The wander step
                // comes only when all three fail.
                self.chooses_again(settler, None);
                return;
            }
        };
        settler.job = SettlerJob::Released {
            carrier,
            step: next,
        };
    }
}
