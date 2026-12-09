//! The people of a building or site that is removed are sent home
//! (TRN-FREE-6.4a, 6.4b).

use super::{LeavingStep, SettlerJob, BACK_LEG_HOLD, BACK_LEG_HOLD_STANDING, OUT_LEG_ENDS_IN_T};
use crate::construction::{ApproachLeft, BuilderPose};
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{movement, Building, ConstructionSite, World};

/// What a site's builder is doing when the site is removed: read while the site
/// still stands (TRN-FREE-6.4b).
#[derive(Clone, Copy)]
pub(crate) struct InterruptedBuilder {
    /// The height sample he stands on.
    stand: Option<Point>,
    /// The ticks his work action has left; 0 when he is not hammering.
    work: u32,
    /// His approach walk under way, which he walks to its end (TRN-FREE T33).
    approach: Option<ApproachLeft>,
    /// His work walk under way, which he walks on to his position (TRN-FREE T34).
    walk: Option<movement::LatticeWalk>,
}

impl World {
    /// What the builder of the site on `at` is doing, if there is one.
    pub(crate) fn interrupted_builder(&self, at: Point) -> InterruptedBuilder {
        let pose = self.builder_pose(at);
        InterruptedBuilder {
            stand: pose.map(|pose| pose.sample()),
            work: match pose {
                Some(BuilderPose::Working { since, .. }) => {
                    self.settings.construct_ticks.saturating_sub(since)
                }
                _ => 0,
            },
            approach: self.approach_left(at),
            walk: self.work_walk_left(at),
        }
    }

    /// The leveller, builder, workers and soldiers of a removed building go home
    /// (ECO-HQ-5.1). `lost`: the building went with land lost, before the
    /// settlers' part of the tick, so the first tick of their way home is the
    /// removal tick and not the one after (TRN-FREE T49).
    pub(crate) fn evict(
        &mut self,
        building: &Building,
        site: Option<&ConstructionSite>,
        builder: InterruptedBuilder,
        lost: bool,
    ) {
        if let Some(leveller) = site.and_then(|s| s.leveller.as_ref()) {
            self.send_home(
                building.owner,
                self.roles.leveller,
                building.at,
                leveller.number,
            );
        }
        if let Some(b) = site.and_then(|s| s.builder) {
            self.evict_builder(building, b.number, builder, lost);
        }
        for id in 0..self.settlers.len() {
            if self.is_evicted_with(id, building) {
                self.evict_worker(id, building, lost);
            }
        }
    }

    /// A removed site's builder goes home, after what he was doing.
    fn evict_builder(
        &mut self,
        building: &Building,
        number: u32,
        was: InterruptedBuilder,
        lost: bool,
    ) {
        // TRN-FREE-6.4b: as after completion (6.4a, T24), from his sample back
        // to the point of the site's flag, T being the tick after the removal;
        // never on the site's field.
        let flag = self
            .terrain
            .neighbour(building.at, FLAG_DIRECTION)
            .unwrap_or(building.at);
        let id =
            self.send_home_after_steps(building.owner, self.roles.builder, flag, was.stand, number);
        let Some(Some(s)) = id.map(|id| &mut self.settlers[id]) else {
            return;
        };
        match (was.approach, was.walk) {
            (None, Some(walk)) => {
                // TRN-FREE T34: in a work walk he walks it on to its position,
                // then the line to the flag's point, from the removal on.
                if let SettlerJob::Leaving { at, health, .. } = s.job {
                    // TRN-FREE T68: T53 after a tear-down too, T being the tick after
                    // the removal (with land lost, the removal tick): a walk
                    // ending in T has its line in T + 1.
                    let at = if lost { at } else { at + 1 };
                    s.job = SettlerJob::Leaving {
                        step: LeavingStep::Through { walk, home: false },
                        at,
                        stand: Some(walk.from),
                        health,
                    };
                }
            }
            (Some(left), _) => {
                // TRN-FREE T33: on his approach walk he walks it to its end,
                // out and back to the flag's point, from T on.
                let back_leg = left.clock >= left.out_ticks;
                let (step, timer) = if back_leg {
                    (
                        LeavingStep::Finish,
                        left.out_ticks + left.back_ticks - left.clock,
                    )
                } else {
                    (
                        LeavingStep::Out { from: left.from },
                        left.out_ticks - left.clock,
                    )
                };
                if let SettlerJob::Leaving { at, health, .. } = s.job {
                    // A builder whose back leg is under way goes home without a
                    // further walk, since that leg already ends on the flag's
                    // point (TRN-FREE-6.4b, TRN-FREE T47). He stands in his
                    // arrival tick A and in A + 1 and walks home in A + 2.
                    //
                    // The end of the walk is held until A, the tick in which
                    // the timer's last count falls, one tick later than after
                    // the out leg. A is taken from the timer, so it makes no
                    // difference whether the site is removed before the
                    // settlers' part of its tick (a command) or after it (a
                    // computer player's, AI-2.1a). A back leg ending in the
                    // removal tick itself counts as standing (TRN-FREE T65).
                    // An out leg ending in T itself is followed by a standing
                    // tick on the far point (TRN-FREE T82).
                    let at = match (back_leg, timer) {
                        (true, 1) => BACK_LEG_HOLD_STANDING,
                        (true, _) => BACK_LEG_HOLD,
                        (false, 1) => OUT_LEG_ENDS_IN_T,
                        _ => at,
                    };
                    s.job = SettlerJob::Leaving {
                        step,
                        at,
                        stand: Some(left.out),
                        health,
                    };
                }
                s.timer = timer;
            }
            (None, None) => {
                // TRN-FREE T58: T49's exception holds for him too: with land lost, T is
                // the removal tick.
                if let SettlerJob::Leaving { at, .. } = &mut s.job {
                    if !lost {
                        *at += 1;
                    }
                }
                // His work action runs on in T, counted down.
                s.timer = was.work;
            }
        }
    }

