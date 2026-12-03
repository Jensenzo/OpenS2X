//! The ships of a save of the original (FMT-SAV-3.8).

use s2_assets::sav::SaveGame;
use s2_sim::{RestoredFinishedShip, RestoredShip};

use super::{building_field, player, point};

/// The ships being built: work is left on one of their parts.
pub(super) fn ships_being_built(save: &SaveGame) -> Vec<RestoredShip> {
    save.saved_ships
        .iter()
        .filter(|s| s.main_left > 0.0 || s.frame_left > 0.0)
        .filter_map(|s| {
            Some(RestoredShip {
                player: player(s.owner),
                coast: point(s.coast?),
                water: point(s.water?),
                frame_left: s.frame_left,
                main_left: s.main_left,
            })
        })
        .collect()
}

/// The finished ships, with no work left on either part, on their water field.
pub(super) fn finished_ships(save: &SaveGame) -> Vec<RestoredFinishedShip> {
    save.saved_ships
        .iter()
        .filter(|s| s.main_left <= 0.0 && s.frame_left <= 0.0)
        .filter_map(|s| {
            let water = point(s.water?);
            Some(RestoredFinishedShip {
                player: player(s.owner),
                coast: s.coast.map_or(water, point),
                water,
                state: s.state,
                counter: s.counter,
                store: s.store.clone(),
                expedition: s.expedition,
                port: s.port.map(point),
                harbour: building_field(save, s.harbour),
                called: building_field(save, s.sent_to),
            })
        })
        .collect()
}
