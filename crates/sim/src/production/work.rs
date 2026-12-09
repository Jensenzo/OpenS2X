//! The workers' cycles: what a building's worker does next (ECO-WORK-3,
//! ECO-OUT-3, 4, ECO-FOOD).

use super::search::PlantSpot;
use super::{DepositState, Work, WorkCycle, PRODUCTIVITY_FIRST, STAT_FIRST};
use crate::float::Bits;
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{grid, movement, Building, BuildingType, PlayerId, Settler, SettlerJob, Target, World};

/// The countdown before a target check or spot search (ECO-OUT-3.2, 4.2).
pub(super) const CHECK_COUNTDOWN: u32 = 50;

/// The arrival tick and the first waiting tick, before a worker's first check
/// in a building that works inside (ECO-WORK-3.1a).
const ARRIVAL_STAND: u32 = 2;

const PRODUCTIVITY_STEP: i32 = 25;

const PRODUCTIVITY_MAX: i32 = 100;

/// ECO-OUT-3.2: "No resources found." below 0.5 (the float32 value).
pub(super) const PRODUCTIVITY_LOW: f32 = 0.5;

const STAT_STEP: f32 = 0.25;

const STAT_MAX: f32 = 1.0;

/// The fisherman retries in ticks with `(tick + n) mod 100` equal to 0
/// (ECO-FOOD-1.3).
const FISH_GRID: u64 = 100;

/// ECO-FOOD-7.3: the shipwright's counter runs from 100 to 0 (101 ticks).
const SHIP_COUNTDOWN: u32 = 100;

/// What every step of a worker reads at the start of the tick.
struct WorkTick {
    /// The field of his building.
    at: Point,
    building: Building,
    kind: BuildingType,
    /// The field of his building's flag.
    flag: Point,
    /// He stands, with no walk left.
    arrived: bool,
    timer_done: bool,
    /// The ticks he rests between two cycles.
    rest: u32,
    /// His own number (ECO-FOOD-1.3).
    number: usize,
}

impl World {
    /// The worker's next step (ECO-WORK-3, ECO-OUT-3, 4, ECO-FOOD); after
    /// timer and movement (ECO-WORK-2.2). `number` is the settler's own
    /// number (ECO-FOOD-1.3).
    pub(crate) fn work(
        &mut self,
        settler: &mut Settler,
        target: Target,
        work: Work,
        number: usize,
    ) -> Work {
        let at = target.at;
        let Some(building) = self.target_building(target).copied() else {
            return work;
        };
        let now = WorkTick {
            at,
            building,
            kind: self.building_types[&building.building_type].clone(),
            flag: self
                .terrain
                .neighbour(at, FLAG_DIRECTION)
                .expect("a building has a flag"),
            arrived: settler.walker.next.is_none() && !settler.walker.is_walking(),
            timer_done: settler.timer == 0,
            rest: self
                .goods
                .get(&settler.profession)
                .map_or(1, |g| g.rest_ticks.max(1)),
            number,
        };
        match work {
            Work::Begin
            | Work::FishRetry
            | Work::Off
            | Work::WaitInputs
            | Work::Working
            | Work::Donkey
            | Work::Take { .. }
            | Work::WaitRoom { .. }
            | Work::Rest => self.works_inside(settler, &now, work),
            Work::WaitTarget { .. }
            | Work::WaitSpot { .. }
            | Work::WaitShip { .. }
            | Work::OutNext { .. }
            | Work::Out { .. }
            | Work::ToSpot { .. }
            | Work::Approach { .. } => self.goes_to_spot(settler, &now, work),
            Work::AtShip { spot, phase } => self.works_at_ship(settler, &now, spot, phase),
            Work::AtSpot { .. } | Work::TakeWare { .. } => self.works_at_spot(settler, &now, work),
            Work::StandBack { .. }
            | Work::Return { .. }
            | Work::WaitBack { .. }
            | Work::Back { .. }
            | Work::WaitFlag
            | Work::AtFlag
            | Work::PutDown { .. }
            | Work::In
            | Work::StepIn => self.comes_back(settler, &now, work),
        }
    }

