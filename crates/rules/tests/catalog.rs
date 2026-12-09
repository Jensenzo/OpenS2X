//! Every value of `specs/ECO-buildings-catalog.md` (ECO-CAT-2 to 6) checked
//! against what the property scripts of the player's install load, and the
//! cycle the simulation derives for each building (ECO-CAT-3 "Cycle").
//! Skipped (passes) when `S2_GAME_DIR` is not set.

use s2_assets::{GameDir, GameDirError};
use s2_rules::model::{BuildingSize as Size, GoodType};
use s2_rules::RuleSet;
use s2_sim::WorkCycle as C;

fn rules() -> Option<RuleSet> {
    match GameDir::from_env() {
        Ok(dir) => Some(s2_rules::load(&dir).unwrap_or_else(|e| panic!("{e}")).0),
        Err(GameDirError::NotSet) => {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

type List = &'static [(&'static str, u32)];

/// One row of ECO-CAT-2 and ECO-CAT-3.
struct Row {
    global: &'static str,
    id: u32,
    size: Size,
    frame: List,
    main: List,
    /// ECO-CAT-2 "Work ticks" (the building complete); None = not built.
    work: Option<u32>,
    worker: Option<&'static str>,
    product: Option<&'static str>,
    second: Option<&'static str>,
    stock: Option<u32>,
    prod_time: Option<u32>,
    radius: Option<u32>,
    cycle: C,
}

const fn row(
    global: &'static str,
    id: u32,
    size: Size,
    frame: List,
    main: List,
    work: Option<u32>,
) -> Row {
    Row {
        global,
        id,
        size,
        frame,
        main,
        work,
        worker: None,
        product: None,
        second: None,
        stock: None,
        prod_time: None,
        radius: None,
        cycle: C::None,
    }
}

impl Row {
    const fn works(
        mut self,
        worker: &'static str,
        product: Option<&'static str>,
        prod_time: u32,
        cycle: C,
    ) -> Self {
        self.worker = Some(worker);
        self.product = product;
        self.prod_time = Some(prod_time);
        self.cycle = cycle;
        self
    }
    const fn worker(mut self, worker: &'static str) -> Self {
        self.worker = Some(worker);
        self
    }
    const fn stock(mut self, n: u32) -> Self {
        self.stock = Some(n);
        self
    }
    const fn radius(mut self, n: u32) -> Self {
        self.radius = Some(n);
        self
    }
    const fn second(mut self, g: &'static str) -> Self {
        self.second = Some(g);
        self
    }
}

const P: &str = "plank";
const S: &str = "stone";

#[expect(clippy::too_many_lines)]
fn table() -> Vec<Row> {
    use Size::*;
    vec![
        row("castle", 0xF6E26CB3, Large, &[], &[], None),
        row(
            "woodCutter",
            0x5A926FA3,
            Small,
            &[(P, 1)],
            &[(P, 1)],
            Some(442),
        )
        .works("good_woodcutter", Some("wood"), 55, C::Gatherer)
        .radius(6),
        row(
            "forester",
            0x3FF43D23,
            Small,
            &[(P, 1)],
            &[(P, 1)],
            Some(442),
        )
        .works("good_forester", None, 55, C::Forester)
        .radius(6),
        row(
            "stonePit",
            0x043185F3,
            Small,
            &[(P, 1)],
            &[(P, 1)],
            Some(442),
        )
        .works("good_stonecutter", Some("stone"), 55, C::Gatherer)
        .radius(8),
        row("fisher", 0x3EF3BC43, Small, &[(P, 1)], &[(P, 1)], Some(442))
            .works("good_fisher", Some("fish"), 333, C::Fisher)
            .radius(8),
        row("hunter", 0x3C10E223, Small, &[(P, 1)], &[(P, 1)], Some(442))
            .works("good_hunter", Some("flesh"), 55, C::Hunter)
            .radius(8),
        row("spring", 0xC2C7C303, Small, &[(P, 1)], &[(P, 1)], Some(442))
            .works("good_helper", Some("water"), 333, C::Workshop)
            .stock(6),
        row(
            "watchTower",
            0x281F0783,
            Small,
            &[(P, 2)],
            &[(P, 2)],
            Some(882),
        )
        .worker("good_explorer"),
        row(
            "barracks",
            0xA7BBC573,
            Small,
            &[(P, 1)],
            &[(P, 1)],
            Some(442),
        )
        .stock(1),
        row(
            "guardHouse",
            0x12E67603,
            Small,
            &[(P, 2)],
            &[(S, 3)],
            Some(1101),
        )
        .stock(2),
        row(
            "tower",
            0x7D00B493,
            Medium,
            &[(P, 3)],
            &[(S, 5)],
            Some(1760),
        )
        .stock(4),
        row(
            "fortress",
            0x8C137E93,
            Large,
            &[(P, 4)],
            &[(S, 7)],
            Some(2419),
        )
        .stock(6),
        row(
            "ironMine",
            0x18282BD3,
            Mine,
            &[(P, 2)],
            &[(P, 2)],
            Some(882),
        )
        .works("good_miner", Some("ironOre"), 333, C::Mine)
        .stock(6)
        .radius(3),
        row(
            "goldMine",
            0x154C1DAE,
            Mine,
            &[(P, 2)],
            &[(P, 2)],
            Some(882),
        )
        .works("good_miner", Some("gold"), 333, C::Mine)
        .stock(6)
        .radius(3),
        row(
            "coalMine",
            0x9B027DAE,
            Mine,
            &[(P, 2)],
            &[(P, 2)],
            Some(882),
        )
        .works("good_miner", Some("coal"), 333, C::Mine)
        .stock(6)
        .radius(3),
        row(
            "stoneMine",
            0x6222A09E,
            Mine,
            &[(P, 2)],
            &[(P, 2)],
            Some(882),
        )
        .works("good_miner", Some("stone"), 333, C::Mine)
        .stock(6)
        .radius(3),
        row(
            "sawMill",
            0x918FF373,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_cabinetmaker", Some("plank"), 333, C::Workshop)
        .stock(6),
        row("mill", 0xF7E2ED93, Medium, &[(P, 2)], &[(S, 2)], Some(882))
            .works("good_miller", Some("flour"), 333, C::Workshop)
            .stock(6),
        row(
            "bakery",
            0x0AF7BB13,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_baker", Some("bread"), 333, C::Workshop)
        .stock(6),
        row(
            "slaughterHouse",
            0x5C5E9743,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_slaughter", Some("flesh"), 333, C::Workshop)
        .stock(6),
        row(
            "smeltery",
            0x154551B3,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_smelter", Some("iron"), 333, C::Workshop)
        .stock(6),
        row(
            "locksmithery",
            0xFAADA31E,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_locksmith", Some("tools"), 333, C::Workshop)
        .stock(6),
        row(
            "smithy",
            0xB779AB83,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_smith", Some("sword"), 333, C::Workshop)
        .second("shield")
        .stock(6),
        row("mint", 0xBC203663, Medium, &[(P, 2)], &[(S, 2)], Some(882))
            .works("good_coiner", Some("coin"), 333, C::Workshop)
            .stock(6),
        row(
            "brewery",
            0xFBCA3A8E,
            Medium,
            &[(P, 2)],
            &[(S, 2)],
            Some(882),
        )
        .works("good_brewer", Some("beer"), 333, C::Workshop)
        .stock(6),
        row(
            "shipYard",
            0x78F8184E,
            Medium,
            &[(P, 2)],
            &[(S, 3)],
            Some(1101),
        )
        .works("good_shipBuilder", Some("boat"), 333, C::Shipyard)
        .second("boat")
        .stock(6)
        .radius(8),
        row(
            "depot",
            0xB3965083,
            Medium,
            &[(P, 4)],
            &[(S, 3)],
            Some(1542),
        ),
        row(
            "catapult",
            0xA1445EF3,
            Medium,
            &[(P, 3)],
            &[(P, 1), (S, 2)],
            Some(1322),
        )
        .worker("good_helper")
        .stock(4)
        .radius(12),
        row("farm", 0x07F63873, Large, &[(P, 3)], &[(S, 3)], Some(1322))
            .works("good_farmer", Some("corn"), 83, C::Farm)
            .radius(2),
        row(
            "piggery",
            0xA6C72EDE,
            Large,
            &[(P, 3)],
            &[(S, 3)],
            Some(1322),
        )
        .works("good_pigfarmer", Some("pig"), 333, C::Workshop)
        .stock(6),
        row(
            "donkeyBreeding",
            0x1F0FCD1E,
            Large,
            &[(P, 3)],
            &[(S, 3)],
            Some(1322),
        )
        .works("good_donkeyBreeder", Some("donkey"), 333, C::DonkeyFarm)
        .stock(6),
        row(
            "harbor",
            0xCF526FF3,
            Harbor,
            &[(P, 4)],
            &[(S, 6)],
            Some(2200),
        ),
    ]
}

fn building<'a>(rules: &'a RuleSet, global: &str) -> &'a s2_rules::model::Building {
    rules
        .buildings
        .get(rules.id_named(global).unwrap())
        .unwrap()
}

fn good(rules: &RuleSet, global: &str) -> u32 {
    rules
        .id_named(global)
        .filter(|&id| rules.goods.contains(id))
        .unwrap_or_else(|| panic!("no good {global}"))
}

fn amounts(rules: &RuleSet, list: List) -> Vec<(u32, u32)> {
    list.iter().map(|&(g, n)| (good(rules, g), n)).collect()
}

// ECO-CAT T1: 33 building types, 32 with a size.
// spec: ECO-CAT-1.1, ECO-CAT-2.1 (ECO-CAT T1)
#[test]
fn the_building_types_of_the_install() {
    let Some(rules) = rules() else { return };
    assert_eq!(rules.buildings.len(), 33);
    assert_eq!(
        rules.buildings.iter().filter(|b| b.size.is_some()).count(),
        32
    );
    assert_eq!(table().len(), 32);
    let site = rules.id_named("construction").unwrap();
    assert_eq!(site, 0x4A2CE4DE);
    assert_eq!(rules.buildings.get(site).unwrap().size, None);
    // The simulation's types skip the construction site (no size).
    assert_eq!(rules.building_types().len(), 32);
}

// ECO-CAT-2, 3: every building row.
#[test]
fn catalog_rows_match_the_scripts_and_the_derived_cycle() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    for r in table() {
        let name = r.global;
        assert_eq!(rules.id_named(name), Some(r.id), "{name}: id");
        let b = rules
            .buildings
            .get(r.id)
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(b.size, Some(r.size), "{name}: size");
        let amt =
            |l: &[s2_rules::model::Amount]| l.iter().map(|a| (a.good, a.count)).collect::<Vec<_>>();
        assert_eq!(
            amt(&b.frame_costs),
            amounts(&rules, r.frame),
            "{name}: frame"
        );
        assert_eq!(amt(&b.costs), amounts(&rules, r.main), "{name}: main");
        assert_eq!(
            b.worker,
            r.worker.map(|w| rules.id_named(w).unwrap()),
            "{name}: worker"
        );
        assert_eq!(
            b.goods.map(|a| (a.good, a.count)),
            r.product.map(|p| (good(&rules, p), 1)),
            "{name}: product (ECO-CAT-1.7: amount 1)"
        );
        assert_eq!(
            b.second_goods.map(|a| a.good),
            r.second.map(|p| good(&rules, p)),
            "{name}: second product"
        );
        assert_eq!(b.stock_limit, r.stock, "{name}: stock");
        assert_eq!(
            b.production_time,
            r.prod_time.map(f64::from),
            "{name}: production time"
        );
        assert_eq!(b.working_radius, r.radius, "{name}: radius");
        // ECO-CAT-1.6: the work ticks the simulation counts.
        match r.work {
            Some(work) => {
                let (frame, total) = sim.construction_work_ticks(r.id).unwrap();
                assert_eq!(total, work, "{name}: work ticks");
                assert!(frame < total);
            }
            None => assert_eq!(b.construction_time, Some(-1.0), "{name}: not built"),
        }
        // ECO-CAT-3: the cycle derived from the data.
        let kind = sim.building_types.iter().find(|t| t.id == r.id).unwrap();
        assert_eq!(kind.cycle, r.cycle, "{name}: cycle");
        assert_eq!(kind.stock_limit, r.stock, "{name}");
        // ECO-CAT-1.5: radius default 4, worker limit default 1.
        assert_eq!(kind.working_radius, r.radius.unwrap_or(4), "{name}");
    }
}

// ECO-CAT T6, T7: the work ticks of the three examples and the others.
// spec: ECO-CAT-1.6 (ECO-CAT T6, T7)
#[test]
fn work_ticks() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    let ticks = |g: &str| {
        sim.construction_work_ticks(rules.id_named(g).unwrap())
            .unwrap()
    };
    // Stronghold: frame done at unit 4 (decrement 4 x 221 - 4... see ECO-HQ-4.7).
    assert_eq!(ticks("fortress").1, 2419);
    assert_eq!(ticks("guardHouse").1, 1101);
    assert_eq!(ticks("harbor").1, 2200);
    assert_eq!(ticks("catapult").1, 1322);
    assert_eq!(ticks("depot").1, 1542);
}

// ECO-CAT-2.4, ECO-CAT T10: door offsets of tribe 1.
#[test]
fn door_offsets_of_the_africans() {
    let Some(rules) = rules() else { return };
    let with: Vec<&str> = table()
        .iter()
        .map(|r| r.global)
        .filter(|g| {
            let b = building(&rules, g);
            b.door_directions
                .iter()
                .any(|&(t, d)| t as u32 == 1 && d == s2_rules::model::DoorDirection::NorthWest)
        })
        .collect();
    assert_eq!(with, ["castle", "farm", "piggery", "donkeyBreeding"]);
}

// ECO-CAT-3.x / T2 / T3 / T4 / T5 / T8 and the inputs of every building
// (ECO-CAT-1.3, ECO-PROD-2.1); the tool of each profession, one tool
// serving several.
// spec: ECO-CAT-1.4, ECO-PROF-2.3
#[test]
fn inputs_are_the_cost_lists_of_the_products() {
    let Some(rules) = rules() else { return };
    let cost = |g: &str| -> Vec<(String, u32)> {
        let good = rules.goods.get(good(&rules, g)).unwrap();
        good.costs
            .iter()
            .map(|a| {
                let name = rules
                    .names
                    .iter()
                    .find(|(_, &id)| id == a.good)
                    .map(|(n, _)| n.clone())
                    .unwrap();
                (name, a.count)
            })
            .collect()
    };
    let list = |v: &[(&str, u32)]| {
        v.iter()
            .map(|&(n, c)| (n.to_string(), c))
            .collect::<Vec<_>>()
    };
    // ECO-CAT-3 "Inputs" column, by product.
    assert_eq!(cost("plank"), list(&[("wood", 1)]));
    assert_eq!(cost("flour"), list(&[("corn", 1)]));
    assert_eq!(cost("bread"), list(&[("water", 1), ("flour", 1)]));
    assert_eq!(cost("beer"), list(&[("water", 1), ("corn", 1)]));
    assert_eq!(cost("pig"), list(&[("corn", 1), ("water", 1)]));
    assert_eq!(cost("flesh"), list(&[("pig", 1)]));
    assert_eq!(cost("donkey"), list(&[("corn", 1), ("water", 1)]));
    assert_eq!(cost("iron"), list(&[("ironOre", 1), ("coal", 1)]));
    assert_eq!(cost("coin"), list(&[("gold", 1), ("coal", 1)]));
    assert_eq!(cost("tools"), list(&[("plank", 1), ("iron", 1)]));
    assert_eq!(cost("sword"), list(&[("iron", 1), ("coal", 1)]));
    assert_eq!(cost("shield"), cost("sword"));
    assert_eq!(cost("boat"), list(&[("plank", 1)]));
    assert!(cost("water").is_empty());
    // ECO-CAT-1.4: the tool of a profession; four need none.
    for (job, tool) in [
        ("good_woodcutter", Some("axe")),
        ("good_forester", Some("shovel")),
        ("good_stonecutter", Some("pickaxe")),
        ("good_fisher", Some("fishingRod")),
        ("good_hunter", Some("spear")),
        ("good_cabinetmaker", Some("saw")),
        ("good_farmer", Some("scythe")),
        ("good_miller", None),
        ("good_baker", Some("rollingPin")),
        ("good_slaughter", Some("hatchet")),
        ("good_brewer", None),
        ("good_miner", Some("pickaxe")),
        ("good_smelter", Some("pot")),
        ("good_smith", Some("hammer")),
        ("good_coiner", Some("pot")),
        ("good_locksmith", Some("gripper")),
        ("good_pigfarmer", None),
        ("good_donkeyBreeder", None),
        ("good_shipBuilder", Some("hammer")),
        ("good_constructor", Some("hammer")),
        ("good_bulldozer", Some("shovel")),
        ("good_scholar", Some("hammer")),
        ("good_explorer", Some("spear")),
    ] {
        let mut expected = vec![(job_helper(), 1)];
        if let Some(t) = tool {
            expected.push((t.to_string(), 1));
        }
        let mut got = cost(job);
        got.sort();
        expected.sort();
        assert_eq!(got, expected, "{job}");
    }
}

fn job_helper() -> String {
    "good_helper".to_string()
}

// ECO-CAT-5: groups, priorities and the sort order.
#[test]
#[expect(clippy::too_many_lines)]
fn goods_match_the_catalog() {
    let Some(rules) = rules() else { return };
    let group_of = |g: &str| {
        let id = good(&rules, g);
        rules.goods.get(id).unwrap().group
    };
    let named = |n: &str| Some(good(&rules, n));
    for f in ["fish", "flesh", "bread"] {
        assert_eq!(group_of(f), named("food"), "{f}");
    }
    for t in [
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
    ] {
        assert_eq!(group_of(t), named("tools"), "{t}");
    }
    for w in ["sword", "shield"] {
        assert_eq!(group_of(w), named("weapons"), "{w}");
    }
    // ECO-CAT-5 "Priority" column (ECO-CAT T9: weapons 1, tools 12).
    for (g, p) in [
        ("wood", 9),
        ("plank", 7),
        ("stone", 8),
        ("pig", 11),
        ("corn", 11),
        ("flour", 11),
        ("fish", 11),
        ("flesh", 11),
        ("bread", 11),
        ("water", 10),
        ("beer", 2),
        ("coal", 6),
        ("ironOre", 5),
        ("iron", 3),
        ("gold", 4),
        ("coin", 0),
        ("gripper", 12),
        ("hammer", 12),
        ("spear", 12),
        ("sword", 1),
        ("shield", 1),
        ("boat", 13),
        ("donkey", 14),
        ("food", 11),
        ("tools", 12),
        ("weapons", 1),
        ("ship", 11),
    ] {
        let id = good(&rules, g);
        assert_eq!(
            rules.goods.get(id).unwrap().transport_priority,
            Some(p),
            "{g}"
        );
    }
    // ECO-CAT-5.1: the 31 ware sort values in the listed order, 0 to 30.
    let order = [
        "wood",
        "plank",
        "stone",
        "pig",
        "corn",
        "flour",
        "fish",
        "flesh",
        "bread",
        "water",
        "beer",
        "coal",
        "ironOre",
        "gold",
        "iron",
        "coin",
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
        "sword",
        "shield",
        "boat",
    ];
    for (i, g) in order.iter().enumerate() {
        let id = good(&rules, g);
        assert_eq!(rules.goods.get(id).unwrap().sort, Some(i as i64), "{g}");
    }
    // Groups: 6 group goods; the boat carrier is typed a group (ECO-CAT-6).
    let groups = rules
        .goods
        .iter()
        .filter(|g| g.good_type == Some(GoodType::Group))
        .count();
    assert_eq!(groups, 6);
    // Rest times (ECO-CAT-6).
    for (job, rest) in [
        ("good_helper", Some(55.0)),
        ("good_woodcutter", Some(222.0)),
        ("good_fisher", Some(1111.0)),
        ("good_miller", Some(55.0)),
        ("good_slaughter", Some(222.0)),
        ("good_pigfarmer", Some(222.0)),
        ("good_shipBuilder", Some(222.0)),
        ("good_constructor", None),
    ] {
        assert_eq!(
            rules.goods.get(good(&rules, job)).unwrap().rest_time,
            rest,
            "{job}"
        );
    }
}

// ECO-CAT-4: military and storage buildings.
#[test]
fn military_and_storage_values() {
    let Some(rules) = rules() else { return };
    // (global, soldiers, territory, explore, coin stock)
    for (g, soldiers, territory, explore, coins) in [
        ("barracks", Some(2), Some(8), Some(11), Some(1)),
        ("guardHouse", Some(3), Some(9), Some(12), Some(2)),
        ("tower", Some(6), Some(10), Some(13), Some(4)),
        ("fortress", Some(9), Some(11), Some(14), Some(6)),
        ("castle", None, Some(9), Some(12), None),
        ("watchTower", None, None, Some(20), None),
    ] {
        let b = building(&rules, g);
        assert_eq!(b.soldier_limit, soldiers, "{g}");
        assert_eq!(b.territory_range, territory, "{g}");
        assert_eq!(b.explore_radius, explore, "{g}");
        assert_eq!(b.stock_limit, coins, "{g}");
    }
    for g in ["castle", "depot", "harbor"] {
        let b = building(&rules, g);
        assert_eq!(b.depot, Some(1), "{g}");
        assert_eq!(b.worker_limit, Some(0), "{g}");
    }
    // ECO-CAT-1.2: the woodcutter's radius is the second call's.
    assert_eq!(building(&rules, "woodCutter").working_radius, Some(6));
}

// ECO-PROD-2.2, 5.4, 7: the goods the production rules need are found.
#[test]
fn production_roles_resolve() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    let id = |g: &str| good(&rules, g);
    assert_eq!(
        sim.production.mine_food,
        [id("fish"), id("bread"), id("flesh")]
    );
    assert_eq!(sim.production.tool_slots.len(), 12);
    assert_eq!(sim.production.tool_slots[0], id("gripper"));
    assert_eq!(sim.production.tool_slots[9], id("hatchet"));
    assert_eq!(sim.production.tools_group, Some(id("tools")));
    // The catapult is flagged and takes stone.
    let catapult = sim.building_types.iter().find(|t| t.catapult).unwrap();
    assert_eq!(catapult.id, 0xA1445EF3);
    assert_eq!(sim.stone, Some(id("stone")));
    // Only the shipyard is switchable.
    let switchable: Vec<u32> = sim
        .building_types
        .iter()
        .filter(|t| t.switchable)
        .map(|t| t.id)
        .collect();
    assert_eq!(switchable, [0x78F8184E]);
}

// ECO-DIST-2.1: every consumer and good of the six distribution tables
// resolves in the scripts, and the table keys are building types.
#[test]
fn distribution_tables_resolve() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().expect("sim rules");
    assert_eq!(sim.distribution.len(), s2_rules::DISTRIBUTION.len());
    for (table, (goods, entries)) in sim.distribution.iter().zip(s2_rules::DISTRIBUTION) {
        assert_eq!(table.goods.len(), goods.len(), "{goods:?}");
        assert_eq!(table.entries.len(), entries.len(), "{goods:?}");
    }
    assert!(sim.construction.is_some());
    // The food table serves fish, meat and bread; the plank table starts
    // with construction.
    assert_eq!(sim.distribution[4].goods.len(), 3);
    assert_eq!(sim.distribution[3].entries[0].0, sim.construction.unwrap());
}

/// The global names of a cost list, sorted.
fn cost_names(rules: &RuleSet, list: &[s2_rules::model::Amount]) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = list
        .iter()
        .map(|a| {
            let name = rules
                .names
                .iter()
                .find(|(_, &id)| id == a.good)
                .map(|(n, _)| n.clone())
                .unwrap();
            (name, a.count)
        })
        .collect();
    out.sort();
    out
}

