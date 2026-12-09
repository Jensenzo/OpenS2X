//! The workers of a save who go on with what they were doing: on their way to
//! their building, at their work inside and on their way back from the land
//! (FMT-SAV-3.5a), and the settlers asked for (FMT-SAV-6.8).

use std::collections::BTreeMap;

use super::{
    Restore, RestoreReport, RestoredFineWalk, RestoredRequester, RestoredSoldier, RestoredStep,
};
use crate::grid::Point;
use crate::movement::Walker;
use crate::{PlayerId, World};

/// A named worker on his way to his building (FMT-SAV-3.5a b).
/// FMT-SAV-3.5a (b2): a listed soldier saved on his way in, made in his place on
/// the list; his walk is found once the roads are there.
pub(super) struct SoldierOnWay {
    pub player: PlayerId,
    pub building: Point,
    pub settler: usize,
    pub healing: u32,
    /// Where he stands, and the goal of his step in progress.
    pub field: Point,
    pub next: Option<Point>,
}

pub(super) struct OnWay {
    pub player: PlayerId,
    pub profession: u32,
    pub building: Point,
    /// His saved object number.
    pub number: Option<u32>,
    /// Where he stands, and the goal of his step in progress.
    pub field: Point,
    pub next: Option<Point>,
}

impl World {
    /// The named workers on their way walk on, now that the roads are there. One
    /// with no road walk from his field (off the roads) is seated (FMT-SAV-3.5a b).
    pub(super) fn restore_workers_on_way(
        &mut self,
        on_way: Vec<OnWay>,
        report: &mut RestoreReport,
    ) {
        for w in on_way {
            let walking = self.numbered(w.number, |world| {
                world.walk_worker(w.player, w.profession, w.building, w.field, w.next)
            });
            match walking {
                Some(_) => report.workers_on_way += 1,
                None => {
                    self.numbered(w.number, |world| {
                        world.seat_worker(w.player, w.profession, w.building)
                    });
                }
            }
        }
    }

    /// A named worker taking his product out holds it again, inside with it and
    /// waiting for its place at the flag (ECO-WORK-3.4), whether he was at the door
    /// or coming back from outside work (FMT-SAV-3.5a).
    pub(super) fn restore_products(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for &(at, good) in &saved.products {
            let worker = self.settlers.iter_mut().flatten().find(
                |s| matches!(&s.job, crate::SettlerJob::Worker { target, .. } if target.at == at),
            );
            if let Some(worker) = worker {
                if let crate::SettlerJob::Worker { work, .. } = &mut worker.job {
                    *work = crate::Work::WaitRoom { score: 0 };
                    worker.carrying = Some(good);
                    worker.timer = 2;
                    report.products += 1;
                }
            }
        }
    }

    /// The named workers inside go on with their work, their wait for a target or
    /// their rest, each from the saved count (FMT-SAV-3.5a b, 3.5b).
    pub(super) fn restore_workers_inside(&mut self, saved: &Restore, report: &mut RestoreReport) {
        // One producing ends his work action after the saved ticks left, then
        // goes on as at its end (ECO-WORK-3.2). One whose job could not start is
        // seated at the start of his cycle, which tries it again in each tick
        // (`seat_worker`, ECO-WORK-3.1a with no ticks to wait).
        for &(at, left) in &saved.workers_working {
            if self.resume_work(at, left) {
                report.workers_working += 1;
            }
        }
        // A farmer waiting in his harvest step, and a hunter waiting for an
        // animal, go on with that wait from the saved countdown, the farm's
        // reserved grain its target (ECO-OUT-3.2, ECO-FOOD-3.2, 5.3).
        for waiting in &saved.workers_waiting {
            if self.resume_waiting(waiting) {
                report.workers_waiting += 1;
            }
        }
        for &(at, ran) in &saved.workers_resting {
            if self.resume_rest(at, ran) {
                report.workers_resting += 1;
            }
        }
    }

    /// A named worker out on the land in one of his jobs goes on with his work
    /// action at his spot, with his fine approach to it (ECO-OUT-3.4, 3.5, 4.7,
    /// ECO-FOOD-7.4a), or with the rough part of his walk out from the saved step,
    /// stopping short as saved (ECO-OUT-3.4, 4.6); then as after any walk out
    /// (FMT-SAV-3.5a b).
    pub(super) fn restore_workers_outdoors(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for outdoor in &saved.workers_outdoors {
            // An indoor producer standing on his building's door field (one
            // other than its own, ECO-WORK-3.8a) is inside.
            let door = outdoor.field == self.door_field(outdoor.at) && outdoor.walk.is_none();
            if let Some(left) = outdoor.left.filter(|_| door) {
                if self.resume_work(outdoor.at, left) {
                    report.workers_working += 1;
                    continue;
                }
            }
            match self.resume_outdoor(outdoor) {
                Some(true) => report.workers_at_spot += 1,
                Some(false) if outdoor.rough.is_some() => report.workers_walking_out += 1,
                Some(false) => report.workers_approaching += 1,
                None => {}
            }
        }
    }