    /// In his building: waiting for his cycle to begin, working, taking the product
    /// in his hands and waiting for room for it at the flag (ECO-WORK-3).
    fn works_inside(&mut self, settler: &mut Settler, now: &WorkTick, work: Work) -> Work {
        match work {
            // ECO-WORK-3.1a: the ticks after arriving, before the first check.
            Work::Begin if now.kind.cycle.works_inside() && !now.timer_done => Work::Begin,
            Work::Begin => self.begins(settler, now),
            Work::FishRetry => {
                // ECO-FOOD-1.3: once per 100 ticks, in the ticks with `(tick +
                // n) mod 100 = 0`.
                if (self.tick + now.number as u64).is_multiple_of(FISH_GRID) {
                    self.start_fishing(now.at, now.flag)
                        .unwrap_or(Work::FishRetry)
                } else {
                    work
                }
            }
            // ECO-WORK-3.1b: switched off, he stands in a state of his own; in
            // the tick after it is on again he only returns to waiting, his
            // first check (3.1) in the next. ECO-WORK T12: a worker already in his input
            // wait stays in it, his checks failing while it is off.
            Work::Off if !now.building.production.enabled => Work::Off,
            Work::WaitInputs if !now.building.production.enabled => work,
            Work::Off => Work::Begin,
            Work::WaitInputs => {
                if self.can_produce(now.at) {
                    settler.timer = now.kind.production_ticks;
                    Work::Working
                } else {
                    work
                }
            }
            Work::Working if now.timer_done && now.kind.cycle == WorkCycle::DonkeyFarm => {
                // ECO-FOOD-6.2: no ware; the donkey is made next tick.
                self.consume_inputs(now.at);
                self.produced(now.at);
                Work::Donkey
            }
            Work::Donkey => {
                // ECO-FOOD-6.2: a settler `good_donkey` at the door (T-door-5);
                // no rest, but in this tick the breeder only goes back to
                // waiting: his first can-produce check is in the next tick
                // (ECO-FOOD T58: a cycle of 335 ticks). SIM-START-4.2: the donkey is a
                // settler made.
                let donkey = self.new_number();
                self.send_home_by_door(now.building.owner, self.roles.donkey, now.at, donkey);
                Work::WaitInputs
            }
            Work::Working if now.timer_done => {
                // ECO-WORK-3.2: the inputs are used, the product exists.
                self.consume_inputs(now.at);
                self.produced(now.at);
                // ECO-PROD-5.1: the product is decided as the taking starts.
                settler.carrying = self.take_product(now.at);
                self.product_made(settler.carrying);
                settler.timer = self.settings.drop_ticks;
                Work::Take { second: false }
            }
            Work::Take { second: false } if now.timer_done => {
                settler.timer = self.settings.pickup_ticks;
                self.take_in_hand(settler);
                Work::Take { second: true }
            }
            // ECO-PROD-5.5: no ware was made, nothing is carried out.
            Work::Take { second: true } if now.timer_done && settler.carrying.is_none() => {
                settler.timer = now.rest;
                Work::Rest
            }
            Work::Take { second: true } if now.timer_done => {
                // ECO-WORK-3.4: he stands in the two ticks after the take; with
                // room the place and the walk out come in the third.
                settler.timer = 2;
                Work::WaitRoom { score: 0 }
            }
            Work::WaitRoom { mut score } if !now.timer_done => {
                // ECO-WORK-3.4 (T-room-1, T-room-2), TRN-CARRY-4.4: the second
                // standing tick makes a whole entry check: it raises the flag's
                // bar (or, at a full flag, adds to the ware's score), and when
                // the bar already holds the ware's score (another ware's bid
                // set it) it admits the ware and he walks out.
                let good = settler.carrying.expect("a product to bring out");
                if settler.timer == 1 && self.flag_bid(now.flag, good, None, &mut score) {
                    self.hold_join(settler.number);
                    self.walk_out(settler, now.at, now.flag);
                    Work::Out { spot: None }
                } else {
                    Work::WaitRoom { score }
                }
            }
            Work::WaitRoom { mut score } => {
                // TRN-CARRY-4.3, 4.4: admitted by the entry check, a place at
                // the flag is reserved for the product (Q-177).
                let good = settler.carrying.expect("a product to bring out");
                if self.flag_bid(now.flag, good, None, &mut score) {
                    // TRN-CARRY-2.4a: admitted, the product joins the flag's
                    // list.
                    self.hold_join(settler.number);
                    self.walk_out(settler, now.at, now.flag);
                    Work::Out { spot: None }
                } else {
                    Work::WaitRoom { score }
                }
            }
            // ECO-OUT-3.10: the next cycle starts in the tick the rest is over,
            // which is already the first tick of the wait; the farmer decides
            // then too (ECO-FOOD-3.2a, ECO-OUT T20), the forester (ECO-OUT-5.2,
            // medium) and the fisherman's trip starts (ECO-FOOD-4.6).
            Work::Rest if now.timer_done => match now.kind.cycle {
                WorkCycle::Gatherer
                | WorkCycle::Hunter
                | WorkCycle::Farm
                | WorkCycle::Forester
                | WorkCycle::Fisher => self.begins(settler, now),
                _ => Work::Begin,
            },
            _ => work,
        }
    }

