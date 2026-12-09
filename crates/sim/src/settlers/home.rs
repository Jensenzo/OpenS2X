//! The way home of a settler who is not needed any more: the steps before he
//! goes, the search for a warehouse, the wandering and the death of one who
//! finds none (TRN-FREE-6.4, TRN-CARRY-7.1).

use super::{
    carried_health, LeavingStep, Settler, SettlerJob, SettlerList, DYING_UPDATES, HOME_FAILURES,
};
use crate::float::Bits;
use crate::grid::direction::{BUILDING_DIRECTION, FLAG_DIRECTION};
use crate::grid::Point;
use crate::movement::Walker;
use crate::{grid, movement, Building, PlayerId, Target, World};

/// TRN-FREE-6.4 step 3: the warehouse search's field distance.
const HOME_WAREHOUSE_RANGE: u32 = 1000;

/// TRN-FREE-6.4 step 3: the farthest network flag a settler free-walks to.
const HOME_FLAG_RANGE: u32 = 30;

impl World {
    /// TRN-CARRY-7.1, ECO-HQ-5.1: a released settler of `profession` at
    /// `field` goes home: to the warehouse of its network with the lowest
    /// route cost (which warehouse is not specified; the storage rule of
    /// ECO-REQ-5.5 is used), or dies if none can be reached. Without a
    /// profession (test worlds) it simply leaves.
    pub(crate) fn send_home(
        &mut self,
        player: PlayerId,
        profession: Option<u32>,
        field: Point,
        number: u32,
    ) {
        let Some(profession) = profession else {
            return;
        };
        let mut settler = self.dying_settler(player, profession, field, number);
        self.plan_home(&mut settler);
        self.add_settler(settler);
    }

    /// FMT-SAV-3.5a (c), TRN-FREE-6.4 step 4: a saved settler going home with
    /// `failures` failed home searches behind it: as [`World::send_home`], a
    /// failed search wandering on with that count.
    pub(crate) fn send_home_after(
        &mut self,
        player: PlayerId,
        profession: u32,
        field: Point,
        number: u32,
        failures: u32,
    ) {
        let mut settler = self.dying_settler(player, profession, field, number);
        settler.job = SettlerJob::Leaving {
            step: LeavingStep::Retry {
                tries: u8::try_from(failures).unwrap_or(u8::MAX),
            },
            at: self.tick,
            stand: None,
            health: None,
        };
        self.plan_home(&mut settler);
        self.add_settler(settler);
    }

    /// ECO-FOOD-6.2, ECO-WORK-3.8a, 3.8b (T-door-5), TRN-FREE-6.4a: a settler
    /// made in the building on `at` (the donkey breeding's donkey) appears on
    /// the building's door field and walks out, the door step onto the
    /// building's field a walk of its own, then the step to the building's
    /// flag. It is sent home on arriving there, as a released soldier is
    /// (MIL-SOL-4.5): TRN-FREE-6.4a from that tick, the walk home searched from
    /// the flag.
    pub(crate) fn send_home_by_door(
        &mut self,
        player: PlayerId,
        profession: Option<u32>,
        at: Point,
        number: u32,
    ) {
        let Some(profession) = profession else {
            return;
        };
        let mut settler = self.dying_settler(player, profession, at, number);
        settler.walker = self.walker_leaving(at, vec![self.flag_of(at)]);
        settler.job = SettlerJob::Leaving {
            step: LeavingStep::StepOut,
            at: self.tick,
            stand: None,
            health: None,
        };
        settler.timer = 0;
        self.add_settler(settler);
    }

    /// A new settler on `field` with nowhere to go yet: dying unless a home
    /// is planned for it.
    pub(crate) fn dying_settler(
        &self,
        player: PlayerId,
        profession: u32,
        field: Point,
        number: u32,
    ) -> Settler {
        Settler {
            number,
            player,
            profession,
            list: self.list_of(profession),
            walker: Walker::new(field),
            job: SettlerJob::Dying { stand: None },
            timer: DYING_UPDATES,
            carrying: None,
        }
    }

    /// `settler` is sent home in this tick: its walk ends with the step in
    /// progress, then one going-home step a tick before its home search
    /// (TRN-FREE-6.4a).
    pub(crate) fn start_leaving(&self, settler: &mut Settler) {
        settler.walker.path.clear();
        settler.walker.pauses.clear();
        settler.walker.road_to = None;
        settler.job = SettlerJob::Leaving {
            step: LeavingStep::Wait,
            at: self.tick,
            stand: None,
            health: carried_health(&settler.job),
        };
    }

