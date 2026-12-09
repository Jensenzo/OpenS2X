//! Starting a new game: what the simulation needs from a map and from the
//! players of the setup screen.

use s2_assets::s2m::{self, Map};
use s2_sim::{GameSetup, Ground, MapDeposit, PlayerId, World};

use crate::{grow_ticks, RuleSet, GROWING_SPEED};

/// A new game on `map` (ECO-HQ): one player per start position, player `i`
/// on start position `i`, with the start resources setting
/// `start_resources` (0 to 3). Player 0 is the local player.
pub fn new_game(
    seed: u64,
    map: &Map,
    rules: &RuleSet,
    start_resources: u8,
) -> Result<World, String> {
    Ok(World::new_game(
        seed,
        map.terrain(),
        rules.sim_rules()?,
        &game_setup(map, rules, start_resources),
    ))
}

/// A player of a game as the start gives it: its entry, the start position
/// it plays from (UI-SETUP-2.1), tribe, colour and team, and its AI profile if
/// a computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupPlayer {
    pub player: PlayerId,
    pub start: usize,
    pub tribe: u8,
    /// FMT-S2M-2.6: 0..7, its own index unless a map says otherwise; two
    /// players may share one.
    pub colour: u8,
    pub team: i8,
    pub profile: Option<u8>,
}

/// The setup of a game with these players, each on its entry's start position,
/// with its tribe and team (UI-SETUP-2.1).
pub fn setup_of_players(
    map: &Map,
    rules: &RuleSet,
    start_resources: u8,
    players: &[SetupPlayer],
) -> GameSetup {
    let mut setup = game_setup(map, rules, start_resources);
    let positions = std::mem::take(&mut setup.players);
    setup.players = players
        .iter()
        .filter_map(|s| positions.get(s.start).map(|&(_, at)| (s.player, at)))
        .collect();
    setup.tribes = players.iter().map(|s| (s.player, s.tribe as i8)).collect();
    setup.teams = players.iter().map(|s| (s.player, s.team)).collect();
    setup
}

