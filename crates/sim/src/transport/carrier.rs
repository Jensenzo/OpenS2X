//! The work of a road's carrier, tick by tick: looking for a ware, fetching it,
//! carrying it along the road and putting it down (TRN-CARRY-2, 3).

use super::{
    along, idle_field, CarrierTask, Entry, WareLocation, IDLE_LOOK_PERIOD, NO_WARE_PRIORITY,
    ROAD_SWAP_PERIOD, ROOM_RETRY_PERIOD,
};
use crate::grid::direction::BUILDING_DIRECTION;
use crate::grid::Point;
use crate::{PlayerId, Tick, World};

/// What a carrier's job reads as it begins, after the movement of its tick.
#[derive(Clone, Copy)]
struct JobTick {
    tick: Tick,
    /// The tick and the carrier's number: its looks and checks come when this is
    /// a multiple of their period (TRN-CARRY-2.1).
    phase: u64,
    /// This tick's movement ended its walk.
    arrived: bool,
    /// This tick's movement ended a step, and its walk stopped short there.
    came_to_stop: bool,
    /// No step is in progress.
    standing: bool,
    /// The field it last reached.
    at: Point,
    /// Its road's idle field.
    idle: Point,
    /// Its road's two end flags.
    ends: (Point, Point),
}

impl JobTick {
    /// It is on one of its road's two end flags.
    fn on_end(self) -> bool {
        self.at == self.ends.0 || self.at == self.ends.1
    }

    /// The end of its road that is not `flag`.
    fn other_end(self, flag: Point) -> Point {
        if self.ends.0 == flag {
            self.ends.1
        } else {
            self.ends.0
        }
    }
}

impl World {
    /// The ware a carrier should fetch, with its flag (TRN-CARRY-2.5).
    pub(super) fn choose_work(&self, carrier: usize) -> Option<(usize, Point)> {
        let c = &self.carriers[carrier];
        let road = self.roads[c.road].as_ref().expect("live road");
        let (first, second) = (road.path[0], *road.path.last().expect("road ends"));
        // 1. Standing on one of its flags: the best ware there.
        if c.walker.next.is_none() && (c.walker.at == first || c.walker.at == second) {
            if let Some((ware, _)) = self.best_ware(c.road, c.walker.at) {
                return Some((ware, c.walker.at));
            }
        }
        // 2. The better end; ties go to the second flag.
        let at_first = self.best_ware(c.road, first);
        let at_second = self.best_ware(c.road, second);
        let p1 = at_first.map_or(NO_WARE_PRIORITY, |(_, p)| p);
        let p2 = at_second.map_or(NO_WARE_PRIORITY, |(_, p)| p);
        if p1 == NO_WARE_PRIORITY && p2 == NO_WARE_PRIORITY {
            return None;
        }
        if p2 <= p1 {
            at_second.map(|(w, _)| (w, second))
        } else {
            at_first.map(|(w, _)| (w, first))
        }
    }

    /// A carrier cut off from its road: no road walk to its idle field can
    /// start from where it stands, so its idle step ends at once and in the
    /// same update it looks at the ware it has claimed. With one it fetches
    /// it, by a road walk to its flag that may fail the same way and is
    /// ordered again in every update; with none it goes home, although its
    /// road stands. A ware waiting at its road's flags is not looked at
    /// (TRN-FREE-6.3, TRN-FREE T56, T80).
    fn cut_off_carrier_looks(&mut self, carrier: usize, tick: Tick) {
        let claimed = self.wares.iter().enumerate().find_map(|(i, w)| match w {
            Some(w) if w.claimed_by == Some(carrier) => match w.location {
                WareLocation::Flag(flag) => Some((i, flag)),
                _ => None,
            },
            _ => None,
        });
        match claimed {
            Some((ware, flag)) => self.start_fetch(carrier, ware, flag, tick),
            None => self.cut_off_carrier_goes_home(carrier),
        }
    }

    pub(super) fn route_carrier(&mut self, carrier: usize, to: Point) {
        let road = self.carriers[carrier].road;
        let (path, owner) = {
            let r = self.roads[road].as_ref().expect("live road");
            (r.path.clone(), r.owner)
        };
        // TRN-CARRY-3.5a: off its road (after carrying along another road)
        // it goes by a road walk.
        let walker = &self.carriers[carrier].walker;
        if !path.contains(&walker.at) && !walker.next.is_some_and(|n| path.contains(&n)) {
            let at = walker.at;
            if let Some(walk) = self.road_walk_to_field(owner, road, at, to) {
                self.carriers[carrier].walker.walk(walk);
            }
            return;
        }
        let walker = &mut self.carriers[carrier].walker;
        // TRN-ROAD-4.2: given the half its step goes to while the field it
        // left is on the other, it finishes that step first.
        if let Some(next) = walker
            .next
            .filter(|n| !path.contains(&walker.at) && path.contains(n))
        {
            walker.path = along(&path, next, to).into();
            walker.pauses.clear();
            walker.road_to = None;
            walker.held = false;
            return;
        }
        let from = walker.at;
        walker.walk(along(&path, from, to));
    }