    /// TRN-FREE T51: a soldier sent to `target` is still on his walk out of the
    /// warehouse: a pause of his walk lies ahead other than the one on the
    /// target's flag (MIL-SOL-4.7a; a building's flag is its neighbour in
    /// direction 1), the last of them the warehouse's flag (ECO-WORK-3.8c).
    pub(super) fn walking_out(&self, walker: &Walker, target: Target) -> bool {
        let flag = self.terrain.neighbour(target.at, FLAG_DIRECTION);
        walker.pauses.iter().any(|&p| Some(p) != flag)
    }

    /// TRN-FREE-6.4a: the walk out of a warehouse ended in this update on the
    /// warehouse's own flag: the walker stands there at progress 0
    /// (ECO-WORK-3.8c; its road walk not begun), which no walk passing a flag
    /// has (it carries its excess on, TRN-MOVE-2.3).
    pub(super) fn walk_out_ended(&self, walker: &Walker) -> bool {
        walker.progress_bits == 0
            && self
                .warehouses
                .keys()
                .any(|&w| self.flag_of(w) == walker.at)
    }

    /// The home search's three tries, all in this tick (TRN-FREE-6.4).
    ///
    /// The first goes over the roads from a flag or road on the settler's
    /// field; on a building's field no road walk starts (6.5 a). When it finds
    /// no warehouse, the second takes the warehouse chosen from the field
    /// south-east and the third the nearest on the landmass, each reached by a
    /// free walk at progress 0 to its network flag nearest to the settler
    /// (`LeavingStep::ToFlag`). Only when all three fail comes the wander step.
    pub(super) fn home_tries(&mut self, settler: &mut Settler, health: Option<u32>) {
        let at = settler.walker.at;
        let on_roads = self.flag_at(at).is_some() || self.road_at(at).is_some();
        // TRN-FREE-6.4 step 1: a home warehouse assigned (SHIP-5.2) that still
        // stands is walked to by road walk.
        let assigned = self
            .home_warehouse
            .remove(&settler.number)
            .filter(|&t| self.target_building(t).is_some());
        if let Some(home) = assigned {
            if on_roads && self.home_found_in(settler, None, Some(home.at)) {
                return;
            }
        }
        if on_roads && self.home_found(settler, None) {
            return;
        }
        let flag = self
            .home_flag_south_east(settler)
            .or_else(|| self.home_network_flag(settler));
        match flag.and_then(|to| self.free_walk(at, to, 0)) {
            Some(walk) => {
                settler.walker.walk(walk);
                settler.job = SettlerJob::Leaving {
                    step: LeavingStep::ToFlag,
                    at: self.tick,
                    stand: None,
                    health,
                };
            }
            None if on_roads => self.wander(settler),
            None => self.plan_home(settler),
        }
    }

    /// TRN-FREE-6.4 "at the end of the walk": into the warehouse north-west
    /// of the flag he stands on, else he chooses again, all in this update; a
    /// way in is ordered with no standing tick (TRN-FREE T32).
    pub(super) fn chooses_again(&mut self, settler: &mut Settler, health: Option<u32>) {
        if self.step_into_warehouse_site(settler) {
            return;
        }
        self.home_tries(settler, health);
        if matches!(settler.job, SettlerJob::Home { .. }) {
            settler.walker.held = false;
            settler.timer = 0;
        }
    }

    /// TRN-FREE-6.4a: a reinforcement whose building went while he walked out
    /// of the warehouse (`evict` left him walking) finds it gone in the update
    /// his walk out ends on the warehouse's flag (A, his last pause passed):
    /// his walk stops there and he goes home from A (T = A). On the warehouse's
    /// own flag his home search in A + 3 orders a walk with no step
    /// (TRN-FREE-6.4c), so he stands in A .. A + 3 and steps in at progress 0
    /// in A + 4.
    pub(super) fn reinforcement_out(&self, settler: &mut Settler) {
        settler.walker.walk([]);
        settler.walker.progress_bits = 0;
        self.start_leaving(settler);
    }

