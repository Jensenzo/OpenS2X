//! The worker's way out to his spot, the fine approach to what he works at, and
//! the way back with his ware (TRN-FREE-5, ECO-OUT-3.4, 3.8, 8.1).

use super::{FinePosition, Work, WorkCycle};
use crate::float::Bits;
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{grid, movement, Settler, SettlerJob, World};

/// ECO-OUT-8.1: the hunter's free walk stops this many fields short of the
/// animal's field ...
const HUNTER_STOP_SHORT: usize = 1;

/// ... and his lattice walk on towards its point this many lattice steps
/// short of it.
const HUNTER_LATTICE_STOP: u32 = 2;

impl World {
    /// ECO-OUT-8.1: the position of the animal the hut on `at` hunts (its
    /// registered field, the start field of a step in progress), the lattice
    /// walk's aim; else `spot`.
    pub(crate) fn hunted_field(&self, at: Point, spot: Point) -> Point {
        self.hunted
            .get(&at)
            .and_then(|&id| self.animal(id))
            .map_or(spot, |a| a.at)
    }

    /// ECO-OUT-8.1: the walk goal of the animal the hut on `at` hunts, the free
    /// walk's aim: the last field of its current walk, its own field while it
    /// stands; else `spot`.
    pub(crate) fn hunted_goal(&self, at: Point, spot: Point) -> Point {
        self.hunted
            .get(&at)
            .and_then(|&id| self.animal(id))
            .map_or(spot, |a| a.walk_goal())
    }

    /// TRN-FREE: the fields of a free walk from `from` to `to`, stopping
    /// `stop_short` fields before the end (TRN-FREE-4.2). A neighbour, and a
    /// building and its flag, are one step without a search (TRN-FREE-2.1,
    /// 2.2). `None` if no walk starts (TRN-FREE-2.8). Its draws are recorded
    /// as the caller's (SIM-RNG-2.4).
    #[track_caller]
    pub(crate) fn free_walk(
        &mut self,
        from: Point,
        to: Point,
        stop_short: usize,
    ) -> Option<Vec<Point>> {
        self.free_walk_marked(from, to, stop_short, false)
    }

    /// [`World::free_walk`]; with `anywhere` (the mark of TRN-FREE-2.8) the
    /// search makes no first try and every field is passable.
    #[track_caller]
    pub(crate) fn free_walk_marked(
        &mut self,
        from: Point,
        to: Point,
        stop_short: usize,
        anywhere: bool,
    ) -> Option<Vec<Point>> {
        if from == to {
            return Some(Vec::new());
        }
        let flag_of = |b: Point| {
            self.building_at(b)
                .and_then(|_| self.terrain.neighbour(b, FLAG_DIRECTION))
        };
        let mut fields = if grid::distance(from, to) == 1
            || flag_of(from) == Some(to)
            || flag_of(to) == Some(from)
        {
            vec![to]
        } else if anywhere {
            movement::free_walk_anywhere(&self.terrain, &mut self.rng, from, to)?.fields
        } else {
            movement::free_walk(&self.terrain, &mut self.rng, from, to)?.fields
        };
        fields.truncate(fields.len().saturating_sub(stop_short));
        Some(fields)
    }

    /// The lattice steps of the fine approach from `field` to the object on
    /// `spot`, if there is one (TRN-FREE-5.1, 5.2).
    pub(super) fn approach_steps(
        &self,
        field: Point,
        spot: Point,
        hunter: bool,
    ) -> Option<Vec<Point>> {
        if hunter {
            // ECO-OUT-8.1: towards the point of the animal's field.
            return Some(movement::fine_approach(
                &self.terrain,
                grid::field_sample(field),
                grid::field_sample(spot),
                HUNTER_LATTICE_STOP,
            ));
        }
        let deposit = self.deposits.get(&spot)?;
        let elevation = self
            .deposit_kinds
            .get(&deposit.kind)
            .map_or(1, |k| k.elevation);
        let from = grid::field_sample(field);
        Some(movement::fine_approach(
            &self.terrain,
            from,
            deposit.position,
            elevation,
        ))
    }

    /// TRN-FREE-5.3: the fine approach from `field` to the object on `spot`
    /// ordered now: its ticks at the heights now and the walk, each step's rate
    /// set when it starts (none without an object).
    pub(super) fn approach_walk(
        &self,
        field: Point,
        spot: Point,
        hunter: bool,
    ) -> (u32, Option<movement::LatticeWalk>) {
        let Some(steps) = self.approach_steps(field, spot, hunter) else {
            return (0, None);
        };
        let speed = self.settings.settler_speed;
        let walk =
            movement::LatticeWalk::along(&self.terrain, speed, grid::field_sample(field), &steps);
        (
            walk.ticks_left_along(&self.terrain, speed, &steps),
            Some(walk),
        )
    }

    /// The sample the fine approach from `field` to the object on `spot`
    /// ends at, if there is an object.
    pub(super) fn approach_end(&self, field: Point, spot: Point, hunter: bool) -> Option<Point> {
        let steps = self.approach_steps(field, spot, hunter)?;
        Some(
            steps
                .last()
                .copied()
                .unwrap_or_else(|| grid::field_sample(field)),
        )
    }