fn named(list: &[(&str, u32)]) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = list.iter().map(|&(n, c)| (n.to_string(), c)).collect();
    out.sort();
    out
}

// ECO-CAT-1.2: the woodcutter's radius is set to 5 and then 6 and keeps 6;
// the cost setters append, so the catapult costs a plank and two stones.
// spec: ECO-CAT-1.2, ECO-OUT-1.1
#[test]
fn a_second_setter_call_wins_and_costs_append() {
    let Some(rules) = rules() else { return };
    assert_eq!(building(&rules, "woodCutter").working_radius, Some(6));
    let catapult = building(&rules, "catapult");
    assert_eq!(
        cost_names(&rules, &catapult.costs),
        named(&[("plank", 1), ("stone", 2)])
    );
}

// ECO-CAT-1.5: what a building type gets for a value its script leaves
// unset: worker limit 1, no stock limit, radius 4, no second product, not
// switchable; and every type that leaves out a construction time is
// still built (only the sign of the time matters).
// spec: ECO-CAT-1.5, ECO-OUT-1.1
#[test]
fn unset_building_values_take_their_defaults() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    for b in rules.buildings.iter().filter(|b| b.size.is_some()) {
        let kind = sim.building_types.iter().find(|t| t.id == b.id).unwrap();
        let name = format!("{:08X}", b.id);
        if b.worker_limit.is_none() {
            assert_eq!(kind.worker_limit, 1, "{name}");
        }
        if b.stock_limit.is_none() {
            assert_eq!(kind.stock_limit, None, "{name}");
        }
        if b.working_radius.is_none() {
            assert_eq!(kind.working_radius, 4, "{name}");
        }
        if b.second_goods.is_none() {
            assert_eq!(kind.second_product, None, "{name}");
        }
        if b.switchable_production.is_none() {
            assert!(!kind.switchable, "{name}");
        }
        if b.construction_time.is_none() {
            assert!(sim.construction_work_ticks(b.id).is_some(), "{name}");
        }
    }
    // The three outdoor workers' buildings (ECO-OUT-1.1).
    for (g, radius, time) in [
        ("woodCutter", 6, 55),
        ("stonePit", 8, 55),
        ("forester", 6, 55),
    ] {
        let kind = sim
            .building_types
            .iter()
            .find(|t| t.id == rules.id_named(g).unwrap())
            .unwrap();
        assert_eq!(kind.working_radius, radius, "{g}");
        assert_eq!(kind.production_ticks, time, "{g}");
    }
    assert_eq!(building(&rules, "forester").goods, None);
}