    /// TRN-FREE-6.4a: a released settler of `profession` on `field` goes
    /// home: a leveller after his last step standing on its point, a builder
    /// whose building is complete on the sample `stand` (TRN-FREE T24). Its id.
    pub(crate) fn send_home_after_steps(
        &mut self,
        player: PlayerId,
        profession: Option<u32>,
        field: Point,
        stand: Option<Point>,
        number: u32,
    ) -> Option<usize> {
        let profession = profession?;
        let mut settler = Settler {
            number,
            player,
            profession,
            list: self.list_of(profession),
            walker: Walker::new(field),
            job: SettlerJob::Dying { stand: None },
            timer: 0,
            carrying: None,
        };
        self.start_leaving(&mut settler);
        if let SettlerJob::Leaving { stand: on, .. } = &mut settler.job {
            // Only off its field's point.
            *on = stand.filter(|&s| s != grid::field_sample(field));
        }
        Some(self.add_settler(settler))
    }

    /// TRN-FREE-6.4a (a), TRN-FREE T24: the lattice steps of the fine walk from
    /// `stand` back to the point of the settler's field (TRN-FREE-5.6).
    pub(super) fn leaving_steps(&self, settler: &Settler, stand: Point) -> Vec<Point> {
        movement::fine_approach(
            &self.terrain,
            stand,
            grid::field_sample(settler.walker.at),
            0,
        )
    }

    /// TRN-FREE-6.4a, TRN-FREE T24: where a settler sent home from a sample
    /// other than its field's point stands on the lattice, or walks back from
    /// it (the walk at progress 0 in the tick it is ordered); `None` once it is
    /// on its field's point.
    pub(crate) fn leaving_fine_position(
        &self,
        settler: &Settler,
    ) -> Option<crate::production::FinePosition> {
        let SettlerJob::Leaving {
            step,
            stand: Some(stand),
            ..
        } = settler.job
        else {
            return None;
        };
        let (at, next, progress) = match step {
            LeavingStep::Finish => {
                let steps = self.leaving_steps(settler, stand);
                let speed = self.settings.settler_speed;
                let total = movement::lattice_walk_ticks(&self.terrain, speed, stand, &steps);
                let elapsed = total.saturating_sub(settler.timer);
                movement::lattice_walk_at(&self.terrain, speed, stand, &steps, elapsed)
            }
            // TRN-FREE T34: the work walk under way, then the line to the point.
            LeavingStep::Through { walk, .. } | LeavingStep::Back { walk } => {
                walk.position(&self.terrain)
            }
            // TRN-FREE T33: on the approach's out leg from `from` to the stand.
            LeavingStep::Out { from } => {
                let steps = movement::fine_approach(&self.terrain, from, stand, 0);
                let speed = self.settings.settler_speed;
                let total = movement::lattice_walk_ticks(&self.terrain, speed, from, &steps);
                let elapsed = total.saturating_sub(settler.timer);
                movement::lattice_walk_at(&self.terrain, speed, from, &steps, elapsed)
            }
            _ => (stand, None, 0.0),
        };
        Some(crate::production::FinePosition {
            at,
            next,
            progress_bits: progress.bits(),
            facing: next.map(|n| movement::direction_toward(at, n)),
        })
    }

    /// Point `settler` at the nearest reachable warehouse, or let it die.
    pub(super) fn plan_home(&mut self, settler: &mut Settler) {
        self.plan_home_excluding(settler, None);
    }

    /// As [`World::plan_home`], leaving out the warehouse on `exclude`. A
    /// warehouse that accepts the profession (ECO-DIST-1.2) is preferred;
    /// when none does, any warehouse takes it.
    pub(crate) fn plan_home_excluding(&mut self, settler: &mut Settler, exclude: Option<Point>) {
        self.plan_home_via(settler, exclude);
    }

    /// TRN-FREE-6.4 step 3: for a settler off the roads, the nearest
    /// finished warehouse of its player on its landmass within field
    /// distance 1000 that accepts its profession, then the flag of that
    /// warehouse's network nearest to the settler, if at most 30 fields
    /// away: the flag it free-walks to before going home.
    pub(crate) fn home_network_flag(&self, settler: &Settler) -> Option<Point> {
        let at = settler.walker.at;
        // Same landmass: equal stored continent indices (FMT-S2M-4.9).
        let landmass = |f: Point| self.continent_of(f);
        let warehouse = self
            .warehouses
            .keys()
            .filter_map(|&w| self.building_at(w))
            .filter(|b| {
                b.owner == settler.player
                    && !b.under_construction
                    && self.warehouse_accepts(b.at, settler.profession)
                    && landmass(b.at) == landmass(at)
                    && grid::distance(at, b.at) <= HOME_WAREHOUSE_RANGE
            })
            .min_by_key(|b| (grid::distance(at, b.at), b.serial))?;
        self.network_flag_near(settler, warehouse.at)
    }