    /// A named worker on the land coming back walks from his field to his
    /// building's flag (ECO-OUT-3.8), carrying his product if he holds one, then
    /// puts it down and goes in as in his cycle (FMT-SAV-3.5a b).
    pub(super) fn restore_workers_back(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for &(at, field) in &saved.workers_back {
            // First the rest of his fine walk back (FMT-SAV-6.6).
            let fine = saved.workers_back_fine.iter().find(|w| w.0 == at);
            if fine.is_some_and(|(_, field, walk)| self.back_worker_fine(at, *field, walk)) {
                report.workers_back += 1;
                continue;
            }
            if self.back_worker(at, field, &saved.steps) {
                report.workers_back += 1;
            }
        }
    }

    /// The constructors their sites name. `site_work` is each site's decrements as
    /// the file has them (FMT-SAV-3.5a e).
    pub(super) fn restore_builders(
        &mut self,
        saved: &Restore,
        site_work: &BTreeMap<Point, u32>,
        report: &mut RestoreReport,
    ) {
        // Each is his site's builder as one who has arrived, whose next unit
        // starts from the site's flag (ECO-HQ-4.6b). His walk to the site is not
        // taken over.
        for &(at, number) in &saved.builders {
            if let Some(site) = self.sites.get_mut(&at) {
                if site.builder.is_none() {
                    site.builder = Some(crate::Builder::arrived(number));
                    report.builders += 1;
                }
            }
        }
        // One in a running unit goes on with it from the saved position and ticks
        // left (ECO-HQ-4.6b step 4).
        for &(at, ordered, left) in &saved.builder_units {
            let Some(number) = self
                .sites
                .get(&at)
                .and_then(|s| s.builder)
                .map(|b| b.number)
            else {
                continue;
            };
            if let Some(builder) = self.resumed_unit(at, number, ordered, left) {
                let site = self.sites.get_mut(&at).expect("a site");
                site.builder = Some(builder);
                // The unit goes on from the decrements made, not from the
                // unit's end that `restore_work` takes without a builder in
                // the middle of one (its material stays used).
                if let Some(&work) = site_work.get(&at) {
                    site.work_done = work.min(site.work_total);
                }
                report.builder_units += 1;
            }
        }
        // One on the fine lattice goes on with his walk from the saved point and
        // progress. On the way back of his approach (leg 2) he chooses his first
        // unit when it ends (ECO-HQ-4.6b step 3); on the way out (leg 1) he first
        // walks back to his flag field's sample; on the way to a construction
        // position he starts his step's action there (step 4).
        for (at, walk, first) in &saved.builder_walks {
            if self.resume_builder_walk(*at, walk, *first) {
                report.builder_walks += 1;
            }
        }
    }

    /// Every settler no list names goes home. He walks to a warehouse of his
    /// network from his field, or, with none in reach (a beaten player's), wanders
    /// between his home searches and dies after the 52nd (TRN-FREE-6.4 step 4),
    /// going on with his saved failure count (FMT-SAV-3.5a c).
    pub(super) fn restore_homeward(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for h in &saved.homeward {
            if self.players.contains(&h.player) && self.terrain.contains(h.field) {
                self.send_home_after(h.player, h.profession, h.field, h.number, h.failures);
                report.homeward += 1;
            }
        }
    }

    /// The request queue as saved (FMT-SAV-6.8). What the rebuild filed goes:
    /// whoever still lacks a settler asks again by his own rules
    /// (ECO-REQ-1).
    pub(super) fn restore_requests(
        &mut self,
        saved: &Restore,
        roads: &[Option<usize>],
        report: &mut RestoreReport,
    ) {
        use crate::requests::{Request, Requester};
        let Some((requests, cursor)) = &saved.requests else {
            return;
        };
        self.queue.clear();
        for r in requests {
            let asked = r.requester.and_then(|requester| match requester {
                RestoredRequester::Road(i) => {
                    let id = (*roads.get(i)?)?;
                    let road = self.roads[id].as_ref()?;
                    Some((road.owner, Requester::Road(id)))
                }
                RestoredRequester::Building(at) => {
                    let target = self.target_of(at)?;
                    let building = self.building_at(at)?;
                    let kind = &self.building_types[&building.building_type];
                    let requester = if building.under_construction {
                        Requester::Site(target)
                    } else if kind.warehouse {
                        Requester::Harbour(target)
                    } else if kind.soldier_limit > 0 {
                        Requester::Military(target)
                    } else {
                        Requester::Building(target)
                    };
                    Some((building.owner, requester))
                }
            });
            report.requests += usize::from(asked.is_some());
            // One whose requester is not there keeps its place in the queue
            // (ECO-REQ-2.3a).
            let (player, requester) = asked.unwrap_or((PlayerId(0), Requester::Unlinked));
            self.queue.push(Request {
                player,
                requester,
                profession: r.profession,
                harbour: None,
            });
        }
        self.queue_cursor = *cursor as usize;
    }