    /// TRN-CARRY-3.5a: leaving the flag `at` with its ware, the carrier carries
    /// it towards the next flag the ware holds: normally its road's far end
    /// `far`; else by a road walk there, which ends at the first flag reached,
    /// where it acts as at the end of its own road.
    fn start_carry(&mut self, carrier: usize, at: Point, far: Point) {
        let ware = self.carriers[carrier].ware.expect("a carried ware");
        let next = self.wares[ware].as_ref().and_then(|w| w.next);
        let own = self.carriers[carrier].road;
        let owner = self.roads[own].as_ref().expect("live road").owner;
        // TRN-CARRY T58: the walk's search counts his own road as 1.
        let walk = next
            .filter(|&n| n != far)
            .and_then(|n| self.road_walk_by(owner, self.own_walk(own), at, n));
        let to = match walk {
            Some(walk) => {
                let flags = &self.flags;
                let terrain = &self.terrain;
                let walker = &mut self.carriers[carrier].walker;
                walker.walk(walk);
                walker.end_at_next(|f| flags[terrain.index(f)].is_some());
                walker.destination()
            }
            None => {
                self.route_carrier(carrier, far);
                far
            }
        };
        self.carriers[carrier].task = CarrierTask::Carry {
            to,
            entry: Entry::Open { stop: false },
        };
    }

    pub(crate) fn start_fetch(&mut self, carrier: usize, ware: usize, flag: Point, tick: Tick) {
        self.wares[ware].as_mut().expect("live ware").claimed_by = Some(carrier);
        // TRN-CARRY-2.2: if the field it last reached is the ware's flag, it
        // is there at once.
        if self.carriers[carrier].walker.at == flag {
            self.carriers[carrier].walker.walk([]);
            self.carriers[carrier].task = CarrierTask::PickUp {
                ware,
                ends: tick + Tick::from(self.settings.drop_ticks),
                second: false,
            };
        } else {
            self.carriers[carrier].task = CarrierTask::Fetch { ware, flag };
            self.route_carrier(carrier, flag);
        }
    }

    /// One tick of a carrier: movement, then job logic (TRN-MOVE-2.1), in
    /// the carriers' list (ECO-REQ-0.2).
    pub(crate) fn update_carrier(&mut self, carrier: usize, tick: Tick) {
        if std::mem::take(&mut self.carriers[carrier].fresh) {
            return;
        }
        // TRN-CARRY-3.2: on its step onto the flag it carries to and refused
        // there (its exchange undone on the way, 3.7), it cancels the step in
        // the next tick: it stands on the last field before the flag, back on
        // its point, and makes no check in that tick; the checks of the 10-tick
        // grid follow. Unless that tick's movement completes the step (TRN-CARRY T51): it
        // then waits on the flag.
        if let CarrierTask::Carry {
            to,
            entry: Entry::Open { stop: true },
        } = self.carriers[carrier].task
        {
            let walker = &mut self.carriers[carrier].walker;
            if walker.next == Some(to) && !walker.completes_step() {
                walker.next = None;
                walker.path.push_front(to);
                walker.progress_bits = 0;
                walker.held = true;
                return;
            }
        }
        let walking = self.carriers[carrier].walker.is_walking();
        let stepping = self.carriers[carrier].walker.next.is_some();
        self.move_carrier(carrier);
        // TRN-CARRY-2.2: the tick its walk to the idle field ends is no look
        // tick, even on its grid: it only becomes a standing carrier there.
        if walking && self.stands_idle_on_idle_field(carrier) {
            return;
        }
        let walker = &self.carriers[carrier].walker;
        let arrived = walking && !walker.is_walking();
        // A step ended and the walk goes no further: stopped short.
        let came_to_stop = stepping && walker.next.is_none() && walker.is_walking();
        self.carrier_job(carrier, tick, arrived, came_to_stop);
    }

    /// An idle carrier standing on its road's idle field (TRN-CARRY-2.2).
    fn stands_idle_on_idle_field(&self, carrier: usize) -> bool {
        let c = &self.carriers[carrier];
        c.task == CarrierTask::Idle
            && !c.walker.is_walking()
            && self.roads[c.road]
                .as_ref()
                .is_some_and(|r| c.walker.at == idle_field(&r.path))
    }

    fn move_carrier(&mut self, carrier: usize) {
        let c = &self.carriers[carrier];
        if matches!(c.task, CarrierTask::Retired) {
            return;
        }
        // TRN-CARRY-3.2: a carrier that may not enter walks on over the road's
        // inner fields and stops on the last one before its target flag; it
        // steps onto the flag only when settled.
        let gate = match c.task {
            CarrierTask::Carry { to, entry } => Some((to, entry)),
            _ => None,
        };
        let base = self.settings.settler_speed;
        let may_enter = |field| match gate {
            Some((to, entry)) => field != to || !matches!(entry, Entry::Open { .. }),
            None => true,
        };
        if c.walker.road_to.is_none() && c.walker.stop_at_flag {
            // TRN-FREE-6.5 g: the walk ends on the first flag it reaches; the
            // step's excess is dropped.
            let (flags, terrain) = (&self.flags, &self.terrain);
            let walker = &mut self.carriers[carrier].walker;
            walker.advance_with(terrain, base, may_enter, &mut |w| {
                if flags[terrain.index(w.at)].is_some() {
                    w.path.clear();
                    w.pauses.clear();
                    w.stop_at_flag = false;
                }
            });
            return;
        }
        if c.walker.road_to.is_none() {
            let terrain = &self.terrain;
            self.carriers[carrier]
                .walker
                .advance(terrain, base, may_enter);
            return;
        }
        // TRN-FREE-6.5 g: its walk to its road searches again at every flag.
        let (own, at) = (c.road, c.walker.at);
        let owner = self.roads[own].as_ref().map(|r| r.owner);
        let mut walker = std::mem::replace(
            &mut self.carriers[carrier].walker,
            crate::movement::Walker::new(at),
        );
        walker.advance_with(&self.terrain, base, may_enter, &mut |walker| {
            if let Some(owner) = owner {
                let route = |at, to| self.road_walk_to_field(owner, own, at, to);
                self.road_walk_arrived(owner, walker, &route);
            }
        });
        self.carriers[carrier].walker = walker;
    }

