//! The rule set in the simulation's own units ([`RuleSet::sim_rules`]), and what
//! the original has in its program instead of its scripts.

use std::collections::BTreeMap;

use s2_sim::{BuildingSize, BuildingType, DepositKind, Rules, Settings, WorkCycle};

use crate::model::{self, RuleSet};

/// The headquarters' base stock, by script global name, in the spec's order:
/// wares, then settlers (ECO-HQ-2.1).
pub const START_STOCK: [(&str, u32); 38] = [
    ("wood", 12),
    ("plank", 22),
    ("stone", 34),
    ("fish", 2),
    ("flesh", 3),
    ("bread", 4),
    ("beer", 3),
    ("coal", 8),
    ("iron", 8),
    ("axe", 3),
    ("saw", 1),
    ("pickaxe", 1),
    ("hammer", 8),
    ("shovel", 2),
    ("pot", 2),
    ("fishingRod", 3),
    ("scythe", 4),
    ("hatchet", 1),
    ("rollingPin", 1),
    ("spear", 1),
    ("sword", 3),
    ("shield", 3),
    ("boat", 6),
    ("good_helper", 26),
    ("good_constructor", 5),
    ("good_bulldozer", 3),
    ("good_woodcutter", 4),
    ("good_forester", 2),
    ("good_stonecutter", 2),
    ("good_hunter", 1),
    ("good_cabinetmaker", 2),
    ("good_miner", 5),
    ("good_smith", 2),
    ("good_locksmith", 1),
    ("good_scholar", 3),
    ("good_explorer", 1),
    // ECO-HQ-2.1: the settler `good_donkey`, not the ware `donkey`.
    ("good_donkey", 4),
    ("good_soldier0", 23),
];

/// The geologist's message for each good, by script global (ECO-SPC-3.3).
pub const FOUND_MESSAGES: [(&str, &str); 5] = [
    ("gold", "Found Gold!"),
    ("coal", "Found Coal!"),
    ("stone", "Found Stone!"),
    ("ironOre", "Found Iron Ore!"),
    ("water", "Found Water!"),
];

/// The foods a mine eats, in the order it eats them, by script global
/// (ECO-PROD-2.2).
pub const MINE_FOOD: [&str; 3] = ["fish", "bread", "flesh"];

/// The tool of each of the 12 priority slots, by script global (gripper, axe,
/// saw, pickaxe, hammer, shovel, pot, fishing rod, scythe, hatchet, rolling
/// pin, spear), and the ware group they belong to (ECO-PROD-7).
pub const TOOL_SLOTS: [&str; 12] = [
    "gripper",
    "axe",
    "saw",
    "pickaxe",
    "hammer",
    "shovel",
    "pot",
    "fishingRod",
    "scythe",
    "hatchet",
    "rollingPin",
    "spear",
];

pub const TOOLS_GROUP: &str = "tools";

/// The goods of the fourteen production counters, by script global, in the
/// counters' order (UI-GAME-8.5b, 8.5e).
pub const PRODUCTION_COUNTERS: [&str; 14] = [
    "wood", "plank", "stone", "food", "water", "beer", "coal", "ironOre", "gold", "iron", "coin",
    "tools", "weapons", "boat",
];

/// One distribution table: goods and (consumer, weight in thousandths).
pub type DistributionTable = (&'static [&'static str], &'static [(&'static str, u32)]);

/// ECO-DIST-2.1: the six distribution tables with their default weights in
/// thousandths, by script global: the goods whose orders use the table, and
/// the consumer building types (`construction` for sites).
pub const DISTRIBUTION: [DistributionTable; 6] = [
    (
        &["corn"],
        &[
            ("mill", 500),
            ("piggery", 300),
            ("donkeyBreeding", 200),
            ("brewery", 300),
        ],
    ),
    (&["iron"], &[("smithy", 800), ("locksmithery", 400)]),
    (
        &["water"],
        &[
            ("bakery", 600),
            ("brewery", 300),
            ("piggery", 200),
            ("donkeyBreeding", 300),
        ],
    ),
    (
        &["plank"],
        &[
            ("construction", 1000),
            ("locksmithery", 400),
            ("shipYard", 200),
        ],
    ),
    (
        &["fish", "flesh", "bread"],
        &[
            ("stoneMine", 300),
            ("coalMine", 500),
            ("ironMine", 700),
            ("goldMine", 1000),
        ],
    ),
    (
        &["coal"],
        &[("smithy", 800), ("smeltery", 600), ("mint", 1000)],
    ),
];