    /// His cycle begins, if it can.
    fn begins(&mut self, settler: &mut Settler, now: &WorkTick) -> Work {
        match now.kind.cycle {
            // ECO-FOOD-7.3: in ship mode the step starts only while production
            // is on; off, he stays in the mode check and tries again every
            // tick.
            WorkCycle::Shipyard if now.building.production.switched => {
                if now.building.production.enabled {
                    // ECO-FOOD-7.1: ship mode.
                    Work::WaitShip {
                        countdown: SHIP_COUNTDOWN,
                    }
                } else {
                    Work::Begin
                }
            }
            WorkCycle::Workshop | WorkCycle::Mine | WorkCycle::DonkeyFarm | WorkCycle::Shipyard => {
                // ECO-PROD-3.1: a cycle begins only while production is on, and
                // a mine only with an ore field.
                if !now.building.production.enabled {
                    // ECO-WORK-3.1b: switched off, a state of his own.
                    Work::Off
                } else if now.kind.cycle == WorkCycle::Mine && !self.take_ore(now.at) {
                    Work::Begin
                } else if self.can_produce(now.at) {
                    settler.timer = now.kind.production_ticks;
                    Work::Working
                } else {
                    Work::WaitInputs
                }
            }
            // ECO-OUT-3.1, 4.1, ECO-FOOD-3.1, 5.3: only while enabled.
            WorkCycle::Gatherer | WorkCycle::Hunter if !now.building.production.enabled => {
                Work::Begin
            }
            WorkCycle::Forester | WorkCycle::Farm if !now.building.production.enabled => {
                Work::Begin
            }
            WorkCycle::Gatherer | WorkCycle::Hunter => Work::WaitTarget {
                countdown: CHECK_COUNTDOWN,
            },
            WorkCycle::Forester => Work::WaitSpot {
                countdown: CHECK_COUNTDOWN,
            },
            // ECO-FOOD-3.2a: the decision in the tick the rest ends.
            WorkCycle::Farm => self.farm_decide(now.at),
            WorkCycle::Fisher => self
                .start_fishing(now.at, now.flag)
                .unwrap_or(Work::FishRetry),
            WorkCycle::None => Work::Begin,
        }
    }

    /// From the search for a place to work at to the end of the walk there.
    fn goes_to_spot(&mut self, settler: &mut Settler, now: &WorkTick, work: Work) -> Work {
        match work {
            Work::OutNext { spot } => {
                self.walk_out(settler, now.at, now.flag);
                Work::Out { spot: Some(spot) }
            }
            Work::WaitTarget { countdown } if countdown > 0 => Work::WaitTarget {
                countdown: countdown - 1,
            },
            Work::WaitTarget { .. } => self.looks_for_target(settler, now),
            Work::WaitSpot { countdown } if countdown > 0 => Work::WaitSpot {
                countdown: countdown - 1,
            },
            Work::WaitSpot { .. } => self.looks_for_plant_spot(settler, now),
            Work::WaitShip { countdown } if countdown > 0 => Work::WaitShip {
                countdown: countdown - 1,
            },
            Work::WaitShip { .. } => self.looks_for_ship(settler, now),
            Work::Out { spot } if now.arrived => match spot {
                Some(spot) => {
                    // ECO-OUT-8.1: the hunter aims at the animal's walk goal as
                    // the walk starts.
                    let spot = match now.kind.cycle {
                        WorkCycle::Hunter => self.hunted_goal(now.at, spot),
                        _ => spot,
                    };
                    self.walk_to_spot(settler, spot, now.kind.cycle)
                }
                None => Work::AtFlag,
            },
            Work::ToSpot { spot } if now.arrived => self.reaches_spot(settler, now, spot),
            Work::Approach { spot, .. }
                if now.timer_done && now.kind.cycle == WorkCycle::Hunter =>
            {
                self.hunter_at_animal(settler, now.at, spot, &now.kind)
            }
            // TRN-FREE-5.3: one tick of the approach; the steps not begun at
            // the heights now give the ticks left.
            Work::Approach {
                spot,
                walk: Some(mut walk),
            } if !now.timer_done => {
                let hunter = now.kind.cycle == WorkCycle::Hunter;
                let steps = self
                    .approach_steps(settler.walker.at, spot, hunter)
                    .unwrap_or_default();
                let speed = self.settings.settler_speed;
                walk.advance_along(&self.terrain, speed, &steps);
                settler.timer = walk.ticks_left_along(&self.terrain, speed, &steps);
                Work::Approach {
                    spot,
                    walk: Some(walk),
                }
            }
            Work::Approach { spot, .. } if now.timer_done => {
                // ECO-OUT-3.5, 4.7: the production time.
                settler.timer = now.kind.production_ticks;
                self.arm_removal(now.kind.cycle, now.kind.production_ticks, spot);
                Work::AtSpot { spot }
            }
            _ => work,
        }
    }