    /// TRN-FREE-6.4 steps 2, 3: the flag of the network of the warehouse on
    /// `warehouse` nearest to the settler (field distance), if at most 30
    /// fields away.
    fn network_flag_near(&self, settler: &Settler, warehouse: Point) -> Option<Point> {
        let at = settler.walker.at;
        let home_flag = self.terrain.neighbour(warehouse, FLAG_DIRECTION)?;
        self.flag_order
            .iter()
            .copied()
            .filter(|&f| self.flag_at(f) == Some(settler.player))
            .filter(|&f| self.road_walk(settler.player, f, home_flag).is_some())
            .min_by_key(|&f| grid::distance(at, f))
            .filter(|&f| grid::distance(at, f) <= HOME_FLAG_RANGE)
    }

    pub(super) fn plan_home_via(&mut self, settler: &mut Settler, exclude: Option<Point>) {
        if !self.home_found(settler, exclude) {
            self.wander(settler);
        }
    }

    /// TRN-FREE-6.4 step 1: points the settler home over the roads if a
    /// warehouse is in reach; false (the settler untouched) if none is.
    pub(super) fn home_found(&mut self, settler: &mut Settler, exclude: Option<Point>) -> bool {
        self.home_found_in(settler, exclude, None)
    }

    /// [`World::home_found`] among the warehouses, or only the one on `only`
    /// (a home warehouse assigned, TRN-FREE-6.4 step 1: whether or not it
    /// accepts the profession).
    fn home_found_in(
        &mut self,
        settler: &mut Settler,
        exclude: Option<Point>,
        only: Option<Point>,
    ) -> bool {
        let accepting = only.is_none()
            && self.warehouses.keys().any(|&w| {
                Some(w) != exclude
                    && self.building_at(w).is_some_and(|b| {
                        b.owner == settler.player
                            && !b.under_construction
                            && self.warehouse_accepts(w, settler.profession)
                    })
            });
        let at = settler.walker.at;
        // TRN-FREE T72: where the sum starts, no first leg added.
        let start = match self.road_at(at) {
            _ if self.flag_at(at).is_some() => at,
            Some(road) => road.path[0],
            None => self.terrain.neighbour(at, FLAG_DIRECTION).unwrap_or(at),
        };
        let boat = self.roles.boat_carrier == Some(settler.profession);
        let mut best: Option<(u32, Target, Vec<Point>)> = None;
        let mut warehouses: Vec<Building> = self
            .warehouses
            .keys()
            .filter_map(|&w| self.building_at(w).copied())
            .filter(|b| b.owner == settler.player && !b.under_construction)
            .filter(|b| Some(b.at) != exclude)
            .filter(|b| only.is_none_or(|o| o == b.at))
            .filter(|b| !accepting || self.warehouse_accepts(b.at, settler.profession))
            .collect();
        warehouses.sort_by_key(|b| b.serial);
        for building in warehouses {
            let flag = self
                .terrain
                .neighbour(building.at, FLAG_DIRECTION)
                .expect("a building has a flag");
            let Some(mut walk) = self.road_walk_from(settler.player, at, flag) else {
                continue;
            };
            // TRN-FREE T35, T71, T72: the route's stored sum of road lengths L, from the
            // settler's flag, a road field's first end or the flag of the
            // building he stands in.
            let Some(cost) = self.stored_walk_cost(settler.player, boat, start, flag) else {
                continue;
            };
            walk.push(building.at);
            if best.as_ref().is_none_or(|&(c, _, _)| cost < c) {
                let target = Target {
                    at: building.at,
                    serial: building.serial,
                    storage: false,
                };
                best = Some((cost, target, walk));
            }
        }
        match best {
            Some((_, target, mut walk)) => {
                // ECO-WORK-3.8b: entering, the walk to the warehouse's flag
                // and on to its field end there, and a one-step walk of its
                // own takes it to the door field (each from progress 0).
                let flag = self.flag_of(target.at);
                let door = self.door_field(target.at);
                let mut pauses: Vec<Point> = (settler.walker.at != flag)
                    .then_some(flag)
                    .into_iter()
                    .collect();
                if door != target.at {
                    walk.push(door);
                    pauses.push(target.at);
                }
                // TRN-FREE-6.4c (1): standing on the warehouse's own flag
                // the road walk has no step: it ends in the next tick, which
                // orders the step in (held until then).
                let on_flag = settler.walker.at == flag;
                settler.walker.walk(walk);
                settler.walker.pauses = pauses;
                // TRN-FREE-6.5: a road walk to the warehouse's flag.
                settler.walker.road_to = Some(flag);
                settler.walker.held = on_flag;
                settler.timer = u32::from(on_flag);
                settler.job = SettlerJob::Home { target };
                true
            }
            None => false,
        }
    }

