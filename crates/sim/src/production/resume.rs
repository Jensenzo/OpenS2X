//! Workers of one of the original's saves taken up where the save left them
//! (FMT-SAV-3.5a).

use super::work::CHECK_COUNTDOWN;
use super::{DepositState, Work, WorkCycle};
use crate::float::Bits;
use crate::grid::Point;
use crate::placement::BuildingType;
use crate::{grid, movement, SettlerJob, Target, Tick, World};

/// The saved state of a worker in his main job (FMT-SAV-3.5a).
const MAIN_JOB: u32 = 33;
/// The saved state of his other job on the land: a farmer sowing, a shipwright at
/// his ship (FMT-SAV-3.5a).
const OTHER_JOB: u32 = 34;

impl World {
    /// FMT-SAV-6.6, TRN-FREE-5.6: the fine walk back of a save, for the
    /// settler standing on `field`: the walk from the saved step and progress
    /// at its rate, and its ticks left. `None` for a walk that is not the
    /// one back to the field's point.
    pub(crate) fn resumed_return(
        &self,
        field: Point,
        walk: &crate::RestoredFineWalk,
    ) -> Option<(Work, u32)> {
        let (stand, done) = walk.start_and_done()?;
        let steps = self.return_steps(stand, field);
        let progress = (0.0..=1.0).contains(&walk.progress);
        let rate = walk.rate.is_finite() && walk.rate > 0.0;
        if steps != walk.line() || !progress || !rate {
            return None;
        }
        let going = movement::LatticeWalk {
            from: stand,
            to: grid::field_sample(field),
            done,
            progress_bits: walk.progress.bits(),
            rate_bits: walk.rate.bits(),
        };
        let left = going.ticks_left_along(&self.terrain, self.settings.settler_speed, &steps);
        let work = Work::Return {
            stand,
            score: 0,
            walk: Some(going),
        };
        Some((work, left))
    }

    /// The worker seated in the building `o.at` is out on the land again in his
    /// job's main state: at his spot in his work action (`Some(true)`) or on his
    /// fine approach to it (`Some(false)`); `None`, and he stays seated, where that
    /// cannot be (FMT-SAV-3.5a b).
    pub(crate) fn resume_outdoor(&mut self, o: &crate::RestoredOutdoor) -> Option<bool> {
        // FMT-SAV-3.5a (b, Q-257): the worker seated in the building `o.at` (as
        // one who has just arrived) is out on the land in his job's main state
        // again: at his spot in his work action with the saved ticks left
        // (`Some(true)`), or on his fine approach to it at the saved point and
        // progress (`Some(false)`). He stands on `o.field`, the field his walk out
        // ended on (ECO-OUT-3.4). What he works at keeps its reservation for the
        // building (ECO-OUT-2.6): a tree or stone pile he harvests (and the farm's
        // grain) is the building's target, a forester's (or the farm's sowing)
        // spot holds the deposit made for it, not growing yet (ECO-OUT-4.5); a
        // woodcutter's tree has its removal armed as at the work's start, so it
        // falls 5 ticks after the action's end even if he is interrupted
        // (ECO-OUT-3.5). A shipwright works the ship on his field (ECO-FOOD-7.4a),
        // a fisherman fishes on his coast spot (ECO-FOOD-4.5). `None`, and he
        // stays seated, for any other job (the hunter), a spot without its deposit
        // or ship, or a walk that is not the straight lattice line our approach
        // walks (TRN-FREE-5.1).
        if !(self.terrain.contains(o.field) && self.terrain.contains(o.spot)) {
            return None;
        }
        let building = *self.building_at(o.at)?;
        let kind = self.building_types.get(&building.building_type)?.clone();
        let target = self.target_of(o.at)?;
        let index = self.settlers.iter().position(|s| {
            s.as_ref().is_some_and(|s| {
                matches!(&s.job, SettlerJob::Worker { target, work: Work::Begin }
                    if target.at == o.at)
            })
        })?;
        let working = o.left.filter(|&l| l > 0 && o.walk.is_none());
        // FMT-SAV-3.5a (b): a farmer going out to harvest.
        if let Some(leg) = o.leg {
            return (matches!(kind.cycle, WorkCycle::Farm | WorkCycle::Gatherer)
                && o.state == MAIN_JOB)
                .then(|| self.resume_harvest_out(o, leg, index, target))
                .flatten();
        }
        // ECO-OUT-4, ECO-FOOD-3.3: the forester plants; the farm sows in its
        // other job's state and harvests in its main one.
        let planting = match kind.cycle {
            WorkCycle::Forester => true,
            WorkCycle::Farm => o.state == OTHER_JOB,
            WorkCycle::Gatherer => false,
            WorkCycle::Shipyard => {
                self.resume_ship_step(building.owner, o.spot)?;
                return self.put_at_spot(index, o, target, working?);
            }
            // FMT-SAV-3.5a (b), ECO-OUT-8.1: a hunter at work.
            WorkCycle::Hunter => return self.resume_hunter(o, index, target),
            WorkCycle::Fisher => {
                return self.resume_fisher(o, index, target, kind.product, working);
            }
            _ => return None,
        };
        self.resume_at_deposit(o, index, target, &kind, planting)
    }