/// The key of a building under construction (ECO-DIST-2.1).
pub const CONSTRUCTION: &str = "construction";

/// The script global of the headquarters' building type (ECO-HQ-1.1).
pub const HEADQUARTERS: &str = "castle";

/// ECO-CAT-3 column "Cycle" = own: buildings with their own work cycle
/// (`ECO-food-mining.md`), by script global.
pub const OWN_CYCLES: [(&str, WorkCycle); 5] = [
    ("farm", WorkCycle::Farm),
    ("fisher", WorkCycle::Fisher),
    ("hunter", WorkCycle::Hunter),
    ("donkeyBreeding", WorkCycle::DonkeyFarm),
    ("shipYard", WorkCycle::Shipyard),
];

/// Which worker cycle a building type runs, from the data alone (ECO-CAT-3):
/// a mine by its size, an outdoor gatherer by a product the map's deposits
/// supply, a forester by a planting good without a product, every other
/// building with a worker and a product as a workshop.
fn work_cycle(rules: &RuleSet, building: &model::Building) -> WorkCycle {
    if let Some(&(_, cycle)) = OWN_CYCLES
        .iter()
        .find(|(name, _)| rules.id_named(name) == Some(building.id))
    {
        return cycle;
    }
    let product = building.goods.map(|a| a.good);
    let gathered = product
        .and_then(|p| rules.goods.get(p))
        .is_some_and(|g| g.deposits_enabled.is_some_and(|d| d != 0));
    match (building.worker, product, building.planting_good) {
        (None, ..) => WorkCycle::None,
        (Some(_), Some(_), _) if building.size == Some(model::BuildingSize::Mine) => {
            WorkCycle::Mine
        }
        (Some(_), Some(_), None) if gathered => WorkCycle::Gatherer,
        (Some(_), None, Some(_)) => WorkCycle::Forester,
        (Some(_), Some(_), _) => WorkCycle::Workshop,
        (Some(_), None, None) => WorkCycle::None,
    }
}

/// The tree kinds of tree types 0 to 3, by deposit name (ECO-OUT-4.5).
pub const TREE_FAMILIES: [&[&str]; 4] = [
    &["AfricanA", "OliveA", "PalmA", "CypressA"],
    &[
        "BirchA",
        "BirchB",
        "BirchC",
        "BroadLeafA",
        "BroadLeafB",
        "BroadLeafC",
    ],
    &["FirA", "FirB"],
    &["BroadLeafB", "FirB"],
];

/// The kind for any other tree type (ECO-OUT-4.5).
pub const DEFAULT_TREE: &str = "BirchA";

/// Growing start size and speed when the script sets none (ECO-OUT-1.4).
pub const GROWING_START: f64 = 0.1;

pub const GROWING_SPEED: f64 = 0.0009;

/// ECO-OUT-6.2: ticks for a deposit to grow from `size` to 1.0 or more,
/// adding `speed` per tick in 32-bit floating point (1001 for a tree from
/// 0.1). Counted here, so that the simulation keeps whole ticks.
pub fn grow_ticks(size: f64, speed: f64) -> u32 {
    let (mut size, speed) = (size as f32, speed as f32);
    if speed <= 0.0 {
        return if size >= 1.0 { 0 } else { u32::MAX };
    }
    let mut ticks = 0;
    while size < 1.0 {
        // A size so far below 1.0 that adding the speed no longer changes it
        // (a damaged map's) never ripens; every size of a real map moves.
        if size + speed == size || ticks == u32::MAX {
            return u32::MAX;
        }
        size += speed;
        ticks += 1;
    }
    ticks
}

