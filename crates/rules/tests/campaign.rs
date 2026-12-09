//! `specs/CAM-campaign-missions.md` on the shipped campaign and tutorial
//! maps: CAM T1, T2 and the scripts of tutorials 3 and 4 (CAM-5.1). Skipped
//! (passes) when `S2_GAME_DIR` is not set.

use std::path::PathBuf;

use s2_assets::{rc00, s2m, GameDir, GameDirError};
use s2_rules::mission::{self, ScriptEvent};
use s2_rules::RuleSet;
use s2_sim::{PlayerId, World};

fn install() -> Option<(GameDir, RuleSet)> {
    match GameDir::from_env() {
        Ok(dir) => {
            let rules = s2_rules::load(&dir).unwrap_or_else(|e| panic!("{e}")).0;
            Some((dir, rules))
        }
        Err(GameDirError::NotSet) => {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// The map's path, its world with its mission, and its script's events of
/// `onLoaded` and `onStarted` (commands submitted).
fn start(
    dir: &GameDir,
    rules: &RuleSet,
    path: &str,
) -> (World, mission::MissionScript, Vec<ScriptEvent>) {
    let file: PathBuf = s2_rules::resolve(dir.root(), path).unwrap();
    let data = std::fs::read(&file).unwrap();
    let data = if rc00::is_wrapped(&data) {
        rc00::decode(file.to_str().unwrap(), &data).unwrap()
    } else {
        data
    };
    let map = s2m::parse(&data).unwrap();
    let mut world = s2_rules::new_game(1, &map, rules, 0).unwrap();
    world.set_mission(mission::mission_of(&map));
    let script = mission::script_for(&file, rules)
        .unwrap()
        .expect("a script");
    let mut events = mission::submit(&mut world, script.on_loaded().unwrap());
    events.extend(mission::submit(&mut world, script.on_started().unwrap()));
    (world, script, events)
}

fn step(world: &mut World, script: &mission::MissionScript) -> Vec<ScriptEvent> {
    world.step();
    let events = script.after_step(world).unwrap();
    mission::submit(world, events)
}

// spec: CAM-1.3, CAM-4.3, ECO-HQ-2.2
#[test]
fn campaign01_briefing_soldiers_and_locks() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let (mut world, script, events) = start(&dir, &rules, r"data\maps\campaignMaps\campaign01.s2m");
    assert_eq!(
        events,
        vec![
            ScriptEvent::AddDebriefing("b01_C_00".into()),
            ScriptEvent::AddDebriefing("b01_C_01".into()),
        ]
    );
    let m = world.mission().unwrap();
    assert_eq!(m.target, 4);
    let names: Vec<&str> = m.triggers.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Region_K", "RegionVictory__0"]);
    let hq = world.buildings().next().unwrap().at;
    let soldiers = world.stock_soldiers(hq)[0];
    let mut book = Vec::new();
    while world.tick() < 260 {
        let e = step(&mut world, &script);
        if world.tick() == 1 {
            // CAM T1: 40 privates more than the start stock, ten types locked.
            // ECO-HQ-2.2 (R13): one of them stands outside on (33, 34), the
            // headquarters' soldier, the rest in stock.
            assert_eq!(world.stock_soldiers(hq)[0], soldiers + 39);
            let outside: Vec<_> = world
                .settlers()
                .filter(|(_, s)| matches!(s.job, s2_sim::SettlerJob::Garrison { target, .. } if target.at == hq))
                .map(|(_, s)| s.walker.at)
                .collect();
            assert_eq!(outside, [(33, 34)]);
            let locked = rules
                .buildings
                .iter()
                .filter(|b| world.is_locked(PlayerId(0), b.id))
                .count();
            assert_eq!(locked, 10);
        }
        if !e.is_empty() && book.is_empty() {
            book = e;
            // CAM T1: the 26th second, the ten ticks 250 to 259.
            assert_eq!(world.tick(), 251);
        }
    }
    assert_eq!(
        book,
        vec![
            ScriptEvent::OpenBook("b01_A_00".into()),
            ScriptEvent::AddPage("b01_A_01".into()),
            ScriptEvent::AddPicture("ui_briefing_screen_1".into()),
        ]
    );
}

// spec: CAM-5.1, CAM-1.3, MIL-ATK-1.3
#[test]
fn tutorial_scripts_build_their_scenes() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let (mut world, script, _) = start(&dir, &rules, r"data\maps\tutorialMaps\tutorial03.s2m");
    step(&mut world, &script);
    for result in world.last_results() {
        assert_eq!(result.outcome, Ok(()), "{:?}", result.command);
    }
    // CAM-5.1: a guard house with sergeant-rank soldiers, a watchtower,
    // the enemy's barracks. CAM-1.3 (T23a): three soldiers each, listed from
    // the start; they walk out to the flag and back in first.
    assert_eq!(world.garrison((51, 36)).len(), 3);
    assert!(world.building_at((51, 38)).is_some());
    assert_eq!(world.building_at((55, 29)).unwrap().owner, PlayerId(1));
    // MIL-ATK-1.3: the lesson's attack target is occupied once they are in
    // (tick 49), so a click on it opens the attack dialog.
    while world.tick() < 49 {
        step(&mut world, &script);
    }
    assert!(world.military_at((55, 29)).is_some_and(|m| m.applied));
    assert!(!world.garrison((55, 29)).is_empty());

    let (mut world, script, _) = start(&dir, &rules, r"data\maps\tutorialMaps\tutorial04.s2m");
    step(&mut world, &script);
    for result in world.last_results() {
        assert_eq!(result.outcome, Ok(()), "{:?}", result.command);
    }
    assert_eq!(world.ships().len(), 2);
}

// spec: CAM-1.1
#[test]
fn free_maps_have_no_script() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let free = s2_rules::resolve(dir.root(), r"data\maps\freeGameMaps").unwrap();
    let map = std::fs::read_dir(free)
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    assert_eq!(mission::map_kind(&map), 0);
    assert!(mission::script_for(&map, &rules).unwrap().is_none());
}