    /// One tick of the carrier's job, after its movement: one function for each
    /// [`CarrierTask`].
    fn carrier_job(&mut self, carrier: usize, tick: Tick, arrived: bool, came_to_stop: bool) {
        let c = &self.carriers[carrier];
        if matches!(c.task, CarrierTask::Retired) {
            return;
        }
        let path = &self.roads[c.road].as_ref().expect("live road").path;
        let now = JobTick {
            tick,
            phase: u64::from(c.number) + tick,
            arrived,
            came_to_stop,
            standing: c.walker.next.is_none(),
            at: c.walker.at,
            idle: idle_field(path),
            ends: (path[0], *path.last().expect("road ends")),
        };
        let off_road = now.standing && !c.walker.is_walking() && !path.contains(&now.at);
        if off_road
            && c.ware.is_none()
            && matches!(c.task, CarrierTask::Idle | CarrierTask::Out { .. })
        {
            self.walk_from_off_road(carrier, now);
            return;
        }
        match self.carriers[carrier].task {
            CarrierTask::Retired => {}
            CarrierTask::Arrive { flag, stand } => self.carrier_arrives(carrier, now, flag, stand),
            CarrierTask::Deliver { flag, back } => self.carrier_delivers(carrier, now, flag, back),
            CarrierTask::Inside { flag, waits: true } => {
                self.carriers[carrier].task = CarrierTask::Inside { flag, waits: false };
            }
            CarrierTask::Inside { flag, waits: false } => self.carrier_hands_over(carrier, flag),
            CarrierTask::Out { flag } if self.carriers[carrier].ware.is_some() => {
                self.carrier_back_with_ware(carrier, now, flag)
            }
            CarrierTask::Out { .. } => {
                // Then as after putting down (TRN-CARRY-3.5).
                self.carriers[carrier].task = CarrierTask::Idle;
                if let Some((ware, flag)) = self.choose_work(carrier) {
                    self.start_fetch(carrier, ware, flag, tick);
                } else {
                    self.route_carrier(carrier, now.idle);
                }
            }
            CarrierTask::Idle => self.carrier_idles(carrier, now),
            CarrierTask::Fetch { ware, flag } => self.carrier_fetches(carrier, now, ware, flag),
            CarrierTask::PickUp { ends, .. } | CarrierTask::PutDown { ends, .. } if tick < ends => {
                // The action at the flag goes on.
            }
            CarrierTask::PickUp {
                ware,
                second: false,
                ..
            } => self.carrier_takes_ware(carrier, now, ware),
            CarrierTask::PickUp {
                ware, second: true, ..
            } => self.carrier_sets_off(carrier, now, ware),
            CarrierTask::Carry { to, entry } => self.carrier_carries(carrier, now, to, entry),
            CarrierTask::Stop { at: flag, exchange } => {
                self.carrier_stops(carrier, now, flag, exchange)
            }
            CarrierTask::PutDown {
                at: flag,
                second: false,
                exchange,
                bid,
                ..
            } => {
                self.put_ware_down(carrier, flag, exchange, bid);
                self.carriers[carrier].task = CarrierTask::PutDown {
                    at: flag,
                    ends: tick + Tick::from(self.settings.pickup_ticks),
                    second: true,
                    exchange,
                    bid,
                };
            }
            CarrierTask::PutDown {
                at: flag,
                second: true,
                ..
            } => self.carrier_turns_back(carrier, now, flag),
        }
    }

    /// On its way to its road, or just out of a building (TRN-CARRY-1.3, 1.4): at
    /// `flag` it goes on to the idle field, looking for work.
    fn carrier_arrives(&mut self, carrier: usize, now: JobTick, flag: Point, stand: bool) {
        let walker = &self.carriers[carrier].walker;
        if walker.ended_short() {
            // TRN-FREE-6.3: its idle step orders the walk to the idle field
            // again, a new road walk from where it stands, in every check.
            let to = walker.road_to.expect("a road walk");
            let own = self.carriers[carrier].road;
            let owner = self.roads[own].as_ref().map(|r| r.owner);
            let route = owner.and_then(|owner| self.road_walk_to_field(owner, own, now.at, to));
            if route.is_some() {
                self.carriers[carrier].walker.reroute(route);
            } else if !now.came_to_stop && !now.arrived {
                // TRN-FREE T76: in the first check after the walk ended no road walk
                // starts: the idle step ends and the job looks on.
                self.cut_off_carrier_looks(carrier, now.tick);
            }
        } else if now.standing && !walker.is_walking() {
            if stand {
                // ECO-WORK-3.8d, TRN-CARRY-1.3, 1.4: one tick on the flag it
                // came out to, its road's or not.
                self.carriers[carrier].task = CarrierTask::Arrive { flag, stand: false };
                // TRN-ROAD-4.2: a fetch claim kept over a split goes in the
                // arrival tick.
                for w in self.wares.iter_mut().flatten() {
                    if w.claimed_by == Some(carrier) {
                        w.claimed_by = None;
                    }
                }
            } else if now.at == flag {
                // On its road: to the idle field, looking for work on the way
                // (TRN-CARRY-2.2). T37: out of a warehouse onto one of its
                // road's two flags it looks once there first and takes a ready
                // ware at once.
                self.carriers[carrier].task = CarrierTask::Idle;
                if let Some((ware, from)) =
                    now.on_end().then(|| self.choose_work(carrier)).flatten()
                {
                    self.start_fetch(carrier, ware, from, now.tick);
                    return;
                }
                self.route_carrier(carrier, now.idle);
            } else if let Some((ware, from)) = self
                .roads
                .get(self.carriers[carrier].road)
                .and_then(Option::as_ref)
                .is_some_and(|r| r.path.contains(&now.at))
                .then(|| self.choose_work(carrier))
                .flatten()
            {
                // TRN-CARRY-2.2 (T72): standing off the idle field on a field
                // of his road, he looks for work there first.
                self.carriers[carrier].task = CarrierTask::Idle;
                self.start_fetch(carrier, ware, from, now.tick);
            } else if let Some(walk) = self.walk_to_idle_field(carrier, now.at) {
                // TRN-CARRY T24: over the roads to its road and on to the idle field as
                // one walk (the excess carries on at its road's flag), ordered
                // here at progress 0.
                self.carriers[carrier].walker.walk(walk);
                self.carriers[carrier].walker.road_to = Some(now.idle);
                self.carriers[carrier].task = CarrierTask::Arrive {
                    flag: now.idle,
                    stand: false,
                };
            } else {
                self.cut_off_carrier_looks(carrier, now.tick);
            }
        }
    }

