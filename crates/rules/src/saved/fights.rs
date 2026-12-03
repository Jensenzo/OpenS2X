//! The fights in progress of a save of the original.

use s2_assets::sav::{SaveGame, SavedFighters, SavedSettler};
use s2_sim::{RestoredFight, RestoredOpponent};

use super::{building_field, point};

/// The fights in progress: the duels (the second list, in its order), then the
/// pairings not yet fighting (the first). Each has its attacker and opponent by
/// their saved numbers, with their home buildings' fields and their own, and the
/// attacker's state number. An opponent named in the third list came out as an
/// interceptor. A record whose soldier, home or target is not in the save is left
/// out (FMT-SAV-3.7a, 3.5c, 3.5h).
pub fn saved_fights(save: &SaveGame) -> Vec<RestoredFight> {
    let duels = save.fight_duels.iter().map(|f| (f, true));
    let pairings = save.fight_pairings.iter().map(|f| (f, false));
    duels
        .chain(pairings)
        .filter_map(|(f, fighting)| fight(save, f, fighting))
        .collect()
}

/// The soldier with this id, if the save has him.
fn soldier(save: &SaveGame, id: Option<u64>) -> Option<&SavedSettler> {
    let id = id?;
    save.settlers[4].iter().find(|s| s.id == id)
}

/// One fight record, `fighting` for a duel.
fn fight(save: &SaveGame, f: &SavedFighters, fighting: bool) -> Option<RestoredFight> {
    let a = soldier(save, f.attacker)?;
    let opponent = match f.opponent {
        Some(_) => {
            let o = soldier(save, f.opponent)?;
            Some(RestoredOpponent {
                number: o.id as u32,
                home: building_field(save, o.soldier?.home)?,
                at: point(o.movement.field?),
                intercept: save
                    .fight_defenders
                    .iter()
                    .any(|d| d.interceptor == Some(o.id)),
            })
        }
        None => None,
    };
    Some(RestoredFight {
        attacker: a.id as u32,
        attacker_home: building_field(save, a.soldier?.home)?,
        attacker_at: point(a.movement.field?),
        attacker_sample: a.movement.fine_at,
        attacker_state: a.state,
        target: building_field(save, f.target)?,
        counter: f.counter,
        field: f.waiting.map(point),
        hit: f.hit_pending,
        fighting,
        opponent,
    })
}