    /// The target search of the gatherers and the hunter: he walks out to what it
    /// found, or waits for the next one.
    fn looks_for_target(&mut self, settler: &mut Settler, now: &WorkTick) -> Work {
        let spot = match now.kind.cycle {
            // ECO-FOOD-5.3
            WorkCycle::Hunter => self
                .hunted
                .get(&now.at)
                .and_then(|&id| self.animal(id))
                .map(|a| a.at),
            // ECO-OUT-3.2, ECO-FOOD-3.2
            _ => self.targets.get(&now.at).copied(),
        };
        match spot {
            Some(spot) => {
                self.walk_out(settler, now.at, now.flag);
                Work::Out { spot: Some(spot) }
            }
            None => {
                if now.building.production.enabled
                    && f32::from_bits(now.building.productivity_bits) < PRODUCTIVITY_LOW
                {
                    self.message(now.building.owner, now.at, "No resources found.");
                }
                Work::WaitTarget {
                    countdown: CHECK_COUNTDOWN,
                }
            }
        }
    }

    /// The search for a spot to plant at (ECO-OUT-4.2 to 4.5).
    fn looks_for_plant_spot(&mut self, settler: &mut Settler, now: &WorkTick) -> Work {
        match self.plant_spot(now.at, &now.kind) {
            // ECO-OUT-4.2 to 4.5
            PlantSpot::Found(spot) => {
                self.walk_out(settler, now.at, now.flag);
                Work::Out { spot: Some(spot) }
            }
            // ECO-FOOD-3.2a: a finished search with no candidate ends the
            // sowing step in its own tick; the farmer decides again in the next
            // (Begin).
            PlantSpot::None if now.kind.cycle == WorkCycle::Farm => Work::Begin,
            // ECO-OUT-4.4: the forester starts again at 4.1 without resting,
            // after a search without a spot or one that did not finish;
            // switched off, the start is refused and he stays inside, trying it
            // every tick (no search, no draw).
            PlantSpot::Unfinished | PlantSpot::None
                if now.kind.cycle == WorkCycle::Forester && !now.building.production.enabled =>
            {
                Work::Begin
            }
            PlantSpot::Unfinished | PlantSpot::None => Work::WaitSpot {
                countdown: CHECK_COUNTDOWN,
            },
        }
    }

    /// The search for a ship to build on (ECO-FOOD-7.3).
    fn looks_for_ship(&mut self, settler: &mut Settler, now: &WorkTick) -> Work {
        // ECO-FOOD-7.3
        if self.can_produce(now.at) {
            if let Some(site) = self.ship_for(now.at, now.building.owner, now.kind.working_radius) {
                // ECO-FOOD-7.4: one plank is consumed and carried;
                // SIM-START-4.2: a ware object, after the ship.
                self.consume_inputs(now.at);
                self.new_number();
                settler.carrying = self.plank;
                self.made(self.plank, 1);
                self.walk_out(settler, now.at, now.flag);
                return Work::Out { spot: Some(site) };
            }
        }
        // ECO-FOOD T54: no ship: back to the mode check for this tick; the next step
        // starts in the next (checks 102 ticks apart).
        Work::Begin
    }

