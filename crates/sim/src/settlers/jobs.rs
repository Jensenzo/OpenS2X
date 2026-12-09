//! What a settler's job makes him do in a tick, after his movement.

use super::{
    carried_health, LeavingStep, Settler, SettlerJob, BACK_LEG_HOLD, BACK_LEG_HOLD_STANDING,
    DYING_UPDATES, OFF_ROADS, OUT_LEG_ENDS_IN_T,
};
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{grid, movement, Target, World};

/// The skeleton doodad comes in the dying settler's update in which this many
/// ticks of the dying have passed (TRN-CARRY-7.1).
const SKELETON_AFTER: u32 = 14;

impl World {
    /// The settler's job logic; false when it leaves the world.
    pub(super) fn settler_job(&mut self, settler: &mut Settler, number: usize) -> bool {
        if settler.walker.ended_short() {
            // Its road walk ended on a flag (TRN-FREE-6.5 e). It is not
            // retried: the walk counts as done where the settler stands, and
            // the job below checks the place (TRN-FREE-6.3). A worker goes home
            // unless he stands on his building's field, and so does a geologist
            // or scout who is not on the order's flag (ECO-SPC-2.1a).
            let walker = &mut settler.walker;
            walker.path.clear();
            walker.pauses.clear();
            walker.held = false;
            walker.road_to = None;
            // One going home chooses again from that flag in this tick, by the
            // tries 1 to 3 of TRN-FREE-6.4; he waits or wanders only when all
            // three fail (TRN-FREE T61).
            if matches!(settler.job, SettlerJob::Home { .. }) {
                let health = carried_health(&settler.job);
                self.home_tries(settler, health);
                return true;
            }
        }
        let arrived = settler.walker.next.is_none() && !settler.walker.is_walking();
        match settler.job.clone() {
            SettlerJob::ToSite { target, builder } => {
                self.goes_to_site(settler, target, builder, arrived)
            }
            SettlerJob::ToBuilding { target } => self.goes_to_building(settler, target, arrived),
            SettlerJob::Worker { target, work } => {
                let work = self.work(settler, target, work, number);
                settler.job = SettlerJob::Worker { target, work };
                // MIL-CON-5.2b: a catapult's cycle is its operator's, so it runs
                // in his update, in the settlers' order.
                if self.target_building(target).is_some() {
                    self.update_catapult(target.at);
                }
                true
            }
            SettlerJob::Home { target } => self.goes_home(settler, target, arrived),
            SettlerJob::ToMilitary { target, health, .. } => {
                // TRN-FREE T51: one `evict` left on his walk out finds his target gone
                // on the warehouse's flag, before any arrival there.
                if self.target_building(target).is_none()
                    && !self.walking_out(&settler.walker, target)
                {
                    self.reinforcement_out(settler);
                } else if arrived {
                    self.soldier_arrived(settler, number, target, health);
                }
                true
            }
            SettlerJob::Garrison { .. } => true,
            SettlerJob::CarryOut {
                warehouse,
                destination,
                target,
                order,
                step,
            } => self.carry_out(settler, warehouse, destination, target, order, step),
            SettlerJob::Attack { home, health, step } => {
                self.attack_job(settler, number, home, health, step);
                true
            }
            SettlerJob::Defend { .. } => {
                self.defend_job(settler, number);
                true
            }
            SettlerJob::Specialist {
                flag,
                spots_left,
                step,
            } => self.specialist_job(settler, flag, spots_left, step),
            SettlerJob::Dying { stand } => self.dies(settler, stand),
            SettlerJob::Leaving {
                step,
                at,
                stand,
                health,
            } => {
                self.leaves(settler, step, at, stand, health);
                true
            }
            SettlerJob::Released { carrier, step } => {
                self.released_carrier(settler, carrier, step);
                true
            }
            SettlerJob::Placed {
                target,
                health,
                step,
            } => {
                self.placed_job(settler, number, target, health, step, arrived);
                true
            }
        }
    }

