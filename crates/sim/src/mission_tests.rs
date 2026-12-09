//! Tests of `specs/CAM-campaign-missions.md` CAM-1.3, 1.4, 2 and 3 on the
//! synthetic military rules.

use crate::grid::Point;
use crate::military_tests::{game, rules, BARRACKS, CASTLE, COIN, HELPER, HUT, P1, RANK};
use crate::mission::{target, LossReason, Mission, MissionEvent, Outcome, Trigger, TriggerKind};
use crate::test_support::*;
use crate::{Cheat, Command, PlayerId, Rejection, World};

const HQ0: Point = (10, 10);

fn trigger(kind: TriggerKind, field: Point, name: &str) -> Trigger {
    Trigger {
        kind,
        field,
        player: P0,
        name: name.to_owned(),
        active: false,
        timer: 0,
    }
}

fn run(world: &mut World, ticks: u32) {
    for _ in 0..ticks {
        world.step();
    }
}

fn apply(world: &mut World, command: Command) -> Result<(), Rejection> {
    world.submit(command);
    world.step();
    world.last_results().last().unwrap().outcome
}

/// One player alone, its land around (10, 10).
fn alone(target: u8, triggers: Vec<Trigger>) -> World {
    let mut world = game(40, 40, &[(P0, HQ0)]);
    world.set_mission(Mission::new(target, triggers));
    world
}

// spec: CAM-2.1, CAM-2.2, CAM-2.3 (CAM T2)
#[test]
fn territory_trigger_fires_at_the_five_second_evaluation() {
    // CAM T2: the field is the player's land; the evaluation comes after 5 s.
    let mut world = alone(
        target::ENDLESS,
        vec![trigger(TriggerKind::Territory, (12, 10), "Region_K")],
    );
    run(&mut world, 49);
    assert_eq!(world.active_trigger(), None);
    run(&mut world, 1);
    assert_eq!(world.active_trigger(), Some("Region_K"));
    // CAM T10: not cleared while the script keeps it.
    run(&mut world, 3);
    assert_eq!(world.active_trigger(), Some("Region_K"));
    assert_eq!(
        apply(
            &mut world,
            Command::RemoveTrigger {
                name: "Region_K".into()
            }
        ),
        Ok(())
    );
    assert_eq!(world.active_trigger(), None);
    assert_eq!(
        apply(
            &mut world,
            Command::RemoveTrigger {
                name: "Region_K".into()
            }
        ),
        Err(Rejection::NoSuchTrigger)
    );
}

// spec: CAM-2.1, CAM-2.3
#[test]
fn trigger_outside_the_land_stays_off_and_list_order_decides() {
    let mut world = alone(
        target::ENDLESS,
        vec![
            trigger(TriggerKind::Territory, (35, 35), "far"),
            trigger(TriggerKind::Explored, (11, 11), "seen"),
            trigger(TriggerKind::Territory, (10, 12), "near"),
        ],
    );
    run(&mut world, 50);
    // CAM-2.3: the first set flag in list order.
    assert_eq!(world.active_trigger(), Some("seen"));
    let m = world.mission().unwrap();
    assert!(!m.triggers[0].active);
    assert!(m.triggers[2].active);
}

// spec: CAM-3.1, CAM-3.3 (CAM T3)
#[test]
fn victory_region_completes_the_map_with_value_4() {
    // CAM T3
    let mut world = alone(
        target::PORTAL,
        vec![trigger(TriggerKind::Victory, (11, 10), "RegionVictory__0")],
    );
    run(&mut world, 50);
    assert_eq!(world.mission().unwrap().completed, Some(4));
    assert!(world
        .mission_events()
        .contains(&MissionEvent::Completed { value: 4 }));
    run(&mut world, 1);
    assert!(world.mission_events().is_empty());
}