    /// His walk out is over: the last steps to the object itself, or the work at once.
    fn reaches_spot(&mut self, settler: &mut Settler, now: &WorkTick, spot: Point) -> Work {
        match now.kind.cycle {
            WorkCycle::Gatherer | WorkCycle::Forester | WorkCycle::Farm => {
                // TRN-FREE-5: on the lattice to the object, stopping short by
                // its elevation size.
                let (ticks, walk) = self.approach_walk(settler.walker.at, spot, false);
                if ticks > 0 {
                    settler.timer = ticks;
                    Work::Approach { spot, walk }
                } else {
                    settler.timer = now.kind.production_ticks;
                    self.arm_removal(now.kind.cycle, now.kind.production_ticks, spot);
                    Work::AtSpot { spot }
                }
            }
            WorkCycle::Hunter => {
                // ECO-OUT-8.1: in the tick the free walk ends, the lattice walk
                // towards the animal's point; ECO-OUT T25, T27: at its position now
                // (the start field of a step).
                let spot = self.hunted_field(now.at, spot);
                let (ticks, walk) = self.approach_walk(settler.walker.at, spot, true);
                if ticks > 0 {
                    settler.timer = ticks;
                    Work::Approach { spot, walk }
                } else {
                    self.hunter_at_animal(settler, now.at, spot, &now.kind)
                }
            }
            WorkCycle::Shipyard => {
                // ECO-FOOD-7.4: first the plank goes down, as at a flag: the
                // drop.
                settler.timer = self.settings.drop_ticks;
                Work::AtShip { spot, phase: 0 }
            }
            _ => {
                settler.timer = now.kind.production_ticks;
                Work::AtSpot { spot }
            }
        }
    }

    /// The shipwright at the ship, before his work step: the plank goes down in
    /// phase 0, the pick-up motion is phase 1, and he stands in phase 2
    /// (ECO-FOOD-7.4).
    fn works_at_ship(
        &mut self,
        settler: &mut Settler,
        now: &WorkTick,
        spot: Point,
        phase: u8,
    ) -> Work {
        match phase {
            // ECO-FOOD-7.4a: the work step starts in his last standing tick:
            // its amount fixed, the first of its 56 decrements (one a tick, to
            // the tick before the walk back).
            2 if settler.timer == 1 => {
                self.ship_step_start(now.building.owner, spot);
                Work::AtShip { spot, phase }
            }
            _ if !now.timer_done => Work::AtShip { spot, phase },
            0 => {
                // ECO-FOOD T55, T56: the drop ends (A + 4): the plank is gone; the
                // pick-up motion.
                if let Some(plank) = settler.carrying.take() {
                    self.used(plank, 1);
                }
                settler.timer = self.settings.pickup_ticks;
                Work::AtShip { spot, phase: 1 }
            }
            1 => {
                // ECO-FOOD T55: he stands from A + 8.
                settler.timer = 2;
                Work::AtShip { spot, phase: 2 }
            }
            _ => {
                // ECO-FOOD T55: the work step's 56 decrements, then the walk back: the
                // trip's stay at the ship is the construct time + 10 (the
                // measured build; the spec's A + 65 for the walk back counts
                // one tick less in our tick numbering).
                settler.timer = self.ship_rules.construct_ticks;
                self.ship_decrement(now.building.owner, spot);
                Work::AtSpot { spot }
            }
        }
    }

    /// At the place he works at, until the ware is in his hands.
    fn works_at_spot(&mut self, settler: &mut Settler, now: &WorkTick, work: Work) -> Work {
        match work {
            // ECO-FOOD-7.4a: a decrement in every tick of the step; in the last
            // (his timer at 1), the 56th, and the step ends.
            Work::AtSpot { spot } if now.kind.cycle == WorkCycle::Shipyard && !now.timer_done => {
                self.ship_decrement(now.building.owner, spot);
                if settler.timer == 1 {
                    self.ship_step_end(now.building.owner, spot);
                }
                work
            }
            Work::AtSpot { spot } if now.timer_done => self.finishes_work(settler, now, spot),
            Work::TakeWare {
                second: false,
                stand,
            } if now.timer_done => {
                settler.timer = self.settings.pickup_ticks;
                self.take_in_hand(settler);
                Work::TakeWare {
                    second: true,
                    stand,
                }
            }
            Work::TakeWare {
                second: true,
                stand,
            } if now.timer_done => {
                // ECO-OUT-3.8a (1): one check as his walk back starts.
                let score = self.ask_flag(settler, now.flag, 0);
                // ECO-OUT-3.8: his walk out had no field: a standing tick
                // first; ECO-FOOD-4.6a: the fisherman stands one tick on the
                // spot too, his walk back from the next.
                if settler.walker.at == now.flag || now.kind.cycle == WorkCycle::Fisher {
                    Work::StandBack { stand, score }
                } else {
                    self.walk_home(settler, stand, now.flag, score)
                }
            }
            _ => work,
        }
    }