/// TRN-FREE-5.5a: the `bp_setConstructionPosition` offsets by tribe and
/// index, truncated toward zero to whole samples; unset ones are (0, 0).
fn construction_positions(building: &model::Building) -> [[(i32, i32); 4]; 3] {
    let mut positions = [[(0, 0); 4]; 3];
    for p in &building.construction_positions {
        if let Some(slot) = positions
            .get_mut(p.tribe as usize)
            .and_then(|t| t.get_mut(p.index as usize))
        {
            *slot = (p.x.trunc() as i32, p.y.trunc() as i32);
        }
    }
    positions
}

impl RuleSet {
    /// Building types with a plot size (`bp_setSize`), for the simulation.
    /// Types without one (the construction-site entry) are left out.
    pub fn building_types(&self) -> Vec<BuildingType> {
        self.buildings
            .iter()
            .filter_map(|building| {
                let size = match building.size? {
                    model::BuildingSize::Small => BuildingSize::Small,
                    model::BuildingSize::Medium => BuildingSize::Medium,
                    model::BuildingSize::Large => BuildingSize::Large,
                    model::BuildingSize::Mine => BuildingSize::Mine,
                    model::BuildingSize::Harbor => BuildingSize::Harbor,
                };
                let amounts = |list: &[model::Amount]| {
                    list.iter().map(|a| (a.good, a.count)).collect::<Vec<_>>()
                };
                Some(BuildingType {
                    id: building.id,
                    size,
                    frame_costs: amounts(&building.frame_costs),
                    costs: amounts(&building.costs),
                    territory_range: building.territory_range.unwrap_or(0),
                    explore_radius: building.explore_radius.unwrap_or(0),
                    soldier_limit: building.soldier_limit.unwrap_or(0),
                    worker: building.worker,
                    // ECO-REQ-1.4: default 1.
                    worker_limit: building.worker_limit.unwrap_or(1),
                    warehouse: building.depot.is_some_and(|d| d != 0),
                    // ECO-REQ-4.1: only the sign matters; default 500.
                    instant: building.construction_time.is_some_and(|t| t <= 0.0),
                    product: building.goods.map(|a| a.good),
                    // ECO-WORK-2.1: a timed action lasts ceil(duration).
                    production_ticks: building
                        .production_time
                        .map_or(0, |t| t.max(0.0).ceil() as u32),
                    stock_limit: building.stock_limit,
                    // ECO-OUT-1.1: default 4.
                    working_radius: building.working_radius.unwrap_or(4),
                    cycle: work_cycle(self, building),
                    second_product: building.second_goods.map(|a| a.good),
                    switchable: building.switchable_production.unwrap_or(false),
                    catapult: building.catapult.unwrap_or(false),
                    planting_good: building.planting_good,
                    spawn: building.spawn.is_some_and(|s| s != 0),
                    construction_positions: construction_positions(building),
                    // ECO-CAT-2.4: the door offset per tribe.
                    doors: [
                        model::Tribe::Romans,
                        model::Tribe::Africans,
                        model::Tribe::Chinese,
                    ]
                    .map(|tribe| {
                        building
                            .door_directions
                            .iter()
                            .find(|&&(t, _)| t == tribe)
                            .map(|&(_, d)| d as u8)
                    }),
                    upgrade_to: self
                        .military
                        .building_upgrades
                        .iter()
                        .find(|&&(from, _)| from == building.id)
                        .map(|&(_, to)| to),
                })
            })
            .collect()
    }
}