    /// The worker `index` stands at his spot in his work action with `left`
    /// ticks to go.
    fn put_at_spot(
        &mut self,
        index: usize,
        o: &crate::RestoredOutdoor,
        target: Target,
        left: u32,
    ) -> Option<bool> {
        let settler = self.settlers[index].as_mut().expect("found");
        settler.walker = movement::Walker::new(o.field);
        settler.timer = left;
        settler.job = SettlerJob::Worker {
            target,
            work: Work::AtSpot { spot: o.spot },
        };
        Some(true)
    }

    /// A fisherman of a save: fishing on his coast spot or on the rough walk
    /// out to it (k = 0, ECO-FOOD-4.4), the fish field taken as at his trip's
    /// start (ECO-FOOD-4.1, 4.5).
    fn resume_fisher(
        &mut self,
        o: &crate::RestoredOutdoor,
        index: usize,
        target: Target,
        product: Option<u32>,
        working: Option<u32>,
    ) -> Option<bool> {
        // The fisherman stands on his coast spot itself (ECO-FOOD-4.4, 4.5).
        if o.field == o.spot {
            let left = working?;
            match self.first_fish_around(o.spot, product?) {
                Some(field) => self.fish_fields.insert(o.at, field),
                None => self.fish_fields.remove(&o.at),
            };
            self.put_at_spot(index, o, target, left)
        } else if o.rough.is_some() && o.left.is_none() && o.walk.is_none() {
            let rough = o.rough.as_ref().expect("checked");
            let walker = self.resumed_rough_walk(o.field, o.spot, rough)?;
            match self.first_fish_around(o.spot, product?) {
                Some(field) => self.fish_fields.insert(o.at, field),
                None => self.fish_fields.remove(&o.at),
            };
            let settler = self.settlers[index].as_mut().expect("found");
            settler.walker = walker;
            settler.timer = 0;
            settler.job = SettlerJob::Worker {
                target,
                work: Work::ToSpot { spot: o.spot },
            };
            Some(false)
        } else {
            None
        }
    }

