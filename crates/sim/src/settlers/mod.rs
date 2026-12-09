//! Settlers other than road carriers: on their way from a warehouse to a
//! site or building, at work in a building, and on their way home
//! (`specs/ECO-requests-dispatch.md` ECO-REQ-3.6, `specs/TRN-carriers-transport.md`
//! TRN-CARRY-1.4, 7.1).
//!
//! This file holds the types of the game state and the settlers' part of a tick.
//! What a settler does in it is in the files beside it:
//!
//! - `jobs`: each job's step after the movement
//! - `home`: the way home and the death of a homeless settler
//! - `evict`: the people of a removed building or site
//! - `helper`: a warehouse's helper carrying a ware out
//! - `released`: the carrier of a removed road

#![warn(missing_docs)]

use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::map::state;
use crate::movement::{self, Walker};
use crate::{PlayerId, Target, World};

mod evict;
mod helper;
mod home;
mod jobs;
mod released;
pub(crate) use released::RELEASED_STAND_TICKS;

/// TRN-CARRY-7.1: a settler that cannot reach a warehouse dies after this
/// many ticks (the settler dying time).
const DYING_TICKS: u32 = 28;
/// TRN-CARRY-7.1, MIL-ATK-6.6: a dying settler's timer: the dying's ticks and
/// one more update, then he is removed (present in the ticks t .. t + 28 of a
/// dying from t).
pub(crate) const DYING_UPDATES: u32 = DYING_TICKS + 1;
/// TRN-FREE T47 (TRN-FREE-6.4b): the start tick of a removed site's builder's
/// leaving step while the approach's back leg he walks on has not arrived: the
/// step waits for its timer's end, the arrival tick, and counts from it.
const BACK_LEG_HOLD: u64 = u64::MAX;
/// TRN-FREE T65 (TRN-FREE-6.4b): as [`BACK_LEG_HOLD`] for a back leg that ends
/// in T itself, the tick he is sent home in: he counts as a settler standing
/// when sent home, so the step counts from the tick after the arrival.
const BACK_LEG_HOLD_STANDING: u64 = u64::MAX - 1;
/// TRN-FREE T82 (TRN-FREE-6.4b): the start tick of a removed site's builder's
/// leaving step while the approach's out leg ends in T itself, the tick he is
/// sent home in: he stands on the far point in T, and the walk back starts at
/// progress 0 in T + 1.
const OUT_LEG_ENDS_IN_T: u64 = u64::MAX - 2;
/// TRN-FREE-6.4 step 4: the failure count above which a homeless settler
/// gives up at the end of its wander step (52 searches and 52 steps).
pub(crate) const HOME_FAILURES: u8 = 50;

