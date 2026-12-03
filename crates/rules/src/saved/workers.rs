//! The workers the buildings of a save of the original name: where each is in
//! his job.

use std::collections::HashMap;

use s2_assets::sav::{state, step, SaveGame, SavedBuilding, SavedHunt, SavedSettler};
use s2_sim::{RestoredFineWalk, RestoredOutdoor, RestoredWaiting};

use super::settlers::{saved_fine_walk, saved_rough_walk};
use super::{current_field, point};

/// Each building that names a worker the save has, with that worker, in the
/// order of the buildings (FMT-SAV-3.4a).
fn named_workers(save: &SaveGame) -> impl Iterator<Item = (&SavedBuilding, &SavedSettler)> {
    let workers: HashMap<u64, &SavedSettler> = save.settlers[0].iter().map(|s| (s.id, s)).collect();
    save.buildings.iter().filter_map(move |b| {
        let worker = b.workers.iter().find_map(|w| workers.get(w))?;
        Some((b, *worker))
    })
}

/// The deposits of the map part (trees, stone piles, grain) by their object ids,
/// which a building's reserved target names (FMT-S2M-5.2, FMT-SAV-3.4b 1).
fn deposit_fields(save: &SaveGame) -> HashMap<u64, (u32, u32)> {
    save.map
        .iter()
        .flat_map(|m| m.deposits.iter().map(|d| (d.id, point(d.field))))
        .collect()
}

/// The worker is in one of the two states in which he comes back to his
/// building.
fn comes_back(worker: &SavedSettler) -> bool {
    matches!(worker.state, state::BRING_HOME | state::BACK_AND_REST)
}

/// The worker is in one of the two states in which he works.
fn at_his_job(worker: &SavedSettler) -> bool {
    matches!(worker.state, state::MAIN_JOB | state::OTHER_JOB)
}

/// The named workers on the land coming back to their building, off its field:
/// the building's field and the worker's current field (FMT-SAV-3.5a b).
pub fn saved_workers_back(save: &SaveGame) -> Vec<((u32, u32), (u32, u32))> {
    named_workers(save)
        .filter_map(|(b, worker)| {
            let field = current_field(worker)?;
            let at = point(b.field);
            (comes_back(worker) && field != at).then_some((at, field))
        })
        .collect()
}

/// The named workers on the land coming back on their fine walk to the point of
/// their field: the building's field, that field (`Movement Rough`'s current
/// one) and the walk (FMT-SAV-6.6).
#[expect(clippy::type_complexity)]
pub fn saved_workers_back_fine(save: &SaveGame) -> Vec<((u32, u32), (u32, u32), RestoredFineWalk)> {
    named_workers(save)
        .filter_map(|(b, worker)| {
            let walk = saved_fine_walk(worker).filter(|_| comes_back(worker))?;
            let field = worker.movement.rough[2]?;
            Some((point(b.field), point(field), walk))
        })
        .collect()
}

/// The named workers resting at home, on their building's field with no step
/// under way: the building's field and the ticks the rest has run. After a
/// product brought home the bring-home state counts them (FMT-SAV-3.5b), after a
/// trip without one the flag-and-rest state (FMT-SAV-6.13).
pub fn saved_workers_resting(save: &SaveGame) -> Vec<((u32, u32), u32)> {
    named_workers(save)
        .filter_map(|(b, worker)| {
            let at = point(b.field);
            // The progress is -1 when no step runs (FMT-SAV-3.5h).
            let walking = worker.movement.progress >= 0.0;
            if current_field(worker)? != at || walking {
                return None;
            }
            match worker.state {
                state::BRING_HOME => Some((at, worker.rest_count?)),
                state::BACK_AND_REST => Some((at, worker.trip_rest_count?)),
                _ => None,
            }
        })
        .collect()
}

/// The named workers producing inside, on their building's field with a work
/// loop running: the building's field and the ticks left, after which the action
/// ends (FMT-SAV-3.5a b). One standing on his building's door field comes with
/// the workers out on the land ([`saved_workers_outdoors`]) and is found inside
/// there.
pub fn saved_workers_working(save: &SaveGame) -> Vec<((u32, u32), u32)> {
    named_workers(save)
        .filter_map(|(b, worker)| {
            let at = point(b.field);
            let inside = worker.state == state::MAIN_JOB && current_field(worker)? == at;
            worker
                .animation
                .work_left()
                .filter(|_| inside)
                .map(|left| (at, left))
        })
        .collect()
}

/// The named workers waiting inside for a target: in their main job, with the
/// harvest state or the hunter state at the waiting step, or with the plant
/// state there (FMT-SAV-3.5a b, 3.5b, 6.2, 6.3).
///
/// Each comes with the building's field, the countdown left of each state that
/// waits (ECO-OUT-3.2) and the field of the building's reserved deposit (3.4b
/// 1). The states keep their counters between uses; the simulation takes the one
/// the building's cycle runs.
pub fn saved_workers_waiting(save: &SaveGame) -> Vec<RestoredWaiting> {
    let deposits = deposit_fields(save);
    let left = |h: &SavedHunt| {
        (h.step == step::WAITING && h.countdown >= 0.0).then(|| h.countdown.round() as u32)
    };
    named_workers(save)
        .filter(|(_, worker)| at_his_job(worker))
        .filter_map(|(b, worker)| {
            let main = worker.state == state::MAIN_JOB;
            let harvest = worker.harvest.as_ref().and_then(left).filter(|_| main);
            let hunt = worker.hunt.as_ref().and_then(left).filter(|_| main);
            // Inside, on his door field or the building's own, he has no step
            // under way.
            let field = current_field(worker)?;
            let stands = worker.movement.progress < 0.0;
            let plant = worker
                .plant
                .filter(|&(left, at_step)| at_step == step::WAITING && left >= 0.0 && stands)
                .map(|(left, _)| left.round() as u32);
            let any = harvest.is_some() || hunt.is_some() || plant.is_some();
            any.then(|| RestoredWaiting {
                at: point(b.field),
                field: stands.then_some(field),
                state: worker.state,
                harvest,
                hunt,
                plant,
                target: b.reserved.and_then(|r| deposits.get(&r).copied()),
            })
        })
        .collect()
}