// spec: CAM-3.3, CAM-3.4 (CAM T4)
#[test]
fn conquering_three_quarters_wins_and_the_rest_lose() {
    // CAM T4: P0's land covers more than 74 % of a small map; P1 elsewhere.
    let mut world = game(14, 14, &[(P0, (6, 6)), (P1, (60, 60))]);
    world.set_mission(Mission::new(target::CONQUER, Vec::new()));
    world.step();
    let owned = world.owners.iter().filter(|o| **o == Some(P0)).count();
    assert!(owned * 100 > 74 * 196, "{owned} fields");
    assert!(matches!(world.outcome(P0), Some(Outcome::Won { .. })));
    // P1 never had a headquarters: lost first by CAM-3.2.
    assert!(matches!(
        world.outcome(P1),
        Some(Outcome::Lost {
            reason: LossReason::CastleDestroyed,
            ..
        })
    ));
    assert_eq!(world.mission().unwrap().completed, Some(target::CONQUER));
}

// CAM T5, T21: the coins target counts the coins the team's mints have made
// (the statistics' running total), not the stock: 106 coins put into the
// headquarters win nothing; the 100th coin made wins at the next test, and the
// other team loses with the mission not completed.
// spec: CAM-3.3, CAM-3.4 (CAM T5, T21)
#[test]
fn the_other_team_loses_with_mission_not_completed() {
    let mut world = game(60, 30, &[(P0, (10, 10)), (P1, (45, 15))]);
    world.set_mission(Mission::new(target::COINS, Vec::new()));
    let add = Command::AddGoods {
        player: P0,
        good: COIN,
        amount: 106,
    };
    assert_eq!(apply(&mut world, add), Ok(()));
    world.step();
    assert_eq!(world.outcome(P0), None);
    world.statistics.entry(P0).or_default().coins = 99;
    world.step();
    assert_eq!(world.outcome(P0), None);
    // Coins spent meanwhile are not taken off: the stock emptied.
    assert_eq!(
        apply(&mut world, Command::ClearGoods { player: P0 }),
        Ok(())
    );
    world.statistics.entry(P0).or_default().coins = 100;
    world.step();
    assert!(matches!(world.outcome(P0), Some(Outcome::Won { .. })));
    assert_eq!(
        world.outcome(P1),
        Some(Outcome::Lost {
            tick: world.tick() - 1,
            reason: LossReason::MissionNotCompleted
        })
    );
    assert!(world
        .mission_events()
        .contains(&MissionEvent::Won { player: P0 }));
}

// CAM T21 (c): two allies whose mints made 60 and 40 win together; a lone
// enemy's coins are not theirs.
// spec: CAM-3.3 (CAM T21)
#[test]
fn a_team_sums_the_coins_its_players_made() {
    let setup = crate::GameSetup {
        players: vec![(P0, (10, 10)), (P1, (45, 15)), (PlayerId(2), (10, 25))],
        local_player: P0,
        teams: vec![(P0, 0), (PlayerId(2), 0), (P1, -1)],
        ..Default::default()
    };
    let mut world = World::new_game(5, flat(60, 40), rules(), &setup);
    world.set_mission(Mission::new(target::COINS, Vec::new()));
    world.statistics.entry(P0).or_default().coins = 60;
    world.statistics.entry(P1).or_default().coins = 99;
    world.step();
    assert_eq!(world.outcome(P0), None);
    assert_eq!(world.outcome(P1), None);
    world.statistics.entry(PlayerId(2)).or_default().coins = 40;
    world.step();
    assert!(matches!(world.outcome(P0), Some(Outcome::Won { .. })));
    assert!(matches!(
        world.outcome(PlayerId(2)),
        Some(Outcome::Won { .. })
    ));
    assert!(matches!(world.outcome(P1), Some(Outcome::Lost { .. })));
    // The briefing panel's figure is each player's own (UI-GAME-2.4).
    assert_eq!(world.coins_produced(P0), 60);
    assert_eq!(world.coins_produced(PlayerId(2)), 40);
}

// spec: CAM-3.2, CAM-3.3 (CAM T6, T7)
#[test]
fn destroying_all_enemies_wins_and_a_lost_castle_loses() {
    // CAM T6, T7: P1's headquarters goes; P1 is lost, then P0 has won.
    let mut world = game(60, 30, &[(P0, (10, 10)), (P1, (45, 15))]);
    world.set_mission(Mission::new(target::DESTROY_ENEMIES, Vec::new()));
    world.step();
    assert_eq!(world.outcome(P0), None);
    let index = world.terrain.index((45, 15));
    world.buildings[index] = None;
    world.step();
    assert!(matches!(
        world.outcome(P1),
        Some(Outcome::Lost {
            reason: LossReason::CastleDestroyed,
            ..
        })
    ));
    assert!(matches!(world.outcome(P0), Some(Outcome::Won { .. })));
    assert_eq!(
        world.mission().unwrap().completed,
        Some(target::DESTROY_ENEMIES)
    );
}