/// What a settler is doing.
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettlerJob {
    /// Walking to a construction site as its builder or leveller.
    ToSite {
        /// The site.
        target: Target,
        /// Whether he is its builder; else its leveller.
        builder: bool,
    },
    /// Walking to a finished building as its worker.
    ToBuilding {
        /// The building.
        target: Target,
    },
    /// The worker of its building, in its work cycle.
    Worker {
        /// His building.
        target: Target,
        /// His step in the cycle.
        work: crate::Work,
    },
    /// Walking home to the warehouse `target` (TRN-CARRY-7.1).
    Home {
        /// The warehouse he goes to.
        target: Target,
    },
    /// Walking to its military building, linked to it from the start
    /// (MIL-SOL-4.7).
    ToMilitary {
        /// The military building.
        target: Target,
        /// His health.
        health: u32,
        /// He has just taken the building or joined it and walks in from its
        /// flag as a soldier returning to his building, so he counts in the
        /// taking condition; one sent to it is only on his way in
        /// (MIL-CON-1.1).
        returning: bool,
    },
    /// MIL-SOL-2.4: inside the building on its door field; heals
    /// (MIL-SOL-1.2).
    Garrison {
        /// The building he is in.
        target: Target,
        /// His health.
        health: u32,
        /// His healing counter (MIL-SOL-1.2).
        heal: u32,
    },
    /// MIL-ATK-2.3: sent out to attack; unlinked from its home building.
    Attack {
        /// The building he was sent from.
        home: Target,
        /// His health.
        health: u32,
        /// How far his attack has got.
        step: crate::combat::AttackStep,
    },
    /// MIL-ATK-3, 5: a soldier of `home` sent out against an attacker; it
    /// stays linked to `home`.
    Defend {
        /// The building he belongs to.
        home: Target,
        /// His health.
        health: u32,
        /// How far his defence has got.
        step: crate::combat::DefendStep,
        /// The attacker (settler id) it fights.
        opponent: Option<usize>,
        /// MIL-ATK-3: sent before the attackers left (an interceptor).
        intercept: bool,
        /// MIL-ATK-3.4: the building an interceptor defends (the attack's
        /// target); he waits outside while it has attackers. None for a
        /// defender of the target (and an older game's interceptor).
        defends: Option<Target>,
        /// MIL-ATK-4.3: an interceptor's meeting field (MIL-ATK-3.3), kept by
        /// his record after he has left it or been paired with another
        /// attacker; it counts as taken in every other attacker's free test.
        /// None for a defender of the target (and an older game's interceptor).
        meeting: Option<Point>,
        /// MIL-ATK-3.2, 5.1: when an interceptor was sent, in the order
        /// interceptors are sent (larger is later; 0 for a defender of the
        /// target and an older game's interceptor, then the settler order
        /// decides).
        sent: u64,
    },
    /// A geologist or scout sent to the flag `flag`, with the spots he still
    /// has to visit (ECO-SPC-2).
    Specialist {
        /// The flag he was sent to.
        flag: Point,
        /// How many spots he still visits.
        spots_left: u8,
        /// What he is doing there.
        step: crate::SpecialistStep,
    },
    /// ECO-REQ-5.3 (b), 5.3c: a warehouse's helper carrying one ware out to
    /// the warehouse's flag, for an order or taken out without one
    /// (ECO-DIST-1.7d), then back in.
    CarryOut {
        /// The warehouse he works in.
        warehouse: Target,
        /// Where the ware goes and for whom; none for a ware taken out.
        destination: Option<Point>,
        /// The building the ware is for.
        target: Option<Target>,
        /// The order its ware serves (ECO-REQ-5.3f).
        order: Option<crate::Order>,
        /// How far he has got.
        step: CarryOutStep,
    },
    /// TRN-CARRY-7.1: no warehouse within reach; MIL-ATK-6.6: killed in a duel.
    /// He stands where he is: on the height sample `stand` when that is not his
    /// field's point (an attacker on his offset step).
    Dying {
        /// The height sample he stands on, when that is not his field's point.
        stand: Option<Point>,
    },
    /// TRN-FREE-6.4a: sent home, before its home search: the step and the
    /// tick it began in (each acts in a later tick), and the height sample
    /// it stands on or walks back from when that is not its field's point
    /// (a builder on his construction position, TRN-FREE T24).
    Leaving {
        /// What he does before the home search.
        step: LeavingStep,
        /// The tick the step began in.
        at: crate::Tick,
        /// The height sample he stands on or walks back from, when that is not his
        /// field's point.
        stand: Option<Point>,
        /// MIL-SOL-1.2, TRN-FREE-6.4 step 4: a soldier's health, which he keeps
        /// while going home (a homeless one loses 1 at each 52nd failure); none
        /// for other settlers, and for a soldier of a game saved before format
        /// 70 (then his rank's maximum).
        health: Option<u32>,
    },
    /// The carrier (or donkey) `carrier` of a removed road, from the removal
    /// until it walks home over the roads (TRN-CARRY-7.1a, 7.1b).
    Released {
        /// The carrier he was.
        carrier: usize,
        /// How far he has got.
        step: ReleasedStep,
    },
    /// CAM-1.3: put into its building by a mission script as a settler
    /// arriving there: he first walks out to its flag and back in, then takes
    /// up his place as one arriving does. A soldier is on the building's list
    /// from the start.
    Placed {
        /// The building.
        target: Target,
        /// A soldier's health; none for the building's worker.
        health: Option<u32>,
        /// How far he has got.
        step: PlacedStep,
    },
}