    /// CAM-1.3: a settler a script put into its building walks out to the
    /// flag, stands there for the tick he arrived in, walks back in, and takes
    /// up his place as one arriving does. A military building with more of them
    /// than places turns away each one reaching the flag while it has too many,
    /// so the first made goes home from there (TRN-FREE-6.4a).
    fn placed_job(
        &mut self,
        settler: &mut Settler,
        id: usize,
        target: Target,
        health: Option<u32>,
        step: super::PlacedStep,
        arrived: bool,
    ) {
        use super::PlacedStep;
        let flag = self.flag_of(target.at);
        let next = match step {
            PlacedStep::Ready => {
                settler.walker.walk([flag]);
                PlacedStep::Out
            }
            PlacedStep::Out if arrived => {
                let surplus = health.is_some()
                    && self.military.get(&target.at).is_some_and(|m| {
                        let limit = self
                            .target_building(target)
                            .map_or(0, |b| self.building_types[&b.building_type].soldier_limit);
                        m.soldiers.len() > limit as usize
                    });
                if surplus {
                    if let Some(m) = self.military.get_mut(&target.at) {
                        m.soldiers.retain(|&s| s != id);
                    }
                    self.start_leaving(settler);
                    return;
                }
                PlacedStep::Flag
            }
            PlacedStep::Flag => {
                settler.walker.walk([target.at]);
                PlacedStep::Back
            }
            PlacedStep::Back if arrived => {
                match health {
                    Some(health) => self.soldier_arrived(settler, id, target, health),
                    None => {
                        self.goes_to_building(settler, target, true);
                    }
                }
                return;
            }
            PlacedStep::Out | PlacedStep::Back => step,
        };
        settler.job = SettlerJob::Placed {
            target,
            health,
            step: next,
        };
    }

    /// On the way to a construction site as its builder or leveller. False when he
    /// is taken up by the site.
    fn goes_to_site(
        &mut self,
        settler: &mut Settler,
        target: Target,
        builder: bool,
        arrived: bool,
    ) -> bool {
        let alive = self.target_building(target).is_some();
        // TRN-FREE-6.4a: a builder still on his walk out of the warehouse walks
        // on; he finds the site gone in the update that walk ends on the
        // warehouse's flag (A), and goes home from A as a reinforcement does
        // (TRN-FREE T51).
        if !alive && builder {
            if self.walking_out(&settler.walker, target) {
                return true;
            }
            if self.walk_out_ended(&settler.walker) {
                self.reinforcement_out(settler);
                return true;
            }
        }
        if !arrived {
            // TRN-FREE-6.4b: his site removed while he walks to it, he goes
            // home as any settler still moving: his walk ends on the next flag
            // he reaches, then the steps of 6.4a.
            if !alive {
                let mut walk = settler.walker.clone();
                walk.end_at_next(|f| self.flag_at(f).is_some());
                self.start_leaving(settler);
                settler.walker.path = walk.path;
            }
            return true;
        }
        let on_flag = settler.walker.at == self.flag_of(target.at);
        // SHIP-5.2: an expedition's builder on the serving warehouse's flag:
        // his walk to the harbour, no site, is refused; he is sent home in his
        // arrival tick (6.4a), his home the harbour (TRN-FREE-6.4 step 1).
        // MIL-SOL-4.7a: so too any settler a warehouse sent for a harbour's
        // request (it goes to no site).
        let for_harbour = builder || !self.sites.contains_key(&target.at);
        if alive && for_harbour && self.harbour_at(target.at).is_some() {
            self.start_leaving(settler);
            self.home_warehouse.insert(settler.number, target);
            return true;
        }
        let Some(site) = self.sites.get_mut(&target.at).filter(|_| alive) else {
            self.plan_home(settler);
            return true;
        };
        if !on_flag {
            // TRN-FREE-6.3: not on the site's flag, he goes home at once. 6.3a:
            // the site keeps him as its builder (or leveller) on the way until
            // his object goes.
            self.linked_home.insert(settler.number, target);
            self.plan_home(settler);
            return true;
        }
        if builder {
            // SHIP-7.2: a road walk that started off the roads (the founded
            // harbour's builder, his timer marked) stands one tick on the flag
            // before it ends.
            if settler.timer > OFF_ROADS / 2 {
                settler.timer = 0;
                return true;
            }
            site.builder_on_way = false;
            if site.builder.is_none() {
                site.builder = Some(crate::Builder::arrived(settler.number));
                return false;
            }
        } else {
            site.leveller_on_way = false;
            if site.leveller.is_none() && !site.levelled() {
                // ECO-HQ-4.3a: on the site's flag, in this tick.
                let arrival = settler.walker.at;
                self.leveller_arrives(target.at, arrival, settler.number);
                return false;
            }
        }
        // Not needed there any more.
        self.plan_home(settler);
        true
    }