    /// Whether the settler `id` is sent home with the removed `building`: its
    /// worker, a soldier in it or one on his way to it.
    ///
    /// A soldier out as a defender loses only his home link and goes on
    /// (MIL-SOL-4.4, `World::defend_job`). A reinforcement still on his walk out
    /// of the warehouse (a pause ahead, the last its flag) finds his target gone
    /// on that flag (TRN-FREE T51, `World::reinforcement_out`).
    fn is_evicted_with(&self, id: usize, building: &Building) -> bool {
        let Some(settler) = self.settlers[id].as_ref() else {
            return false;
        };
        let (SettlerJob::Worker { target, .. }
        | SettlerJob::ToMilitary { target, .. }
        | SettlerJob::Garrison { target, .. }
        | SettlerJob::Placed { target, .. }) = settler.job
        else {
            return false;
        };
        let walking_out = matches!(settler.job, SettlerJob::ToMilitary { .. })
            && self.walking_out(&settler.walker, target);
        target.at == building.at && target.serial == building.serial && !walking_out
    }

    /// A worker or soldier of a removed building goes home.
    fn evict_worker(&mut self, id: usize, building: &Building, lost: bool) {
        // TRN-FREE-6.4a: home after the going-home steps, T being the tick
        // after the removal (TRN-FREE T28); for land lost (TER-6.2, 6.3, before the
        // settlers' part) the removal tick itself (TRN-FREE T49).
        let mut settler = self.settlers[id].take().expect("a settler");
        // TRN-FREE T50: a worker on a free walk (no road walk) with a step in progress
        // walks all of it.
        let free_walk = matches!(settler.job, SettlerJob::Worker { .. })
            && settler.walker.road_to.is_none()
            && settler.walker.next.is_some();
        let path = free_walk.then(|| settler.walker.path.clone());
        // TRN-FREE T55: a walk ordered but not yet begun (its first step set, at
        // progress 0) counts as moving: he finishes that first step, and only
        // that step.
        let ordered = matches!(settler.job, SettlerJob::Worker { .. })
            .then(|| settler.walker.first_step())
            .flatten()
            .map(|(_, first)| first);
        // TRN-FREE T70: standing at his work off his field's point, he walks back to it
        // first.
        let at_work = self.work_stand(&settler, building);
        let approach = match &settler.job {
            SettlerJob::Worker {
                work: crate::Work::Approach { walk, .. },
                ..
            } => *walk,
            _ => None,
        };
        let back = match &settler.job {
            SettlerJob::Worker {
                work: crate::Work::Return { walk, .. },
                ..
            } => *walk,
            _ => None,
        };
        self.start_leaving(&mut settler);
        if let SettlerJob::Leaving { step, stand, .. } = &mut settler.job {
            *stand = at_work;
            // TRN-FREE T74: on his fine approach he walks it to its end, then back to
            // his field's point, as a builder his work walk (TRN-FREE T34).
            if let Some(walk) = approach {
                *step = LeavingStep::Through { walk, home: false };
                *stand = Some(walk.from);
            }
            // TRN-FREE T77: on his fine walk back he walks it on to its end.
            if let Some(walk) = back {
                *step = LeavingStep::Back { walk };
                *stand = Some(walk.from);
            }
        }
        if let Some(path) = path {
            settler.walker.path = path;
        } else if let Some(first) = ordered {
            settler.walker.path.push_back(first);
        }
        if let SettlerJob::Leaving { at, .. } = &mut settler.job {
            if !lost {
                *at += 1;
            }
        }
        // TRN-CARRY-7.2a: sent home, he loses the ware in his hands at once (a
        // worker's product from its pickup on): into no warehouse, not put
        // down.
        if let Some(good) = settler.carrying.take() {
            self.used(good, 1);
            self.drop_held_join(settler.number);
        }
        self.settlers[id] = Some(settler);
    }
}