// spec: SHIP-6.1 (T15), SHIP-2.7, SHIP-7.1 (T16), CAM-5.3a, CAM-1.2
#[test]
fn lesson_four_ships_wait_with_their_landings() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let (mut world, script, _) = start(&dir, &rules, r"data\maps\tutorialMaps\tutorial04.s2m");
    step(&mut world, &script);
    step(&mut world, &script);
    // CAM-5.3a: both ships made by createShip, in expedition mode with the
    // load aboard, waiting for orders.
    let ships = world.ships();
    assert_eq!(ships.len(), 2);
    assert_eq!(ships[0].position(), (101, 63));
    assert_eq!(ships[1].position(), (127, 36));
    for s in ships {
        assert!(s.vessel.expedition);
        assert!(!s.vessel.aboard.is_empty());
    }
    // CAM-5.3a 2: the first ship's SouthWest button (direction 2) is lit.
    assert!(ships[0].vessel.options[2].is_some());
    // SHIP-2.7 (SHIP T16): each ship's last port position is its first land
    // neighbour: (128, 36) for (127, 36), (102, 62) for (101, 63).
    assert_eq!(ships[1].vessel.port, Some((128, 36)));
    assert_eq!(ships[0].vessel.port, Some((102, 62)));
    // The first ship's options skip the spots of continent 66 within 3
    // fields of it, (103, 60) among them.
    assert!(world.harbour_spots().contains(&(103, 60)));
    assert_eq!(s2_sim::grid::distance((101, 63), (103, 60)), 3);
    assert!(ships[0]
        .vessel
        .options
        .iter()
        .flatten()
        .all(|l| l.spot != (103, 60)));
    // "go 2": the first ship has no last port position while it sails.
    world.submit(s2_sim::Command::ExpeditionGo {
        player: PlayerId(0),
        ship: 0,
        direction: 2,
    });
    world.step();
    assert_eq!(world.last_results()[0].outcome, Ok(()));
    world.step();
    assert!(world.ships()[0].vessel.walker.is_walking());
    assert_eq!(world.ships()[0].vessel.port, None);
    // SHIP-7.1 (SHIP T16): the second ship's spot (129, 34) is 3 fields away
    // and free, so Construct harbor is possible and the command makes a harbour
    // site of player 0 there (CAM-5.3 step 0x0b).
    assert!(world.can_found_harbour(PlayerId(0), 1));
    world.submit(s2_sim::Command::ExpeditionBuildHarbor {
        player: PlayerId(0),
        ship: 1,
    });
    world.step();
    assert_eq!(world.last_results()[0].outcome, Ok(()));
    let site = world.building_at((129, 34)).expect("a harbour site");
    assert_eq!(site.owner, PlayerId(0));
}