    /// On the way to a finished building as its worker.
    fn goes_to_building(&mut self, settler: &mut Settler, target: Target, arrived: bool) -> bool {
        if !arrived {
            // TRN-FREE-6.4b: his building removed while he walks to it, he goes
            // home as the builder of a removed site: his walk ends on the next
            // flag he reaches, then the steps of 6.4a (standing A, A + 1, home
            // in A + 2).
            if self.target_building(target).is_none() {
                let mut walk = settler.walker.clone();
                walk.end_at_next(|f| self.flag_at(f).is_some());
                self.start_leaving(settler);
                settler.walker.path = walk.path;
            }
            return true;
        }
        if self.target_building(target).is_none() {
            self.plan_home(settler);
            return true;
        }
        // TRN-FREE-6.3: every work routine checks, when the walk to its
        // building has ended, that the worker stands on the building's field
        // (entered, its door field included); otherwise he goes home from
        // where he stands, by the steps of 6.4a with T the tick his walk ended
        // (TRN-FREE T79). 6.3a Worker: the building keeps him as its worker on the way
        // until his object goes, then its 101-tick timer asks again.
        let at = settler.walker.at;
        if at != target.at && at != self.door_field(target.at) {
            self.linked_home.insert(settler.number, target);
            self.start_leaving(settler);
            return true;
        }
        let index = self.terrain.index(target.at);
        self.buildings[index].as_mut().expect("a building").active = true;
        self.worker_arrived(settler, target);
        true
    }

    /// On the way home to the warehouse `target` (TRN-CARRY-7.1, TRN-FREE-6.4).
    /// False when a warehouse has taken him in.
    fn goes_home(&mut self, settler: &mut Settler, target: Target, arrived: bool) -> bool {
        if !arrived {
            // TRN-FREE-6.4: his road walk ended in this update on the flag of a
            // warehouse that is gone: he chooses again there at once.
            let flag = self.terrain.neighbour(target.at, FLAG_DIRECTION);
            if Some(settler.walker.at) == flag
                && settler.walker.progress_bits == 0
                && self.target_building(target).is_none()
            {
                self.chooses_again(settler, None);
            }
            return true;
        }
        // TRN-FREE-6.4b: his walk home cut by a removed road ended short of the
        // warehouse, which still stands: he chooses his way home again in this,
        // his arrival tick.
        let door = self.door_field(target.at);
        // TRN-FREE-6.4: stepped into a warehouse type's building that was no
        // finished warehouse of his own (`World::step_into_warehouse_site`):
        // with no finished warehouse of his own within field distance 1, he
        // dies there.
        let entered_site = self.building_at(target.at).is_some_and(|b| {
            b.serial == target.serial && (b.under_construction || b.owner != settler.player)
        });
        // With one, it is that warehouse that takes him in, whatever he
        // entered.
        let near = entered_site
            .then(|| self.own_warehouse_near(settler))
            .flatten();
        if settler.timer == 0 && entered_site && near.is_none() {
            self.die_homeless(settler);
            return true;
        }
        let short = settler.walker.at != door && settler.walker.at != target.at;
        if settler.timer == 0 && short && self.target_building(target).is_some() {
            self.home_again_now(settler);
            return true;
        }
        // ECO-REQ-5.3c, ECO-WORK-3.8b: it stands on the door field in its
        // arrival tick and is gone in the next (the timer, set to 2 on arrival,
        // reads 1 after the next tick's countdown). TRN-FREE-6.4c (2): where
        // the door is the building's own field the one-step walk to it has no
        // step and takes a tick: gone a tick later (3).
        if settler.timer == 0 {
            let no_door = self.door_field(target.at) == target.at;
            settler.timer = if no_door { 3 } else { 2 };
            return true;
        }
        if settler.timer > 1 {
            return true;
        }
        let home = near.unwrap_or(target.at);
        if self.target_building(target).is_some() && (near.is_some() || !entered_site) {
            // SHIP-5.2 (SHIP T23, Q-1077 reading (a)): a builder taken in by a
            // harbour gathering an expedition without one is set aside at once,
            // never counting as its stock.
            let gathering = self.harbours.iter_mut().find(|h| {
                h.at == home
                    && h.expedition == crate::navy::ExpeditionState::Gathering
                    && !h.builder_aside
            });
            if let Some(h) = gathering.filter(|_| Some(settler.profession) == self.roles.builder) {
                h.builder_aside = true;
                self.release_claims_of(settler.number);
                return false;
            }
            if let Some(warehouse) = self.warehouses.get_mut(&home) {
                warehouse.add(settler.profession, 1);
                // TRN-ROAD-6.3: a released carrier's claims end as it is taken
                // in.
                self.release_claims_of(settler.number);
                return false;
            }
        }
        self.plan_home(settler);
        true
    }