// ECO-CAT-1.7: every building that makes something makes one per cycle.
// spec: ECO-CAT-1.7
#[test]
fn every_product_amount_is_one() {
    let Some(rules) = rules() else { return };
    let mut makers = 0;
    for b in rules.buildings.iter() {
        if let Some(goods) = b.goods {
            assert_eq!(goods.count, 1, "{:08X}", b.id);
            makers += 1;
        }
        if let Some(second) = b.second_goods {
            assert_eq!(second.count, 1, "{:08X}", b.id);
        }
    }
    assert!(makers > 20, "{makers}");
}

// ECO-CAT-6.1, MIL-PROM-1.1: the five ranks, their professions in order and
// their health 3 to 7; the upgrade chain of the military buildings.
// spec: ECO-CAT-6.1, MIL-PROM-1.1
#[test]
fn soldier_ranks_health_and_the_upgrade_chain() {
    let Some(rules) = rules() else { return };
    let m = &rules.military;
    let ids = [0x15E86843, 0xBA0E7F83, 0x466C6C23, 0x906014F3, 0x559DDEA3];
    for (rank, &id) in ids.iter().enumerate() {
        assert_eq!(m.soldiers[rank], Some(id), "rank {rank}");
        assert_eq!(rules.id_named(&format!("good_soldier{rank}")), Some(id));
    }
    assert_eq!(m.soldier_max_health, [3, 4, 5, 6, 7].map(Some));
    let id = |g: &str| rules.id_named(g).unwrap();
    let mut chain = vec![id("barracks")];
    while let Some(&(_, to)) = m
        .building_upgrades
        .iter()
        .find(|&&(from, _)| from == *chain.last().unwrap())
    {
        chain.push(to);
    }
    assert_eq!(
        chain,
        [
            id("barracks"),
            id("guardHouse"),
            id("tower"),
            id("fortress")
        ]
    );
}