/// Where a settler a mission script put into a building is on his walk out to
/// its flag and back in (CAM-1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacedStep {
    /// Made, his walk to the flag not yet ordered (a soldier, in his first
    /// update).
    Ready,
    /// Walking to the flag.
    Out,
    /// Standing on the flag in the tick he reached it; the walk back is
    /// ordered in his next update.
    Flag,
    /// Walking back onto the building's field.
    Back,
}

/// The steps of going home before the home search (TRN-FREE-6.4a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeavingStep {
    /// (a) Waiting for the step in progress to end.
    Wait,
    /// (b) Finishing the step (the fine walk back to its field's point from
    /// the stand, its remaining ticks in the timer; none on the point).
    Finish,
    /// TRN-FREE-6.4b: a removed site's builder on his approach walk
    /// (ECO-HQ-4.6b step 2) walks on: the rest of its out leg from `from` to
    /// the stand, its remaining ticks in the timer; then (b), back to his
    /// field's point.
    Out {
        /// The height sample the leg began at.
        from: Point,
    },
    /// (c) The home search of TRN-FREE-6.4 is due.
    Search,
    /// MIL-SOL-4.5: a released soldier's step from the building's field to its
    /// flag; on arriving it goes through (a) to (c) from that tick.
    StepOut,
    /// TRN-FREE-6.4b: a removed site's builder in a work walk (ECO-HQ-4.6b step
    /// 4) walks the rest of it, `walk`, on to the construction position it goes
    /// to (each step's rate set when it starts, TRN-MOVE-2.5, the excess
    /// carried within it, TRN-FREE-5.3).
    /// In the tick he reaches it, without a standing tick, `walk` becomes the
    /// straight line from there to his field's point (TRN-FREE-5.1), ordered at
    /// progress 0, the excess dropped (`home`); then (c).
    Through {
        /// The walk he is on.
        walk: movement::LatticeWalk,
        /// Whether it is the line to his field's point already.
        home: bool,
    },
    /// TRN-FREE-6.4 steps 2, 3: off the roads, the free walk to the home
    /// warehouse's network flag nearest to it.
    ToFlag,
    /// TRN-FREE-6.4 step 4: no warehouse in reach after `tries` failed home
    /// searches: a single step to a neighbouring field.
    Wander {
        /// The home searches that have failed.
        tries: u8,
    },
    /// TRN-FREE-6.4 step 4: the home search again (as [`LeavingStep::Search`])
    /// after `tries` failed ones.
    Retry {
        /// The home searches that have failed.
        tries: u8,
    },
    /// TRN-FREE-6.4b (T77): an outdoor worker sent home on his fine walk back
    /// walks it on to its end, his field's point; that walk is going home's
    /// own, so (b) has nothing left to walk: he stands in the arrival tick and
    /// the next, and searches home in the tick after.
    Back {
        /// The walk back he is on.
        walk: movement::LatticeWalk,
    },
}

/// Where a released carrier is before it turns home (TRN-CARRY-7.1a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleasedStep {
    /// Its road is gone and it has not noticed; `walking`: a step was in
    /// progress then; `to_road`: it was on its way to that road over other
    /// roads (TRN-CARRY-7.1a, a step ending in the notice tick counts as
    /// standing).
    Unnoticed {
        /// Whether a step was in progress when the road went.
        walking: bool,
        /// Whether it was on its way to the road over other roads.
        to_road: bool,
    },
    /// Finishing the step it was walking.
    Finishing,
    /// Standing on the step's end field until its timer runs out.
    Standing,
    /// TRN-CARRY-7.1b: off the roads, free-walking to a network flag of a
    /// warehouse (TRN-FREE-6.4 steps 2, 3).
    ToFlag,
}