    /// A forester's, farmer's or gatherer's worker of a save at the deposit or
    /// object of his spot, which keeps its reservation for the building
    /// (ECO-OUT-2.6, 4.5).
    fn resume_at_deposit(
        &mut self,
        o: &crate::RestoredOutdoor,
        index: usize,
        target: Target,
        kind: &BuildingType,
        planting: bool,
    ) -> Option<bool> {
        let deposit = self.deposits.get(&o.spot)?;
        if deposit.reserved_by.is_some_and(|t| t.at != o.at) {
            return None;
        }
        let mut walker = movement::Walker::new(o.field);
        let (work, timer) = match (o.left, &o.walk, &o.rough) {
            (Some(left), None, None) if left > 0 => (Work::AtSpot { spot: o.spot }, left),
            (None, Some(walk), None) => {
                let left = self.approach_left_from(o.field, o.spot, walk, false)?;
                (
                    Work::Approach {
                        spot: o.spot,
                        walk: None,
                    },
                    left,
                )
            }
            // FMT-SAV-3.5a (b), ECO-OUT-3.4, 4.6: on the rough part of the walk
            // out, walking to the last field before the object; then his fine
            // approach as after any walk out.
            (None, None, Some(rough)) => {
                walker = self.resumed_rough_walk(o.field, o.spot, rough)?;
                (Work::ToSpot { spot: o.spot }, 0)
            }
            _ => return None,
        };
        let deposit = self.deposits.get_mut(&o.spot).expect("checked");
        deposit.reserved_by = Some(target);
        if planting {
            deposit.state = DepositState::Sapling;
        } else {
            self.targets.insert(o.at, o.spot);
        }
        self.deposit_version += 1;
        if let (Work::AtSpot { .. }, false) = (work, planting) {
            // ECO-OUT-3.5: the action's last tick is the (timer)th after the
            // load, tick T + timer - 1; it began production time before, and
            // the removal was armed then for work time + 5 after it.
            let began = (self.tick + Tick::from(timer))
                .saturating_sub(1 + Tick::from(kind.production_ticks));
            self.arm_removal_from(began, kind.cycle, kind.production_ticks, o.spot);
        }
        let settler = self.settlers[index].as_mut().expect("found");
        settler.walker = walker;
        settler.timer = timer;
        settler.job = SettlerJob::Worker { target, work };
        Some(matches!(work, Work::AtSpot { .. }))
    }

    /// A farmer, woodcutter or stonemason of a save going out to harvest (step 8)
    /// finishes the saved step of his walk out; `None`, and he stays seated, where
    /// that cannot be (FMT-SAV-3.5a b).
    fn resume_harvest_out(
        &mut self,
        o: &crate::RestoredOutdoor,
        leg: u32,
        index: usize,
        target: Target,
    ) -> Option<bool> {
        // FMT-SAV-3.5a (b): a farmer of a save going out to harvest (harvest step
        // 8) finishes the saved step of his walk out (ECO-OUT-3.3): on the door
        // step (`leg` 1, from the door field onto the farm's field) and then the
        // walk to the flag as a walk of its own from progress 0 (ECO-WORK-3.8b),
        // or on the walk to the flag (`leg` 0, from the farm's field). From the
        // flag on he walks to the farm's reserved grain on `o.spot` as after any
        // walk out (ECO-OUT-3.4), which keeps its reservation for the farm
        // (ECO-OUT-2.6). A woodcutter or stonemason in step 8 the same way: their
        // routine runs the same harvest state; starting on the building's own
        // field, theirs is leg 0. `None`, and he stays seated, for a walk that is
        // not its leg's, or no object on the spot or one another building holds.
        let (door, flag) = (self.door_field(o.at), self.flag_of(o.at));
        let (from, to) = match leg {
            1 if door != o.at => (door, o.at),
            0 => (o.at, flag),
            _ => return None,
        };
        let rough = o.rough.as_ref().filter(|r| r.stop_short == 0)?;
        if o.field != from {
            return None;
        }
        let mut walker = self.resumed_rough_walk(from, to, rough)?;
        if to == o.at {
            walker.path.push_back(flag);
            walker.pauses.push(o.at);
        }
        let deposit = self.deposits.get_mut(&o.spot)?;
        if deposit.reserved_by.is_some_and(|t| t.at != o.at) {
            return None;
        }
        deposit.reserved_by = Some(target);
        self.targets.insert(o.at, o.spot);
        self.deposit_version += 1;
        let settler = self.settlers[index].as_mut().expect("found");
        settler.walker = walker;
        settler.timer = 0;
        settler.job = SettlerJob::Worker {
            target,
            work: Work::Out { spot: Some(o.spot) },
        };
        Some(false)
    }