impl RuleSet {
    /// What the simulation takes from the scripts, in its own units. Fails
    /// naming the first setting the scripts left unset.
    pub fn sim_rules(&self) -> Result<Rules, String> {
        let settings = self.sim_settings()?;
        let start_stock = self.start_stock()?;
        let good = |name: &str| self.good_id(name);
        Ok(Rules {
            recipes: self.recipes(),
            building_types: self.building_types(),
            transport_priorities: self
                .goods
                .iter()
                .filter_map(|good| Some((good.id, good.transport_priority?)))
                .collect(),
            settings,
            headquarters: self
                .id_named(HEADQUARTERS)
                .filter(|&id| self.buildings.contains(id)),
            start_stock,
            plank: good("plank"),
            stone: good("stone"),
            goods: self.good_rules(),
            roles: self.roles(),
            deposit_kinds: self.deposit_kinds(),
            tree_families: TREE_FAMILIES
                .iter()
                .map(|names| names.iter().filter_map(|n| self.deposit_named(n)).collect())
                .collect(),
            default_tree: self.deposit_named(DEFAULT_TREE),
            production: s2_sim::ProductionRules {
                mine_food: MINE_FOOD.iter().filter_map(|n| good(n)).collect(),
                tool_slots: TOOL_SLOTS.iter().filter_map(|n| good(n)).collect(),
                tools_group: good(TOOLS_GROUP),
            },
            ship: self.ship_rules(&settings),
            distribution: self.distribution(),
            construction: self.id_named(CONSTRUCTION),
            specialists: self.specialist_rules(),
            animals: self.animal_kinds(),
            military: self.military_rules(),
        })
    }

    /// The good a script global holds (`good_plank`).
    fn good_id(&self, global: &str) -> Option<u32> {
        self.id_named(global).filter(|&id| self.goods.contains(id))
    }

    /// The settings; the first one left unset as the error.
    fn sim_settings(&self) -> Result<Settings, String> {
        let settings = &self.settings;
        let missing = |name: &str| format!("the scripts do not set {name}");
        // TRN-MOVE-1.1: progress per tick in millionths of a step.
        let speed = settings
            .settler_speed
            .ok_or_else(|| missing("cfg_setSettlerSpeed"))?;
        // Timed actions last ceil(duration) ticks (ECO-WORK-2.1).
        let ticks = |value: Option<f64>, name: &str| {
            value
                .map(|v| v.ceil().max(0.0) as u32)
                .ok_or_else(|| missing(name))
        };
        Ok(Settings {
            settler_speed: (speed * 1_000_000.0).round() as u32,
            pickup_ticks: ticks(settings.pickup_time, "cfg_setPickupTime")?,
            drop_ticks: ticks(settings.drop_time, "cfg_setDropTime")?,
            flag_package_limit: settings
                .flag_package_limit
                .ok_or_else(|| missing("cfg_setFlagPackageLimit"))?,
            bulldoze_ticks: ticks(settings.bulldoze_time, "cfg_setBulldozeTime")?,
            construct_ticks: ticks(settings.construct_time, "cfg_setConstructTime")?,
            fishing_distance: settings
                .fishing_distance
                .ok_or_else(|| missing("cfg_setFishingDistance"))?,
            // MIL-CON-5.4: whole ticks per unit; 11 in the shipped game.
            catapult_turn_ticks: settings
                .catapult_rotation_time_factor
                .map_or(11, |f| f.round().max(0.0) as u32),
            catapult_flight_ticks: settings
                .catapult_flight_time_factor
                .map_or(11, |f| f.round().max(0.0) as u32),
            // TRN-CARRY-7.1: a doodad the scripts define.
            skeleton_doodad: settings
                .settler_skeleton_doodad
                .filter(|&d| self.doodads.contains(d)),
        })
    }

    /// What a headquarters starts with, by `START_STOCK`'s names.
    fn start_stock(&self) -> Result<Vec<(u32, u32)>, String> {
        START_STOCK
            .iter()
            .map(|&(name, count)| {
                let good = self
                    .good_id(name)
                    .ok_or_else(|| format!("the scripts define no good {name}"))?;
                Ok((good, count))
            })
            .collect()
    }