// The second ship skips the spot (129, 34) (its own continent's, SHIP-2.7),
// so the landing field search for it is checked with a ship in open water
// west of it, which has no last port position.
// spec: SHIP-6.1 (SHIP T15), SHIP-2.7
#[test]
fn lesson_four_spot_lands_on_the_first_water_field_of_ring_two() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let (mut world, script, _) = start(&dir, &rules, r"data\maps\tutorialMaps\tutorial04.s2m");
    step(&mut world, &script);
    step(&mut world, &script);
    assert!(world.ships()[1]
        .vessel
        .options
        .iter()
        .flatten()
        .all(|l| l.spot != (129, 34)));
    let terrain = world.terrain();
    let water = |f: (u32, u32)| terrain.has(f, s2_sim::map::state::WATER);
    let open = (110..126)
        .rev()
        .map(|x| (x, 36))
        .find(|&f| water(f) && terrain.neighbours(f).iter().flatten().all(|&n| water(n)))
        .expect("open water west of the second ship");
    world.submit(s2_sim::Command::CreateShip {
        player: PlayerId(0),
        at: open,
    });
    world.step();
    world.step();
    let ship = world.ships().last().unwrap();
    assert_eq!(ship.vessel.port, None);
    // SHIP-6.1 (SHIP T15): the spot (129, 34) lands on (127, 34), the first
    // Water field of ring 2 in ring order, not on (127, 36).
    let landing = ship
        .vessel
        .options
        .iter()
        .flatten()
        .find(|l| l.spot == (129, 34))
        .expect("an option for the spot (129, 34)");
    assert_eq!(landing.field, (127, 34));
}

/// CAM-2.1, FMT-S2M-3.3 (Q-187 a): a trigger's player is the `u32` after
/// its name: 2 for campaign 5's `RegionVictory__1` to `__3`, 0 for its
/// `RegionVictory__0` and every other campaign trigger; only the human's
/// victory region starts explored for the human (CAM-3.6).
// spec: CAM-2.1, CAM-3.6, FMT-S2M-3.3
#[test]
fn a_triggers_player_is_the_number_after_its_name() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let (world, _, _) = start(&dir, &rules, r"data\maps\campaignMaps\campaign05.s2m");
    let players: Vec<(&str, u8)> = world
        .mission()
        .unwrap()
        .triggers
        .iter()
        .map(|t| (t.name.as_str(), t.player.0))
        .collect();
    assert_eq!(
        players,
        [
            ("RegionVictory__0", 0),
            ("RegionVictory__1", 2),
            ("RegionVictory__2", 2),
            ("RegionVictory__3", 2),
        ]
    );
    for n in 1..=4 {
        let path = format!(r"data\maps\campaignMaps\campaign0{n}.s2m");
        let (world, _, _) = start(&dir, &rules, &path);
        assert!(
            world
                .mission()
                .unwrap()
                .triggers
                .iter()
                .all(|t| t.player.0 == 0),
            "{path}"
        );
    }
}

/// CAM-1.1, LUA-PROP-1.1: every shipped campaign and tutorial script runs in
/// a state without the standard library: it loads and its callbacks run for
/// the first 2 000 ticks (200 seconds) without an error. Our sandbox (no
/// base library, the instruction limit) takes nothing a script uses.
// spec: CAM-1.1, CAM-1.2, LUA-PROP-1.1
#[test]
fn every_shipped_mission_script_runs_in_the_sandbox() {
    let Some((dir, rules)) = install() else {
        return;
    };
    let mut ran = 0;
    for folder in [r"data\maps\campaignMaps", r"data\maps\tutorialMaps"] {
        let folder = s2_rules::resolve(dir.root(), folder).unwrap();
        let mut maps: Vec<PathBuf> = std::fs::read_dir(folder)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("s2m")))
            .collect();
        maps.sort();
        for file in maps {
            if mission::script_for(&file, &rules).unwrap().is_none() {
                continue;
            }
            let rel = file
                .strip_prefix(dir.root())
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let (mut world, script, _) = start(&dir, &rules, &rel);
            for _ in 0..2_000 {
                world.step();
                let events = script
                    .after_step(&world)
                    .unwrap_or_else(|e| panic!("{rel}: {e}"));
                mission::submit(&mut world, events);
            }
            ran += 1;
        }
    }
    assert!(ran >= 10, "{ran} scripts");
}

/// CAM-4.1: the shipped missions are `campaign01` to `campaign10`; each map
/// file's stem is `campaign%02d` and its map name the same.
// spec: CAM-4.1
#[test]
fn the_ten_missions_are_campaign01_to_campaign10() {
    let Some((dir, _)) = install() else {
        return;
    };
    let folder = s2_rules::resolve(dir.root(), r"data\maps\campaignMaps").unwrap();
    let mut stems: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("s2m")))
        .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    stems.sort();
    let expected: Vec<String> = (1..=10).map(|n| format!("campaign{n:02}")).collect();
    assert_eq!(stems, expected);
    for stem in &stems {
        let file = folder.join(format!("{stem}.s2m"));
        let data = std::fs::read(&file).unwrap();
        let data = if rc00::is_wrapped(&data) {
            rc00::decode(file.to_str().unwrap(), &data).unwrap()
        } else {
            data
        };
        let map = s2m::parse(&data).unwrap();
        assert_eq!(map.info.name, *stem, "{stem}");
    }
}