/// The named workers out on the land in one of their jobs, off their building's
/// field (FMT-SAV-3.5a b).
///
/// Each is working at his spot (a work loop with ticks left), walking his fine
/// approach to it (no animation, a fine walk) or on the rough part of his walk
/// out. His field is the current field of `Movement Rough`, where the walk out
/// ended and the fine approach starts; the closing field follows the fine
/// cursor. His spot is the rough walk's target (3.5h).
pub fn saved_workers_outdoors(save: &SaveGame) -> Vec<RestoredOutdoor> {
    // A hunter's animal is his building's reserved target (3.4b 1), by its
    // object id in the map part's animal list (FMT-S2M-5.4).
    let animals: HashMap<u64, usize> = save
        .map
        .iter()
        .flat_map(|m| m.animals.iter().enumerate().map(|(i, a)| (a.id, i)))
        .collect();
    let deposits = deposit_fields(save);
    named_workers(save)
        .filter_map(|(b, worker)| {
            let going_out = worker
                .harvest
                .filter(|h| worker.state == state::MAIN_JOB && h.step == step::WALKING_OUT);
            match going_out {
                Some(out) => farmer_going_out(b, worker, &out, &deposits),
                None => worker_outdoors(b, worker, &animals),
            }
        })
        .collect()
}

/// A farmer going out to harvest: on the door step onto the farm's field (leg 1)
/// or the walk to its flag (leg 0). The farm's reserved target is the grain he
/// goes to after it (FMT-SAV-3.4b 1).
fn farmer_going_out(
    b: &SavedBuilding,
    worker: &SavedSettler,
    out: &SavedHunt,
    deposits: &HashMap<u64, (u32, u32)>,
) -> Option<RestoredOutdoor> {
    let m = &worker.movement;
    let rough = saved_rough_walk(m).filter(|_| !m.fine_on)?;
    Some(RestoredOutdoor {
        at: point(b.field),
        field: *rough.path.get(rough.index as usize + 1)?,
        spot: *deposits.get(&b.reserved?)?,
        state: worker.state,
        left: None,
        walk: None,
        rough: Some(rough),
        animal: None,
        leg: Some(out.walk_step),
    })
}

/// Any other worker out on the land: at his spot, or on his way to it.
fn worker_outdoors(
    b: &SavedBuilding,
    worker: &SavedSettler,
    animals: &HashMap<u64, usize>,
) -> Option<RestoredOutdoor> {
    let at = point(b.field);
    if !at_his_job(worker) || current_field(worker)? == at {
        return None;
    }
    let m = &worker.movement;
    let left = work_ticks_left(worker);
    let walk = saved_fine_walk(worker).filter(|_| worker.animation.is_none());
    // No fine flag and an active free path: the rough part of his walk out.
    let rough = saved_rough_walk(m).filter(|_| left.is_none() && walk.is_none() && !m.fine_on);
    if left.is_none() && walk.is_none() && rough.is_none() {
        return None;
    }
    let animal = b.reserved.and_then(|r| animals.get(&r).copied());
    if animal.is_some() {
        // A hunter is taken while he works at his animal or walks to it, on the
        // free walk (walk step 0) or the lattice walk (1). Waiting inside or on
        // his way to the flag he is seated.
        let hunt = worker.hunt?;
        let on_the_hunt = match (hunt.step, hunt.walk_step) {
            (step::WORKING, _) => left.is_some(),
            (step::TO_TARGET, 0) => rough.is_some(),
            (step::TO_TARGET, 1) => walk.is_some(),
            _ => false,
        };
        if !on_the_hunt {
            return None;
        }
    }
    Some(RestoredOutdoor {
        at,
        field: point(m.rough[2]?),
        spot: point(m.rough[3]?),
        state: worker.state,
        left,
        walk,
        rough,
        animal,
        leg: None,
    })
}

/// The ticks left of the work a worker does at his spot, if he is at work. A
/// shipwright's step ends in the saved countdown + 1 ticks, and his walk back
/// starts one tick later (FMT-SAV-6.12).
fn work_ticks_left(worker: &SavedSettler) -> Option<u32> {
    let left = worker.animation.work_left()?;
    match worker.ship_mode {
        Some((countdown, step::WORKING)) if worker.state == state::OTHER_JOB => {
            Some(countdown.min(1000) + 2)
        }
        _ => Some(left),
    }
}

/// The named workers on their way to their building: the building's field, the
/// worker's current field and the goal of his step in progress, `Movement
/// Rough`'s second cursor (FMT-SAV-3.5a b, 3.5h).
#[expect(clippy::type_complexity)]
pub fn saved_workers_on_way(save: &SaveGame) -> Vec<((u32, u32), (u32, u32), Option<(u32, u32)>)> {
    named_workers(save)
        .filter(|(_, worker)| worker.state == state::GOING_TO_WORK)
        .filter_map(|(b, worker)| {
            let m = &worker.movement;
            let next = m.rough[1].filter(|_| m.progress >= 0.0);
            Some((point(b.field), current_field(worker)?, next.map(point)))
        })
        .collect()
}