// ECO-CAT-6.2: the helper's own cost list names the helper.
// spec: ECO-CAT-6.2
#[test]
fn the_helpers_cost_list_names_the_helper() {
    let Some(rules) = rules() else { return };
    let helper = rules.goods.get(good(&rules, "good_helper")).unwrap();
    assert_eq!(
        cost_names(&rules, &helper.costs),
        named(&[("good_helper", 1)])
    );
}

// ECO-CAT-7: the production chains, each step as a building's product and
// the product's cost list.
// spec: ECO-FOOD-5.5, ECO-PROD-5.3, ECO-CAT-7.2, ECO-CAT-7.3, ECO-CAT-7.4, ECO-CAT-7.5, ECO-CAT-7.6, ECO-CAT-7.7
#[test]
fn the_production_chains() {
    let Some(rules) = rules() else { return };
    let product = |b: &str| {
        let goods = building(&rules, b).goods.unwrap_or_else(|| panic!("{b}"));
        cost_names(
            &rules,
            &[s2_rules::model::Amount {
                good: goods.good,
                count: goods.count,
            }],
        )[0]
        .0
        .clone()
    };
    let cost = |g: &str| cost_names(&rules, &rules.goods.get(good(&rules, g)).unwrap().costs);
    // (building, product, the product's inputs)
    for (b, p, inputs) in [
        // 7.2 stone
        ("stonePit", "stone", &[][..]),
        ("stoneMine", "stone", &[]),
        // 7.3 grain
        ("farm", "corn", &[]),
        ("mill", "flour", &[("corn", 1)]),
        ("brewery", "beer", &[("corn", 1), ("water", 1)]),
        ("piggery", "pig", &[("corn", 1), ("water", 1)]),
        ("slaughterHouse", "flesh", &[("pig", 1)]),
        ("donkeyBreeding", "donkey", &[("corn", 1), ("water", 1)]),
        ("bakery", "bread", &[("flour", 1), ("water", 1)]),
        // 7.4 food
        ("fisher", "fish", &[]),
        // 7.5 metal
        ("smeltery", "iron", &[("coal", 1), ("ironOre", 1)]),
        ("smithy", "sword", &[("coal", 1), ("iron", 1)]),
        ("mint", "coin", &[("coal", 1), ("gold", 1)]),
        // 7.7 ships
        ("shipYard", "boat", &[("plank", 1)]),
    ] {
        assert_eq!(product(b), p, "{b}");
        assert_eq!(cost(p), named(inputs), "{p}");
    }
    // 7.4: the hunter's ham is the slaughterhouse's good, but his own cycle
    // takes no pig (ECO-FOOD-5.5).
    assert_eq!(product("hunter"), "flesh");
    let sim = rules.sim_rules().unwrap();
    let hunter = rules.id_named("hunter").unwrap();
    let kind = sim.building_types.iter().find(|t| t.id == hunter).unwrap();
    assert_eq!(kind.cycle, C::Hunter);
    assert_eq!(kind.stock_limit, None);
    // ECO-PROD-5.3: both of the shipyard's slots are the boat.
    let yard = building(&rules, "shipYard");
    assert_eq!(
        yard.second_goods.map(|a| a.good),
        Some(good(&rules, "boat"))
    );
    // 7.5: the smithy's second product, and the metalworks makes one tool.
    let smithy = building(&rules, "smithy");
    assert_eq!(
        smithy.second_goods.map(|a| a.good),
        Some(good(&rules, "shield"))
    );
    assert_eq!(cost("shield"), named(&[("coal", 1), ("iron", 1)]));
    assert_eq!(cost("tools"), named(&[("iron", 1), ("plank", 1)]));
    let tools = rules.goods.get(good(&rules, "tools")).unwrap();
    assert_eq!(tools.good_type, Some(GoodType::Group));
    // 7.4: fish, ham and bread form the food group, which the three
    // ore-and-coal mines eat.
    for f in ["fish", "flesh", "bread"] {
        assert_eq!(
            rules.goods.get(good(&rules, f)).unwrap().group,
            Some(good(&rules, "food")),
            "{f}"
        );
    }
    for (mine, ore) in [
        ("ironMine", "ironOre"),
        ("goldMine", "gold"),
        ("coalMine", "coal"),
    ] {
        assert_eq!(product(mine), ore);
        // The mine's food is its ore's cost list.
        assert_eq!(cost(ore), named(&[("food", 1)]), "{ore}");
    }
    let id = |g: &str| good(&rules, g);
    assert_eq!(
        sim.production.mine_food,
        [id("fish"), id("bread"), id("flesh")]
    );
    // 7.6 military: a private from a helper and sword, shield and beer; each
    // rank above from the one below and a coin.
    assert_eq!(
        cost("good_soldier0"),
        named(&[("beer", 1), ("good_helper", 1), ("shield", 1), ("sword", 1)])
    );
    for rank in 1..5 {
        let below = format!("good_soldier{}", rank - 1);
        assert_eq!(
            cost(&format!("good_soldier{rank}")),
            named(&[(below.as_str(), 1), ("coin", 1)]),
            "rank {rank}"
        );
    }
}