    /// Walking into the building at `flag` with its ware, or (`back`) out again
    /// (TRN-CARRY-3.3).
    fn carrier_delivers(&mut self, carrier: usize, now: JobTick, flag: Point, back: bool) {
        let walker = &self.carriers[carrier].walker;
        if !now.standing || walker.is_walking() {
            return;
        }
        if !back {
            // TRN-CARRY-3.3a: the tick the walk in ends is spent standing, and
            // the next too but in a building with a door offset (on its door
            // field; TRN-CARRY T27). TRN-CARRY-3.3: with the building gone meanwhile the
            // next tick is the hand-over tick, the walk out ordered in it: one
            // standing tick.
            let door = self
                .terrain
                .neighbour(flag, BUILDING_DIRECTION)
                .is_some_and(|b| self.door_field(b) != b);
            let gone = !self.carriers[carrier]
                .ware
                .and_then(|w| self.wares[w].as_ref())
                .and_then(|w| w.target)
                .is_some_and(|t| self.target_building(t).is_some());
            self.carriers[carrier].task = CarrierTask::Inside {
                flag,
                waits: !door && !gone,
            };
        } else if self.carriers[carrier].ware.is_some() {
            // TRN-CARRY T60: back with the ware the removed building did not take (its
            // place taken now, as a granted one). TRN-CARRY-3.3a: he stands in
            // A as after any delivery; from A + 1 he puts it down as at the end
            // of a carrying walk (`Out` with a ware in hand, then `Stop`).
            *self.flag_reserved.entry(flag).or_default() += 1;
            let key = self.take_join();
            if let Some(ware) = self.carriers[carrier].ware {
                self.wares[ware].as_mut().expect("live ware").joined = key;
            }
            self.carriers[carrier].task = CarrierTask::Out { flag };
        } else {
            // ECO-WORK-3.8d: back on the flag it stands this tick.
            self.carriers[carrier].task = CarrierTask::Out { flag };
        }
    }

    /// The building receives the ware and the walk out to the flag starts at
    /// progress 0, from a door field over the building's field (TRN-CARRY-3.3, 3.3a).
    fn carrier_hands_over(&mut self, carrier: usize, flag: Point) {
        let ware = self.carriers[carrier].ware.expect("a carried ware");
        let road = self.carriers[carrier].road;
        if let Some(r) = self.roads[road].as_mut() {
            r.traffic.transport_count += 1;
        }
        let target = self.wares[ware].as_ref().and_then(|w| w.target);
        if target.is_some_and(|t| self.target_building(t).is_some()) {
            self.carriers[carrier].ware = None;
            let w = self.wares[ware].take().expect("live ware");
            self.hand_over(target.expect("a target"), w.good, w.order);
        } else if let Some(w) = self.wares[ware].as_mut() {
            // TRN-CARRY T60: the building went while he walked in: the hand-over finds no
            // order, nothing is delivered and the ware stays in his hands,
            // bound for nothing; he brings it back out and puts it down at the
            // flag.
            w.target = None;
            w.order = None;
            w.destination = None;
        }
        self.carriers[carrier].task = CarrierTask::Deliver { flag, back: true };
        let building = self
            .terrain
            .neighbour(flag, BUILDING_DIRECTION)
            .unwrap_or(flag);
        let walker = &mut self.carriers[carrier].walker;
        if walker.at == building {
            walker.walk([flag]);
        } else {
            // ECO-WORK-3.8b: the door step is a walk of its own.
            walker.walk([building, flag]);
            walker.pauses = vec![building];
        }
    }