/// SHIP-7.2: the timer of a builder whose road walk to his site started off the
/// roads (the founded harbour's, made on the site's field); counted down as any
/// timer, it marks the one standing tick on the site's flag before his walk
/// ends there (TRN-CARRY-3.5a).
pub(crate) const OFF_ROADS: u32 = u32::MAX;

/// Where a warehouse's helper is in its round (ECO-REQ-5.3c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarryOutStep {
    /// Standing on the door field, bidding for the ware's place at the flag
    /// (TRN-CARRY-4.4, its wait score): the first check raises the flag's bar,
    /// a later one admits it (ECO-REQ-5.3c).
    Door { score: i64 },
    /// Standing on the door field with the ware's place granted, until the
    /// door ticks are over; the walk ordered in the third tick at the
    /// earliest.
    Admitted,
    /// The chain of walks to the flag (ECO-WORK-3.8b, 3.8c).
    Out,
    /// The put-down action at the flag; the ware lies there when it ends.
    PutDown,
    /// A pick-up action with nothing to pick up.
    Pickup,
    /// Standing in the going-home state before the walk back.
    Stand,
    /// Walking back in.
    Back,
    /// On the door field; gone in the next tick.
    In,
}

/// ECO-REQ-5.3c: a new helper stands on the door field in its first two
/// ticks; its walk is ordered in the third. It is made by the transport's
/// part (ECO-TIME-1.5), after the settlers' update of its first tick, so
/// its timer counts down from the next.
pub(crate) const HELPER_DOOR_TICKS: u32 = 2;

/// ECO-REQ-0.2, FMT-SAV-3.5: the six lists of settlers, in the order the
/// settlers' part of a tick updates them. A settler is in the list of what
/// it was made for and stays in it while it changes jobs: a worker or a
/// carrier going home is still a worker or a carrier (a helper can be either:
/// the well's helper is in the workers' list).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettlerList {
    /// Workers of buildings.
    Workers,
    /// Builders.
    Constructors,
    /// Road carriers and warehouse helpers, with donkeys and boat carriers.
    Carriers,
    /// Levellers.
    Levellers,
    /// Soldiers.
    Soldiers,
    /// Geologists and scouts.
    Specialists,
}

/// A member of the settlers' lists as this program keeps it (ECO-REQ-0.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Member {
    /// A settler of [`World::settlers`], by id.
    Settler(usize),
    /// A road carrier, by its index.
    Carrier(usize),
    /// The builder at work on the site on this field.
    Builder(Point),
    /// The leveller at work on the site on this field.
    Leveller(Point),
}

/// A settler other than a road carrier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settler {
    /// SIM-START-4.2: its object number, taken when it was made (a settler
    /// keeps it while it changes jobs: a carrier, builder or leveller going
    /// home is the same settler).
    pub number: u32,
    /// Whose settler it is.
    pub player: PlayerId,
    /// Its profession (a good of type settler).
    pub profession: u32,
    /// The list it was made in (ECO-REQ-0.2).
    pub list: SettlerList,
    /// Where it is and where it walks.
    pub walker: Walker,
    /// What it is doing.
    pub job: SettlerJob,
    /// ECO-WORK-2.1: the action timer; 0 when no action runs.
    pub timer: u32,
    /// The ware it carries.
    pub carrying: Option<u32>,
}

/// MIL-SOL-1.2: the health a soldier's job carries (a soldier going home keeps
/// his); none for other jobs.
pub(crate) fn carried_health(job: &SettlerJob) -> Option<u32> {
    match *job {
        SettlerJob::Leaving { health, .. } | SettlerJob::Placed { health, .. } => health,
        SettlerJob::Attack { health, .. }
        | SettlerJob::Defend { health, .. }
        | SettlerJob::Garrison { health, .. }
        | SettlerJob::ToMilitary { health, .. } => Some(health),
        _ => None,
    }
}