    /// Dying for want of a warehouse, or killed in a duel (TRN-CARRY-7.1,
    /// MIL-ATK-6.6). False when the dying is over.
    fn dies(&mut self, settler: &mut Settler, stand: Option<Point>) -> bool {
        if settler.timer == DYING_UPDATES - SKELETON_AFTER {
            self.lay_skeleton(settler, stand);
        }
        if settler.timer > 0 {
            return true;
        }
        // TRN-ROAD-6.3: a released carrier's bindings end with it.
        self.release_claims_of(settler.number);
        false
    }

    /// Sent home: the steps before the home search and the search itself
    /// (TRN-FREE-6.4, 6.4a).
    fn leaves(
        &mut self,
        settler: &mut Settler,
        step: LeavingStep,
        at: crate::Tick,
        stand: Option<Point>,
        health: Option<u32>,
    ) {
        match step {
            LeavingStep::Through { walk, home } => {
                settler.job = self.leaves_through(settler.walker.at, walk, home, at, stand, health);
            }
            LeavingStep::Back { walk } => settler.job = self.leaves_back(walk, stand, health),
            LeavingStep::Out { .. } => {
                // TRN-FREE T33: the approach walk's out leg goes on to its end,
                // then the walk back (the approach's back leg) from there.
                if settler.timer == 0 {
                    // TRN-FREE T82: an out leg that ended in T itself turns
                    // from the tick after: one more tick on the far point.
                    let late = u32::from(at == OUT_LEG_ENDS_IN_T);
                    if let Some(s) = stand {
                        let steps = self.leaving_steps(settler, s);
                        settler.timer = movement::lattice_walk_ticks(
                            &self.terrain,
                            self.settings.settler_speed,
                            s,
                            &steps,
                        ) + late;
                    }
                    let at = if late == 1 { self.tick } else { at };
                    settler.job = SettlerJob::Leaving {
                        step: LeavingStep::Finish,
                        at,
                        stand,
                        health,
                    };
                }
            }
            LeavingStep::Finish if at == BACK_LEG_HOLD || at == BACK_LEG_HOLD_STANDING => {
                // TRN-FREE T47 (TRN-FREE-6.4b, the back leg): held until the
                // walk's arrival tick A, which then counts as the step's start.
                if settler.timer == 0 {
                    // TRN-FREE T65: ending in T itself, from the tick after.
                    let late = u64::from(at == BACK_LEG_HOLD_STANDING);
                    settler.job = SettlerJob::Leaving {
                        step,
                        at: self.tick + late,
                        stand,
                        health,
                    };
                }
            }
            // MIL-CON-4.3: a fallen warehouse's donkey starts his way out in
            // his first update.
            LeavingStep::StepOut if settler.timer > 0 => {
                settler.timer = 0;
                self.stock_donkey_out(settler);
            }
            // TRN-FREE-6.4a: one step a tick, after the tick it began.
            _ if self.tick <= at => {}
            LeavingStep::StepOut if settler.walker.is_walking() => {}
            LeavingStep::StepOut => {
                // On the flag's point: TRN-FREE-6.4a counts from now.
                settler.job = SettlerJob::Leaving {
                    step: LeavingStep::Wait,
                    at: self.tick,
                    stand: None,
                    health,
                };
            }
            LeavingStep::Wait if settler.walker.next.is_some() => {}
            LeavingStep::Wait => {
                // (a): the fine walk back to its field's point (TRN-FREE T24), nothing
                // to walk on the point.
                let walk = stand.map(|s| (s, self.leaving_steps(settler, s)));
                let stand = match walk {
                    Some((s, steps)) if !steps.is_empty() => {
                        settler.timer = movement::lattice_walk_ticks(
                            &self.terrain,
                            self.settings.settler_speed,
                            s,
                            &steps,
                        );
                        Some(s)
                    }
                    _ => None,
                };
                settler.job = SettlerJob::Leaving {
                    step: LeavingStep::Finish,
                    at: self.tick,
                    stand,
                    health,
                };
            }
            // (b): until the fine walk's arrival tick.
            LeavingStep::Finish if stand.is_some() && settler.timer > 0 => {}
            LeavingStep::Finish => {
                settler.job = SettlerJob::Leaving {
                    step: LeavingStep::Search,
                    at: self.tick,
                    stand: None,
                    health,
                };
            }
            // TRN-FREE-6.4 step 4: the wander step, then the search again in
            // the next tick, or the end.
            LeavingStep::Wander { .. } if settler.walker.is_walking() => {}
            LeavingStep::Wander { tries } => self.after_wander(settler, tries),
            LeavingStep::Search | LeavingStep::Retry { .. } => {
                self.home_tries(settler, health);
            }
            LeavingStep::ToFlag if settler.walker.is_walking() => {}
            // At the walk's end it chooses again from the flag, in this tick; a
            // way into the warehouse there is ordered in the arrival tick and
            // moves from the next, with no standing tick (TRN-FREE T32: 6.4c (1)'s
            // belongs to a home search started on the flag).
            LeavingStep::ToFlag => self.chooses_again(settler, health),
        }
    }