    /// Back on the flag with the ware a removed building did not take: it puts the
    /// ware down there (TRN-CARRY-3.3a).
    fn carrier_back_with_ware(&mut self, carrier: usize, now: JobTick, flag: Point) {
        // TRN-CARRY-3.3a: with a ware ready for the way back at the flag (one
        // he claimed, else the best one there, 3.7) he makes no bid: the
        // drop-time action runs from this tick, A + 1, taking the exchange ware
        // in the same two actions; his walk back starts in A + 9.
        let road = self.carriers[carrier].road;
        let claimed = self.flag_wares.get(&flag).and_then(|list| {
            list.iter()
                .copied()
                .find(|&w| self.claimed_at(w, carrier, flag))
        });
        let exchange = claimed.or_else(|| {
            let (other, _) = self.best_ware(road, flag)?;
            self.wares[other].as_mut()?.claimed_by = Some(carrier);
            Some(other)
        });
        self.carriers[carrier].task = match exchange {
            Some(x) => CarrierTask::PutDown {
                at: flag,
                ends: now.tick + Tick::from(self.settings.drop_ticks),
                second: false,
                exchange: Some(x),
                bid: false,
            },
            // TRN-CARRY-3.3a: the ware a building did not take, from A + 1 put
            // down as at the end of a carrying walk: it stands this tick (the
            // bid), the drop-time action from the next.
            None => CarrierTask::Stop {
                at: flag,
                exchange: None,
            },
        };
    }

    /// Without work: it looks for a ware on its idle field, and off it once before
    /// it walks there (TRN-CARRY-2.1, 2.2).
    fn carrier_idles(&mut self, carrier: usize, now: JobTick) {
        // TRN-CARRY-2.2: during its walk to the idle field it does not look for
        // work.
        if self.carriers[carrier].walker.is_walking() {
            return;
        }
        let on_idle_field = now.standing && now.at == now.idle;
        // TRN-CARRY-2.1 on the idle field; off it, once, then the walk to the
        // idle field.
        let look = !on_idle_field || now.phase.is_multiple_of(IDLE_LOOK_PERIOD);
        if look {
            if let Some((ware, flag)) = self.choose_work(carrier) {
                self.start_fetch(carrier, ware, flag, now.tick);
                return;
            }
        }
        if !on_idle_field {
            self.route_carrier(carrier, now.idle);
        }
    }

    /// On its way to the ware it claimed at `flag` (TRN-CARRY-2.2).
    fn carrier_fetches(&mut self, carrier: usize, now: JobTick, ware: usize, flag: Point) {
        if now.standing && now.at == flag && !self.carriers[carrier].walker.is_walking() {
            // ECO-REQ-5.3e: a ware redirected while it was fetched lost this
            // carrier's claim: finding no ware claimed by it at the flag, the
            // carrier stands in the arrival tick and chooses work again in the
            // next.
            let mine = self.wares[ware].as_ref().is_some_and(|w| {
                w.claimed_by == Some(carrier) && w.location == WareLocation::Flag(flag)
            });
            if !mine {
                self.carriers[carrier].task = CarrierTask::Idle;
                return;
            }
            self.carriers[carrier].task = CarrierTask::PickUp {
                ware,
                ends: now.tick + Tick::from(self.settings.drop_ticks),
                second: false,
            };
        } else if now.standing && !self.carriers[carrier].walker.is_walking() {
            let on_road = self
                .roads
                .get(self.carriers[carrier].road)
                .and_then(Option::as_ref)
                .is_some_and(|r| r.path.contains(&now.at));
            if !on_road {
                // TRN-FREE-6.3 carrier (T56): cut off from his road, the walk
                // to the ware is ordered again in every update.
                self.route_carrier(carrier, flag);
                return;
            }
            // TRN-ROAD-4.2 (T38): his walk ended short of the ware's flag (on
            // a split's new flag): his claim ends in the arrival tick. From
            // the next he looks for work as any carrier off his idle field
            // (TRN-CARRY-2.2), with the next flags the wares hold then.
            if let Some(w) = self.wares[ware].as_mut() {
                if w.claimed_by == Some(carrier) {
                    w.claimed_by = None;
                }
            }
            self.carriers[carrier].task = CarrierTask::Idle;
        }
    }

    /// The first of its two actions at the flag ends: the ware is in its hands
    /// (TRN-CARRY-3.1).
    fn carrier_takes_ware(&mut self, carrier: usize, now: JobTick, ware: usize) {
        // ECO-REQ-5.3e: he takes the ware only while it is still linked to
        // him; a claim released by the matching's redirect leaves him
        // without it, and he plays the pick-up half all the same.
        let mine = self.wares[ware].as_ref().is_some_and(|w| {
            w.claimed_by == Some(carrier) && w.location == WareLocation::Flag(now.at)
        });
        if !mine {
            self.carriers[carrier].task = CarrierTask::PickUp {
                ware,
                ends: now.tick + Tick::from(self.settings.pickup_ticks),
                second: true,
            };
            return;
        }
        // TRN-CARRY-3.1: the ware leaves the flag when the drop action ends
        // and is held by the carrier.
        if let Some(list) = self.flag_wares.get_mut(&now.at) {
            list.retain(|&w| w != ware);
        }
        self.ware_left(now.at);
        let w = self.wares[ware].as_mut().expect("live ware");
        w.location = WareLocation::Carried(carrier);
        w.wait_score = 0;
        self.carriers[carrier].ware = Some(ware);
        self.carriers[carrier].task = CarrierTask::PickUp {
            ware,
            ends: now.tick + Tick::from(self.settings.pickup_ticks),
            second: true,
        };
    }

    /// The second action ends: it carries the ware to the other end of its road
    /// (TRN-CARRY-3.2).
    fn carrier_sets_off(&mut self, carrier: usize, now: JobTick, ware: usize) {
        if self.carriers[carrier].ware != Some(ware) {
            // ECO-REQ-5.3e: without a ware he goes on as a carrier without one
            // (TRN-CARRY-2.2).
            self.carriers[carrier].task = CarrierTask::Idle;
            return;
        }
        // TRN-CARRY-3.2: the first entry check comes in the tick after the walk
        // is ordered.
        self.start_carry(carrier, now.at, now.other_end(now.at));
    }