// MIL-SOL-2.3: the most soldiers each military building asks for.
// spec: MIL-SOL-2.3
#[test]
fn the_soldier_limits() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    for (g, limit) in [
        ("barracks", 2),
        ("guardHouse", 3),
        ("tower", 6),
        ("fortress", 9),
    ] {
        let kind = sim
            .building_types
            .iter()
            .find(|t| t.id == rules.id_named(g).unwrap())
            .unwrap();
        assert_eq!(kind.soldier_limit, limit, "{g}");
    }
}

// MIL-CON-5.1: the catapult is medium, worked by a helper, radius 12, holds
// four stones; SHIP-1.4: the harbour is a large warehouse that makes
// helpers, built from 4 planks and 6 stones.
// spec: MIL-CON-5.1, SHIP-1.4
#[test]
fn the_catapult_and_the_harbour() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    let kind = |g: &str| {
        sim.building_types
            .iter()
            .find(|t| t.id == rules.id_named(g).unwrap())
            .unwrap()
    };
    let catapult = kind("catapult");
    assert_eq!(catapult.size, s2_sim::BuildingSize::Medium);
    assert_eq!(catapult.worker, rules.id_named("good_helper"));
    assert_eq!(catapult.working_radius, 12);
    assert_eq!(catapult.stock_limit, Some(4));
    assert!(catapult.catapult);
    let harbour = kind("harbor");
    // A large building's footprint, placed only where the help says harbour.
    assert_eq!(harbour.size, s2_sim::BuildingSize::Harbor);
    assert!(harbour.warehouse && harbour.spawn);
    let b = building(&rules, "harbor");
    assert_eq!(cost_names(&rules, &b.frame_costs), named(&[("plank", 4)]));
    assert_eq!(cost_names(&rules, &b.costs), named(&[("stone", 6)]));
}