    /// Each good with its costs, rest and counter.
    fn good_rules(&self) -> BTreeMap<u32, s2_sim::GoodRules> {
        self.goods
            .iter()
            .map(|g| {
                let rules = s2_sim::GoodRules {
                    costs: g.costs.iter().map(|a| (a.good, a.count)).collect(),
                    // ECO-WORK-3.9: over when the counter is greater than
                    // the rest time.
                    rest_ticks: g.rest_time.map_or(0, |r| r.max(0.0).floor() as u32 + 1),
                    gathered: g.deposits_enabled.is_some_and(|d| d != 0),
                    resource: g.fields_enabled.is_some_and(|d| d != 0),
                    kind: match g.good_type {
                        // Q-033: a good without gp_setType is a ware.
                        Some(model::GoodType::Ware) | None => s2_sim::GoodKind::Ware,
                        Some(model::GoodType::Settler) => s2_sim::GoodKind::Settler,
                        Some(model::GoodType::Group) => s2_sim::GoodKind::Group,
                        Some(model::GoodType::Invalid) => s2_sim::GoodKind::Other,
                    },
                    // UI-GAME-8.5e: a good with a group counts as its group.
                    production_counter: PRODUCTION_COUNTERS
                        .iter()
                        .position(|&name| {
                            let counter = self.id_named(name);
                            counter.is_some() && counter == Some(g.group.unwrap_or(g.id))
                        })
                        .map(|counter| counter as u8),
                };
                (g.id, rules)
            })
            .collect()
    }

    /// The professions and the coin the simulation knows by what they do.
    fn roles(&self) -> s2_sim::Roles {
        let good = |name: &str| self.good_id(name);
        s2_sim::Roles {
            helper: good("good_helper"),
            builder: good("good_constructor"),
            leveller: good("good_bulldozer"),
            donkey: good("good_donkey"),
            coin: good("coin"),
            boat_carrier: good("good_shipHelper"),
        }
    }

    /// A project's recipes (`reborn.bp_addInput`); none in the original's scripts.
    fn recipes(&self) -> BTreeMap<u32, Vec<(u32, u32)>> {
        self.buildings
            .iter()
            .filter(|b| !b.inputs.is_empty())
            .map(|b| (b.id, b.inputs.iter().map(|a| (a.good, a.count)).collect()))
            .collect()
    }

    /// The kinds of trees, rocks and fields.
    fn deposit_kinds(&self) -> Vec<DepositKind> {
        self.deposits
            .iter()
            .map(|d| DepositKind {
                id: d.id,
                good: d.good,
                next: d.next_deposit,
                // TRN-FREE-5.2: 1 for trees and small stones.
                elevation: d
                    .elevation_size
                    .map_or(1, |e| u32::try_from(e).unwrap_or(1)),
                grow_ticks: grow_ticks(
                    d.growing_start_size.unwrap_or(GROWING_START),
                    d.growing_speed.unwrap_or(GROWING_SPEED),
                ),
                blocking: d.blocking.unwrap_or(false),
                // TRN-FREE-5.4: default on.
                random_offset: d.random_fine_pos_offset.unwrap_or(true),
                life_time: d
                    .life_time
                    .filter(|&t| t > 0)
                    .map(|t| u32::try_from(t).unwrap_or(u32::MAX)),
                needs_plantable: d.needs_plantable_pattern.unwrap_or(false),
            })
            .collect()
    }

    /// The shares of the distribution tables, by the names in `DISTRIBUTION`.
    fn distribution(&self) -> Vec<s2_sim::DistributionRules> {
        DISTRIBUTION
            .iter()
            .map(|&(goods, entries)| {
                let goods: Vec<u32> = goods.iter().filter_map(|n| self.good_id(n)).collect();
                let mut entries: Vec<(u32, u32)> = entries
                    .iter()
                    .filter_map(|&(n, w)| Some((self.id_named(n)?, w)))
                    .collect();
                // A project's consumers of the table's goods
                // (`reborn.dist_addConsumer`), after the original's, once
                // each; none in the original's scripts.
                for &(g, building, weight) in &self.dist_consumers {
                    if goods.contains(&g) && !entries.iter().any(|&(k, _)| k == building) {
                        entries.push((building, weight));
                    }
                }
                s2_sim::DistributionRules { goods, entries }
            })
            .collect()
    }