    /// Carrying its ware along the road to the flag `to`.
    fn carrier_carries(&mut self, carrier: usize, now: JobTick, to: Point, entry: Entry) {
        let arrived = now.standing && now.at == to && !self.carriers[carrier].walker.is_walking();
        if arrived {
            // TRN-ROAD T39b: the exchange ware kept over a split is free in
            // the tick he arrives at the new flag.
            if let Some(other) = self.carriers[carrier].split_claim.take() {
                if let Some(w) = self.wares[other].as_mut() {
                    if w.claimed_by == Some(carrier) {
                        w.claimed_by = None;
                    }
                }
            }
            self.carrier_at_far_flag(carrier, now, to, entry);
            return;
        }
        let entry = self.entry_on_the_way(carrier, to, entry);
        if matches!(entry, Entry::Open { .. }) {
            self.carrier_asks_for_entry(carrier, now, to);
        }
    }

    /// Whether the entry granted on the way still holds; if not, it is open again
    /// and asked for as before.
    ///
    /// An exchange ware whose claim went on the way (ECO-REQ-5.3e) undoes the
    /// exchange at once (TRN-CARRY-3.7). A building's entry holds only while the
    /// building takes the ware, tested in every tick (TRN-CARRY-3.3).
    fn entry_on_the_way(&mut self, carrier: usize, to: Point, entry: Entry) -> Entry {
        let holds = match entry {
            Entry::Exchange(other) => self.claimed_at(other, carrier, to),
            Entry::Building => self.carriers[carrier]
                .ware
                .is_none_or(|w| self.delivers_here(w, to).is_some()),
            Entry::Open { .. } | Entry::Reserved => true,
        };
        if holds {
            return entry;
        }
        let open = Entry::Open { stop: false };
        self.carriers[carrier].task = CarrierTask::Carry { to, entry: open };
        open
    }

    /// Standing on the flag it carries to, with the entry it has there.
    fn carrier_at_far_flag(&mut self, carrier: usize, now: JobTick, to: Point, entry: Entry) {
        match entry {
            Entry::Open { stop: true } => {
                // TRN-CARRY-3.2: refused on its step onto the flag, which the
                // movement then completed: it waits on the flag like one
                // waiting before it, with no check in the tick it came, then
                // checks on the 10-tick grid and road swaps on the 200-tick
                // grid; admitted, the next tick is its arrival tick (3.3a).
                if !now.arrived && now.phase.is_multiple_of(ROOM_RETRY_PERIOD) {
                    let settled = self.entry_check(carrier, to);
                    if !settled && now.phase.is_multiple_of(ROAD_SWAP_PERIOD) {
                        self.road_swap(carrier, to);
                    }
                }
            }
            Entry::Open { stop: false } => {
                // No answer yet at the flag (an exchange that fell through):
                // from the tick after the arrival, every tick (TRN-CARRY-3.7).
                if !now.arrived {
                    self.check_on_flag(carrier, now, to);
                }
            }
            Entry::Building => {
                let ware = self.carriers[carrier].ware.expect("a carried ware");
                if let Some(building) = self.delivers_here(ware, to) {
                    self.carriers[carrier].task = CarrierTask::Deliver {
                        flag: to,
                        back: false,
                    };
                    // TRN-CARRY-3.3a: into a building with a door offset, sites
                    // included, on to its door field.
                    let door = self.door_field(building);
                    if door != building {
                        // ECO-WORK-3.8b: the door step is a walk of its own.
                        let walker = &mut self.carriers[carrier].walker;
                        walker.walk([building, door]);
                        walker.pauses = vec![building];
                    } else {
                        self.carriers[carrier].walker.walk([building]);
                    }
                } else {
                    self.carriers[carrier].task = CarrierTask::Carry {
                        to,
                        entry: Entry::Open { stop: false },
                    };
                }
            }
            Entry::Exchange(other) => {
                let here = self.wares[other].as_ref().is_some_and(|w| {
                    w.location == WareLocation::Flag(to) && w.claimed_by == Some(carrier)
                });
                if here {
                    // TRN-CARRY-3.3a: it stands in the arrival tick.
                    self.carriers[carrier].task = CarrierTask::Stop {
                        at: to,
                        exchange: Some(other),
                    };
                } else {
                    // TRN-CARRY-3.7: the exchange is cancelled.
                    self.carriers[carrier].task = CarrierTask::Carry {
                        to,
                        entry: Entry::Open { stop: false },
                    };
                }
            }
            Entry::Reserved => {
                // TRN-CARRY-3.3a: it stands in the arrival tick.
                self.carriers[carrier].task = CarrierTask::Stop {
                    at: to,
                    exchange: None,
                };
            }
        }
    }

    /// On its way to the flag `to` without an entry there: it checks in every
    /// tick while it walks. Stopped short, it checks only in the ticks of the
    /// 10-tick grid and tries a road swap in those of the 200-tick grid
    /// (TRN-CARRY-3.2), but not in the tick it came to a stop, even on the grid
    /// (TRN-CARRY T56).
    fn carrier_asks_for_entry(&mut self, carrier: usize, now: JobTick, to: Point) {
        let stopped = now.standing && self.carriers[carrier].walker.is_walking();
        let on_grid = now.phase.is_multiple_of(ROOM_RETRY_PERIOD);
        if !stopped || (on_grid && !now.came_to_stop) {
            let settled = self.entry_check(carrier, to);
            if stopped && settled {
                // TRN-CARRY-3.2a: admitted, its walk is ordered again in this
                // tick (its first step advances in the next).
                self.carriers[carrier].walker.held = false;
            }
            if stopped && !settled && now.phase.is_multiple_of(ROAD_SWAP_PERIOD) {
                self.road_swap(carrier, to);
            }
        }
    }

