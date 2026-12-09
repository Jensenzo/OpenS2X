//! The buildings and sites of a save of the original, with the workers and
//! soldiers they name.

use std::collections::{HashMap, HashSet};

use s2_assets::sav::{state, SaveGame, SavedBuilding};
use s2_sim::{RestoredBuilding, RestoredSoldier};

use super::{player, point};

/// The buildings and sites, with their own ids and those of their workers, which
/// all are kept (FMT-SAV-2.2, 3.4a, 3.4b).
pub(super) fn buildings(save: &SaveGame) -> Vec<RestoredBuilding> {
    let workers = workers_at_their_building(save);
    let soldiers = soldiers(save);
    save.buildings
        .iter()
        .map(|b| RestoredBuilding {
            player: player(b.owner),
            building_type: b.building_type,
            at: point(b.field),
            remaining: remaining(b),
            levelled: b.levelled,
            delivered: b.delivered.clone(),
            production_on: b.production_on,
            stock: b.stock.clone(),
            held: b.held.clone(),
            good_flags: b.good_flags.clone(),
            timer: Some(b.timer),
            search: Some(b.search),
            // The value of the `LogicStatistics` list (FMT-SAV-6.15).
            productivity: save
                .productivity
                .iter()
                .find(|(id, _)| *id == b.id)
                .map(|&(_, value)| value),
            territory_applied: Some(b.territory_applied),
            military_switches: b.military_switches,
            worker: b.workers.iter().any(|w| workers.contains(w)),
            number: Some(b.id as u32),
            worker_number: b
                .workers
                .iter()
                .find(|w| workers.contains(w))
                .map(|&w| w as u32),
            soldiers: b
                .soldiers
                .iter()
                .filter_map(|id| soldiers.get(id).copied())
                .collect(),
        })
        .collect()
}

/// The work left on the frame and on the main part of a site, none for a
/// finished building. The file has the main part first: wherever the first
/// number is below 1, the second is 0 (FMT-SAV-3.4b).
fn remaining(b: &SavedBuilding) -> Option<[f32; 2]> {
    let [main, frame] = b.construction_left;
    (b.construction_left != [0.0, 0.0]).then_some([frame, main])
}

/// The ids of the workers but those going home, who are not their building's any
/// more even where it names them (FMT-SAV-3.5a b, c).
fn workers_at_their_building(save: &SaveGame) -> HashSet<u64> {
    let going_home = super::settlers::workers_going_home(save);
    save.settlers[0]
        .iter()
        .map(|s| s.id)
        .filter(|w| !going_home.contains(w))
        .collect()
}

/// The soldiers by their ids. A soldier's rank is his profession id, his health
/// and healing counter are his `SettlersLivePoints` (FMT-SAV-3.5c).
fn soldiers(save: &SaveGame) -> HashMap<u64, RestoredSoldier> {
    save.settlers[4]
        .iter()
        .filter_map(|s| {
            let points = s.live_points?;
            // FMT-SAV-3.5a (b2): listed, but in state 4 still on his way in.
            let on_way = (s.state == state::GOING_TO_WORK)
                .then(|| {
                    let next = s.movement.rough[1].filter(|_| s.movement.progress >= 0.0);
                    Some((super::current_field(s)?, next.map(point)))
                })
                .flatten();
            let soldier = RestoredSoldier {
                number: Some(s.id as u32),
                profession: s.profession,
                health: points.health.round().max(0.0) as u32,
                healing: points.healing,
                on_way,
            };
            Some((s.id, soldier))
        })
        .collect()
}