impl World {
    /// TRN-CARRY-4.3: the flags at which workers hold a reserved place for the
    /// product they carry out or are about to put down; a warehouse helper
    /// holds one for its ware (ECO-REQ-5.3 b).
    pub(crate) fn worker_reservations(&self) -> Vec<Point> {
        self.settlers
            .iter()
            .flatten()
            .filter(|s| s.carrying.is_some())
            .filter_map(|s| match s.job {
                // ECO-REQ-5.3c: a helper's place counts from its ware's
                // admission.
                SettlerJob::CarryOut {
                    step: CarryOutStep::Door { .. },
                    ..
                } => None,
                SettlerJob::CarryOut { warehouse, .. } => Some(self.flag_of(warehouse.at)),
                SettlerJob::Worker {
                    target,
                    work:
                        crate::Work::Out { spot: None }
                        | crate::Work::AtFlag
                        | crate::Work::PutDown { second: false },
                } => Some(self.flag_of(target.at)),
                // ECO-OUT-3.8a: walking back, from his ware's admission.
                SettlerJob::Worker {
                    target,
                    work:
                        crate::Work::StandBack { .. }
                        | crate::Work::Return { .. }
                        | crate::Work::WaitBack { .. }
                        | crate::Work::Back { .. },
                } if self.held_joins.contains_key(&s.number) => Some(self.flag_of(target.at)),
                _ => None,
            })
            .collect()
    }

    pub(crate) fn add_settler(&mut self, settler: Settler) -> usize {
        let id = self.settlers.len();
        self.settlers.push(Some(settler));
        id
    }

    /// ECO-REQ-0.2a (2): the list of a settler made at a warehouse's door
    /// without a request, by its `profession` (ECO-DIST-1.7a: moved to
    /// another warehouse or a harbour; MIL-CON: out of a burning
    /// warehouse): builders constructors, levellers levellers, helpers and
    /// donkeys carriers, scouts and geologists specialists, the soldier ranks
    /// soldiers, every other profession (a boat carrier too) workers.
    pub(crate) fn door_list_of(&self, profession: u32) -> SettlerList {
        if Some(profession) == self.roles.boat_carrier {
            SettlerList::Workers
        } else {
            self.list_of(profession)
        }
    }

    /// ECO-REQ-0.2, 0.2a: the list of a settler by its `profession`: of a
    /// builder or leveller sent home from his site (the same settler, made
    /// in that list), of a released road carrier (made a carrier), of one
    /// sent for a harbour's request (SHIP-4.3) and of a donkey of a donkey
    /// farm (made a carrier). A settler sent for a building's, road's or
    /// site's request is made in the request kind's list where it is sent.
    pub(crate) fn list_of(&self, profession: u32) -> SettlerList {
        let p = Some(profession);
        if p == self.roles.builder {
            SettlerList::Constructors
        } else if p == self.roles.leveller {
            SettlerList::Levellers
        } else if [
            self.roles.helper,
            self.roles.donkey,
            self.roles.boat_carrier,
        ]
        .contains(&p)
        {
            SettlerList::Carriers
        } else if self.soldier_rank(profession).is_some() {
            SettlerList::Soldiers
        } else if [self.specialist_rules.geologist, self.specialist_rules.scout].contains(&p) {
            SettlerList::Specialists
        } else {
            SettlerList::Workers
        }
    }

    /// ECO-REQ-0.2: the members of the settlers' lists in the order of the
    /// settlers' part: list by list, each in the order its settlers were
    /// made (their object numbers, SIM-START-4.2: the original's lists hold
    /// their settlers in ascending numbers in every tick of three recordings).
    /// A released road carrier is the settler it became.
    pub(crate) fn settler_order(&self) -> Vec<(SettlerList, u32, Member)> {
        let mut members: Vec<(SettlerList, u32, Member)> = self
            .settlers()
            .map(|(id, s)| (s.list, s.number, Member::Settler(id)))
            .collect();
        members.extend(
            self.carriers
                .iter()
                .enumerate()
                .filter(|(_, c)| !matches!(c.task, crate::CarrierTask::Retired))
                .map(|(i, c)| (SettlerList::Carriers, c.number, Member::Carrier(i))),
        );
        for (&at, site) in &self.sites {
            if let Some(builder) = site.builder {
                members.push((
                    SettlerList::Constructors,
                    builder.number,
                    Member::Builder(at),
                ));
            }
            if let Some(leveller) = &site.leveller {
                members.push((
                    SettlerList::Levellers,
                    leveller.number,
                    Member::Leveller(at),
                ));
            }
        }
        members.sort_by_key(|&(list, number, _)| (list, number));
        members
    }