/// The setup of [`new_game`]: players on the map's start positions, its
/// deposits, ground types and resources.
pub fn game_setup(map: &Map, rules: &RuleSet, start_resources: u8) -> GameSetup {
    let players = map
        .info
        .start_positions
        .iter()
        // FMT-S2M-2.2: the original keeps at most the first 6.
        .take(6)
        .enumerate()
        .map(|(i, p)| (PlayerId(i as u8), (p.x, p.y)))
        .collect();
    GameSetup {
        players,
        start_resources,
        local_player: PlayerId(0),
        deposits: rules.map_deposits(map),
        ground: rules.ground(map),
        resources: map
            .resources
            .iter()
            .map(|r| {
                (r.good != s2m::NO_GOOD && r.amount > 0).then(|| s2_sim::FieldResource {
                    good: r.good,
                    amount: u8::try_from(r.amount).unwrap_or(u8::MAX),
                })
            })
            .collect(),
        // TRN-FREE-5.5b, Q-051: every player is a Roman until the setup
        // says otherwise.
        tribes: Vec::new(),
        // MIL-SOL-3.1: no teams, everyone is an enemy.
        teams: Vec::new(),
        // SHIP-1.1: the positions the map lists on its land continents.
        // SIM-START-3.1: each player on its own start position.
        shuffle_starts: false,
        // ECO-HQ-3.6: fog of war On, as a new game opens.
        fog_of_war_off: false,
        // SIM-START-4.5: the counter is set to the map file's next id
        // (FMT-S2M-3.1), its low 32 bits.
        next_object: map.logic.next_unique_id as u32,
        // FMT-S2M-5.5: accumulator, rate, then the cell cursor's x and y.
        respawn: s2_sim::Respawn {
            accumulator: map.animal_respawn.counter,
            rate: map.animal_respawn.target_population,
            cursor: (
                u32::try_from(map.animal_respawn.timer[0]).unwrap_or(0),
                u32::try_from(map.animal_respawn.timer[1]).unwrap_or(0),
            ),
        },
        // FMT-S2M-4.9: the stored continent layer, as loaded, and the
        // positions of the land continents.
        continents: map.continent_of.clone(),
        land_spots: map
            .continents
            .iter()
            .filter(|c| !c.is_water)
            .map(|c| {
                (
                    c.index as i32,
                    c.positions.iter().map(|p| (p.x, p.y)).collect(),
                )
            })
            .collect(),
        harbour_spots: map
            .continents
            .iter()
            .filter(|c| !c.is_water)
            .flat_map(|c| c.positions.iter().map(|p| (p.x, p.y)))
            .collect(),
        // TRN-CARRY-7.1, GFX-OBJ-1.4a: every doodad of the three lists on its
        // sample, with its type's delete-by-street switch (on unless a
        // script turns it off).
        map_doodads: [
            &map.doodads.non_blocking,
            &map.doodads.unknown,
            &map.doodads.blocking,
        ]
        .into_iter()
        .flatten()
        .map(|d| s2_sim::MapDoodad {
            sample: (d.position.x, d.position.y),
            by_street: rules
                .doodads
                .get(d.type_id)
                .and_then(|t| t.delete_by_street)
                .unwrap_or(true),
        })
        .collect(),
        // FMT-S2M-5.4: each animal on the field it is on.
        animals: map
            .animals
            .iter()
            .map(|a| {
                let field = |p: &s2m::FieldPos| (p.x, p.y);
                // ECO-FOOD-5.13: the record's state and counter; a walking
                // animal's path is stored destination first, entry `index`
                // the step in progress (FMT-S2M-5.4).
                let walk = a
                    .path
                    .as_ref()
                    .filter(|_| a.counters[0] == 2)
                    .and_then(|p| {
                        let index = p.index as usize;
                        let step = field(p.fields.get(index)?);
                        let rest = p.fields[..index].iter().rev().map(field).collect();
                        let progress = s2_sim::float::Bits::bits(a.progress.max(0.0));
                        Some((step, progress, rest))
                    });
                s2_sim::MapAnimal {
                    kind: a.type_id,
                    field: field(&a.position),
                    home: field(&a.home),
                    state: a.counters[0],
                    counter: a.counters[1],
                    walk,
                    // ECO-FOOD-5.13: the step in progress at the record's rate.
                    step_rate: s2_sim::float::Bits::bits(a.progress_per_tick.max(0.0)),
                    // ECO-FOOD-5.14a: the walk's start clock.
                    walk_start: s2_sim::float::Bits::bits(a.walk_start),
                }
            })
            .collect(),
    }
}

/// A test world on `map` with the rules of `rules`, in which `owner` owns
/// and has explored every field, as the ECO-PLACE and TRN-ROAD test cases
/// assume.
pub fn new_world(seed: u64, map: &Map, rules: &RuleSet, owner: PlayerId) -> Result<World, String> {
    Ok(World::with_map(
        seed,
        map.terrain(),
        rules.sim_rules()?,
        owner,
    ))
}

impl RuleSet {
    /// The forester's view of each field's terrain (ECO-OUT-4.3, 4.5).
    pub fn ground(&self, map: &Map) -> Vec<Ground> {
        map.patterns
            .iter()
            .map(|&id| match self.patterns.get(id) {
                Some(p) => Ground {
                    plantable: !p.for_mining.unwrap_or(false) && !p.for_harbor.unwrap_or(false),
                    for_planting: p.for_planting.unwrap_or(false),
                    tree_type: p.tree_type.map(|t| t as u8),
                },
                None => Ground::default(),
            })
            .collect()
    }

    /// The map's deposits with the ticks each still needs to be ripe
    /// (ECO-OUT-6.1: 1.0 is fully grown).
    pub fn map_deposits(&self, map: &Map) -> Vec<MapDeposit> {
        map.deposits
            .iter()
            .map(|d| {
                let speed = self
                    .deposits
                    .get(d.type_id)
                    .and_then(|k| k.growing_speed)
                    .unwrap_or(GROWING_SPEED);
                let ripe_in = if d.size >= 1.0 {
                    0
                } else {
                    grow_ticks(f64::from(d.size), speed)
                };
                MapDeposit {
                    field: (d.field.x, d.field.y),
                    kind: d.type_id,
                    position: (d.position.x, d.position.y),
                    ripe_in,
                }
            })
            .collect()
    }
}