    /// A worker of a save waiting inside for a target (step 7) goes on with his
    /// wait from the saved countdown; false, and he stays seated, where that cannot
    /// be (FMT-SAV-3.5a b).
    pub(crate) fn resume_waiting(&mut self, w: &crate::RestoredWaiting) -> bool {
        // FMT-SAV-3.5a (b): a farmer of a save waiting inside in his harvest step
        // (7) goes on with the wait for a target (ECO-OUT-3.2, ECO-FOOD-3.2) from
        // the saved countdown, not from the start of his cycle: his first check
        // comes `countdown + 1` ticks after the load, as the countdown falls to 0
        // and is checked in the tick after. The farm's reserved grain (3.4b 1)
        // stays its target, reserved for it (ECO-OUT-2.6), unless another building
        // holds it. A woodcutter or stonemason waiting in step 7 the same way,
        // with his building's reserved tree or stone pile. (from code) A hunter
        // waiting inside for an animal (hunt step 7) goes on with his wait the
        // same way (ECO-FOOD-5.3). False, and he stays seated, for another cycle
        // (which of the worker's two saved states runs is the building's), a
        // countdown above the wait's start or a worker not seated in the building.
        let Some(building) = self.building_at(w.at).copied() else {
            return false;
        };
        let Some(cycle) = self
            .building_types
            .get(&building.building_type)
            .map(|k| k.cycle)
        else {
            return false;
        };
        // FMT-SAV-6.2: a forester, or a farmer in his sowing state.
        let planting = match cycle {
            WorkCycle::Forester => true,
            WorkCycle::Farm => w.state == OTHER_JOB,
            _ => false,
        };
        let countdown = match cycle {
            _ if planting => w.plant,
            WorkCycle::Farm | WorkCycle::Gatherer => w.harvest,
            WorkCycle::Hunter => w.hunt,
            _ => None,
        };
        let Some(countdown) = countdown.filter(|&c| c <= CHECK_COUNTDOWN) else {
            return false;
        };
        let Some(target) = self.target_of(w.at) else {
            return false;
        };
        let Some(index) = self.settlers.iter().position(|s| {
            s.as_ref().is_some_and(|s| {
                matches!(&s.job, SettlerJob::Worker { target, work: Work::Begin }
                    if target.at == w.at)
            })
        }) else {
            return false;
        };
        let door = self.door_field(w.at);
        let harvests = matches!(cycle, WorkCycle::Farm | WorkCycle::Gatherer) && !planting;
        if let (true, Some(spot)) = (harvests, w.target) {
            if let Some(deposit) = self.deposits.get_mut(&spot) {
                if deposit.reserved_by.is_none_or(|t| t.at == w.at) {
                    deposit.reserved_by = Some(target);
                    self.targets.insert(w.at, spot);
                    self.deposit_version += 1;
                }
            }
        }
        let settler = self.settlers[index].as_mut().expect("found");
        // FMT-SAV-6.3: on the door field he steps back from there.
        if w.field == Some(door) {
            settler.walker = movement::Walker::new(door);
        }
        settler.timer = 0;
        let work = if planting {
            Work::WaitSpot { countdown }
        } else {
            Work::WaitTarget { countdown }
        };
        settler.job = SettlerJob::Worker { target, work };
        true
    }