    /// A removed site's builder in his work walk, or on the line home from its
    /// end: his job after this tick's step (TRN-FREE-6.4b).
    fn leaves_back(
        &self,
        mut walk: movement::LatticeWalk,
        stand: Option<Point>,
        health: Option<u32>,
    ) -> SettlerJob {
        // His work action runs on until the walk replaces it, its time counted down
        // before the job as in any tick. The work walk goes on every tick to its
        // position. In the tick he reaches it the line to his field's point is
        // ordered at progress 0, and the home search follows in the tick after the
        // line's arrival. A work walk that ends in the removal tick T itself orders
        // the line in T + 1 only, so he moves from T + 2.
        // TRN-FREE-6.4b (T77): an outdoor worker on his fine walk back walks on
        // to its end, his field's point (A); then (b) with nothing to walk, from
        // A.
        walk.advance(&self.terrain, self.settings.settler_speed);
        let (step, stand) = if walk.is_done(&self.terrain) {
            (LeavingStep::Finish, None)
        } else {
            (LeavingStep::Back { walk }, stand)
        };
        SettlerJob::Leaving {
            step,
            at: self.tick,
            stand,
            health,
        }
    }

    fn leaves_through(
        &self,
        field: Point,
        mut walk: movement::LatticeWalk,
        mut home: bool,
        at: crate::Tick,
        stand: Option<Point>,
        health: Option<u32>,
    ) -> SettlerJob {
        let speed = self.settings.settler_speed;
        walk.advance(&self.terrain, speed);
        if !home && walk.is_done(&self.terrain) && self.tick > at {
            let point = grid::field_sample(field);
            walk = movement::LatticeWalk::new(&self.terrain, speed, walk.to, point);
            home = true;
        }
        if home && walk.is_done(&self.terrain) {
            SettlerJob::Leaving {
                step: LeavingStep::Search,
                at: self.tick,
                stand: None,
                health,
            }
        } else {
            SettlerJob::Leaving {
                step: LeavingStep::Through { walk, home },
                at,
                stand,
                health,
            }
        }
    }
}