    /// One wander step, taken when a home search found no warehouse
    /// (TRN-FREE-6.4 step 4).
    ///
    /// A draw gives r = draw mod 6. The neighbours in ring order (directions 4,
    /// 5, 0, 1, 2, 3) count r down if they are inside the map, walkable for the
    /// settler (water for a boat carrier) and explored by its player. The step
    /// goes to the one at which r drops below 0, else to the last that
    /// qualified; with none the settler stays.
    pub(super) fn wander(&mut self, settler: &mut Settler) {
        // The failure count, 0 when sent home, goes on in the leaving steps. What
        // follows the step is `World::after_wander`.
        let tries = match settler.job {
            SettlerJob::Leaving {
                step: LeavingStep::Retry { tries },
                ..
            } => tries,
            _ => 0,
        };
        let at = settler.walker.at;
        let boat = self.roles.boat_carrier == Some(settler.profession);
        let mut r = i64::from(self.rng.draw() % 6);
        let mut step = None;
        for d in [4u8, 5, 0, 1, 2, 3] {
            let Some(n) = self.terrain.neighbour(at, d) else {
                continue;
            };
            let walkable = if boat {
                self.terrain.has(n, crate::map::state::WATER)
            } else {
                !self.terrain.has(n, movement::NOT_WALKABLE)
            };
            if !walkable || !self.is_explored(settler.player, n) {
                continue;
            }
            step = Some(n);
            r -= 1;
            if r < 0 {
                break;
            }
        }
        settler.walker.walk(step);
        settler.job = SettlerJob::Leaving {
            step: LeavingStep::Wander { tries },
            at: self.tick,
            stand: None,
            health: carried_health(&settler.job),
        };
        settler.timer = 0;
    }

    /// What follows a wander step (TRN-FREE-6.4 step 4).
    ///
    /// With the failure count at most [`HOME_FAILURES`] the count goes up by
    /// one and the home search runs again in the next tick. Above it, at the
    /// 52nd failure, the settler dies (TRN-CARRY-7.1).
    pub(super) fn after_wander(&self, settler: &mut Settler, tries: u8) {
        // A soldier loses 1 health instead (MIL-SOL-1.2), with no search for a
        // military building, no draw and no healing meanwhile. At 0 or below he
        // dies as the others do; else his count starts over at 0 and he searches
        // again in the next tick.
        let mut health = carried_health(&settler.job);
        let next = if tries <= HOME_FAILURES {
            tries + 1
        } else if settler.list == SettlerList::Soldiers {
            // A soldier of an older save kept no health: his rank's maximum.
            let full = || {
                self.soldier_rank(settler.profession)
                    .map(|rank| self.soldier_max_health(rank))
                    .unwrap_or(0)
            };
            let left = health.unwrap_or_else(full).saturating_sub(1);
            health = Some(left);
            if left == 0 {
                self.die_homeless(settler);
                return;
            }
            0
        } else {
            self.die_homeless(settler);
            return;
        };
        settler.job = SettlerJob::Leaving {
            step: LeavingStep::Retry { tries: next },
            at: self.tick,
            stand: None,
            health,
        };
    }

    /// TRN-CARRY-7.1: 14 ticks into his dying the doodad the config names is
    /// put on the dying settler's sample (`stand`, or his field's point) and
    /// takes the next object number, in his place in the settlers' part;
    /// nothing when the config names none or one already lies there. (The map's
    /// own doodads are not in the simulation.)
    pub(super) fn lay_skeleton(&mut self, settler: &Settler, stand: Option<Point>) {
        let Some(doodad) = self.settings.skeleton_doodad else {
            return;
        };
        let sample = stand.unwrap_or_else(|| grid::field_sample(settler.walker.at));
        // None where a doodad already stands on the sample, a skeleton or one
        // of the map's own (TRN-CARRY T69): no number is taken then.
        if self.skeletons.contains_key(&sample) || self.map_doodad_on(sample) {
            return;
        }
        // TRN-CARRY T62: it belongs to the nearest field of its sample (MAP-GRID-4.4),
        // not the truncated one.
        let field = stand.map_or(settler.walker.at, |s| {
            grid::sample_field_nearest(s, self.terrain.width, self.terrain.height)
        });
        let number = self.new_number();
        self.skeletons.insert(
            sample,
            crate::Skeleton {
                doodad,
                number,
                field,
            },
        );
    }