    /// FMT-SAV-3.5b: a worker of a save resting at home after a product brought
    /// home goes on with his rest (ECO-OUT-3.10, ECO-FOOD-4.6): with `ran` the
    /// ticks it has run, his next cycle starts in the save's
    /// counter + T + 1 - `ran`, T the script's rest time and `rest_ticks` T + 1 (the
    /// fisherman's 1112, the others' 223, 56 for a farmer), in job state 36 as
    /// in 37 (FMT-SAV-6.13; a count at or above it: in the first tick after the
    /// load). False, and he stays seated, for a worker not seated in the
    /// building or not an outdoor worker's (no such rest).
    pub(crate) fn resume_rest(&mut self, at: Point, ran: u32) -> bool {
        let Some(target) = self.target_of(at) else {
            return false;
        };
        // The rest after a product brought home is the outdoor workers'
        // (ECO-OUT-3.10, ECO-FOOD-4.6).
        let outdoor = self.building_at(at).is_some_and(|b| {
            self.building_types.get(&b.building_type).is_some_and(|k| {
                matches!(
                    k.cycle,
                    WorkCycle::Gatherer
                        | WorkCycle::Hunter
                        | WorkCycle::Farm
                        | WorkCycle::Forester
                        | WorkCycle::Fisher
                )
            })
        });
        if !outdoor {
            return false;
        }
        let Some(index) = self.settlers.iter().position(|s| {
            s.as_ref().is_some_and(|s| {
                matches!(&s.job, SettlerJob::Worker { target, work: Work::Begin }
                    if target.at == at)
            })
        }) else {
            return false;
        };
        let settler = self.settlers[index].as_mut().expect("found");
        let rest = self
            .goods
            .get(&settler.profession)
            .map_or(1, |g| g.rest_ticks.max(1));
        settler.timer = rest.saturating_sub(ran);
        settler.job = SettlerJob::Worker {
            target,
            work: Work::Rest,
        };
        true
    }

    /// FMT-SAV-3.5a (b), ECO-OUT-8.1: a hunter of a save out at work, his
    /// animal (the hut's reserved target) held for the hut as it stands
    /// (hunted, or shot: ours keeps it until the work ends): hunt step 10,
    /// working with the saved ticks left, at the animal's field; step 9 on the
    /// lattice walk to it (walk step 1), from the saved step and progress; step
    /// 9 on the free walk to its walk goal (walk step 0), the rough walk on
    /// from the saved step. `None` (he is seated inside) without his animal or
    /// when the walk does not fit.
    fn resume_hunter(
        &mut self,
        o: &crate::RestoredOutdoor,
        index: usize,
        target: Target,
    ) -> Option<bool> {
        let id = o.animal?;
        let animal = self.animals.get(id)?.as_ref()?;
        if animal.hunted_by.is_some_and(|t| t.at != o.at) || self.hunted.contains_key(&o.at) {
            return None;
        }
        let field = animal.at;
        let (work, timer, walker) = match (o.left, &o.walk, &o.rough) {
            (Some(left), None, None) if left > 0 => (
                Work::AtSpot { spot: field },
                left,
                movement::Walker::new(o.field),
            ),
            (None, Some(walk), None) => (
                Work::Approach {
                    spot: field,
                    walk: None,
                },
                self.approach_left_from(o.field, field, walk, true)?,
                movement::Walker::new(o.field),
            ),
            (None, None, Some(rough)) => (
                Work::ToSpot { spot: o.spot },
                0,
                self.resumed_rough_walk(o.field, o.spot, rough)?,
            ),
            _ => return None,
        };
        let animal = self.animals[id].as_mut().expect("checked");
        animal.hunted_by = Some(target);
        animal.state = crate::AnimalState::Hunted {
            counter: animal.state.counter(),
        };
        self.hunted.insert(o.at, id);
        let settler = self.settlers[index].as_mut().expect("found");
        settler.walker = walker;
        settler.timer = timer;
        settler.job = SettlerJob::Worker { target, work };
        Some(matches!(work, Work::AtSpot { .. }))
    }