// ECO-OUT-1.2: the three outdoor professions rest 222, so a rest lasts 223
// ticks.
// spec: ECO-OUT-1.2
#[test]
fn the_outdoor_workers_rest_222() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    for job in ["good_woodcutter", "good_stonecutter", "good_forester"] {
        let id = good(&rules, job);
        assert_eq!(rules.goods.get(id).unwrap().rest_time, Some(222.0), "{job}");
        assert_eq!(sim.goods[&id].rest_ticks, 223, "{job}");
    }
}

// ECO-OUT-1.4, 1.5: the scripts set no growth or lifetime for trees and
// stones, so each takes the defaults: start size 0.1 and speed 0.0009 (1001
// ticks to ripen) and no lifetime; trees keep the random offset, stone piles
// switch it off and block, trees do not block.
// spec: ECO-OUT-1.4, ECO-OUT-1.5, TRN-FREE-5.4
#[test]
fn trees_and_stones_take_the_deposit_defaults() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    let (wood, stone) = (good(&rules, "wood"), good(&rules, "stone"));
    let (mut trees, mut stones) = (0, 0);
    for d in rules.deposits.iter() {
        let is_tree = d.good == Some(wood);
        if !is_tree && d.good != Some(stone) {
            continue;
        }
        let name = d.name.clone().unwrap_or_default();
        assert_eq!(d.growing_start_size, None, "{name}");
        assert_eq!(d.growing_speed, None, "{name}");
        assert_eq!(d.life_time, None, "{name}");
        let kind = sim.deposit_kinds.iter().find(|k| k.id == d.id).unwrap();
        assert_eq!(kind.grow_ticks, 1001, "{name}");
        assert_eq!(kind.life_time, None, "{name}");
        // The offset is the default for trees; stone piles switch it off
        // (TRN-FREE-5.4).
        assert_eq!(kind.random_offset, is_tree, "{name}");
        assert_eq!(kind.blocking, !is_tree, "{name}");
        if is_tree {
            trees += 1;
        } else {
            stones += 1;
        }
    }
    assert!(trees > 0 && stones > 0);
}