// spec: CAM-3.1
#[test]
fn no_mission_no_results() {
    let mut world = game(60, 30, &[(P0, (10, 10)), (P1, (200, 200))]);
    run(&mut world, 3);
    assert_eq!(world.outcome(P1), None);
    assert!(world.mission_events().is_empty());
}

// spec: CAM-1.3 (CAM T1)
#[test]
fn locked_buildings_cannot_be_placed() {
    // CAM T1 (the locks): the type is refused for that player only.
    let mut world = alone(target::ENDLESS, Vec::new());
    let lock = Command::LockBuilding {
        player: P0,
        building: HUT,
    };
    assert_eq!(apply(&mut world, lock), Ok(()));
    assert!(world.is_locked(P0, HUT));
    assert!(!world.is_locked(P1, HUT));
    let place = Command::PlaceBuilding {
        player: P0,
        building: HUT,
        at: (14, 10),
    };
    assert_eq!(apply(&mut world, place), Err(Rejection::BuildingLocked));
}

// spec: CAM-1.3 (CAM T1)
#[test]
fn script_stock_commands() {
    // CAM T1: 40 soldiers of rank 0 into the headquarters; clearResources.
    let mut world = alone(target::ENDLESS, Vec::new());
    let soldiers = world.stock_soldiers(HQ0)[0];
    let add = |good| Command::AddGoods {
        player: P0,
        good,
        amount: 40,
    };
    assert_eq!(apply(&mut world, add(RANK[0])), Ok(()));
    // One may have left for the step's own needs.
    assert!(world.stock_soldiers(HQ0)[0] + 1 >= soldiers + 40);
    assert_eq!(apply(&mut world, add(COIN)), Ok(()));
    assert_eq!(world.warehouse(HQ0).unwrap().count(COIN), 40);
    assert_eq!(
        apply(&mut world, Command::ClearGoods { player: P0 }),
        Ok(())
    );
    assert!(world.stock(HQ0).unwrap().is_empty());
    let unknown = Command::AddGoods {
        player: P0,
        good: 9999,
        amount: 1,
    };
    assert_eq!(apply(&mut world, unknown), Err(Rejection::UnknownGood));
}

// spec: CAM-1.3 (CAM T23a)
#[test]
fn created_buildings_are_finished_and_manned() {
    let mut world = alone(target::ENDLESS, Vec::new());
    let barracks = Command::CreateBuilding {
        player: P0,
        building: BARRACKS,
        at: (16, 12),
        settler: Some(RANK[3]),
    };
    assert_eq!(apply(&mut world, barracks), Ok(()));
    let b = *world.building_at((16, 12)).unwrap();
    assert!(!b.under_construction);
    assert_eq!(world.flags().count(), 2);
    // Three soldiers, listed from the start, not yet inside: they walk out
    // to the flag and back first (CAM-1.3, T23a).
    let garrison = world.garrison((16, 12));
    assert_eq!(garrison.len(), 3);
    assert!(garrison
        .iter()
        .all(|s| (s.rank, s.health, s.present) == (3, 6, false)));
    let hut = Command::CreateBuilding {
        player: P0,
        building: HUT,
        at: (6, 14),
        settler: Some(HELPER),
    };
    assert_eq!(apply(&mut world, hut), Ok(()));
    assert_eq!(world.building_at((6, 14)).unwrap().workers, 1);
    let again = Command::CreateBuilding {
        player: P0,
        building: CASTLE,
        at: (6, 14),
        settler: None,
    };
    assert_eq!(apply(&mut world, again), Err(Rejection::TooCloseToBuilding));
}

