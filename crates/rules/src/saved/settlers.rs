//! The other settlers of a save of the original: the builders at their sites, the
//! settlers going home, the steps under way and the open requests.

use std::collections::{HashMap, HashSet};

use s2_assets::sav::{state, step, SaveGame, SavedMovement, SavedSettler};
use s2_sim::{
    PlayerId, RestoredFineWalk, RestoredRequest, RestoredRequester, RestoredRoughWalk,
    RestoredSettler, RestoredStep,
};

use super::{building_field, current_field, point};

/// The fields of the sites, buildings with work left on them, by their ids.
fn sites(save: &SaveGame) -> HashMap<u64, (u32, u32)> {
    save.buildings
        .iter()
        .filter(|b| b.construction_left != [0.0, 0.0])
        .map(|b| (b.id, point(b.field)))
        .collect()
}

/// The workers going home, whether a building still names them or not
/// (FMT-SAV-3.5a b, c).
pub(super) fn workers_going_home(save: &SaveGame) -> HashSet<u64> {
    save.settlers[0]
        .iter()
        .filter(|s| s.state == state::GOING_HOME)
        .map(|s| s.id)
        .collect()
}

/// The constructors that name a site of the save, on their way to it or at it:
/// the site's field and their saved number (FMT-SAV-3.5a e).
pub fn saved_builders(save: &SaveGame) -> Vec<((u32, u32), u32)> {
    let sites = sites(save);
    save.settlers[1]
        .iter()
        .filter(|s| matches!(s.state, state::GOING_TO_WORK | state::AT_SITE))
        .filter_map(|s| Some((*sites.get(&s.home?)?, s.id as u32)))
        .collect()
}

/// The constructors at a site of the save in a running unit: the site's field, c
/// (construction positions ordered so far: at or walking to position c - 1 of
/// TRN-FREE-5.5) and r (ticks left of the 55-tick step; FMT-SAV-3.5a e).
pub fn saved_builder_units(save: &SaveGame) -> Vec<((u32, u32), u32, u32)> {
    let sites = sites(save);
    save.settlers[1]
        .iter()
        .filter(|s| s.state == state::AT_SITE)
        .filter_map(|s| {
            let [ordered, left, at_step] = s.site_work?;
            (at_step == step::WORKING).then_some((*sites.get(&s.home?)?, ordered, left))
        })
        .collect()
}

/// A settler's walk on the fine lattice, if he is on one: the fine flag set and a
/// fine path (from the target back to the start, the index naming the running
/// step's goal) with a step under way (FMT-SAV-3.5a, 3.5h).
pub(super) fn saved_fine_walk(s: &SavedSettler) -> Option<RestoredFineWalk> {
    let m = &s.movement;
    (m.fine_on && m.fine_path.len() >= 2 && m.progress >= 0.0).then(|| RestoredFineWalk {
        path: m.fine_path.clone(),
        index: m.fine_index,
        progress: m.progress,
        rate: m.per_tick,
    })
}

/// A settler's rough walk on a free path (`Path` kind 1, its `Movement Path Base`
/// active), if he has a step under way: the fields from the target back, the
/// running step's index, its progress and rate, and the stop-short count
/// (FMT-SAV-3.5a b, 3.5h).
pub(super) fn saved_rough_walk(m: &SavedMovement) -> Option<RestoredRoughWalk> {
    let usable = m.path_kind == 1 && m.free_path.len() >= 2 && m.progress >= 0.0;
    usable.then(|| RestoredRoughWalk {
        path: m.free_path.iter().copied().map(point).collect(),
        index: m.free_index,
        progress: m.progress,
        rate: m.per_tick,
        stop_short: m.stop_short,
    })
}

/// The ticks of one step of a constructor's unit. While all of them are left he
/// still walks to the position he is to work at (FMT-SAV-3.5a e).
const UNIT_STEP_TICKS: u32 = 55;

/// The constructors at a site walking on the fine lattice, either approaching it
/// or on the way to a construction position in a running unit: the site's field,
/// the walk and the work state's first number (on the approach its leg, 1 out, 2
/// back; FMT-SAV-3.5a e).
pub fn saved_builder_walks(save: &SaveGame) -> Vec<((u32, u32), RestoredFineWalk, u32)> {
    let sites = sites(save);
    save.settlers[1]
        .iter()
        .filter(|s| s.state == state::AT_SITE)
        .filter_map(|s| {
            let [_, left, at_step] = s.site_work?;
            let walking = at_step == step::APPROACHING
                || (at_step == step::WORKING && left == UNIT_STEP_TICKS);
            let walk = saved_fine_walk(s).filter(|_| walking)?;
            Some((*sites.get(&s.home?)?, walk, s.site_leg?))
        })
        .collect()
}

/// The open settler requests in queue order, each with the building or site, or
/// the road, that asks. One of any other requester, or of none the save has, is
/// `None` there (FMT-SAV-6.8).
pub fn saved_requests(save: &SaveGame) -> Vec<RestoredRequest> {
    let requester = |id: u64| {
        building_field(save, Some(id))
            .map(RestoredRequester::Building)
            .or_else(|| {
                let road = save.streets.iter().position(|s| s.id == id);
                road.map(RestoredRequester::Road)
            })
    };
    save.requests
        .iter()
        .map(|r| RestoredRequest {
            profession: r.good,
            requester: r.requester.and_then(requester),
        })
        .collect()
}

/// The steps between two fields under way (no fine walk, a progress from 0 to
/// 1), of every settler list (FMT-SAV-6.17, 3.5h).
pub fn saved_steps(save: &SaveGame) -> Vec<RestoredStep> {
    save.settlers
        .iter()
        .enumerate()
        .flat_map(|(list, settlers)| settlers.iter().map(move |s| (list, s)))
        .filter_map(|(list, s)| {
            let m = &s.movement;
            let (from, to) = (point(m.rough[0]?), point(m.rough[1]?));
            let index = m.free_index as usize;
            let on_free = m.path_kind == 1 && m.free_path.get(index) == m.rough[1].as_ref();
            let rest = if on_free { &m.free_path[..index] } else { &[] };
            (m.progress >= 0.0 && !m.fine_on).then(|| RestoredStep {
                number: s.id as u32,
                from,
                to,
                progress: m.progress,
                rate: m.per_tick,
                rest: rest.iter().rev().copied().map(point).collect(),
                carrier_back: list == 2 && s.state == state::CARRIER_BACK,
                carrier_idle: list == 2 && s.state == state::CARRIER_IDLE,
            })
        })
        .collect()
}

/// The settlers of every list that no building's worker or soldier list and no
/// street's carrier refs name and who are going home: owner, profession,
/// current field and saved number (FMT-SAV-3.5a c).
pub fn saved_homeward(save: &SaveGame) -> Vec<RestoredSettler> {
    let going_home = workers_going_home(save);
    let mut named: HashSet<u64> = save
        .buildings
        .iter()
        .flat_map(|b| b.workers.iter().chain(&b.soldiers).copied())
        .filter(|id| !going_home.contains(id))
        .collect();
    named.extend(save.streets.iter().flat_map(|s| s.carriers));
    save.settlers
        .iter()
        .flatten()
        .filter(|s| s.state == state::GOING_HOME && !named.contains(&s.id))
        .filter_map(|s| {
            Some(RestoredSettler {
                player: PlayerId(u8::try_from(s.owner).ok()?),
                profession: s.profession,
                field: current_field(s)?,
                number: s.id as u32,
                failures: s.home_failures,
            })
        })
        .collect()
}