    /// The worker of the building on `at` on his way to it from `field`,
    /// stepping to `next` (FMT-SAV-3.5a b).
    ///
    /// He goes over the roads to its flag, from his field or else from his
    /// step's goal, then in, the door step a walk of its own (ECO-WORK-3.8,
    /// 3.8c), as the economy sends one (ECO-REQ-3). `None` (nothing made) when
    /// no road walk leads from either to the flag.
    pub(super) fn walk_worker(
        &mut self,
        player: PlayerId,
        profession: u32,
        at: Point,
        field: Point,
        next: Option<Point>,
    ) -> Option<usize> {
        let target = self.target_of(at)?;
        let door = Some(self.door_field(at)).filter(|&d| d != at);
        let walker = self.walker_on_way(player, at, (field, next), door)?;
        let index = self.terrain.index(at);
        self.buildings[index].as_mut()?.workers += 1;
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        Some(self.add_settler(crate::Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Workers,
            walker,
            job: crate::SettlerJob::ToBuilding { target },
            timer: 0,
            carrying: None,
        }))
    }

    /// FMT-SAV-3.5a (b2): a soldier the military building on `at` lists, saved
    /// on his way in (state 4), is made in his place on its list, on his way to
    /// it: he is not present until he has stepped in (MIL-ATK-1.3). His walk
    /// follows once the roads are there ([`Self::restore_soldiers_on_way`]).
    pub(crate) fn place_soldier_on_way(
        &mut self,
        player: PlayerId,
        soldier: RestoredSoldier,
        at: Point,
        field: Point,
    ) -> Option<usize> {
        let profession = soldier.profession;
        let rank = self.soldier_rank(profession)?;
        let target = self.target_of(at)?;
        if !self.military.contains_key(&at) {
            return None;
        }
        let health = soldier
            .health
            .clamp(1, self.soldier_max_health(rank).max(1));
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        let id = self.add_settler(crate::Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Soldiers,
            walker: Walker::new(field),
            job: crate::SettlerJob::ToMilitary {
                target,
                health,
                returning: false,
            },
            timer: 0,
            carrying: None,
        });
        if let Some(m) = self.military.get_mut(&at) {
            m.soldiers.push(id);
        }
        Some(id)
    }

    /// The listed soldiers on their way in walk on from their step over the
    /// roads to their building's flag and in. One with no road walk from his
    /// field is seated inside, in his place on the list (FMT-SAV-3.5a b2).
    pub(super) fn restore_soldiers_on_way(&mut self, on_way: Vec<SoldierOnWay>) {
        for w in on_way {
            let walker = self.walker_on_way(w.player, w.building, (w.field, w.next), None);
            let target = self.target_of(w.building);
            let Some(settler) = self.settlers.get_mut(w.settler).and_then(Option::as_mut) else {
                continue;
            };
            match (walker, target) {
                (Some(walker), _) => settler.walker = walker,
                (None, Some(target)) => {
                    let health = crate::settlers::carried_health(&settler.job).unwrap_or(1);
                    settler.walker = Walker::new(w.building);
                    settler.job = crate::SettlerJob::Garrison {
                        target,
                        health,
                        heal: w.healing,
                    };
                }
                (None, None) => {}
            }
        }
    }

    /// The walk of a settler saved on his way to the building on `at`: the
    /// step he was saved in first, then over the roads to the building's flag
    /// and onto its field, and on to its door field if he has one
    /// (FMT-SAV-3.5a b, 6.17).
    fn walker_on_way(
        &self,
        player: PlayerId,
        at: Point,
        (field, next): (Point, Option<Point>),
        door: Option<Point>,
    ) -> Option<Walker> {
        let flag = self.flag_of(at);
        let from = |start: Point| -> Option<Vec<Point>> {
            if start == flag {
                Some(Vec::new())
            } else {
                self.road_walk_from(player, start, flag)
            }
        };
        // FMT-SAV-6.17: the step he was saved in first, then on from its goal.
        let through = next.filter(|&n| n != field).and_then(|next| {
            let mut walk = vec![next];
            if next != at || field != flag {
                walk.extend(from(next)?);
                walk.push(at);
            }
            Some(walk)
        });
        let mut walk = match through {
            Some(walk) => walk,
            None => {
                let mut walk = from(field)?;
                walk.push(at);
                walk
            }
        };
        walk.extend(door);
        let mut walker = Walker::new(field);
        walker.walk(walk);
        walker.road_to = Some(flag);
        if walker.path.contains(&flag) {
            walker.pauses.push(flag);
        }
        if door.is_some() {
            walker.pauses.push(at);
        }
        Some(walker)
    }

    /// FMT-SAV-3.5a (b): the worker seated in the building on `at`, which works
    /// inside, is in his work action (ECO-WORK-3.2) with `left` ticks of it to
    /// go. False without such a worker or building.
    pub(super) fn resume_work(&mut self, at: Point, left: u32) -> bool {
        let inside = self
            .building_at(at)
            .and_then(|b| self.building_types.get(&b.building_type))
            .is_some_and(|kind| kind.cycle.works_inside());
        if !inside || left == 0 {
            return false;
        }
        let worker = self.settlers.iter_mut().flatten().find(|s| {
            matches!(&s.job, crate::SettlerJob::Worker { target, work: crate::Work::Begin }
                if target.at == at)
        });
        let Some(worker) = worker else {
            return false;
        };
        if let crate::SettlerJob::Worker { work, .. } = &mut worker.job {
            *work = crate::Work::Working;
            worker.timer = left;
        }
        true
    }

    /// FMT-SAV-6.6: the worker seated in his building on `at`, whose rough
    /// field is `field`, finishes his fine walk back to that field's point at
    /// its saved rate, then walks home (ECO-OUT-3.8). False, and he stays
    /// seated, without such a worker or for a walk that does not fit.
    pub(super) fn back_worker_fine(
        &mut self,
        at: Point,
        field: Point,
        walk: &RestoredFineWalk,
    ) -> bool {
        if !self.terrain.contains(field) {
            return false;
        }
        let Some((back, left)) = self.resumed_return(field, walk) else {
            return false;
        };
        let seated = self.settlers.iter_mut().flatten().find(
            |s| matches!(&s.job, crate::SettlerJob::Worker { target, .. } if target.at == at),
        );
        let Some(worker) = seated else {
            return false;
        };
        worker.walker = Walker::new(field);
        worker.timer = left;
        if let crate::SettlerJob::Worker { work, .. } = &mut worker.job {
            *work = back;
        }
        true
    }

    /// FMT-SAV-3.5a (b): the worker seated in his building on `at` stands on
    /// `field` and walks back to the building's flag (ECO-OUT-3.8), with the
    /// product he holds. False without such a worker, or on the building's
    /// own field.
    /// FMT-SAV-6.17: saved on a step of his free walk to the flag he goes on
    /// with that walk, on the step from his flag into the building with
    /// that one.
    pub(super) fn back_worker(&mut self, at: Point, field: Point, steps: &[RestoredStep]) -> bool {
        if field == at || !self.terrain.contains(field) {
            return false;
        }
        let Some(index) = self.settlers.iter().position(|s| {
            s.as_ref().is_some_and(
                |s| matches!(&s.job, crate::SettlerJob::Worker { target, .. } if target.at == at),
            )
        }) else {
            return false;
        };
        let mut settler = self.settlers[index].take().expect("a settler");
        let crate::SettlerJob::Worker { target, .. } = settler.job else {
            unreachable!("found as a worker");
        };
        settler.walker = Walker::new(field);
        settler.timer = 0;
        let flag = self.flag_of(at);
        let step = steps
            .iter()
            .find(|s| s.number == settler.number && s.from == field);
        let on_free_walk = step.filter(|s| s.rest.last().unwrap_or(&s.to) == &flag);
        let work = match (step, on_free_walk) {
            (Some(s), _) if field == flag && s.to == at && settler.carrying.is_none() => {
                self.walk_in(&mut settler, at);
                crate::Work::In
            }
            (_, Some(s)) if !s.rest.is_empty() => {
                let walk = [s.to].into_iter().chain(s.rest.iter().copied());
                settler.walker.walk(walk);
                crate::Work::Back { score: 0 }
            }
            _ => self.walk_back(&mut settler, flag, 0, true),
        };
        settler.job = crate::SettlerJob::Worker { target, work };
        self.settlers[index] = Some(settler);
        true
    }
}