// ECO-FOOD-1.1, ECO-WORK-1.1, 1.2: which cycle a building's worker runs once
// inside. The four mines run the workshop cycle with a mine's own checks
// (ECO-PROD-3.1, 3.3); the lookout tower and the catapult have cycles of
// their own, outside these.
// spec: ECO-FOOD-1.1, ECO-WORK-1.1, ECO-WORK-1.2
#[test]
fn each_building_runs_its_workers_cycle() {
    let Some(rules) = rules() else { return };
    let sim = rules.sim_rules().unwrap();
    let cycle = |g: &str| {
        let id = rules.id_named(g).unwrap();
        sim.building_types
            .iter()
            .find(|t| t.id == id)
            .unwrap()
            .cycle
    };
    for g in ["woodCutter", "stonePit"] {
        assert_eq!(cycle(g), C::Gatherer, "{g}");
    }
    assert_eq!(cycle("forester"), C::Forester);
    assert_eq!(cycle("farm"), C::Farm);
    assert_eq!(cycle("fisher"), C::Fisher);
    assert_eq!(cycle("hunter"), C::Hunter);
    assert_eq!(cycle("donkeyBreeding"), C::DonkeyFarm);
    assert_eq!(cycle("shipYard"), C::Shipyard);
    for g in ["watchTower", "catapult"] {
        assert_eq!(cycle(g), C::None, "{g}");
    }
    for g in ["ironMine", "goldMine", "coalMine", "stoneMine"] {
        assert_eq!(cycle(g), C::Mine, "{g}");
    }
    for g in [
        "sawMill",
        "mill",
        "bakery",
        "brewery",
        "slaughterHouse",
        "piggery",
        "spring",
        "smeltery",
        "smithy",
        "locksmithery",
        "mint",
    ] {
        assert_eq!(cycle(g), C::Workshop, "{g}");
    }
}