    /// The sample the worker of `building` (which may be gone already) stands
    /// on at his work, if it is not his field's point (TRN-FREE-6.4a).
    pub(crate) fn work_stand(
        &self,
        settler: &Settler,
        building: &crate::Building,
    ) -> Option<Point> {
        let SettlerJob::Worker { work, .. } = &settler.job else {
            return None;
        };
        let field = settler.walker.at;
        let hunter = self
            .building_types
            .get(&building.building_type)
            .is_some_and(|k| k.cycle == WorkCycle::Hunter);
        match *work {
            Work::AtSpot { spot } => self.approach_end(field, spot, hunter),
            Work::TakeWare { stand, .. } | Work::StandBack { stand, .. } => stand,
            _ => None,
        }
        .filter(|&s| s != grid::field_sample(field))
    }

    /// TRN-FREE-5: where an outdoor worker stands on the height lattice
    /// while he walks his fine approach, works at the object and takes the
    /// ware: the sample he last reached, the next one and the progress
    /// toward it (of [`movement::ONE`]), and the lattice direction he faces.
    /// `None` in his other steps, and where he made no fine approach (no
    /// object at the spot); then he stands on his field.
    pub fn fine_position(&self, settler: &Settler) -> Option<FinePosition> {
        let work = match &settler.job {
            SettlerJob::Worker { work, .. } => work,
            // TRN-FREE-6.4a, TRN-FREE T24: a builder sent home from his
            // position.
            SettlerJob::Leaving { .. } => return self.leaving_fine_position(settler),
            // MIL-ATK-6.1a: an attacker's step off his waiting field's point.
            SettlerJob::Attack { .. } => return self.attacker_fine_position(settler),
            // MIL-ATK-6.6: dying where his offset step left him.
            SettlerJob::Dying { stand: Some(at) } => {
                return Some(FinePosition {
                    at: *at,
                    next: None,
                    progress_bits: 0,
                    facing: None,
                })
            }
            _ => return None,
        };
        let field = settler.walker.at;
        let hunter = match &settler.job {
            SettlerJob::Worker { target, .. } => self
                .target_building(*target)
                .and_then(|b| self.building_types.get(&b.building_type))
                .is_some_and(|k| k.cycle == WorkCycle::Hunter),
            _ => false,
        };
        let facing = |at: Point, spot: Point| {
            self.deposits
                .get(&spot)
                .filter(|d| d.position != at)
                .map(|d| movement::direction_toward(at, d.position))
        };
        match *work {
            Work::Approach { spot, walk } => {
                let steps = self.approach_steps(field, spot, hunter)?;
                let from = grid::field_sample(field);
                let (at, next, progress) = self.lattice_progress(walk, from, &steps, settler.timer);
                let facing = match next {
                    Some(n) => Some(movement::direction_toward(at, n)),
                    None => facing(at, spot),
                };
                Some(FinePosition {
                    at,
                    next,
                    progress_bits: progress.bits(),
                    facing,
                })
            }
            Work::AtSpot { spot } => {
                let at = self.approach_end(field, spot, hunter)?;
                Some(FinePosition {
                    at,
                    next: None,
                    progress_bits: 0,
                    facing: facing(at, spot),
                })
            }
            Work::TakeWare {
                stand: Some(at), ..
            }
            | Work::StandBack {
                stand: Some(at), ..
            } => Some(FinePosition {
                at,
                next: None,
                progress_bits: 0,
                facing: None,
            }),
            Work::Return { stand, walk, .. } => {
                let steps = self.return_steps(stand, field);
                // GFX-ANIM-3.8e (W + 63): in the tick it is ordered it is
                // already walking, at progress 0.
                let (at, next, progress) =
                    self.lattice_progress(walk, stand, &steps, settler.timer);
                Some(FinePosition {
                    at,
                    next,
                    progress_bits: progress.bits(),
                    facing: next.map(|n| movement::direction_toward(at, n)),
                })
            }
            _ => None,
        }
    }

    /// Where a fine walk from `from` over `steps` stands: the steps as walked
    /// (TRN-FREE-5.3), or without them by the ticks `left` of its whole time.
    fn lattice_progress(
        &self,
        walk: Option<movement::LatticeWalk>,
        from: Point,
        steps: &[Point],
        left: u32,
    ) -> (Point, Option<Point>, f32) {
        if let Some(walk) = walk {
            return walk.position_along(steps);
        }
        let speed = self.settings.settler_speed;
        let total = movement::lattice_walk_ticks(&self.terrain, speed, from, steps);
        let elapsed = total.saturating_sub(left);
        movement::lattice_walk_at(&self.terrain, speed, from, steps, elapsed)
    }

