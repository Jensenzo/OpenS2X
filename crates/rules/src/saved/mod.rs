//! A game continued from a save of the original (`specs/FMT-savegame.md`,
//! FMT-SAV-2, 3): what `s2_assets::sav` has read, in the form
//! `World::restore` takes.

mod buildings;
mod fights;
mod settlers;
mod ships;
mod wares;
mod workers;

use std::collections::{HashMap, HashSet};

use s2_assets::s2m::{FieldPos, Map};
use s2_assets::sav::{SaveGame, SavedSettler, NO_ROUTE};
use s2_sim::{PlayerId, Restore, RestoredMilitarySettings, RestoredRoad, RestoredRouteCost, World};

use crate::{game_setup, RuleSet};

use buildings::buildings;
use ships::{finished_ships, ships_being_built};

pub use fights::saved_fights;
pub use settlers::{
    saved_builder_units, saved_builder_walks, saved_builders, saved_homeward, saved_requests,
    saved_steps,
};
pub use wares::{restored_wares, saved_products, saved_wares};
pub use workers::{
    saved_workers_back, saved_workers_back_fine, saved_workers_on_way, saved_workers_outdoors,
    saved_workers_resting, saved_workers_waiting, saved_workers_working,
};

/// A game continued from a save read by [`s2_assets::sav`] (FMT-SAV-2, 3).
///
/// The world is made from the save's map part, with no headquarters placed.
/// `World::restore` then puts back the buildings, flags, roads, territory and
/// exploration, the workers the buildings name, the carriers and donkeys the
/// streets name with their numbers, the packages with their destinations and
/// orders, the ships being built and the statistics. Settlers no list names go
/// home (3.5a). What the save is only partly read for is in Q-204 and Q-257.
pub fn restore_game(
    save: &SaveGame,
    rules: &RuleSet,
) -> Result<(World, s2_sim::RestoreReport), String> {
    let map = save
        .map
        .as_ref()
        .ok_or("the save's map part did not read")?;
    let mut setup = game_setup(map, rules, 0);
    setup.players.clear();
    let sim = rules.sim_rules()?;
    let mut world = World::new_game(s2_sim::rng::SIM_SEED as u64, map.terrain(), sim, &setup);
    let report = world.restore(&saved_state(save, map));
    Ok((world, report))
}

/// Everything `World::restore` takes from a save and its map part.
fn saved_state(save: &SaveGame, map: &Map) -> Restore {
    Restore {
        players: save
            .players
            .iter()
            .filter(|p| p.active)
            .map(|p| player(p.index))
            .collect(),
        tick: u64::try_from(map.logic.tick).unwrap_or(0),
        owners: map
            .territory
            .iter()
            .map(|&o| u8::try_from(o).ok().map(PlayerId))
            .collect(),
        explored: explored(map),
        buildings: buildings(save),
        flags: save
            .flags
            .iter()
            .map(|f| (player(f.owner), point(f.field)))
            .collect(),
        roads: roads(save),
        flag_bars: save
            .flags
            .iter()
            .filter(|f| f.bar >= 0)
            .map(|f| (point(f.field), i64::from(f.bar)))
            .collect(),
        wares: restored_wares(save),
        ships: ships_being_built(save),
        random: save.random.map(random_words),
        // `LogicSystem`'s counter (FMT-SAV-2.2).
        next_object: Some(map.logic.next_unique_id as u32),
        statistics: save
            .statistics
            .iter()
            .enumerate()
            .map(|(slot, series)| (player(slot as u32), series.clone()))
            .collect(),
        // The coins produced and the frags so far (FMT-SAV-3.11).
        totals: save
            .statistic_totals
            .iter()
            .enumerate()
            .map(|(slot, t)| (player(slot as u32), [t[0], t[1]]))
            .collect(),
        productivity_count: save.statistics_cycle,
        products: saved_products(save),
        homeward: saved_homeward(save),
        builders: saved_builders(save),
        workers_on_way: saved_workers_on_way(save),
        builder_units: saved_builder_units(save),
        workers_back: saved_workers_back(save),
        workers_working: saved_workers_working(save),
        workers_outdoors: saved_workers_outdoors(save),
        workers_waiting: saved_workers_waiting(save),
        workers_resting: saved_workers_resting(save),
        workers_back_fine: saved_workers_back_fine(save),
        builder_walks: saved_builder_walks(save),
        fights: saved_fights(save),
        steps: saved_steps(save),
        requests: save
            .request_cursor
            .map(|cursor| (saved_requests(save), cursor)),
        military_counters: save.military_counters,
        military_settings: military_settings(save),
        route_costs: route_costs(save),
        finished_ships: finished_ships(save),
    }
}

/// A field cursor as the simulation's point.
fn point(f: FieldPos) -> (u32, u32) {
    (f.x, f.y)
}