    /// His work at `spot` is done.
    fn finishes_work(&mut self, settler: &mut Settler, now: &WorkTick, spot: Point) -> Work {
        match now.kind.cycle {
            WorkCycle::Forester => {
                let stand = self.approach_end(settler.walker.at, spot, false);
                // ECO-OUT-4.7b: a planting that ends with its spot raises the
                // hut's productivity as a product would.
                if self.plant(spot) {
                    self.produced(now.at);
                }
                self.walk_home(settler, stand, now.flag, 0)
            }
            WorkCycle::Farm
                if self
                    .deposits
                    .get(&spot)
                    .is_some_and(|d| d.state == DepositState::Sapling) =>
            {
                self.finishes_sowing(settler, now, spot)
            }
            WorkCycle::Hunter => {
                // ECO-FOOD-5.3: the animal is killed.
                if let Some(id) = self.hunted.remove(&now.at) {
                    self.remove_animal(id);
                }
                // TRN-FREE-5.6: home first by the fine walk back.
                let stand = self.approach_end(settler.walker.at, spot, true);
                self.takes_up_product(settler, now, stand)
            }
            WorkCycle::Fisher => {
                // ECO-FOOD-4.5: a unit from the fish field, or from the first
                // one around him; 4.6: the fish is made in every case.
                self.catch_fish(now.at, settler.walker.at);
                self.takes_up_product(settler, now, None)
            }
            WorkCycle::Shipyard => {
                // ECO-FOOD-7.4: the plank is down (AtShip), one step is worked.
                self.produced(now.at);
                self.walk_back(settler, now.flag, 0, false)
            }
            _ => {
                let stand = self.approach_end(settler.walker.at, spot, false);
                self.harvest(now.at, spot);
                self.takes_up_product(settler, now, stand)
            }
        }
    }

    /// The sowing ends and the field is sown (ECO-FOOD-3.3, 1.2).
    fn finishes_sowing(&mut self, settler: &mut Settler, now: &WorkTick, spot: Point) -> Work {
        let stand = self.approach_end(settler.walker.at, spot, false);
        // ECO-OUT-9.1: the planting step makes the field's deposit once more,
        // its lattice direction drawn (TRN-FREE-5.4): one draw, no number, the
        // field the same.
        self.rng.draw();
        self.plant(spot);
        // ECO-FOOD-1.2: the sowing does not raise the farm's productivity; the
        // harvest does. ECO-OUT-9.1, ECO-FOOD-3.2a: back to the flag, in, rest
        // (TRN-FREE-5.6: first back on the lattice).
        self.walk_home(settler, stand, now.flag, 0)
    }

    /// The product of his work outside is made and he bends for it; `stand` is where
    /// his fine walk back starts (TRN-FREE-5.6).
    fn takes_up_product(
        &mut self,
        settler: &mut Settler,
        now: &WorkTick,
        stand: Option<Point>,
    ) -> Work {
        self.produced(now.at);
        settler.carrying = now.kind.product;
        self.product_made(now.kind.product);
        settler.timer = self.settings.drop_ticks;
        Work::TakeWare {
            second: false,
            stand,
        }
    }