    /// FMT-SAV-3.5a (b), 3.5h: the walker of a saved rough walk out: on the
    /// running step from `field` (the list's point after its index) to the
    /// index's point at the saved progress and rate, then the points before the
    /// index down to the stop-short count's (TRN-FREE-4.2: it ends k fields
    /// before the target, which must be `spot`). `None` for a list that does
    /// not hold together (a step between fields that are not neighbours, the
    /// step's start not `field`, no step under way).
    fn resumed_rough_walk(
        &self,
        field: Point,
        spot: Point,
        rough: &crate::RestoredRoughWalk,
    ) -> Option<movement::Walker> {
        let (path, i, k) = (&rough.path, rough.index as usize, rough.stop_short as usize);
        if i + 1 >= path.len() || k > i || path[i + 1] != field || path.first() != Some(&spot) {
            return None;
        }
        if !(0.0..=1.0).contains(&rough.progress) {
            return None;
        }
        let adjacent = |a: Point, b: Point| (0..6).any(|d| self.terrain.neighbour(a, d) == Some(b));
        if !path[..=i + 1].windows(2).all(|w| adjacent(w[0], w[1])) {
            return None;
        }
        let goal = path[i];
        let rate = if rough.rate > 0.0 && rough.rate.is_finite() {
            rough.rate
        } else {
            movement::step_rate(
                &self.terrain,
                self.settings.settler_speed,
                field,
                goal,
                true,
            )
        };
        let mut walker = movement::Walker::new(field);
        walker.walk(path[k..i].iter().rev().copied());
        walker.next = Some(goal);
        walker.progress_bits = rough.progress.bits();
        walker.rate_bits = rate.bits();
        Some(walker)
    }

    /// TRN-FREE-5.1 to 5.3, FMT-SAV-3.5a (b): the ticks left of the fine
    /// approach from `field` to the object on `spot` for a worker at the
    /// saved `walk`'s point and progress: the walk must be our approach's
    /// line (from the field's sample to the object's position, ending
    /// `elevation` steps short of it; for a hunter to the point of the
    /// animal's field, ending 2 short, ECO-OUT-8.1), and the ticks walked are
    /// those whose step and progress are the saved ones (the nearest
    /// progress).
    fn approach_left_from(
        &self,
        field: Point,
        spot: Point,
        walk: &crate::RestoredFineWalk,
        hunter: bool,
    ) -> Option<u32> {
        let point = if hunter {
            grid::field_sample(spot)
        } else {
            self.deposits.get(&spot)?.position
        };
        let (start, done) = walk.start_and_done()?;
        let from = grid::field_sample(field);
        if start != from || walk.path.first() != Some(&point) {
            return None;
        }
        if movement::fine_approach(&self.terrain, from, point, 0) != walk.line() {
            return None;
        }
        let steps = self.approach_steps(field, spot, hunter)?;
        let done = done as usize;
        let (at, goal) = (
            if done == 0 {
                from
            } else {
                steps.get(done - 1).copied()?
            },
            *steps.get(done)?,
        );
        let speed = self.settings.settler_speed;
        let total = movement::lattice_walk_ticks(&self.terrain, speed, from, &steps);
        let elapsed = (0..total)
            .filter_map(|e| {
                let (a, next, p) = movement::lattice_walk_at(&self.terrain, speed, from, &steps, e);
                (a == at && next == Some(goal)).then_some((e, (p - walk.progress).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        Some(total - elapsed)
    }

    /// ECO-FOOD-7.4a, FMT-SAV-3.5a (b): the work step under way on the
    /// player's ship on `spot` (being built): its amount as fixed at the
    /// step's start, `1 / (construct time x frame planks)` while the frame
    /// has work left, else with the main planks. `None` without that ship.
    fn resume_ship_step(&mut self, owner: crate::PlayerId, spot: Point) -> Option<()> {
        let rules = self.ship_rules;
        let ship = self
            .ships
            .iter_mut()
            .find(|s| s.at == spot && s.owner == owner && !s.finished())?;
        let planks = if ship.frame_work != 0 {
            rules.frame_planks
        } else {
            rules.main_planks
        };
        let amount = 1.0f32 / (rules.construct_ticks * planks) as f32;
        ship.step_amount = Some(amount.bits());
        Some(())
    }
}