/// A player index of the save; one too large for a player becomes the largest,
/// which no game has.
fn player(index: u32) -> PlayerId {
    PlayerId(u8::try_from(index).unwrap_or(u8::MAX))
}

/// The field a settler stands on: the closing field of his movement, else the
/// current field of `Movement Rough` (FMT-SAV-3.5h).
fn current_field(s: &SavedSettler) -> Option<(u32, u32)> {
    s.movement.field.or(s.movement.rough[2]).map(point)
}

/// The field of the building with this id, if the save has it.
fn building_field(save: &SaveGame, id: Option<u64>) -> Option<(u32, u32)> {
    let id = id?;
    let building = save.buildings.iter().find(|b| b.id == id)?;
    Some(point(building.field))
}

/// For each field, the players who have explored it, one bit each.
fn explored(map: &Map) -> Vec<u8> {
    let mut explored = vec![0u8; map.territory.len()];
    for (index, layer) in map.exploration.iter().enumerate().take(8) {
        for (bits, &cell) in explored.iter_mut().zip(layer) {
            if cell > 0 {
                *bits |= 1 << index;
            }
        }
    }
    explored
}

/// The roads with the carriers and donkeys the streets name, where each stands
/// (FMT-SAV-3.5h) and their own ids, which they keep (FMT-SAV-2.2, 3.9).
fn roads(save: &SaveGame) -> Vec<RestoredRoad> {
    let carriers: HashSet<u64> = save.settlers[2].iter().map(|s| s.id).collect();
    save.streets
        .iter()
        .map(|s| RestoredRoad {
            player: player(s.owner),
            path: s.fields.iter().copied().map(point).collect(),
            carrier: carriers.contains(&s.carriers[0]),
            donkey: carriers.contains(&s.carriers[1]),
            numbers: s
                .carriers
                .map(|id| carriers.contains(&id).then_some(id as u32)),
            standing: s.carriers.map(|id| {
                save.settlers[2]
                    .iter()
                    .find(|c| c.id == id)
                    .and_then(|c| c.movement.field)
                    .map(point)
            }),
            putting_down: s.carriers.map(|id| {
                save.settlers[2]
                    .iter()
                    .find(|c| c.id == id && c.state == s2_assets::sav::state::CARRIER_PUT_DOWN)
                    .and_then(|c| c.animation.put_down_left())
            }),
        })
        .collect()
}

/// The players' stored route costs, table k of player p the store of network
/// kind k; the flags are named by their network ids (FMT-SAV-3.9).
fn route_costs(save: &SaveGame) -> Vec<RestoredRouteCost> {
    let fields: HashMap<u64, (u32, u32)> =
        save.flags.iter().map(|f| (f.net, point(f.field))).collect();
    let mut out = Vec::new();
    for (p, tables) in save.routing.iter().enumerate() {
        for (kind, table) in (0u8..).zip(tables) {
            for node in table {
                let Some(&from) = fields.get(&node.from) else {
                    continue;
                };
                for &(other, cost) in &node.costs {
                    let Some(&to) = fields.get(&other) else {
                        continue;
                    };
                    out.push(RestoredRouteCost {
                        player: player(p as u32),
                        kind,
                        from,
                        to,
                        cost: (cost != NO_ROUTE).then_some(cost),
                    });
                }
            }
        }
    }
    out
}

/// Each player's military settings (FMT-SAV-6.11).
fn military_settings(save: &SaveGame) -> Vec<(PlayerId, RestoredMilitarySettings)> {
    save.players
        .iter()
        .map(|p| {
            let m = &p.military;
            let settings = RestoredMilitarySettings {
                recruit_count: m.recruit_count.max(0.0) as u32,
                allocation: [m.near, m.medium, m.far],
                attack: m.attack,
                defenders: m.intercepting,
                prefer_strong: m.defense_type == 1,
            };
            (player(p.index), settings)
        })
        .collect()
}

/// FMT-SAV-3.2, SIM-RNG-2.3: the generator's 8 bytes as its two words, the
/// state first, then the seed (little-endian; the order read from the
/// samples, whose second word is the seed 0x5432ACE0 of SIM-RNG-2.1).
pub fn random_words(bytes: [u8; 8]) -> [u32; 2] {
    let word = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    [word(0), word(4)]
}

/// FMT-SAV-3.10a: the save's active computer players as `(slot, profile)`
/// for the AI (`s2_ai::AiSystem::activate_all`): the saved profile is the
/// AI's profile number (3 for "Hard", UI-SETUP-2.5); one outside 1 to 3 is
/// left out. Their records follow with `s2_ai::AiSystem::take_over`.
pub fn computer_players(save: &SaveGame) -> Vec<(PlayerId, u8)> {
    save.computer_players
        .iter()
        .filter_map(|c| {
            let slot = u8::try_from(c.slot).ok()?;
            let profile = u8::try_from(c.profile)
                .ok()
                .filter(|p| (1..=3).contains(p))?;
            Some((PlayerId(slot), profile))
        })
        .collect()
}