    /// The tick after its arrival at `flag`: it looks for a ware to take back and
    /// begins to put its own down (TRN-CARRY-3.3a, 3.7).
    fn carrier_stops(
        &mut self,
        carrier: usize,
        now: JobTick,
        flag: Point,
        exchange: Option<usize>,
    ) {
        // TRN-CARRY-3.7: with its place reserved it looks again as its put-down
        // begins: a ware ready for the way back is claimed now and taken in the
        // same two actions.
        let bid = exchange.is_none();
        // TRN-CARRY T57: an exchange ware whose claim went in the arrival tick counts as
        // none: it looks again the same way.
        let exchange = exchange.filter(|&x| self.claimed_at(x, carrier, flag));
        let road = self.carriers[carrier].road;
        let exchange = exchange.or_else(|| {
            let (other, _) = self.best_ware(road, flag)?;
            self.wares[other].as_mut()?.claimed_by = Some(carrier);
            Some(other)
        });
        if exchange.is_none() && !bid {
            // None ready either: the put-down begins with the whole entry
            // check, made now and in every tick until it says yes (3.7).
            self.check_on_flag(carrier, now, flag);
            return;
        }
        self.carriers[carrier].task = {
            // TRN-CARRY-3.3a: the drop-time action from the tick after the
            // arrival.
            CarrierTask::PutDown {
                at: flag,
                ends: now.tick + Tick::from(self.settings.drop_ticks),
                second: false,
                exchange,
                bid,
            }
        };
    }

    /// TRN-CARRY-3.7, 3.3a: a carrier standing on the flag `flag` with neither
    /// a place kept nor an exchange ware makes the entry check of 3.2 in every
    /// tick; a no keeps it asking in the next tick (the 10-tick grid is only
    /// for one refused while walking), a yes starts the put-down's two actions
    /// in this tick.
    fn check_on_flag(&mut self, carrier: usize, now: JobTick, flag: Point) {
        if !self.entry_check(carrier, flag) {
            self.carriers[carrier].task = CarrierTask::Carry {
                to: flag,
                entry: Entry::Open { stop: false },
            };
            return;
        }
        let (exchange, bid) = match self.carriers[carrier].task {
            CarrierTask::Carry {
                entry: Entry::Exchange(x),
                ..
            } => (Some(x), false),
            CarrierTask::Carry {
                entry: Entry::Reserved,
                ..
            } => (None, true),
            // Into the building at the flag: as on arriving with that entry.
            _ => return,
        };
        self.carriers[carrier].task = CarrierTask::PutDown {
            at: flag,
            ends: now.tick + Tick::from(self.settings.drop_ticks),
            second: false,
            exchange,
            bid,
        };
    }

    /// Both actions of the put-down are over: back with an exchange ware, or
    /// standing once more without one (TRN-CARRY-3.4, 3.5).
    fn carrier_turns_back(&mut self, carrier: usize, now: JobTick, flag: Point) {
        // TRN-CARRY-3.4: the put-down counts on the road now that both its
        // actions are over, after the roads' update of this tick (in the next
        // period if this tick ended one, TRN-CARRY-6.1).
        let road = self.carriers[carrier].road;
        if let Some(r) = self.roads[road].as_mut() {
            r.traffic.transport_count += 1;
        }
        // TRN-CARRY-3.5: an exchange ware goes back at once; else take a ware
        // for the way back, or go to the idle field. ECO-REQ-5.3e: an exchange
        // ware redirected during the put-down was not taken: he goes on as
        // without one.
        if self.carriers[carrier].ware.is_some() {
            // TRN-CARRY-3.2: the first check in the next tick.
            self.start_carry(carrier, flag, now.other_end(flag));
            return;
        }
        // TRN-CARRY-3.3a: without one it stands once more, then acts
        // (`CarrierTask::Out`).
        self.carriers[carrier].task = CarrierTask::Out { flag };
    }

    /// A carrier standing off its road with nothing to carry walks to its idle
    /// field, as on its way to its road: it was given the half of a split road
    /// that it was not on, while it was in a building (TRN-FREE-6.3,
    /// TRN-ROAD-4.2).
    fn walk_from_off_road(&mut self, carrier: usize, now: JobTick) {
        self.carriers[carrier].task = CarrierTask::Arrive {
            flag: now.idle,
            stand: false,
        };
        if let Some(walk) = self.walk_to_idle_field(carrier, now.at) {
            let walker = &mut self.carriers[carrier].walker;
            walker.walk(walk);
            walker.road_to = Some(now.idle);
        } else {
            self.cut_off_carrier_looks(carrier, now.tick);
        }
    }