// spec: CAM-3.7
#[test]
fn cheats() {
    let mut world = alone(target::COINS, Vec::new());
    let cheat = |cheat| Command::Cheat { player: P0, cheat };
    assert_eq!(apply(&mut world, cheat(Cheat::ShowMeTheWorld)), Ok(()));
    assert!(world.is_explored(P0, (39, 39)));
    let coins = world
        .stock(HQ0)
        .unwrap()
        .iter()
        .find(|g| g.0 == COIN)
        .map_or(0, |g| g.1);
    assert_eq!(apply(&mut world, cheat(Cheat::GiveMeSomeMore)), Ok(()));
    let after = world
        .stock(HQ0)
        .unwrap()
        .iter()
        .find(|g| g.0 == COIN)
        .unwrap()
        .1;
    assert_eq!(after, coins + 10);
    assert_eq!(apply(&mut world, cheat(Cheat::INeedSomeHelp)), Ok(()));
    assert_eq!(world.mission().unwrap().completed, Some(target::COINS));
    // The interface hears of it as of any completion (seen in the harness: the
    // event was cleared before the step's end).
    assert_eq!(
        world.mission_events(),
        [MissionEvent::Completed {
            value: target::COINS
        }]
    );
    assert_eq!(world.outcome(PlayerId(0)), None);
    world.step();
    assert_eq!(world.mission_events(), []);
}

// spec: none (determinism of missions: same commands, same world)
#[test]
fn missions_are_deterministic() {
    let make = || {
        let mut w = game(60, 30, &[(P0, (10, 10)), (P1, (45, 15))]);
        w.set_mission(Mission::new(
            target::CONQUER,
            vec![trigger(TriggerKind::Territory, (12, 10), "a")],
        ));
        run(&mut w, 120);
        w.state_hash()
    };
    assert_eq!(make(), make());
    let _ = rules();
}

// CAM-3.1b (CAM T15): at a campaign game's set-up a victory region's 19 fields
// within distance 2 start explored for its player; an explored or a territory
// trigger's field does not, nor any field beyond the ring 2.
// spec: CAM-3.1b (CAM T15)
#[test]
fn a_victory_regions_surroundings_start_explored() {
    let gate = (30, 30);
    let mut world = alone(
        target::PORTAL,
        vec![
            trigger(TriggerKind::Explored, (30, 20), "seen"),
            trigger(TriggerKind::Territory, (20, 30), "land"),
            trigger(TriggerKind::Victory, gate, "RegionVictory__0"),
        ],
    );
    let explored = |w: &World| -> Vec<Point> {
        (0..40)
            .flat_map(|y| (0..40).map(move |x| (x, y)))
            .filter(|&f| w.is_explored(P0, f) && crate::grid::distance(f, HQ0) > 12)
            .collect()
    };
    assert!(explored(&world).is_empty());
    world.explore_victory_regions();
    let patch = explored(&world);
    assert_eq!(patch.len(), 19);
    assert!(patch.iter().all(|&f| crate::grid::distance(f, gate) <= 2));
    assert!(!world.is_explored(P0, (30, 20)) && !world.is_explored(P0, (20, 30)));
    assert!(!world.is_explored(P1, gate));
}

/// The ends of every road, either way round.
fn road_ends(world: &World) -> Vec<(Point, Point)> {
    world
        .roads()
        .map(|r| (r.path[0], *r.path.last().unwrap()))
        .collect()
}

fn has_road(ends: &[(Point, Point)], a: Point, b: Point) -> bool {
    ends.contains(&(a, b)) || ends.contains(&(b, a))
}

/// CAM-1.3b T16: `createStreet` between two flags builds the road; one
/// ending on a field of another road without a flag places a flag there,
/// which splits that road, and builds its road to it (tutorial03's two
/// calls, on the synthetic map).
// spec: CAM-1.3b (CAM T16)
#[test]
fn create_street_joins_flags_and_splits_a_road_it_ends_on() {
    let mut world = alone(target::ENDLESS, Vec::new());
    let a = world.flags().next().expect("the headquarters' flag").0;
    let (c, d) = ((a.0 + 4, a.1 - 3), (a.0 + 4, a.1 + 3));
    for at in [c, d] {
        assert_eq!(
            apply(&mut world, Command::PlaceFlag { player: P0, at }),
            Ok(())
        );
    }
    let first = Command::CreateStreet {
        player: P0,
        from: c,
        to: d,
    };
    assert_eq!(apply(&mut world, first), Ok(()));
    assert!(has_road(&road_ends(&world), c, d));
    let x = world
        .roads()
        .last()
        .unwrap()
        .path
        .iter()
        .copied()
        .find(|&f| crate::grid::distance(f, c) >= 2 && crate::grid::distance(f, d) >= 2)
        .expect("a middle field");
    assert_eq!(world.flag_at(x), None);
    let second = Command::CreateStreet {
        player: P0,
        from: a,
        to: x,
    };
    assert_eq!(apply(&mut world, second), Ok(()));
    assert_eq!(world.flag_at(x), Some(P0));
    let ends = road_ends(&world);
    assert_eq!(ends.len(), 3, "{ends:?}");
    for (p, q) in [(c, x), (x, d), (a, x)] {
        assert!(has_road(&ends, p, q), "no road {p:?} - {q:?} in {ends:?}");
    }
    // The player's roads, on land (each asks for its carrier as the
    // player's own, through the same builder as the road command).
    assert!(world.roads().all(|r| r.owner == P0 && !r.water));
}