    /// The buildings one of whose settlers (its worker, or one walking to it as
    /// its worker) stands, not walking, on the building's field (AI-CON-9.2).
    pub fn workers_at_home(&self) -> std::collections::BTreeSet<Point> {
        self.settlers()
            .filter_map(|(_, s)| match s.job {
                SettlerJob::Worker { target, .. } | SettlerJob::ToBuilding { target }
                    if s.walker.at == target.at && !s.walker.has_walk() =>
                {
                    Some(target.at)
                }
                _ => None,
            })
            .collect()
    }

    /// All settlers other than road carriers, with their ids.
    pub fn settlers(&self) -> impl Iterator<Item = (usize, &Settler)> {
        self.settlers
            .iter()
            .enumerate()
            .filter_map(|(id, s)| s.as_ref().map(|s| (id, s)))
    }

    /// The fields from `field` to the flag `to` over the roads: from a flag,
    /// from a field of a road (first to one of its ends, TRN-FREE-6.1 T43),
    /// or from a building's field (first out to its flag).
    pub(crate) fn road_walk_from(
        &self,
        player: PlayerId,
        field: Point,
        to: Point,
    ) -> Option<Vec<Point>> {
        if self.flag_at(field).is_some() {
            return self.road_walk(player, field, to);
        }
        if let Some(road) = self.road_at(field) {
            // TRN-FREE-6.1: from the road's first flag's search.
            let path = road.path.clone();
            return self.road_walk_from_road_field(player, field, &path, to);
        }
        let flag = self.terrain.neighbour(field, FLAG_DIRECTION)?;
        self.flag_at(flag)?;
        let mut walk = vec![flag];
        walk.extend(self.road_walk(player, flag, to)?);
        Some(walk)
    }

    /// TRN-FREE-6.5 c, d: a road walk of `player` that has just reached one
    /// of the player's flags before its destination searches its route
    /// there again (`route` from that flag to the destination, 6.1), over
    /// the roads as they are now; without a route it ends there (e). On the
    /// destination the road walk is done. (h): it goes on only while the
    /// field reached still carries the road mark; otherwise it ends there,
    /// the step begun before the road went finished. The end of a walk of its
    /// own before it (the door step, ECO-WORK-3.8b) is no road walk's field.
    pub(crate) fn road_walk_arrived(
        &self,
        player: PlayerId,
        walker: &mut Walker,
        route: &dyn Fn(Point, Point) -> Option<Vec<Point>>,
    ) {
        let Some(to) = walker.road_to else {
            return;
        };
        if walker.at == to {
            walker.road_to = None;
        } else if walker.path.contains(&to)
            && walker.pauses.first() != Some(&walker.at)
            && !self.terrain.has(walker.at, state::STREET)
        {
            walker.path.clear();
            walker.held = true;
        } else if self.flag_at(walker.at) == Some(player) {
            walker.reroute(route(walker.at, to));
        }
    }