// AI-CON-1.5: the goods gathered from deposits are wood, stone and corn; the
// goods of fields stone, fish, coal, iron ore and gold.
// spec: AI-CON-1.5
#[test]
fn the_deposit_and_field_goods() {
    let Some(rules) = rules() else { return };
    let mut deposits = Vec::new();
    let mut fields = Vec::new();
    for g in rules.goods.iter() {
        let name = cost_names(
            &rules,
            &[s2_rules::model::Amount {
                good: g.id,
                count: 1,
            }],
        )[0]
        .0
        .clone();
        if g.deposits_enabled.is_some_and(|v| v != 0) {
            deposits.push(name.clone());
        }
        if g.fields_enabled.is_some_and(|v| v != 0) {
            fields.push(name);
        }
    }
    deposits.sort();
    fields.sort();
    assert_eq!(deposits, ["corn", "stone", "wood"]);
    assert_eq!(fields, ["coal", "fish", "gold", "ironOre", "stone"]);
}

// ECO-TIME-3.2, 3.3, 3.4: the scripts' times are ticks and may be
// fractional (pick-up and drop 3.3, a duel round 16.7); speeds are per tick
// (a settler 0.045 of a step, 22.2 ticks a field); the grain field grows
// 0.00075 a tick, 1333 ticks from 0 to 1.
// spec: ECO-TIME-3.2, ECO-TIME-3.3, ECO-TIME-3.4
#[test]
fn script_times_are_ticks_and_speeds_per_tick() {
    let Some(rules) = rules() else { return };
    let s = &rules.settings;
    assert_eq!(s.game_speed.unwrap_or(0.1), 0.1);
    assert_eq!((s.pickup_time, s.drop_time), (Some(3.3), Some(3.3)));
    assert_eq!(rules.military.fighting_time, Some(16.7));
    assert_eq!(s.settler_speed, Some(0.045));
    let grain = rules
        .deposits
        .iter()
        .find(|d| d.good == Some(good(&rules, "corn")))
        .expect("the grain field");
    assert_eq!(grain.growing_speed, Some(0.00075));
}