/// CAM-1.3b T17: an end on a free field that is on no road gets neither a
/// flag nor a road; and without the player's flag at the start nothing is
/// built at all.
// spec: CAM-1.3b (CAM T17)
#[test]
fn create_street_to_a_free_field_or_from_no_flag_builds_nothing() {
    let mut world = alone(target::ENDLESS, Vec::new());
    let a = world.flags().next().expect("the headquarters' flag").0;
    let free = (a.0 + 4, a.1);
    assert_eq!(world.flag_at(free), None);
    assert!(world.road_at(free).is_none());
    let to_free = Command::CreateStreet {
        player: P0,
        from: a,
        to: free,
    };
    assert!(apply(&mut world, to_free).is_err());
    assert_eq!(world.flag_at(free), None);
    assert_eq!(world.roads().count(), 0);
    // From a field without a flag to the headquarters' flag: no flag is
    // placed at the start, no road built.
    let from_free = Command::CreateStreet {
        player: P0,
        from: free,
        to: a,
    };
    assert_eq!(apply(&mut world, from_free), Err(Rejection::NoFlagAtStart));
    assert_eq!(world.flag_at(free), None);
    assert_eq!(world.roads().count(), 0);
}

/// A settler's number, field and step progress.
type Placed = (u32, Point, f32);

/// The settlers of `profession` on the map, by object number.
fn made(world: &World, profession: u32) -> Vec<Placed> {
    let mut found: Vec<Placed> = world
        .settlers()
        .map(|(_, s)| s)
        .filter(|s| s.profession == profession)
        .map(|s| (s.number, s.walker.at, s.walker.progress()))
        .collect();
    found.sort_by_key(|&(n, _, _)| n);
    found
}