    /// TRN-CARRY-3.2: the entry check of the carrier for the flag `to`, in
    /// its order: the building, a ware to exchange, a full flag, the bid.
    /// Records the outcome in the carrier's task; true when settled.
    pub(super) fn entry_check(&mut self, carrier: usize, to: Point) -> bool {
        let ware = self.carriers[carrier].ware.expect("a carried ware");
        let road = self.carriers[carrier].road;
        // 1. into the building at the flag.
        let entry = if self.delivers_here(ware, to).is_some() {
            Some(Entry::Building)
        } else if let Some((other, _)) = self.best_ware(road, to) {
            // 2. a ware ready for the way back: claimed, entry regardless of room.
            self.wares[other].as_mut().expect("live ware").claimed_by = Some(carrier);
            Some(Entry::Exchange(other))
        } else {
            // 3., 4.
            let w = self.wares[ware].as_ref().expect("live ware");
            let (good, mut score, destination) = (w.good, w.wait_score, w.destination.is_some());
            // TRN-CARRY-5.4: the flag after `to`, from the ware's memory, asked
            // only by the last-place test (the ware would take `to`'s last
            // place); at a full flag or with more places free it asks and
            // stores nothing.
            let limit = self.settings.flag_package_limit as usize;
            let next = if self.flag_load(to) + 1 == limit {
                self.next_flag_after(ware, to)
            } else {
                None
            };
            let admitted = self.flag_bid_next(to, good, (destination, next), &mut score);
            self.wares[ware].as_mut().expect("live ware").wait_score = score;
            // TRN-CARRY-2.4a: admitted, it joins the flag's list now.
            if admitted {
                let key = self.take_join();
                self.wares[ware].as_mut().expect("live ware").joined = key;
            }
            admitted.then_some(Entry::Reserved)
        };
        let Some(entry) = entry else {
            self.carriers[carrier].task = CarrierTask::Carry {
                to,
                entry: Entry::Open { stop: true },
            };
            return false;
        };
        self.carriers[carrier].task = CarrierTask::Carry { to, entry };
        true
    }

    /// A carry walk to the flag `to` started again from where the carrier
    /// stands, with the road it now holds at cost 1 (TRN-FREE-6.1): from a
    /// flag, or from a road's field by TRN-FREE T43 (TRN-CARRY-3.5a, 3.6a).
    pub(crate) fn carry_walk_again(
        &self,
        carrier: usize,
        player: PlayerId,
        to: Point,
    ) -> Option<Vec<Point>> {
        let c = &self.carriers[carrier];
        let search = self.own_walk(c.road);
        let at = c.walker.at;
        if self.flag_at(at).is_some() {
            return self.road_walk_by(player, search, at, to);
        }
        let path = &self.road_at(at)?.path;
        self.road_walk_from_road_field_by(player, search, at, path, to)
    }

    /// TRN-CARRY-3.3, 3.7: the ware lies at the flag, its reserved place
    /// used; with `exchange` the carrier takes that ware off the flag in
    /// the same moment. A debug ware put down at its destination flag (no
    /// building) is delivered and leaves the world (Q-103). One put down at its
    /// building's flag keeps its destination (the storage run or the matching
    /// takes it from there, ECO-REQ-5.7). It counts on the road when the
    /// put-down is over (TRN-CARRY-3.4).
    pub(super) fn put_ware_down(
        &mut self,
        carrier: usize,
        flag: Point,
        exchange: Option<usize>,
        bid: bool,
    ) {
        let ware = self.carriers[carrier].ware.take().expect("a carried ware");
        // ECO-REQ-5.3e: the pick-up half takes the exchange ware only while it
        // is still claimed by him and lies at the flag.
        let take = exchange.filter(|&other| self.claimed_at(other, carrier, flag));
        // TRN-CARRY-4.3: a reserved place is used now, the exchange claimed at
        // the put-down's start too. One cleared into a building before his
        // road was split had none, and his ware joins the flag's list now
        // (TRN-ROAD-4.2, T39a).
        let placeless = self.carriers[carrier].placeless;
        if (exchange.is_none() || bid) && !placeless {
            self.unreserve(flag);
        }
        match exchange {
            None => {}
            Some(_) if take.is_none() => {}
            Some(other) => {
                if let Some(list) = self.flag_wares.get_mut(&flag) {
                    list.retain(|&w| w != other);
                }
                self.ware_left(flag);
                let x = self.wares[other].as_mut().expect("live ware");
                x.location = WareLocation::Carried(carrier);
                x.wait_score = 0;
            }
        }
        // TRN-CARRY-3.7: in an exchange the carrier holds the other ware only
        // after the put-down ware's next flag is computed, so in that search
        // his road counts him as free (L, not 3L).
        let w = self.wares[ware].as_mut().expect("live ware");
        w.wait_score = 0;
        // TRN-CARRY T59: put down at the flag of the building it is bound for (that
        // building no longer taking it), it keeps that destination, with
        // no next flag (ECO-REQ-5.7 a, c).
        if w.destination == Some(flag) && w.target.is_none() {
            // A ware sent to a bare flag (`DropWare`) ends there.
            let good = w.good;
            self.wares[ware] = None;
            self.used(good, 1);
            self.carriers[carrier].ware = take;
            return;
        }
        w.location = WareLocation::Flag(flag);
        w.claimed_by = None;
        // TRN-CARRY-2.4a: an exchange ware entered without a bid and joins
        // the list now; an admitted one joined when its place was granted.
        if (exchange.is_some() && !bid) || placeless {
            let key = self.take_join();
            self.wares[ware].as_mut().expect("live ware").joined = key;
        }
        // ECO-REQ-5.4a: put down without a destination, it is appended to
        // its free-ware list unless it is on it.
        if self.wares[ware]
            .as_ref()
            .is_some_and(|w| w.destination.is_none())
        {
            self.join_free_list(ware);
        }
        self.lay_at_flag(flag, ware);
        // TRN-CARRY-5.4, TRN-ROAD-6.6: arriving at the flag, its next flag
        // is computed over the ware networks.
        self.route_ware(ware);
        self.carriers[carrier].ware = take;
    }
}