    /// A homeless settler gives up and dies (TRN-CARRY-7.1).
    pub(super) fn die_homeless(&self, settler: &mut Settler) {
        settler.walker.walk([]);
        settler.job = SettlerJob::Dying { stand: None };
        settler.timer = DYING_UPDATES;
    }

    /// A settler whose walk home a removed road cut chooses his way home again
    /// at once (TRN-FREE-6.4b), by the three tries of TRN-FREE-6.4.
    ///
    /// On a flag or a road he goes over the roads. Off them he walks freely,
    /// from progress 0 now, to the nearest network flag of the warehouse chosen
    /// from the field south-east, else of the nearest warehouse; on that flag,
    /// in its arrival tick, the road walk goes on (`LeavingStep::ToFlag`).
    pub(super) fn home_again_now(&mut self, settler: &mut Settler) {
        let at = settler.walker.at;
        let on_roads = self.flag_at(at).is_some() || self.road_at(at).is_some();
        if !on_roads {
            let flag = self
                .home_flag_south_east(settler)
                .or_else(|| self.home_network_flag(settler));
            if let Some(walk) = flag.and_then(|to| self.free_walk(at, to, 0)) {
                settler.walker.walk(walk);
                settler.job = SettlerJob::Leaving {
                    step: LeavingStep::ToFlag,
                    at: self.tick,
                    stand: None,
                    health: carried_health(&settler.job),
                };
                return;
            }
        }
        self.plan_home(settler);
        if matches!(settler.job, SettlerJob::Home { .. }) {
            settler.walker.held = false;
            settler.timer = 0;
        }
    }

    /// Steps into a warehouse type's building north-west of the flag a walk
    /// ended on, finished or not and whoever owns it (TRN-FREE-6.4).
    ///
    /// The step onto its field is ordered at progress 0 in the arrival tick, as
    /// the way into a warehouse is. A finished warehouse of his own is left to
    /// the home search, which takes it.
    pub(super) fn step_into_warehouse_site(&self, settler: &mut Settler) -> bool {
        let at = settler.walker.at;
        if self.flag_at(at).is_none() {
            return false;
        }
        let Some(field) = self.terrain.neighbour(at, BUILDING_DIRECTION) else {
            return false;
        };
        let Some(building) = self.building_at(field) else {
            return false;
        };
        let warehouse_type = self
            .building_types
            .get(&building.building_type)
            .is_some_and(|kind| kind.warehouse);
        if !warehouse_type || (building.owner == settler.player && !building.under_construction) {
            return false;
        }
        let target = Target {
            at: field,
            serial: building.serial,
            storage: false,
        };
        settler.walker.walk([field]);
        settler.walker.held = false;
        settler.timer = 0;
        settler.job = SettlerJob::Home { target };
        true
    }

    /// The finished warehouse of the settler's player on his field or a
    /// neighbour, his own field first (TRN-FREE-6.4).
    pub(super) fn own_warehouse_near(&self, settler: &Settler) -> Option<Point> {
        let at = settler.walker.at;
        std::iter::once(Some(at))
            .chain(self.terrain.neighbours(at))
            .flatten()
            .find(|f| {
                self.warehouses.contains_key(f)
                    && self
                        .building_at(*f)
                        .is_some_and(|b| b.owner == settler.player && !b.under_construction)
            })
    }

    /// TRN-FREE-6.4 step 2: when a flag, a building or a road lies south-east
    /// of the settler, the warehouse chosen from there as in step 1, and that
    /// warehouse's network flag nearest to the settler, within 30 fields.
    pub(super) fn home_flag_south_east(&mut self, settler: &Settler) -> Option<Point> {
        let field = self.terrain.neighbour(settler.walker.at, FLAG_DIRECTION)?;
        let something = self.flag_at(field).is_some()
            || self.road_at(field).is_some()
            || self.building_at(field).is_some();
        if !something {
            return None;
        }
        let mut probe = settler.clone();
        probe.walker = Walker::new(field);
        self.home_found(&mut probe, None);
        let SettlerJob::Home { target } = probe.job else {
            return None;
        };
        self.network_flag_near(settler, target.at)
    }
}