    /// From the place he worked at to the flag, where he puts his ware down, and
    /// into his building.
    fn comes_back(&mut self, settler: &mut Settler, now: &WorkTick, work: Work) -> Work {
        match work {
            Work::StandBack { stand, score } => self.starts_back(settler, now, stand, score),
            Work::Return { score, .. } if now.timer_done => {
                self.walk_back(settler, now.flag, score, true)
            }
            // TRN-FREE-5.3: one tick of the walk back, as the approach.
            Work::Return {
                stand,
                score,
                walk: Some(mut walk),
            } => {
                let steps = self.return_steps(stand, settler.walker.at);
                let speed = self.settings.settler_speed;
                walk.advance_along(&self.terrain, speed, &steps);
                settler.timer = walk.ticks_left_along(&self.terrain, speed, &steps);
                Work::Return {
                    stand,
                    score,
                    walk: Some(walk),
                }
            }
            Work::WaitBack { score } => self.walk_back(settler, now.flag, score, true),
            Work::Back { score } if now.arrived => self.reaches_flag(settler, now, score),
            // ECO-OUT-3.8a (3): walking, a check in every tick.
            Work::Back { score } => {
                let before = self.admitted(settler);
                let score = self.ask_flag(settler, now.flag, score);
                // ECO-OUT-3.8a (3) the view on admission (T28): held before the
                // flag and admitted now, his walk shows again at once (at
                // progress 0); the step moves from the next tick.
                if !before && self.admitted(settler) && settler.walker.held {
                    settler.walker.held = false;
                }
                Work::Back { score }
            }
            Work::WaitFlag => {
                let good = settler.carrying.expect("a product to put down");
                if self.flag_reserve_direct(now.flag, good, &mut 0) {
                    self.hold_join(settler.number);
                    Work::AtFlag
                } else {
                    work
                }
            }
            // The place at the flag is reserved (TRN-CARRY-4.3).
            Work::AtFlag => {
                settler.timer = self.settings.drop_ticks;
                Work::PutDown { second: false }
            }
            Work::PutDown { second: false } if now.timer_done => {
                let good = settler.carrying.take().expect("a ware to put down");
                self.unreserve(now.flag);
                let joined = self.drop_held_join(settler.number);
                self.new_ware_joined(good, now.flag, None, None, joined);
                settler.timer = self.settings.pickup_ticks;
                Work::PutDown { second: true }
            }
            Work::PutDown { second: true } if now.timer_done => {
                self.walk_in(settler, now.at);
                Work::In
            }
            Work::In if now.arrived => Work::StepIn,
            Work::StepIn => {
                settler.timer = now.rest;
                Work::Rest
            }
            _ => work,
        }
    }

    /// The standing tick before the walk back is over (ECO-FOOD-4.6a, ECO-OUT-3.8).
    fn starts_back(
        &mut self,
        settler: &mut Settler,
        now: &WorkTick,
        stand: Option<Point>,
        score: i64,
    ) -> Work {
        // ECO-FOOD-4.6a: one standing tick only; the walk back starts now,
        // admitted or not, and asks for his ware's place on the way
        // (ECO-OUT-3.8a (2), (3)).
        let score = self.ask_flag(settler, now.flag, score);
        // ECO-OUT-3.8a (4) (ECO-OUT T31): his walk out had no field (he stands
        // on the flag's field): refused, he does not start the walk back; he
        // stands and checks again in the next tick. Not the fisherman
        // (ECO-FOOD-4.6a).
        if now.kind.cycle != WorkCycle::Fisher
            && settler.walker.at == now.flag
            && !self.admitted(settler)
        {
            return Work::StandBack { stand, score };
        }
        // TRN-FREE-5.6 step 3: standing exactly on the point of the field his
        // sample truncates to, he walks to the flag from that field at once.
        let on_point = stand
            .map(grid::sample_field_truncating)
            .filter(|&f| stand == Some(grid::field_sample(f)) && self.terrain.contains(f));
        match on_point {
            Some(field) => {
                settler.walker = movement::Walker::new(field);
                self.walk_back(settler, now.flag, score, false)
            }
            None => self.walk_home(settler, stand, now.flag, score),
        }
    }

    /// His walk back has ended, on the flag or short of it.
    fn reaches_flag(&mut self, settler: &mut Settler, now: &WorkTick, score: i64) -> Work {
        if settler.walker.at != now.flag {
            // ECO-OUT-3.8: no route; try again.
            return self.walk_back(settler, now.flag, score, false);
        }
        if settler.carrying.is_some() && self.admitted(settler) {
            // ECO-OUT-3.8a: admitted on the way, the put-down at once.
            return Work::AtFlag;
        }
        if let Some(good) = settler.carrying {
            if self.flag_reserve_direct(now.flag, good, &mut 0) {
                self.hold_join(settler.number);
                Work::AtFlag
            } else {
                Work::WaitFlag
            }
        } else {
            self.walk_in(settler, now.at);
            Work::In
        }
    }