    /// The game animals.
    fn animal_kinds(&self) -> Vec<s2_sim::AnimalKind> {
        self.animals
            .iter()
            .map(|a| {
                let mut kind = s2_sim::AnimalKind::new(a.id);
                // -1 when `an_setRange` is not called.
                kind.range = a.range.map_or(-1, |r| r as i32);
                kind.move_distance = a.move_distance.unwrap_or(kind.move_distance);
                if let Some(speed) = a.movement_speed {
                    kind.speed = (speed * 1_000_000.0).round() as u32;
                }
                kind.avoid_buildings = a.avoid_buildings.unwrap_or(true);
                if let Some(f) = a.idle_time_factor {
                    kind.idle_thousandths = (f * 1000.0).round().max(0.0) as u32;
                }
                kind
            })
            .collect()
    }

    /// The soldiers' ranks, their health and the length of a round.
    fn military_rules(&self) -> s2_sim::MilitaryRules {
        s2_sim::MilitaryRules {
            soldiers: self.military.soldiers,
            max_health: self
                .military
                .soldier_max_health
                .map(|h| h.map_or(0, |h| u32::try_from(h).unwrap_or(0))),
            fighting_ticks: self
                .military
                .fighting_time
                .map_or(0, |t| t.max(0.0).ceil() as u32),
        }
    }

    /// ECO-SPC: the geologist's and scout's professions, the sign table
    /// (`si_addSignDoodadId`) with each sign doodad's lifetime, and the
    /// message for each good a geologist reports (ECO-SPC-3.3).
    fn specialist_rules(&self) -> s2_sim::SpecialistRules {
        let good = |name: &str| self.good_id(name);
        s2_sim::SpecialistRules {
            geologist: good("good_scholar"),
            scout: good("good_explorer"),
            water: good("water"),
            signs: self
                .signs
                .iter()
                .map(|s| s2_sim::SignRule {
                    good: s.good,
                    threshold: s.threshold,
                    doodad: s.doodad,
                    life_time: self
                        .doodads
                        .get(s.doodad)
                        .and_then(|d| d.life_time)
                        .filter(|&t| t > 0)
                        .map(|t| u32::try_from(t).unwrap_or(u32::MAX)),
                })
                .collect(),
            found: FOUND_MESSAGES
                .iter()
                .filter_map(|&(name, text)| Some((good(name)?, text)))
                .collect(),
        }
    }

    /// Planks of the ship's frame and main part and the ticks of one work step
    /// (ECO-FOOD-7.4).
    fn ship_rules(&self, settings: &Settings) -> s2_sim::ShipRules {
        let plank = self.id_named("plank");
        let planks = |list: &[model::Amount]| {
            list.iter()
                .filter(|a| Some(a.good) == plank)
                .map(|a| a.count)
                .sum()
        };
        s2_sim::ShipRules {
            // SHIP-3.1: progress per tick, in millionths of a step.
            speed: self
                .ship
                .speed
                .map_or(0, |v| (v.max(0.0) * 1_000_000.0).round() as u32),
            stock_limit: self.ship.stock_limit.unwrap_or(0),
            frame_planks: planks(&self.ship.frame_costs),
            main_planks: planks(&self.ship.costs),
            // ECO-FOOD-7.4: the ship's own construct time, else the
            // construction time.
            construct_ticks: self
                .ship
                .construct_time
                .map_or(settings.construct_ticks, |t| t.ceil().max(0.0) as u32),
        }
    }

    /// The id of the deposit type with this name.
    pub fn deposit_named(&self, name: &str) -> Option<u32> {
        self.deposits
            .iter()
            .find(|d| d.name.as_deref() == Some(name))
            .map(|d| d.id)
    }
}