    /// ECO-REQ-0.2: the settlers' part of the tick: the six lists one after
    /// the other, workers, constructors, carriers and helpers (with donkeys
    /// and boat carriers), levellers, soldiers, specialists, each in its
    /// order ([`World::settler_order`]). A settler that leaves the world is
    /// taken out where it stands; one made during the pass (or becoming
    /// another member, a builder arriving at his site) is first updated in
    /// the next tick.
    pub(crate) fn update_settler_lists(&mut self) {
        let tick = self.tick;
        for (_, number, member) in self.settler_order() {
            match member {
                Member::Settler(id) => self.update_settler(id),
                Member::Carrier(carrier) => self.update_carrier(carrier, tick),
                Member::Builder(at) => {
                    let site = self.sites.get(&at);
                    if site
                        .and_then(|s| s.builder)
                        .is_some_and(|b| b.number == number)
                    {
                        self.build(at);
                    }
                }
                Member::Leveller(at) => {
                    let site = self.sites.get(&at);
                    if site
                        .and_then(|s| s.leveller.as_ref())
                        .is_some_and(|l| l.number == number)
                    {
                        self.level(at);
                    }
                }
            }
        }
    }

    /// One tick of a settler: timer, movement, job (ECO-WORK-2.2).
    pub(crate) fn update_settler(&mut self, id: usize) {
        let speed = self.settings.settler_speed;
        let Some(mut settler) = self.settlers[id].take() else {
            return;
        };
        // MIL-SOL-4.7a: a soldier sent for a request stands while its
        // timer runs (its creation tick); its walk starts after it.
        // TRN-FREE-6.4c (1): a walk home held for its no-step tick is
        // ordered then and moves from the next.
        // MIL-SOL-4.7a: a soldier sent for a harbour's request too.
        let mut stands = matches!(
            settler.job,
            SettlerJob::ToMilitary { .. } | SettlerJob::ToSite { builder: false, .. }
        ) && settler.timer > 0;
        if matches!(settler.job, SettlerJob::Home { .. })
            && settler.timer > 0
            && settler.walker.held
        {
            settler.walker.held = false;
            stands = true;
        }
        settler.timer = settler.timer.saturating_sub(1);
        let player = settler.player;
        let route = |at: Point, to: Point| self.road_walk(player, at, to);
        // ECO-OUT-3.8a (3): a worker walking back with his ware not yet
        // admitted does not step onto the flag.
        let barred = match settler.job {
            SettlerJob::Worker {
                target,
                work: crate::Work::Back { .. },
            } if !self.admitted(&settler) => Some(self.flag_of(target.at)),
            _ => None,
        };
        if matches!(settler.job, SettlerJob::Placed { .. }) {
            // CAM-1.3: the walk out and back goes at the level rate whatever
            // the rise.
            settler.walker.advance_level(&self.terrain, speed);
        } else if !stands {
            settler.walker.advance_with(
                &self.terrain,
                speed,
                |f| Some(f) != barred,
                &mut |walker| self.road_walk_arrived(player, walker, &route),
            );
        }
        match settler.job {
            SettlerJob::ToMilitary { .. }
            | SettlerJob::Attack { .. }
            | SettlerJob::Defend { .. } => {
                self.soldier_explores(settler.player, settler.walker.at);
            }
            SettlerJob::Garrison { .. } => self.heal_soldier(&mut settler),
            _ => {}
        }
        let keep = self.settler_job(&mut settler, id);
        if !keep {
            // TRN-FREE-6.3a: his object goes (taken into a stock, or dead):
            // the building or site still holding him lets him go.
            if let Some(target) = self.linked_home.remove(&settler.number) {
                let leveller = Some(settler.profession) == self.roles.leveller;
                self.unlink_target(target, id, leveller);
            }
        }
        if keep {
            let fights = matches!(
                settler.job,
                SettlerJob::Attack { .. } | SettlerJob::Defend { .. }
            );
            self.settlers[id] = Some(settler);
            if fights {
                self.note_complete_pair(id);
            }
        } else if let Some(good) = settler.carrying {
            // A settler that leaves the world (steps into a warehouse, dies)
            // with a ware in hand takes it along, and it is gone. Not specified
            // for a released worker; a released carrier's ware is destroyed
            // (TRN-CARRY-7.2).
            self.used(good, 1);
            self.drop_held_join(settler.number);
        }
    }
}