    /// ECO-OUT-3.4, 4.6: the free walk with stop short 1 (TRN-FREE-4.2);
    /// waits at the flag while no walk starts. The hunter stops two fields
    /// short of the animal (ECO-OUT-8.1); the fisherman stands on the Coast
    /// spot itself (ECO-FOOD-4.4). The shipwright walks to the field itself
    /// (ECO-FOOD-7.4: the stop point is not traced).
    pub(super) fn walk_to_spot(
        &mut self,
        settler: &mut Settler,
        spot: Point,
        cycle: WorkCycle,
    ) -> Work {
        let (goal, stop_short) = match cycle {
            WorkCycle::Fisher | WorkCycle::Shipyard => (spot, 0),
            WorkCycle::Hunter => (spot, HUNTER_STOP_SHORT),
            _ => (spot, 1),
        };
        match self.free_walk(settler.walker.at, goal, stop_short) {
            Some(walk) => {
                settler.walker.walk(walk);
                Work::ToSpot { spot }
            }
            None => Work::Out { spot: Some(spot) },
        }
    }

    /// ECO-OUT-8.1, ECO-FOOD-5.3, 5.4: the hunter's walk to the animal on
    /// `spot` has ended (the lattice walk included): the action runs only if
    /// the animal is still reserved for the hut on `at` (and where it was);
    /// else no action, no kill, a ham all the same.
    pub(super) fn hunter_at_animal(
        &mut self,
        settler: &mut Settler,
        at: Point,
        spot: Point,
        kind: &crate::BuildingType,
    ) -> Work {
        let there = self
            .hunted
            .get(&at)
            .and_then(|&id| self.animal(id))
            .is_some_and(|a| a.at == spot);
        if there {
            settler.timer = kind.production_ticks;
            return Work::AtSpot { spot };
        }
        self.hunted.remove(&at);
        self.produced(at);
        settler.carrying = kind.product;
        self.product_made(kind.product);
        settler.timer = self.settings.drop_ticks;
        let stand = self.approach_end(settler.walker.at, spot, true);
        Work::TakeWare {
            second: false,
            stand,
        }
    }

    /// TRN-FREE-5.6: the lattice line from `stand` back to the point of
    /// `field` (5.1's line, not stopping short).
    pub(super) fn return_steps(&self, stand: Point, field: Point) -> Vec<Point> {
        movement::fine_approach(&self.terrain, stand, grid::field_sample(field), 0)
    }

    /// TRN-FREE-5.6, ECO-OUT-3.8: the walk home of a worker standing on the
    /// lattice at `stand` after a fine approach: first the fine walk back
    /// to the point of his field (the one his walk out stopped on), then
    /// the free walk to the flag from there; without a stand, or already on
    /// the point, the free walk at once.
    pub(super) fn walk_home(
        &mut self,
        settler: &mut Settler,
        stand: Option<Point>,
        flag: Point,
        score: i64,
    ) -> Work {
        let Some(stand) = stand else {
            return self.walk_back(settler, flag, score, false);
        };
        let steps = self.return_steps(stand, settler.walker.at);
        if steps.is_empty() {
            return self.walk_back(settler, flag, score, false);
        }
        // TRN-FREE-5.3: each step's rate when it starts.
        let speed = self.settings.settler_speed;
        let walk = movement::LatticeWalk::along(&self.terrain, speed, stand, &steps);
        settler.timer = walk.ticks_left_along(&self.terrain, speed, &steps);
        Work::Return {
            stand,
            score,
            walk: Some(walk),
        }
    }

    /// ECO-OUT-3.8, 4.8: the free walk to the flag itself. 3.8a (2), (3):
    /// carrying a ware not yet admitted, a walk of one step is ordered only
    /// once a check (`check`: in this tick too) admits it, the wait standing
    /// on his field; a longer walk at once, without a check.
    pub(crate) fn walk_back(
        &mut self,
        settler: &mut Settler,
        flag: Point,
        score: i64,
        check: bool,
    ) -> Work {
        let Some(walk) = self.free_walk(settler.walker.at, flag, 0) else {
            return Work::Back { score };
        };
        let mut score = score;
        if walk.len() == 1 && !self.admitted(settler) {
            if check {
                score = self.ask_flag(settler, flag, score);
            }
            if !self.admitted(settler) {
                return Work::WaitBack { score };
            }
        }
        settler.walker.walk(walk);
        Work::Back { score }
    }

    /// A worker arrived in its building (ECO-REQ-4.2).
    /// ECO-WORK-3.8, 3.8a (T-door-4): the worker of the building on `at`
    /// goes out to its flag: from a door field other than the building's
    /// own, a step of its own back onto the building's field first, then
    /// the walk to the flag from progress 0.
    pub(super) fn walk_out(&self, settler: &mut Settler, at: Point, flag: Point) {
        let door = self.door_field(at);
        if door != at && settler.walker.at == door {
            settler.walker.walk([at, flag]);
            settler.walker.pauses.push(at);
        } else {
            settler.walker.walk([flag]);
        }
    }

    /// ECO-WORK-3.8, 3.8b (T-door-4): the worker comes back into the
    /// building on `at`: the walk ends on the building's field and a step
    /// of its own from progress 0 takes it to a door field other than the
    /// building's own, where it waits.
    pub(crate) fn walk_in(&self, settler: &mut Settler, at: Point) {
        let door = self.door_field(at);
        if door != at {
            settler.walker.walk([at, door]);
            settler.walker.pauses.push(at);
        } else {
            settler.walker.walk([at]);
        }
    }
}