    /// ECO-FOOD-3.1, 3.2a: the farmer's decision: with a reserved ripe
    /// field the target step, the woodcutter's 51-tick target wait (ECO-OUT
    /// ECO-OUT T21: the harvest trip starts when it succeeds); otherwise the sowing
    /// step, which waits 50 ticks inside before its spot search.
    fn farm_decide(&self, at: Point) -> Work {
        match self.targets.get(&at) {
            Some(_) => Work::WaitTarget {
                countdown: CHECK_COUNTDOWN,
            },
            None => Work::WaitSpot {
                countdown: CHECK_COUNTDOWN,
            },
        }
    }

    /// ECO-OUT-3.8a: the entry check of TRN-CARRY-4.4 for the flag of a
    /// worker carrying a ware back (no destination) until it is admitted;
    /// admitted, its place is his (TRN-CARRY-2.4a, 4.3). The wait score
    /// after the check.
    pub(super) fn ask_flag(&mut self, settler: &Settler, flag: Point, mut score: i64) -> i64 {
        let Some(good) = settler.carrying else {
            return score;
        };
        if self.admitted(settler) || self.flag_at(flag).is_none() {
            return score;
        }
        if self.flag_bid(flag, good, None, &mut score) {
            self.hold_join(settler.number);
        }
        score
    }

    /// ECO-OUT-3.8a: the worker's ware has its place at the flag (or he
    /// carries none).
    pub(crate) fn admitted(&self, settler: &Settler) -> bool {
        settler.carrying.is_none() || self.held_joins.contains_key(&settler.number)
    }

    /// ECO-OUT-3.11: the building on `at` produced. UI-GAME-8.5e: the counter of
    /// its type's first good gets +1.
    pub(super) fn produced(&mut self, at: Point) {
        let index = self.terrain.index(at);
        let building = self.buildings[index].as_mut().expect("a building");
        let made = self
            .building_types
            .get(&building.building_type)
            .and_then(|kind| kind.product)
            .map(|good| (building.owner, good));
        building.productivity = if building.productivity < 0 {
            PRODUCTIVITY_FIRST
        } else {
            (building.productivity + PRODUCTIVITY_STEP).min(PRODUCTIVITY_MAX)
        };
        // AI-MIL T24: the float32 value, the same step in float32.
        let value = f32::from_bits(building.productivity_bits);
        let value = if value < 0.0 {
            STAT_FIRST
        } else {
            (value + STAT_STEP).min(STAT_MAX)
        };
        building.productivity_bits = value.bits();
        if let Some((owner, good)) = made {
            self.count_production(owner, good);
        }
    }

    /// A worker's product exists (ECO-WORK-3.2, ECO-OUT, ECO-FOOD): it is
    /// counted as made. Its number comes with the pick-up (`take_in_hand`).
    pub(super) fn product_made(&mut self, good: Option<u32>) {
        self.made(good, 1);
    }

    /// SIM-START-4.4 f': a produced ware takes its number in the first tick of
    /// its worker's pick-up action after the work, as he takes it in hand
    /// (plank 90520 at 3505).
    fn take_in_hand(&mut self, settler: &Settler) {
        if settler.carrying.is_some() {
            self.new_number();
        }
    }

    /// ECO-REQ-4.2: a worker of `profession` put into the finished building
    /// on `at` as one that has just arrived (a mission's settler, a restored
    /// game's worker); its id.
    pub(crate) fn seat_worker(&mut self, player: PlayerId, profession: u32, at: Point) -> usize {
        let target = self.target_of(at).expect("a building");
        let index = self.terrain.index(at);
        let b = self.buildings[index].as_mut().expect("a building");
        b.workers += 1;
        b.active = true;
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        let id = self.add_settler(Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Workers,
            walker: crate::movement::Walker::new(at),
            job: SettlerJob::Worker {
                target,
                work: Work::Begin,
            },
            timer: 0,
            carrying: None,
        });
        self.file_input_orders(at);
        id
    }

    pub(crate) fn worker_arrived(&mut self, settler: &mut Settler, target: Target) {
        settler.job = SettlerJob::Worker {
            target,
            work: Work::Begin,
        };
        // ECO-WORK-3.1a: in a building that works inside, the worker stands
        // in the arrival tick and one more; its first check comes after.
        let inside = self
            .target_building(target)
            .is_some_and(|b| self.building_types[&b.building_type].cycle.works_inside());
        if inside {
            settler.timer = ARRIVAL_STAND;
        }
        // ECO-REQ-4.2: the building files its input orders in its own update,
        // in the next tick's buildings' part.
        self.orders_due.push(target);
    }
}