/// CAM T23a (CAM-1.3): `createBuildingWithSettler` puts three soldiers into a
/// military building, one settler into any other, all on the building's own
/// field. Each walks to the flag and back at the level rate whatever the rise:
/// a soldier begins his step in tick 1 and moves from tick 2, stands on the
/// flag in tick 24 and on the building's field in tick 48, garrison from 49;
/// the other settler is one tick ahead (flag 23, field 47). A barracks with
/// two places turns away the first made soldier on its flag in tick 24; the
/// soldier pass releases none of them on the way and files no request.
// spec: CAM-1.3 (CAM T23a)
#[test]
fn script_settlers_walk_out_to_the_flag_and_back_in() {
    let mut world = alone(target::ENDLESS, Vec::new());
    let (barracks, hut) = ((16, 12), (6, 14));
    // A rise between each building and its flag: the walk ignores it.
    for at in [barracks, hut] {
        crate::test_support::set_height(&mut world.terrain, at, 4);
    }
    world.submit(Command::CreateBuilding {
        player: P0,
        building: BARRACKS,
        at: barracks,
        settler: Some(RANK[0]),
    });
    world.submit(Command::CreateBuilding {
        player: P0,
        building: HUT,
        at: hut,
        settler: Some(HELPER),
    });
    let start = world.tick();
    let flag = world.flag_of(barracks);
    let mut soldiers_at: Vec<(u64, Vec<Placed>)> = Vec::new();
    let mut helper_at: Vec<(u64, Point, f32)> = Vec::new();
    let mut requests = 0;
    for _ in 0..50 {
        world.step();
        let t = world.tick() - start;
        let walking: Vec<_> = made(&world, RANK[0])
            .into_iter()
            .filter(|&(_, at, _)| at == barracks || at == flag)
            .collect();
        soldiers_at.push((t, walking));
        let helpers: Vec<_> = made(&world, HELPER)
            .into_iter()
            .filter(|&(_, at, _)| at == hut || at == world.flag_of(hut))
            .collect();
        if let Some(&(_, at, p)) = helpers.first() {
            helper_at.push((t, at, p));
        }
        requests = requests.max(world.linked_requests(P0, world.target_of(barracks).unwrap()));
        if t < 48 {
            assert_eq!(world.present_soldiers(barracks), 0, "tick {t}");
        }
    }
    let at = |t: u64| soldiers_at[(t - 1) as usize].1.clone();
    // Tick 1: three soldiers on the building's field, not yet moving.
    let first = at(1);
    assert_eq!(first.len(), 3, "{first:?}");
    assert!(first.iter().all(|&(_, f, p)| f == barracks && p == 0.0));
    // Tick 2: the level rate, 0.045.
    assert!(at(2).iter().all(|&(_, _, p)| (p - 0.045).abs() < 1e-6));
    assert!(at(23).iter().all(|&(_, f, _)| f == barracks));
    assert!(at(24).iter().all(|&(_, f, p)| f == flag && p == 0.0));
    // Tick 25: the step back begun at progress 0 (the turned-away one stands).
    assert!(at(25).iter().all(|&(_, f, p)| f == flag && p == 0.0));
    let numbers: Vec<u32> = first.iter().map(|&(n, _, _)| n).collect();
    let military = world.military_at(barracks).unwrap();
    assert_eq!(military.soldiers.len(), 2, "one turned away");
    let kept: Vec<u32> = military
        .soldiers
        .iter()
        .map(|&id| world.settlers[id].as_ref().unwrap().number)
        .collect();
    assert_eq!(kept, numbers[1..].to_vec(), "the first made goes");
    let back = at(48);
    for n in &numbers[1..] {
        assert!(
            back.iter().any(|&(m, f, _)| m == *n && f == barracks),
            "{back:?}"
        );
    }
    assert!(at(47)
        .iter()
        .filter(|&&(n, _, _)| n != numbers[0])
        .all(|&(_, f, _)| f == flag));
    assert_eq!(world.present_soldiers(barracks), 2, "garrison from 49");
    assert_eq!(requests, 0, "no request filed");
    // The helper: moving in tick 1, on the flag in 23, back in 47.
    let h = |t: u64| {
        helper_at
            .iter()
            .find(|&&(u, _, _)| u == t)
            .copied()
            .unwrap()
    };
    assert!((h(1).2 - 0.045).abs() < 1e-6, "{:?}", h(1));
    assert_eq!(h(22).1, hut);
    assert_eq!((h(23).1, h(23).2), (world.flag_of(hut), 0.0));
    assert_eq!(h(46).1, world.flag_of(hut));
    assert_eq!(h(47).1, hut);
    assert_eq!(world.building_at(hut).unwrap().workers, 1);
}

/// CAM-1.3b (T23a): starting `createStreet`'s route search takes one object
/// number before the road's own, so it counts one number more than the same
/// road built by the player.
// spec: CAM-1.3b (CAM T23a)
#[test]
fn create_street_takes_one_number_more_than_a_players_road() {
    let numbers_for = |command: fn(Point, Point) -> Command| {
        let mut world = alone(target::ENDLESS, Vec::new());
        let a = world.flags().next().expect("the headquarters' flag").0;
        let b = (a.0 + 4, a.1);
        assert_eq!(
            apply(&mut world, Command::PlaceFlag { player: P0, at: b }),
            Ok(())
        );
        let before = world.next_object;
        assert_eq!(world.apply(&command(a, b)), Ok(()));
        assert_eq!(world.roads().count(), 1);
        world.next_object - before
    };
    let script = numbers_for(|from, to| Command::CreateStreet {
        player: P0,
        from,
        to,
    });
    let player = numbers_for(|from, to| Command::BuildRoad {
        player: P0,
        from,
        to,
    });
    assert_eq!(script, player + 1);
}
