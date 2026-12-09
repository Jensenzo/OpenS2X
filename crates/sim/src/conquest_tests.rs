//! Tests of `specs/MIL-conquest.md`.

use crate::combat_tests::{attack, fill, privates, scene, TARGET};
use crate::conquest::{catapult_misses, turn_steps};
use crate::grid::{self, Point};
use crate::map::state;
use crate::military_tests::*;
use crate::movement::{self, Walker};
use crate::test_support::{apply, P0};
use crate::{AttackRecord, AttackStep, CatapultPhase, DefendStep, PlayerId, Settler, SettlerJob};
use crate::{BuildingSize, World, SOLDIER_RANKS};
use crate::{Command, Rejection};

fn message_count(world: &World, player: PlayerId, text: &str) -> usize {
    world
        .messages()
        .iter()
        .filter(|m| m.player == player && m.text == text)
        .count()
}

/// The soldiers of the building on `at` are dead.
fn kill_defenders(world: &mut World, at: Point) {
    let ids = std::mem::take(&mut world.military.get_mut(&at).unwrap().soldiers);
    for id in ids {
        world.settlers[id] = None;
    }
}

/// An attacker of player 0 waiting on `field` for the target on `TARGET`.
fn waiting_attacker(world: &mut World, home: Point, field: Point) -> usize {
    let home = world.target_of(home).unwrap();
    let target = world.target_of(TARGET).unwrap();
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home,
            health: 3,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    // MIL-ATK-2.3: he stays on his home's list.
    world.military.get_mut(&home.at).unwrap().soldiers.push(id);
    world.attackers.push(AttackRecord {
        soldier: id,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    id
}

// MIL-CON T1: the interceptor and the soldier inside both keep the building.
// spec: MIL-CON-1.1 (MIL-CON T1)
#[test]
fn con_t1_soldiers_out_still_defend() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3), (0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let ids = world.military_at(TARGET).unwrap().soldiers.clone();
    assert!(!world.can_take(target, P0));
    world.settlers[ids[1]].as_mut().unwrap().job = SettlerJob::Defend {
        home: target,
        health: 3,
        step: DefendStep::Waiting,
        opponent: None,
        intercept: true,
        defends: Some(target),
        meeting: None,
        sent: 0,
    };
    // The one inside is an opponent still.
    assert!(!world.can_take(target, P0));
    world.settlers[ids[0]] = None;
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .retain(|&s| s != ids[0]);
    // The interceptor counts although nobody is inside.
    assert!(!world.can_take(target, P0));
    world.settlers[ids[1]] = None;
    world.military.get_mut(&TARGET).unwrap().soldiers.clear();
    assert!(world.can_take(target, P0));
}

// MIL-CON T2: a soldier still walking in does not count.
// spec: MIL-CON-1.1, MIL-SOL-2.4 (T2)
#[test]
fn con_t2_walking_in_does_not_count() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    let target = world.target_of(TARGET).unwrap();
    let walker = world.add_settler(Settler {
        number: 0,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new((60, 20)),
        job: SettlerJob::ToMilitary {
            target,
            health: 3,
            returning: false,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .push(walker);
    assert!(world.can_take(target, P0));
    // An own building can always be entered (MIL-CON-1.1).
    let defender = garrison(&mut world, TARGET, 0, 3);
    assert!(!world.can_take(target, P0));
    assert!(world.can_take(target, P1));
    let _ = defender;
}

// MIL-CON T20 (MIL-CON-1.1 condition 2): every soldier on the target's list
// only on his way in, but an interceptor of another building waits outside for
// it, unpaired: no opponent is missing, so it cannot be taken. Without him it
// can.
// spec: MIL-CON-1.1 (MIL-CON T20), MIL-ATK-5.1
#[test]
fn con_t20_an_available_interceptor_keeps_the_building() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    let target = world.target_of(TARGET).unwrap();
    let other = world.target_of((60, 20)).unwrap();
    let coming = world.add_settler(Settler {
        number: 0,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new((58, 20)),
        job: SettlerJob::ToMilitary {
            target,
            health: 3,
            returning: false,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .push(coming);
    assert!(world.can_take(target, P0), "condition 1 holds");
    let interceptor = garrison(&mut world, (60, 20), 0, 3);
    {
        let s = world.settlers[interceptor].as_mut().unwrap();
        s.walker = Walker::new((52, 21));
        s.job = SettlerJob::Defend {
            home: other,
            health: 3,
            step: DefendStep::Waiting,
            opponent: None,
            intercept: true,
            defends: Some(target),
            meeting: Some((52, 21)),
            sent: 1,
        };
    }
    assert!(!world.can_take(target, P0), "an interceptor is available");
    // Defending another building he is no opponent here.
    if let SettlerJob::Defend { defends, .. } =
        &mut world.settlers[interceptor].as_mut().unwrap().job
    {
        *defends = Some(other);
    }
    assert!(world.can_take(target, P0));
}

/// MIL-CON-6: the messages of a conquest go to their players at their
/// places: "Lost Military Building to enemy." to the old owner and
/// "Military Building conquered." to the conqueror, both at the building,
/// and "Lost Territory." to the field's previous owner at the field. With
/// no defender left no duel is fought, so nobody is told "You are under
/// attack!".
// spec: MIL-CON-6, TER-3.3
#[test]
fn the_war_messages_go_to_their_players_at_their_places() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    run(&mut world, 700);
    assert_eq!(world.building_at(TARGET).expect("taken").owner, P0);
    let at = |player: PlayerId, text: &str| -> Vec<Point> {
        world
            .messages()
            .iter()
            .filter(|m| m.player == player && m.text == text)
            .map(|m| m.at)
            .collect()
    };
    assert!(at(P1, "You are under attack!").is_empty());
    assert_eq!(at(P1, "Lost Military Building to enemy."), [TARGET]);
    assert!(at(P0, "Lost Military Building to enemy.").is_empty());
    assert_eq!(at(P0, "Military Building conquered."), [TARGET]);
    assert!(at(P1, "Military Building conquered.").is_empty());
    let lost = at(P1, "Lost Territory.");
    assert!(!lost.is_empty(), "the old owner lost land");
    for field in lost {
        assert_eq!(world.field_owner(field), Some(P0), "{field:?}");
    }
    assert!(at(P0, "Lost Territory.").is_empty());
}

// MIL-CON T3: the whole way, from the order to the taken building.
// spec: MIL-CON-1.1, MIL-CON-1.2, MIL-CON-2.2, MIL-CON-2.3 (T3), MIL-ATK-2.3
#[test]
fn con_t3_conquest() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    let old = world.building_at(TARGET).unwrap().serial;
    run(&mut world, 700);
    let b = world.building_at(TARGET).expect("the new tower");
    assert_eq!(b.owner, P0);
    assert_eq!(b.building_type, TOWER);
    assert!(!b.under_construction);
    assert_ne!(b.serial, old);
    assert!(world.ruins().is_empty(), "no ruin for a conquest");
    assert_eq!(
        message_count(&world, P1, "Lost Military Building to enemy."),
        1
    );
    assert_eq!(message_count(&world, P0, "Military Building conquered."), 1);
    // It claimed at once: range 10 around it.
    assert!(world.military_at(TARGET).unwrap().applied);
    assert_eq!(world.field_owner((59, 20)), Some(P0));
    assert!(world.is_explored(P0, (62, 20)));
    // The taker went in, and left the guard house's list (MIL-ATK-2.3).
    assert_eq!(world.military_at(TARGET).unwrap().soldiers.len(), 1);
    assert_eq!(world.military_at((40, 20)).unwrap().soldiers.len(), 1);
    assert_eq!(world.present_soldiers(TARGET), 1);
    assert!(world.attack_records().is_empty());
    // It has the creation defaults.
    let m = world.military_at(TARGET).unwrap();
    assert!(m.coin_switch && !m.move_out);
}

// MIL-CON T23 (MIL-CON-2.2 step 4): the building a take-over makes is created
// finished and levels its ground at once: a tower (a levelled size) whose six
// neighbours stand higher than its field (another site's levelling beside it)
// has them set to its own field's height, which it keeps (no mean taken first).
// spec: MIL-CON-2.2 (T23), ECO-HQ-1.2, ECO-HQ-4.8
#[test]
fn con_t23_a_taken_building_levels_its_ground() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let own = world.terrain().height_at(TARGET);
    let neighbours: Vec<Point> = world
        .terrain()
        .neighbours(TARGET)
        .into_iter()
        .flatten()
        .collect();
    for (k, &n) in neighbours.iter().enumerate() {
        world.set_field_height(n, own + 100 + 10 * k as i32);
    }
    assert!(neighbours
        .iter()
        .all(|&n| world.terrain().height_at(n) != own));
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    run(&mut world, 700);
    assert_eq!(world.building_at(TARGET).unwrap().owner, P0, "taken");
    assert_eq!(
        world.terrain().height_at(TARGET),
        own,
        "its own height kept"
    );
    for &n in &neighbours {
        assert_eq!(world.terrain().height_at(n), own, "{n:?} levelled");
    }
}

// MIL-CON T31 (MIL-CON-2.2 step 4): a tower taken while it is being made a
// fortress becomes a tower of the tower's own size: the larger footprint the
// upgrade had blocked is walkable again.
// spec: MIL-CON-2.2 (MIL-CON T31)
#[test]
fn con_t31_a_conquered_upgrade_keeps_the_old_size() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    // The upgrade to a fortress has begun: the building blocks a large area.
    let tower = world.building_types.get_mut(&TOWER).unwrap();
    tower.upgrade_to = Some(FORTRESS);
    let fortress = world.building_types.get_mut(&FORTRESS).unwrap();
    fortress.costs = vec![(crate::military_tests::STONE, 5)];
    let at = TARGET;
    assert_eq!(
        apply(&mut world, Command::UpgradeBuilding { player: P1, at }),
        Ok(())
    );
    assert_eq!(world.upgrading(TARGET), Some(FORTRESS));
    let medium = world.footprint_of(TARGET, BuildingSize::Medium);
    let large = world.footprint_of(TARGET, BuildingSize::Large);
    assert!(large
        .iter()
        .all(|&f| world.terrain().has(f, state::MOVEMENT_BLOCKED)));
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    run(&mut world, 700);
    let b = world.building_at(TARGET).expect("taken");
    assert_eq!((b.owner, b.building_type), (P0, TOWER));
    assert_eq!(b.size, BuildingSize::Medium, "the tower's own size");
    assert_eq!(world.upgrading(TARGET), None, "the upgrade forgotten");
    for field in large.iter().filter(|f| !medium.contains(f)) {
        assert!(
            !world.terrain().has(*field, state::MOVEMENT_BLOCKED),
            "{field:?} walkable again"
        );
    }
}

// MIL-CON T18 (MIL-CON-1.2, 2.3): an attacker reaching the door (the target's
// flag) with the condition holding only turns to capturing in that update (the
// building still the enemy's); in his next update he takes it and stands on the
// flag (the walk to the flag, of no step, ordered then); the step from the flag
// into the building starts at progress 0 in the update after and moves from the
// next.
// spec: MIL-CON-1.2 (MIL-CON T18), MIL-CON-2.3, MIL-CON-2.2
#[test]
fn con_t18_the_take_over_one_update_after_the_arrival() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let door = world.flag_of(TARGET);
    let attacker = waiting_attacker(&mut world, (40, 20), door);
    kill_defenders(&mut world, TARGET);
    // He walks to the door from its neighbour west, the field emptied.
    world.attackers[0].field = None;
    let guard = world.target_of((40, 20)).unwrap();
    {
        let s = world.settlers[attacker].as_mut().unwrap();
        s.walker = Walker::new((door.0 - 1, door.1));
        s.walker.walk([door]);
        s.job = SettlerJob::Attack {
            home: guard,
            health: 3,
            step: AttackStep::Walking,
        };
    }
    let owner = |w: &World| w.building_at(TARGET).map(|b| b.owner);
    let mut arrived = None;
    for _ in 0..100 {
        world.step();
        let s = world.settlers[attacker].as_ref().unwrap();
        if s.walker.at == door && !s.walker.is_walking() {
            arrived = Some(world.tick());
            break;
        }
    }
    let a = arrived.expect("at the door");
    assert_eq!(
        owner(&world),
        Some(P1),
        "still the enemy's in the arrival update"
    );
    assert!(matches!(
        world.settlers[attacker].as_ref().unwrap().job,
        SettlerJob::Attack {
            step: AttackStep::Capturing,
            ..
        }
    ));
    world.step();
    assert_eq!(world.tick(), a + 1);
    assert_eq!(owner(&world), Some(P0), "taken in his next update");
    let s = world.settlers[attacker].as_ref().unwrap();
    assert_eq!(s.walker.at, door, "on the flag");
    assert!(s.walker.next.is_none());
    world.step();
    let s = world.settlers[attacker].as_ref().unwrap();
    assert_eq!(s.walker.at, door, "the step in at progress 0");
    assert!(s.walker.next.is_none() && s.walker.has_walk());
    world.step();
    let s = world.settlers[attacker].as_ref().unwrap();
    assert_eq!(s.walker.next, Some(TARGET), "moving from the next update");
    assert!(s.walker.progress() > 0.0);
}

// MIL-CON-2.2 step 3a: the old flag goes as by the player: its roads, the
// wares lying on it. The new building has a fresh flag with no roads.
#[test]
fn con_t3a_the_old_flag_is_removed() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let flag = world.flag_of(TARGET);
    let other = (flag.0 + 3, flag.1);
    let p1 = PlayerId(1);
    assert_eq!(
        apply(
            &mut world,
            Command::PlaceFlag {
                player: p1,
                at: other
            }
        ),
        Ok(())
    );
    assert_eq!(
        apply(
            &mut world,
            Command::BuildRoad {
                player: p1,
                from: flag,
                to: other
            }
        ),
        Ok(())
    );
    assert_eq!(world.roads().count(), 1);
    for _ in 0..2 {
        world.new_ware_at(1, flag, None, None);
    }
    assert_eq!(world.wares_at(flag).len(), 2);
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    run(&mut world, 700);
    assert_eq!(world.building_at(TARGET).unwrap().owner, P0);
    assert_eq!(world.roads().count(), 0);
    assert_eq!(world.flag_of(TARGET), flag);
    assert_eq!(world.flag_at(flag), Some(P0));
    assert!(world.wares_at(flag).is_empty());
}

// TRN-ROAD T14: destroying a flag takes its roads, the building behind it
// with remains, and the wares lying on it.
// spec: TRN-ROAD-6.2, MIL-CON-4.4 (TRN-ROAD T14)
#[test]
fn road_t14_destroy_a_flag() {
    let mut world = owned_world(40, 40);
    finished(&mut world, P0, BARRACKS, (20, 20));
    let flag = world.flag_of((20, 20));
    let other = (flag.0 + 3, flag.1);
    assert_eq!(
        apply(
            &mut world,
            Command::PlaceFlag {
                player: P0,
                at: other
            }
        ),
        Ok(())
    );
    assert_eq!(
        apply(
            &mut world,
            Command::BuildRoad {
                player: P0,
                from: flag,
                to: other
            }
        ),
        Ok(())
    );
    for _ in 0..3 {
        world.new_ware_at(1, flag, None, None);
    }
    let outcome = apply(
        &mut world,
        Command::RemoveFlag {
            player: P0,
            at: flag,
        },
    );
    assert_eq!(outcome, Ok(()));
    assert_eq!(world.roads().count(), 0);
    assert!(world.building_at((20, 20)).is_none());
    assert_eq!(world.ruins().len(), 1, "removed with remains");
    assert_eq!(world.flag_at(flag), None);
    assert!(world.wares_at(flag).is_empty());
    assert_eq!(world.wares().count(), 0);
    // The other end flag stays (TRN-ROAD-6.1).
    assert_eq!(world.flag_at(other), Some(P0));
    // Not an owner's flag, not a road.
    assert_eq!(
        apply(
            &mut world,
            Command::RemoveFlag {
                player: P0,
                at: flag
            }
        ),
        Err(Rejection::NotAFlag)
    );
    assert_eq!(
        apply(
            &mut world,
            Command::RemoveRoad {
                player: P0,
                at: (21, 20)
            }
        ),
        Err(Rejection::NoRoad)
    );
}

// TRN-ROAD T15: a ware on its way to a building, destroyed with its flag:
// the building's order for that good is open again.
// spec: TRN-ROAD-6.4 (TRN-ROAD T15)
#[test]
fn road_t15_destroyed_ware_is_ordered_again() {
    let mut world = owned_world(40, 40);
    finished(&mut world, P0, BARRACKS, (30, 20));
    let target = world.target_of((30, 20)).unwrap();
    let destination = world.flag_of((30, 20));
    let lost = (22, 20);
    assert_eq!(
        apply(
            &mut world,
            Command::PlaceFlag {
                player: P0,
                at: lost
            }
        ),
        Ok(())
    );
    world.new_ware_at(COIN, lost, Some(destination), Some(target));
    let before = world.orders().len();
    assert_eq!(
        apply(
            &mut world,
            Command::RemoveFlag {
                player: P0,
                at: lost
            }
        ),
        Ok(())
    );
    assert_eq!(world.wares().count(), 0);
    let new: Vec<_> = world.orders()[before..].iter().collect();
    assert_eq!(new.len(), 1);
    assert_eq!((new[0].good, new[0].target.at), (COIN, (30, 20)));
}

// MIL-CON T4: eight attackers wait; the taker and five others go in (wanted 6),
// the other two walk home.
// spec: MIL-CON-2.3, MIL-CON-3.1 (MIL-CON T4)
#[test]
fn con_t4_filling_the_taken_building() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    // An enemy near, so that the new tower wants its full limit.
    fill(&mut world, P1, GUARD, (56, 20), &privates(1));
    fill(&mut world, P0, FORTRESS, (40, 20), &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    let flag = world.flag_of(TARGET);
    let fields: Vec<Point> = (1..=2)
        .flat_map(|k| grid::ring(TARGET, k, 100, 50))
        .filter(|&f| f != flag && !world.terrain().has(f, movement::NOT_WALKABLE))
        .take(8)
        .collect();
    assert_eq!(fields.len(), 8);
    for f in fields {
        waiting_attacker(&mut world, (40, 20), f);
    }
    run(&mut world, 1000);
    assert_eq!(world.building_at(TARGET).unwrap().owner, P0);
    assert_eq!(world.military_at(TARGET).unwrap().soldiers.len(), 6);
    assert_eq!(world.present_soldiers(TARGET), 6);
    // The two that did not fit are back in the fortress.
    assert_eq!(world.military_at((40, 20)).unwrap().soldiers.len(), 3);
    assert!(world.attack_records().is_empty());
    assert_eq!(
        world
            .settlers()
            .filter(|(_, s)| matches!(s.job, SettlerJob::Attack { .. }))
            .count(),
        0
    );
}

// A taken building's enemy distance is -1 until its first distance update,
// so it wants its full soldier limit then whatever the land around it: with
// no enemy near, the two attackers at its door both join in the take-over,
// though a far building wants one soldier; after the first update the
// building is far and lets one go.
// spec: MIL-CON-3.2, MIL-SOL-3.2, MIL-CON-3.1
#[test]
fn a_taken_building_first_wants_its_full_limit() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, FORTRESS, (40, 20), &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    let flag = world.flag_of(TARGET);
    let fields: Vec<Point> = (1..=2)
        .flat_map(|k| grid::ring(TARGET, k, 100, 50))
        .filter(|&f| f != flag && !world.terrain().has(f, movement::NOT_WALKABLE))
        .take(8)
        .collect();
    for f in fields {
        waiting_attacker(&mut world, (40, 20), f);
    }
    let mut taken = None;
    for _ in 0..1000 {
        world.step();
        if world.building_at(TARGET).unwrap().owner == P0 {
            let m = world.military_at(TARGET).unwrap();
            taken.get_or_insert((m.enemy_distance, m.soldiers.len()));
        }
    }
    assert_eq!(taken, Some((-1, 2)));
    let m = world.military_at(TARGET).unwrap();
    assert!(m.enemy_distance > 24, "far: {}", m.enemy_distance);
    assert_eq!(m.soldiers.len(), 1);
}

// MIL-CON T5: a headquarters is destroyed; the settlers of its stock walk out.
// spec: MIL-CON-2.1, MIL-CON-4.3 (MIL-CON T5), MIL-CON-6
#[test]
fn con_t5_headquarters_falls() {
    let mut world = scene();
    fill(&mut world, P0, GUARD, (76, 20), &privates(3));
    let hq = (85, 20);
    world.military.get_mut(&hq).unwrap().castle = [0; SOLDIER_RANKS];
    // Its soldiers go back into the stock, which is then set by hand.
    run(&mut world, 3);
    world.warehouses.get_mut(&hq).unwrap().stock = vec![(WOODCUTTER, 4), (HELPER, 30), (PLANK, 50)];
    world.submit(crate::Command::Attack {
        player: P0,
        target: hq,
        count: 1,
        strong_first: false,
    });
    for _ in 0..800 {
        world.step();
        if world.building_at(hq).is_none() {
            break;
        }
    }
    assert!(world.building_at(hq).is_none(), "the headquarters fell");
    assert_eq!(message_count(&world, P0, "Attacked Castle destroyed."), 1);
    // MIL-CON-4.1 (MIL-CON T25): a captured headquarters leaves burning
    // remains.
    assert_eq!(world.ruins().len(), 1);
    let walking = world
        .settlers()
        .filter(|(_, s)| s.player == P1 && s.profession == WOODCUTTER)
        .count();
    assert_eq!(walking, 4);
    // The attacker goes home.
    assert!(world
        .settlers()
        .any(|(_, s)| s.player == P0 && matches!(s.job, SettlerJob::Attack { .. })));
}

// MIL-CON-4.3 with soldiers in the stock: helpers and wares are lost.
#[test]
fn con_4_3_stock_settlers_walk_out() {
    let mut world = scene();
    let hq = (85, 20);
    world.military.get_mut(&hq).unwrap().castle = [0; SOLDIER_RANKS];
    run(&mut world, 3);
    world.warehouses.get_mut(&hq).unwrap().stock =
        vec![(WOODCUTTER, 4), (RANK[0], 2), (HELPER, 30), (PLANK, 50)];
    world.remove_with_remains(hq);
    let mut found: Vec<u32> = world
        .settlers()
        .filter(|(_, s)| s.player == P1)
        .map(|(_, s)| s.profession)
        .collect();
    found.sort_unstable();
    assert_eq!(
        found,
        vec![RANK[0], RANK[0], WOODCUTTER, WOODCUTTER, WOODCUTTER, WOODCUTTER]
    );
}

// MIL-CON T24 (4.3): a fallen warehouse's settlers are made in ascending
// profession id read as a signed 32-bit number, one after the other within a
// profession: a storehouse's seven, in the recorded order.
// spec: MIL-CON-4.3 (MIL-CON T24), SIM-START-4.2
#[test]
fn con_t24_stock_settlers_in_signed_id_order() {
    const RECORDED: [u32; 7] = [
        0xDD2D_AEBE,
        0x2195_BC53,
        0x2740_000E,
        0x2C50_533E,
        0x2C50_533E,
        0x35A8_2813,
        0x6EBA_970E,
    ];
    let mut world = scene();
    let hq = (85, 20);
    world.military.get_mut(&hq).unwrap().castle = [0; SOLDIER_RANKS];
    run(&mut world, 3);
    let settler = world.goods[&WOODCUTTER].clone();
    for id in RECORDED {
        world.goods.insert(id, settler.clone());
    }
    world.warehouses.get_mut(&hq).unwrap().stock = vec![
        (0x2740_000E, 1),
        (0x2C50_533E, 2),
        (PLANK, 50),
        (0x6EBA_970E, 1),
        (0x2195_BC53, 1),
        (0xDD2D_AEBE, 1),
        (0x35A8_2813, 1),
    ];
    let before = world.next_object();
    world.remove_with_remains(hq);
    let mut made: Vec<(u32, u32)> = world
        .settlers()
        .filter(|(_, s)| s.player == P1 && RECORDED.contains(&s.profession))
        .map(|(_, s)| (s.number, s.profession))
        .collect();
    made.sort_unstable();
    let recorded: Vec<(u32, u32)> = (before..).zip(RECORDED).collect();
    assert_eq!(made, recorded);
}

/// A finished hut of player 0 on (20, 20) whose type costs frame 2 planks
/// and main 3 planks and 4 stones.
fn costly_hut() -> (World, Point) {
    let mut world = owned_world(40, 40);
    let hut = world.building_types.get_mut(&HUT).unwrap();
    hut.frame_costs = vec![(PLANK, 2)];
    hut.costs = vec![(PLANK, 3), (STONE, 4)];
    finished(&mut world, P0, HUT, (20, 20));
    let flag = world.flag_of((20, 20));
    (world, flag)
}

fn goods_at(world: &World, flag: Point) -> Vec<u32> {
    world
        .wares_at(flag)
        .iter()
        .map(|&w| world.ware(w).unwrap().good)
        .collect()
}

// MIL-CON T17 (4.1, 4.4; AI-CON-9.3): the computer player's demolish
// removes the building with remains. Frame round(1 x 2) = 2 planks, main
// M = 7: 3 planks, 4 stones; halved rounded up: 3 planks, 2 stones, put on
// the flag in ascending good order one per round (stone 65, plank 67): stone,
// plank, stone, plank, plank; the five wares take their numbers, then the
// ruin one more.
// spec: MIL-CON-4.1, MIL-CON-4.4 (MIL-CON T17), AI-CON-9.3, SIM-START-4.2
#[test]
fn con_t17_a_torn_down_building_leaves_material_and_a_ruin() {
    let (mut world, flag) = costly_hut();
    let before = world.next_object();
    let torn = Command::TearDown {
        player: P0,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, torn), Ok(()));
    assert!(world.building_at((20, 20)).is_none());
    assert_eq!(world.ruins().len(), 1);
    assert_eq!(goods_at(&world, flag), [STONE, PLANK, STONE, PLANK, PLANK]);
    assert_eq!(world.next_object(), before + 6);
    // Only the owner tears down.
    let (mut world, _) = costly_hut();
    let foreign = Command::TearDown {
        player: P1,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, foreign), Err(Rejection::NoBuilding));
}

// MIL-CON T14 (4.4): remains of 5 wares on a flag already holding 4: 2 are
// put down (the flag at 6), 3 lost.
// spec: MIL-CON-4.4 (MIL-CON T14)
#[test]
fn con_t14_remains_that_do_not_fit_are_lost() {
    let (mut world, flag) = costly_hut();
    for _ in 0..4 {
        world.new_ware_at(COIN, flag, None, None);
    }
    world.remove_with_remains((20, 20));
    assert_eq!(
        goods_at(&world, flag),
        [COIN, COIN, COIN, COIN, STONE, PLANK]
    );
}

// MIL-CON T29 (4.4 step 5): the flag's count is TRN-CARRY-4.1's, the wares
// lying there and the places kept for wares on their way: with 4 lying and 2
// coming, nothing of the remains fits and no ware takes a number (Paradise
// Island's woodcutter (183, 165), counter 14 175).
// spec: MIL-CON-4.4 (MIL-CON T29), TRN-CARRY-4.1
#[test]
fn con_t29_places_kept_for_coming_wares_count() {
    let (mut world, flag) = costly_hut();
    for _ in 0..4 {
        world.new_ware_at(COIN, flag, None, None);
    }
    let mut score = 0;
    for _ in 0..2 {
        assert!(world.flag_reserve_direct(flag, COIN, &mut score));
    }
    let before = world.next_object();
    world.remove_with_remains((20, 20));
    assert_eq!(goods_at(&world, flag), [COIN; 4]);
    // The ruin alone takes a number.
    assert_eq!(world.next_object(), before + 1);
}

// MIL-CON-4.4 step 4: a site before any work gives back nothing of its
// type's material but its unused material in full, and leaves no ruin.
// spec: MIL-CON-4.4, MIL-CON-4.1
#[test]
fn con_4_4_a_site_gives_back_its_unused_material() {
    let mut world = owned_world(40, 40);
    let hut = world.building_types.get_mut(&HUT).unwrap();
    hut.frame_costs = vec![(PLANK, 2)];
    hut.costs = vec![(PLANK, 3), (STONE, 4)];
    let placed = Command::PlaceBuilding {
        player: P0,
        building: HUT,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, placed), Ok(()));
    world.sites.get_mut(&(20, 20)).unwrap().on_site = vec![(PLANK, 3)];
    let flag = world.flag_of((20, 20));
    world.remove_with_remains((20, 20));
    assert_eq!(goods_at(&world, flag), [PLANK, PLANK, PLANK]);
    assert!(world.ruins().is_empty());
}

// MIL-CON-4.1: a burnt warehouse leaves a ruin that burns out.
#[test]
fn con_4_1_ruins_burn_out() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    world.remove_with_remains(TARGET);
    assert_eq!(world.ruins().len(), 1);
    assert!(world.building_at(TARGET).is_none());
    run(&mut world, 332);
    assert_eq!(world.ruins().len(), 1);
    run(&mut world, 2);
    assert!(world.ruins().is_empty());
}

// MIL-CON T33, T34 (MIL-CON-4.1a): the ruins count down in the buildings' part
// of the tick. A ruin made before that part of tick T (the player's command, or
// land lost in the buildings' update) is counted in T already and is gone in
// T + 332; one made after it (a computer player's tear-down at the tick's end)
// is gone in T + 333.
// spec: MIL-CON-4.1a (MIL-CON T33, T34), ECO-REQ-0.2
#[test]
fn con_t33_t34_ruins_count_down_in_the_buildings_part() {
    let burns = |late: bool| {
        let mut world = scene();
        fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
        let remove = Command::RemoveBuilding {
            player: P1,
            at: TARGET,
        };
        let made = world.tick();
        if late {
            world.step_then(|_, _, _, _| vec![remove]);
        } else {
            world.submit(remove);
            world.step();
        }
        assert_eq!(world.ruins().len(), 1);
        while !world.ruins().is_empty() {
            world.step();
        }
        // The tick it went in.
        world.tick() - 1 - made
    };
    assert_eq!(burns(false), 332, "made before the buildings' part");
    assert_eq!(burns(true), 333, "made after it");
}

// MIL-CON-4.1a: while the ruin burns its field is marked like a building's
// (Blocked): no building or flag can be placed on it; burnt out, the mark
// is cleared and the field takes a building again.
// spec: MIL-CON-4.1a, ECO-PLACE-5.1, MIL-CON-4.1
#[test]
fn con_4_1a_a_burning_ruin_blocks_its_field() {
    let (mut world, _) = costly_hut();
    let at = (20, 20);
    world.remove_with_remains(at);
    assert_eq!(world.ruins().len(), 1);
    assert!(world.terrain().has(at, state::BLOCKED));
    assert!(world.check_building(P0, at, BuildingSize::Small).is_err());
    let flag = Command::PlaceFlag { player: P0, at };
    assert!(apply(&mut world, flag).is_err());
    run(&mut world, 340);
    assert!(world.ruins().is_empty());
    assert!(!world.terrain().has(at, state::BLOCKED));
    assert_eq!(world.check_building(P0, at, BuildingSize::Small), Ok(()));
}

// ---- The catapult ----

const CATAPULT_AT: Point = (40, 20);

/// Player 0 owns the map; player 1 occupies barracks at `targets`; a
/// catapult of player 0 with one stone stands on `CATAPULT_AT`.
fn catapult_scene(targets: &[Point]) -> World {
    let mut world = owned_world(100, 50);
    for &t in targets {
        occupied(&mut world, P1, BARRACKS, t);
    }
    finished(&mut world, P0, CATAPULT, CATAPULT_AT);
    // MIL-CON-5.2b: the catapult works in its operator's update.
    let operator = world.building_types[&CATAPULT].worker.unwrap_or(0);
    world.seat_worker(P0, operator, CATAPULT_AT);
    world.inputs.insert(CATAPULT_AT, vec![(STONE, 1)]);
    world
}

fn phase(world: &World) -> CatapultPhase {
    world
        .catapult_at(CATAPULT_AT)
        .map_or(CatapultPhase::Idle, |c| c.phase)
}

fn run_until(world: &mut World, limit: u64, done: impl Fn(&World) -> bool) -> u64 {
    for i in 0..limit {
        if done(world) {
            return i;
        }
        world.step();
    }
    panic!("not reached: {:?}", phase(world));
}

// MIL-CON T6: the nearest enemy building is the target; the search comes after
// 301 updates.
// spec: MIL-CON-5.2, MIL-CON-5.3 (MIL-CON T6)
#[test]
fn con_t6_nearest_target_after_301_updates() {
    let mut world = catapult_scene(&[(52, 20), (50, 20)]);
    let started = run_until(&mut world, 10, |w| {
        matches!(phase(w), CatapultPhase::Searching { .. })
    });
    let tick = world.tick();
    run_until(&mut world, 400, |w| {
        matches!(phase(w), CatapultPhase::Turning { .. })
    });
    // Found in the 301st update after the search step started.
    assert_eq!(world.tick() - tick, 301);
    let _ = started;
    let CatapultPhase::Turning { aim, .. } = phase(&world) else {
        unreachable!()
    };
    assert_eq!(aim, (50, 20), "distance 10, not 12");
    // Hit chance: 13 - d of 19 draws hit.
    for (d, hits) in [(1, 12), (10, 3), (12, 1)] {
        let n = (0..19)
            .filter(|&draw| !catapult_misses(12, d, draw))
            .count();
        assert_eq!(n, hits);
    }
}

// No target within 12: the search goes on 301 updates later.
// spec: MIL-CON-5.2, MIL-CON-5.3 (T6b)
#[test]
fn con_5_2_no_target_searches_again() {
    let mut world = catapult_scene(&[(53, 20)]);
    assert_eq!(grid::distance(CATAPULT_AT, (53, 20)), 13);
    run_until(&mut world, 10, |w| {
        matches!(phase(w), CatapultPhase::Searching { .. })
    });
    run(&mut world, 700);
    assert!(matches!(phase(&world), CatapultPhase::Searching { .. }));
    assert_eq!(world.catapult_stones(CATAPULT_AT), 1);
}

// MIL-CON T21 (MIL-CON-5.2a): two stones, production on, no target: the idle
// check passes in update u; the searches come at u + 301 (none) and u + 602,
// where the enemy guard house placed at u + 400 is found and the shot starts.
// Production switched off at u + 500 changes nothing in the step; after the
// shot one stone is left and the idle check fails while production is off.
// spec: MIL-CON-5.2a (MIL-CON T21), MIL-CON-5.2
#[test]
fn con_t21_the_search_step_tests_nothing() {
    for switch_off in [false, true] {
        let mut world = catapult_scene(&[]);
        world.inputs.insert(CATAPULT_AT, vec![(STONE, 2)]);
        run_until(&mut world, 10, |w| {
            matches!(phase(w), CatapultPhase::Searching { .. })
        });
        let u = world.tick();
        let mut shot_at = None;
        while shot_at.is_none() && world.tick() < u + 700 {
            world.step();
            let t = world.tick();
            if t == u + 400 {
                // 12 fields off (the spec's example says 8): nearer, the
                // test world's free land would go to the new barracks with
                // the catapult on it.
                occupied(&mut world, P1, BARRACKS, (52, 20));
            }
            if switch_off && t == u + 500 {
                let index = world.terrain().index(CATAPULT_AT);
                world.buildings[index].as_mut().unwrap().production.enabled = false;
            }
            if t == u + 301 {
                assert_eq!(
                    phase(&world),
                    CatapultPhase::Searching { counter: 0 },
                    "the first search finds nothing"
                );
            }
            if matches!(phase(&world), CatapultPhase::Turning { .. }) {
                shot_at = Some(t);
            }
        }
        assert!(world.building_at(CATAPULT_AT).is_some());
        assert_eq!(shot_at, Some(u + 602), "switched off: {switch_off}");
        run_until(&mut world, 2000, |w| phase(w) == CatapultPhase::Idle);
        assert_eq!(world.catapult_stones(CATAPULT_AT), 1);
        run(&mut world, 400);
        let idle = phase(&world) == CatapultPhase::Idle;
        assert_eq!(idle, switch_off, "the idle check fails only while off");
    }
}

// MIL-CON-5.6: with radius 12 a shot at distance d hits for 13 - d of the
// 19 draws: 12 at d = 1, 1 at d = 12.
// spec: MIL-CON-5.6, MIL-CON-5.4
#[test]
fn the_hit_chance_is_13_minus_d_in_19() {
    for d in 0..=12 {
        let hits = (0..19)
            .filter(|&draw| !crate::conquest::catapult_misses(12, d, draw))
            .count();
        assert_eq!(hits, 13 - d as usize, "d = {d}");
    }
}

// MIL-CON T7, T8: turn steps and times.
// spec: MIL-CON-5.4 (MIL-CON T7, T8)
#[test]
fn con_t7_t8_turning() {
    // Facing 1, landing direction 5: 6 - 5 = 1 step, 22 ticks; back: (1 - 5)
    // mod 6 = 2 steps, 33 ticks.
    assert_eq!(turn_steps(1, 5), 1);
    assert_eq!(turn_steps(5, 1), 2);
    // Facing 1, direction 3: 2 steps.
    assert_eq!(turn_steps(1, 3), 2);
    assert_eq!(turn_steps(1, 1), 0);
    assert_eq!(turn_steps(1, 4), 2);
    assert_eq!(turn_steps(1, 0), 5);
    assert_eq!(turn_steps(1, 2), 1);
}

// MIL-CON T11 and the cycle: turn, throw (a stone is used), flight of 11 ticks
// per field, impact, turn back, idle.
// spec: MIL-CON-5.4 (MIL-CON T11)
#[test]
fn con_5_4_the_shot() {
    let mut world = catapult_scene(&[(50, 20)]);
    run_until(&mut world, 400, |w| {
        matches!(phase(w), CatapultPhase::Turning { .. })
    });
    let CatapultPhase::Turning { aim, landing, left } = phase(&world) else {
        unreachable!()
    };
    let n = movement::direction_toward(CATAPULT_AT, landing);
    assert_eq!(left, (turn_steps(1, n) + 1) * 11);
    assert_eq!(aim, (50, 20));
    assert_eq!(world.catapult_stones(CATAPULT_AT), 1);
    let turn = run_until(&mut world, 200, |w| {
        matches!(phase(w), CatapultPhase::Flying { .. })
    });
    assert_eq!(u32::try_from(turn).unwrap(), left);
    let CatapultPhase::Flying { left, .. } = phase(&world) else {
        unreachable!()
    };
    assert_eq!(left, grid::distance(CATAPULT_AT, landing) * 11);
    // The stone has left the stock.
    assert_eq!(world.catapult_stones(CATAPULT_AT), 0);
    assert_eq!(world.catapult_at(CATAPULT_AT).unwrap().facing, n);
    run_until(&mut world, 400, |w| {
        matches!(phase(w), CatapultPhase::TurningBack { .. })
    });
    run_until(&mut world, 200, |w| matches!(phase(w), CatapultPhase::Idle));
    assert_eq!(world.catapult_at(CATAPULT_AT).unwrap().facing, 1);
}

// MIL-CON T9: the weakest present soldier dies, the building stays.
// spec: MIL-CON-5.5 (MIL-CON T9)
#[test]
fn con_t9_hit_kills_the_weakest() {
    let mut world = catapult_scene(&[]);
    fill(&mut world, P1, TOWER, (52, 20), &[(2, 5), (0, 3), (0, 2)]);
    assert_eq!(world.catapult_kills(P0), 0);
    world.catapult_hit(CATAPULT_AT, (52, 20));
    let left: Vec<(usize, u32)> = world
        .garrison((52, 20))
        .iter()
        .map(|s| (s.rank, s.health))
        .collect();
    assert_eq!(left, vec![(2, 5), (0, 2)]);
    assert!(world.building_at((52, 20)).is_some());
    assert_eq!(message_count(&world, P1, "Soldier killed by Catapult"), 1);
    let m = world
        .messages()
        .iter()
        .find(|m| m.text == "Soldier killed by Catapult")
        .unwrap();
    assert_eq!(m.at, CATAPULT_AT, "at the catapult's field");
    assert_eq!(world.catapult_kills(P0), 1);
}

// MIL-CON T27 (5.4 (3)): the throw orders exactly one new stone, whatever the
// production switch and the stock limit say.
// spec: MIL-CON-5.4 (MIL-CON T27), ECO-REQ-4.4
#[test]
fn con_t27_a_throw_orders_one_stone() {
    for (enabled, already) in [(true, 0), (false, 0), (true, 4)] {
        let mut world = catapult_scene(&[(50, 20)]);
        run_until(&mut world, 400, |w| {
            matches!(phase(w), CatapultPhase::Turning { .. })
        });
        let index = world.terrain().index(CATAPULT_AT);
        world.buildings[index].as_mut().unwrap().production.enabled = enabled;
        world.orders.retain(|o| o.target.at != CATAPULT_AT);
        for _ in 0..already {
            world.order(CATAPULT_AT, STONE);
        }
        run_until(&mut world, 200, |w| {
            matches!(phase(w), CatapultPhase::Flying { .. })
        });
        assert_eq!(
            world.open_orders(CATAPULT_AT, STONE),
            already + 1,
            "on: {enabled}, ordered: {already}"
        );
    }
}

// MIL-CON T28 (5.5 "how he dies"): the catapult's victim leaves the building's
// soldiers in the hit's tick and starts the step to its flag at progress 0,
// dying; his skeleton lies on the building's field's point in the 14th tick of
// a level step; he stands on the flag, then he is gone.
// spec: MIL-CON-5.5 (MIL-CON T28), TRN-CARRY-7.1
#[test]
fn con_t28_the_victim_dies_on_his_way_to_the_flag() {
    let mut world = catapult_scene(&[]);
    let tower = (52, 20);
    fill(&mut world, P1, TOWER, tower, &[(2, 5), (0, 3)]);
    world.settings.skeleton_doodad = Some(5);
    let flag = world.flag_of(tower);
    let victim = *world.military_at(tower).unwrap().soldiers.last().unwrap();
    world.catapult_hit(CATAPULT_AT, tower);
    assert_eq!(world.military_at(tower).unwrap().soldiers.len(), 1);
    let s = world.settlers[victim].as_ref().expect("still on the map");
    assert!(matches!(s.job, SettlerJob::Dying { stand: None }));
    assert_eq!((s.walker.at, s.walker.destination()), (tower, flag));
    assert_eq!(s.walker.progress_bits, 0);
    let number = world.next_object();
    let mut laid = None;
    let mut gone = None;
    let mut on_flag = false;
    for tick in 1..40 {
        world.step();
        if laid.is_none() && world.skeletons().count() == 1 {
            laid = Some(tick);
            let (at, skeleton) = world.skeletons().next().unwrap();
            assert_eq!(at, grid::field_sample(tower), "the building's field");
            assert_eq!(skeleton.number, number);
        }
        match &world.settlers[victim] {
            Some(s) => on_flag |= s.walker.at == flag && !s.walker.has_walk(),
            None => {
                gone = Some(tick);
                break;
            }
        }
    }
    assert_eq!(laid, Some(14));
    assert!(on_flag, "standing on the flag at the end");
    assert_eq!(gone, Some(29));
}

// MIL-CON T10: the last present soldier dies and the building burns down.
// spec: MIL-CON-5.5, MIL-CON-4.1 (MIL-CON T10)
#[test]
fn con_t10_last_soldier_burns_the_building() {
    let mut world = catapult_scene(&[]);
    fill(&mut world, P1, TOWER, (52, 20), &[(0, 3)]);
    assert_eq!(world.field_owner((52, 20)), Some(P1));
    world.catapult_hit(CATAPULT_AT, (52, 20));
    assert!(world.building_at((52, 20)).is_none());
    assert_eq!(world.ruins().len(), 1);
    assert_eq!(world.field_owner((52, 20)), None, "the land was released");
}

// MIL-CON T32 (5.3): a building is spared while it is under attack (some
// soldier, whoever's, has it as his attack target) and fewer than 2 of its
// soldiers are present; interceptors out alone do not spare it (the catapult
// game, catapult (55, 17) and the attacked (58, 27) in counter 36 758).
// spec: MIL-CON-5.3 (MIL-CON T32)
#[test]
fn con_t32_a_building_under_attack_with_one_present_is_spared() {
    let mut world = catapult_scene(&[(50, 20)]);
    let radius = 12;
    let target = world.target_of((50, 20)).unwrap();
    assert_eq!(world.present_soldiers((50, 20)), 1);
    world.attackers.push(AttackRecord {
        soldier: usize::MAX,
        target,
        counter: 0,
        field: None,
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    assert_eq!(world.catapult_target(CATAPULT_AT, P0, radius), None);
    garrison(&mut world, (50, 20), 0, 3);
    assert_eq!(
        world.catapult_target(CATAPULT_AT, P0, radius),
        Some((50, 20)),
        "two present"
    );
    // Not attacked, one present, an interceptor out: a target.
    let mut world = catapult_scene(&[(50, 20)]);
    let out = world.add_settler(Settler {
        number: 0,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new((49, 20)),
        job: SettlerJob::Defend {
            home: target,
            health: 3,
            step: DefendStep::Out,
            opponent: None,
            intercept: true,
            defends: Some(target),
            meeting: None,
            sent: 0,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&(50, 20))
        .unwrap()
        .soldiers
        .push(out);
    assert_eq!(
        world.catapult_target(CATAPULT_AT, P0, radius),
        Some((50, 20))
    );
}

// MIL-CON-5.3: buildings under attack with fewer than 2 present,
// headquarters and out of reach are no targets.
#[test]
fn con_5_3_who_is_a_target() {
    let mut world = catapult_scene(&[(50, 20)]);
    let radius = 12;
    assert_eq!(
        world.catapult_target(CATAPULT_AT, P0, radius),
        Some((50, 20))
    );
    // Own buildings are no targets.
    assert_eq!(world.catapult_target(CATAPULT_AT, P1, radius), None);
    // Under attack and fewer than 2 present: spared.
    let target = world.target_of((50, 20)).unwrap();
    let out = world.add_settler(Settler {
        number: 0,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new((49, 20)),
        job: SettlerJob::Defend {
            home: target,
            health: 3,
            step: DefendStep::Out,
            opponent: None,
            intercept: true,
            defends: Some(target),
            meeting: None,
            sent: 0,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&(50, 20))
        .unwrap()
        .soldiers
        .push(out);
    world.attackers.push(AttackRecord {
        soldier: usize::MAX,
        target,
        counter: 0,
        field: None,
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    assert_eq!(world.catapult_target(CATAPULT_AT, P0, radius), None);
    // Two soldiers present: not spared any more.
    garrison(&mut world, (50, 20), 0, 3);
    assert_eq!(
        world.catapult_target(CATAPULT_AT, P0, radius),
        Some((50, 20))
    );
}

// MIL-CON-2.3: the taker stands on the target's flag, the door (MIL-ATK-4.2),
// and walks in from it as every settler enters a building: one step onto the
// building's field at the usual walking time; he is not present while he walks
// and present once the walk ends.
// spec: MIL-CON-2.3, MIL-ATK-4.2
#[test]
fn con_the_taker_walks_in_from_the_flag() {
    let mut world = scene();
    fill(&mut world, P1, TOWER, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    attack(&mut world, 1, false);
    kill_defenders(&mut world, TARGET);
    let flag = world.flag_of(TARGET);
    let mut taken_at = None;
    for _ in 0..1000 {
        world.step();
        let ours = world.building_at(TARGET).is_some_and(|b| b.owner == P0);
        if ours && taken_at.is_none() {
            taken_at = Some(world.tick());
            let id = world.military_at(TARGET).unwrap().soldiers[0];
            let s = world.settlers[id].as_ref().unwrap();
            assert_eq!(s.walker.at, flag, "taken from the flag");
            assert!(
                matches!(s.job, SettlerJob::ToMilitary { .. }),
                "{:?}",
                s.job
            );
            assert_eq!(world.present_soldiers(TARGET), 0, "not in yet");
        }
        if let (Some(t), 1) = (taken_at, world.present_soldiers(TARGET)) {
            let walk = world.tick() - t;
            assert!((8..=40).contains(&walk), "one step's walking time: {walk}");
            return;
        }
    }
    panic!("never inside");
}

/// A hut of player 0 on (20, 20) whose type costs frame 1 plank and main
/// 1 plank (the woodcutter's hut of MIL-CON T17a).
fn woodcutter_like_hut(world: &mut World) {
    let hut = world.building_types.get_mut(&HUT).unwrap();
    hut.frame_costs = vec![(PLANK, 1)];
    hut.costs = vec![(PLANK, 1)];
}

// MIL-CON T17a (4.1b): the human player's demolish (`Command::RemoveBuilding`,
// the building window's destroy button) removes with remains as the computer's
// tear-down: the finished hut (frame 1 plank, main 1 plank) gives 1 plank on
// its flag (2 halved, rounded up) and leaves a ruin, gone 332 ticks after the
// command's tick (made before the buildings' part, it counts there, 4.1a); a site
// whose frame is done, main share 0, with its main plank delivered and unused
// gives 1 plank for the frame plus the unused one, 2 planks, and no ruin. The
// flag and its roads stay.
// spec: MIL-CON-4.1b (MIL-CON T17a), MIL-CON-4.1, MIL-CON-4.1a, MIL-CON-4.4
#[test]
fn con_t17a_the_players_demolish_leaves_material_and_a_ruin() {
    let mut world = owned_world(40, 40);
    woodcutter_like_hut(&mut world);
    finished(&mut world, P0, HUT, (20, 20));
    let flag = world.flag_of((20, 20));
    let other = (24, 20);
    assert_eq!(
        apply(
            &mut world,
            Command::PlaceFlag {
                player: P0,
                at: other
            }
        ),
        Ok(())
    );
    let road = Command::BuildRoad {
        player: P0,
        from: flag,
        to: other,
    };
    assert_eq!(apply(&mut world, road), Ok(()));
    let roads = world.roads().count();
    let demolish = Command::RemoveBuilding {
        player: P0,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, demolish), Ok(()));
    assert!(world.building_at((20, 20)).is_none());
    assert_eq!(goods_at(&world, flag), [PLANK]);
    assert_eq!(world.ruins().len(), 1);
    assert_eq!(world.ruins()[0].burns_until, world.tick() - 1 + 332);
    assert!(world.flag_at(flag).is_some());
    assert_eq!(world.roads().count(), roads);
    // The site: its frame done, its main plank on site.
    let mut world = owned_world(40, 40);
    woodcutter_like_hut(&mut world);
    let placed = Command::PlaceBuilding {
        player: P0,
        building: HUT,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, placed), Ok(()));
    let site = world.sites.get_mut(&(20, 20)).unwrap();
    site.work_done = site.frame_end;
    site.on_site = vec![(PLANK, 1)];
    let flag = world.flag_of((20, 20));
    let demolish = Command::RemoveBuilding {
        player: P0,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, demolish), Ok(()));
    assert_eq!(goods_at(&world, flag), [PLANK, PLANK]);
    assert!(world.ruins().is_empty());
    assert!(world.flag_at(flag).is_some());
}

// MIL-CON T19 (MIL-CON-2.2 step 1): the target is taken while an interceptor of
// another building, defending it, is paired with another attacker: the
// take-over unlinks nobody. The pair holds on both sides (the duel goes on),
// the other attacker's record now names the new building, and the interceptor
// still defends the old target (gone), so his defense wait sends him home once
// his duel is over (MIL-ATK-3.4).
// spec: MIL-CON-2.2 (T19), MIL-ATK-3.4
#[test]
fn con_t19_fights_at_a_taken_target_go_on() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    fill(&mut world, P1, GUARD, (70, 20), &[(0, 1)]);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let target = world.target_of(TARGET).unwrap();
    let home = world.target_of((40, 20)).unwrap();
    let door = world.flag_of(TARGET);
    let taker = waiting_attacker(&mut world, (40, 20), door);
    let fighter = waiting_attacker(&mut world, (40, 20), (52, 22));
    let interceptor = world.military_at((70, 20)).unwrap().soldiers[0];
    let defender_home = world.target_of((70, 20)).unwrap();
    world.settlers[interceptor].as_mut().unwrap().job = SettlerJob::Defend {
        home: defender_home,
        health: 1,
        step: DefendStep::Waiting,
        opponent: Some(fighter),
        intercept: true,
        defends: Some(target),
        meeting: None,
        sent: 0,
    };
    let record = |w: &World, id: usize| w.attackers.iter().position(|r| r.soldier == id).unwrap();
    let r = record(&world, fighter);
    world.attackers[r].opponent = Some(interceptor);
    assert!(world.can_take(target, P0));
    let rt = record(&world, taker);
    let mut s = world.settlers[taker].take().unwrap();
    world.take_building(&mut s, taker, rt, home, 3);
    world.settlers[taker] = Some(s);
    assert_eq!(world.building_at(TARGET).unwrap().owner, P0);
    // The pair holds on both sides.
    let r = record(&world, fighter);
    assert_eq!(world.attackers[r].opponent, Some(interceptor));
    assert_ne!(
        world.attackers[r].target, target,
        "linked to the new building"
    );
    match world.settlers[interceptor].as_ref().unwrap().job {
        SettlerJob::Defend {
            opponent, defends, ..
        } => {
            assert_eq!(opponent, Some(fighter));
            assert_eq!(defends, Some(target));
        }
        ref j => panic!("{j:?}"),
    }
}

// MIL-CON T22 (4.3): a removed warehouse's stock settler (no job) walks out as
// a settler taken out of a warehouse: the door step, then the step to the
// building's flag, ordered in the removal tick and already advanced in it. On
// the flag in A he is sent home there (TRN-FREE-6.4a, T = A): he stands in A, A
// + 1 and A + 2 and walks home at progress 0 in A + 3. The remains take their
// number after the stock's settlers.
// spec: MIL-CON-4.3 (MIL-CON T22), TRN-FREE-6.4a, SIM-START-4.2
#[test]
fn con_t22_the_stocks_settlers_walk_out_to_the_flag_first() {
    let mut world = owned_world(60, 50);
    finished(&mut world, P0, CASTLE, (20, 25));
    world.building_types.get_mut(&HUT).unwrap().warehouse = true;
    let store = (36, 25);
    finished(&mut world, P0, HUT, store);
    road_between(&mut world, (20, 25), store);
    world.warehouses.get_mut(&store).unwrap().stock = vec![(WOODCUTTER, 1)];
    run(&mut world, 3);
    let flag = world.flag_of(store);
    let before = world.next_object();
    world.remove_with_remains_as(store, true);
    // Numbers: no wares (a hut of no costs), the settler, then the remains.
    assert_eq!(world.next_object(), before + 2);
    let (id, s) = world
        .settlers()
        .find(|(_, s)| s.profession == WOODCUTTER)
        .expect("the stock's settler");
    assert_eq!(s.number, before, "the settler before the remains");
    assert!(matches!(
        s.job,
        SettlerJob::Leaving {
            step: crate::LeavingStep::StepOut,
            ..
        }
    ));
    assert!(s.walker.has_walk(), "his walk out is ordered at once");
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(s.walker.progress_bits > 0, "advanced in the removal tick");
    let mut a = None;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if s.walker.at == flag && !s.walker.has_walk() {
            a = Some(world.tick() - 1);
            break;
        }
    }
    let a = a.expect("he reaches the flag");
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(s.job, SettlerJob::Leaving { at, .. } if at == a),
        "sent home in A: {:?}",
        s.job
    );
    for tick in ["A + 1", "A + 2"] {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        assert!(!s.walker.has_walk(), "he stands in {tick}");
    }
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(s.walker.has_walk(), "A + 3: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
}

// MIL-CON T25 (2.1, 4.1, 4.3): a captured castle. Its stock's settlers take
// their numbers first, then the renumberings of the roads that go with its
// land, the remains last, which burn 333 ticks. It falls in the soldiers' part:
// in that tick all are on the door field, a worker on the door step at progress
// 0, a specialist (his part comes after) advanced, a donkey standing without a
// walk. The donkey starts the door step at progress 0 in his next update, and
// is sent home where it ends, on the castle's field (A): standing A, A + 1, A +
// 2 and on at progress 0 in A + 3. The worker goes on to the flag's field.
// spec: MIL-CON-2.1 (MIL-CON T25), MIL-CON-4.1, MIL-CON-4.3, SIM-START-4.2, SIM-START-4.3
#[test]
#[expect(clippy::too_many_lines)]
fn con_t25_a_castle_falls() {
    const DONKEY: u32 = 0x2740_0001;
    const GEOLOGIST: u32 = 0x2740_0002;
    let mut world = scene();
    fill(&mut world, P0, GUARD, (76, 20), &privates(3));
    let hq = (85, 20);
    let kind = world.building_at(hq).unwrap().building_type;
    world.building_types.get_mut(&kind).unwrap().doors = [Some(4); 3];
    world.military.get_mut(&hq).unwrap().castle = [0; SOLDIER_RANKS];
    world.roles.donkey = Some(DONKEY);
    world.specialist_rules.geologist = Some(GEOLOGIST);
    let settler = world.goods[&WOODCUTTER].clone();
    for id in [DONKEY, GEOLOGIST] {
        world.goods.insert(id, settler.clone());
    }
    run(&mut world, 3);
    let (door, flag) = (world.door_field(hq), world.flag_of(hq));
    assert_ne!(door, hq);
    let other = (flag.0 + 3, flag.1);
    assert_eq!(
        apply(
            &mut world,
            Command::PlaceFlag {
                player: P1,
                at: other
            }
        ),
        Ok(())
    );
    world.warehouses.get_mut(&hq).unwrap().stock = Vec::new();
    let build = Command::BuildRoad {
        player: P1,
        from: flag,
        to: other,
    };
    assert_eq!(apply(&mut world, build), Ok(()));
    world.warehouses.get_mut(&hq).unwrap().stock =
        vec![(WOODCUTTER, 1), (DONKEY, 1), (GEOLOGIST, 1)];
    world.submit(crate::Command::Attack {
        player: P0,
        target: hq,
        count: 1,
        strong_first: false,
    });
    let mut before = world.next_object();
    for _ in 0..800 {
        before = world.next_object();
        world.step();
        if world.building_at(hq).is_none() {
            break;
        }
    }
    assert!(world.building_at(hq).is_none(), "the headquarters fell");
    let of = |w: &World, good: u32| {
        w.settlers()
            .find(|(_, s)| s.player == P1 && s.profession == good)
            .map(|(_, s)| s.clone())
            .expect("a settler")
    };
    // The three settlers, the carrierless road's two, the remains.
    let numbers = [WOODCUTTER, DONKEY, GEOLOGIST].map(|g| of(&world, g).number);
    assert_eq!(numbers, [before, before + 1, before + 2]);
    assert_eq!(world.roads().count(), 0);
    assert_eq!(world.next_object(), before + 3 + 2 + 1);
    let fell = world.tick() - 1;
    assert_eq!(world.ruins().len(), 1);
    assert_eq!(
        (world.ruins()[0].at, world.ruins()[0].burns_until),
        (hq, fell + 333)
    );
    for g in [WOODCUTTER, DONKEY, GEOLOGIST] {
        assert_eq!(of(&world, g).walker.at, door);
    }
    let walk = |w: &World, g: u32| {
        let k = of(w, g).walker;
        (k.has_walk(), k.progress())
    };
    assert_eq!(walk(&world, WOODCUTTER), (true, 0.0));
    assert_eq!(walk(&world, DONKEY), (false, 0.0));
    assert!(walk(&world, GEOLOGIST).1 > 0.0);
    world.step();
    assert!(walk(&world, WOODCUTTER).1 > 0.0);
    assert_eq!(walk(&world, DONKEY), (true, 0.0));
    let mut a = None;
    for _ in 0..100 {
        world.step();
        let k = of(&world, DONKEY).walker;
        if !k.has_walk() {
            assert_eq!(k.at, hq, "the door step ended on the castle's field");
            a = Some(world.tick() - 1);
            break;
        }
    }
    let a = a.expect("he arrives");
    let job = of(&world, DONKEY).job;
    assert!(
        matches!(job, SettlerJob::Leaving { at, .. } if at == a),
        "sent home in A: {job:?}"
    );
    for tick in ["A + 1", "A + 2"] {
        world.step();
        assert!(!of(&world, DONKEY).walker.has_walk(), "standing in {tick}");
    }
    world.step();
    assert_eq!(walk(&world, DONKEY), (true, 0.0), "on in A + 3");
    for _ in 0..100 {
        if of(&world, WOODCUTTER).walker.at == flag {
            break;
        }
        world.step();
    }
    assert_eq!(of(&world, WOODCUTTER).walker.at, flag);
}

// MIL-CON T30 (4.3, the flag gone too): a storehouse without a door offset and
// its flag fall together: the stock's donkey still orders his first step, the
// one to the flag's field, one tick after the others, and is sent home where
// it ends (the catapult game's storehouse (35, 31) and flag (36, 30)).
// spec: MIL-CON-4.3 (MIL-CON T30)
#[test]
fn con_t30_a_storehouses_donkey_steps_out_when_its_flag_falls_with_it() {
    const DONKEY: u32 = 0x2740_0001;
    let mut world = owned_world(60, 50);
    finished(&mut world, P0, CASTLE, (20, 25));
    world.building_types.get_mut(&HUT).unwrap().warehouse = true;
    let store = (36, 25);
    finished(&mut world, P0, HUT, store);
    road_between(&mut world, (20, 25), store);
    world.roles.donkey = Some(DONKEY);
    let settler = world.goods[&WOODCUTTER].clone();
    world.goods.insert(DONKEY, settler);
    run(&mut world, 3);
    world.warehouses.get_mut(&store).unwrap().stock = vec![(DONKEY, 1)];
    let flag = world.flag_of(store);
    world.remove_with_remains_as(store, true);
    world.remove_flag(flag);
    assert_eq!(world.flag_at(flag), None);
    world.step();
    let donkey = |w: &World| {
        w.settlers()
            .find(|(_, s)| s.profession == DONKEY)
            .map(|(_, s)| s.clone())
            .expect("the donkey")
    };
    let walker = donkey(&world).walker;
    assert!(walker.has_walk() && walker.progress() == 0.0, "{walker:?}");
    assert_eq!(walker.destination(), flag);
    let mut sent = None;
    for _ in 0..200 {
        world.step();
        let s = donkey(&world);
        if let SettlerJob::Leaving {
            step: crate::LeavingStep::Wait,
            ..
        } = s.job
        {
            sent = Some(s.walker.at);
            break;
        }
    }
    assert_eq!(sent, Some(flag), "sent home where the step ends");
}

// MIL-CON T26 (4.3): a storehouse that falls before the settlers' part: in that
// tick a donkey of its stock is on his way out at progress 0, the others have
// advanced, and he stays one tick behind them; his flag stands, so he walks on
// to it and is sent home there.
// spec: MIL-CON-4.3 (MIL-CON T26)
#[test]
fn con_t26_a_storehouses_donkey_is_one_tick_behind() {
    const DONKEY: u32 = 0x2740_0001;
    let mut world = owned_world(60, 50);
    finished(&mut world, P0, CASTLE, (20, 25));
    world.building_types.get_mut(&HUT).unwrap().warehouse = true;
    let store = (36, 25);
    finished(&mut world, P0, HUT, store);
    road_between(&mut world, (20, 25), store);
    world.roles.donkey = Some(DONKEY);
    let settler = world.goods[&WOODCUTTER].clone();
    world.goods.insert(DONKEY, settler);
    world.warehouses.get_mut(&store).unwrap().stock = vec![(WOODCUTTER, 1), (DONKEY, 1)];
    run(&mut world, 3);
    world.warehouses.get_mut(&store).unwrap().stock = vec![(WOODCUTTER, 1), (DONKEY, 1)];
    let flag = world.flag_of(store);
    world.remove_with_remains_as(store, true);
    world.step();
    let of = |w: &World, good: u32| {
        w.settlers()
            .find(|(_, s)| s.profession == good)
            .map(|(_, s)| s.clone())
            .expect("a settler")
    };
    let donkey = of(&world, DONKEY).walker;
    assert!(donkey.has_walk() && donkey.progress() == 0.0);
    assert!(of(&world, WOODCUTTER).walker.progress() > 0.0);
    // Each one's tick of being sent home on the flag.
    let mut sent = [None; 2];
    for _ in 0..200 {
        world.step();
        for (i, good) in [WOODCUTTER, DONKEY].into_iter().enumerate() {
            let s = of(&world, good);
            if let SettlerJob::Leaving {
                step: crate::LeavingStep::Wait,
                at,
                ..
            } = s.job
            {
                assert_eq!(s.walker.at, flag);
                sent[i].get_or_insert(at);
            }
        }
        if sent.iter().all(Option::is_some) {
            break;
        }
    }
    assert_eq!(sent[1], sent[0].map(|t| t + 1));
}

/// An attacker of `player` from the building on `home`, waiting on `field` for
/// the target on `TARGET`.
fn waiting_attacker_of(world: &mut World, player: PlayerId, home: Point, field: Point) -> usize {
    let id = waiting_attacker(world, home, field);
    world.settlers[id].as_mut().unwrap().player = player;
    id
}

/// Player 0's soldier takes the building on `TARGET` from player 1 at once,
/// as at the end of his capturing update.
fn take_now(world: &mut World, taker: usize, home: Point) {
    let home = world.target_of(home).unwrap();
    let record = world
        .attackers
        .iter()
        .position(|r| r.soldier == taker)
        .unwrap();
    let mut s = world.settlers[taker].take().unwrap();
    world.take_building(&mut s, taker, record, home, 3);
    world.settlers[taker] = Some(s);
}

// MIL-CON T35 (MIL-CON-1.1, the taker walking in): the soldier who has just
// taken a building walks in from its flag as a soldier returning to his
// building, so he counts. While he walks in, an attacker of a third player
// reaching the flag cannot take the building from him.
// spec: MIL-CON-1.1 (MIL-CON T35), MIL-CON-2.3
#[test]
fn con_t35_the_taker_walking_in_counts() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    kill_defenders(&mut world, TARGET);
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    fill(&mut world, P2, GUARD, (50, 40), &privates(2));
    let door = world.flag_of(TARGET);
    let taker = waiting_attacker(&mut world, (40, 20), door);
    take_now(&mut world, taker, (40, 20));
    let new = world.target_of(TARGET).unwrap();
    assert_eq!(world.building_at(TARGET).unwrap().owner, P0);
    let s = world.settlers[taker].as_ref().unwrap();
    assert!(
        matches!(s.job, SettlerJob::ToMilitary { .. }),
        "{:?}",
        s.job
    );
    assert_eq!(world.present_soldiers(TARGET), 0, "not in yet");
    assert!(!world.can_take(new, P2), "the walking-in taker counts");
    // A soldier sent from a warehouse walking in still does not count (MIL-CON T2).
    let mut other = scene();
    fill(&mut other, P1, BARRACKS, TARGET, &[(0, 3)]);
    kill_defenders(&mut other, TARGET);
    let target = other.target_of(TARGET).unwrap();
    let coming = other.add_settler(Settler {
        number: 0,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(other.flag_of(TARGET)),
        job: SettlerJob::ToMilitary {
            target,
            health: 3,
            returning: false,
        },
        timer: 0,
        carrying: None,
    });
    other
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .push(coming);
    assert!(other.can_take(target, P0));
}

// MIL-CON T36 (MIL-CON-2.2 step 6): the take-over re-links the old building's
// other attackers to the new one as new attacks: each of another player than
// the new owner gets a new fight record with its round counter drawn anew (one
// draw), each of the new owner's own player none.
// spec: MIL-CON-2.2 (MIL-CON T36), MIL-ATK-6.2
#[test]
fn con_t36_the_take_over_relinks_with_a_draw() {
    // The draws of a take-over with the given third-player and own extra
    // attackers.
    let draws = |enemies: usize, own: usize| {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        kill_defenders(&mut world, TARGET);
        fill(&mut world, P0, GUARD, (40, 20), &privates(4));
        fill(&mut world, P2, GUARD, (50, 40), &privates(4));
        let door = world.flag_of(TARGET);
        let taker = waiting_attacker(&mut world, (40, 20), door);
        for k in 0..enemies {
            waiting_attacker_of(&mut world, P2, (50, 40), (52 + k as u32, 24));
        }
        for k in 0..own {
            waiting_attacker(&mut world, (40, 20), (46 + k as u32, 22));
        }
        let before = world.rng.draws();
        take_now(&mut world, taker, (40, 20));
        let new = world.target_of(TARGET).unwrap();
        assert!(world.attackers.iter().all(|r| r.target == new), "re-linked");
        world.rng.draws() - before
    };
    let base = draws(0, 0);
    assert_eq!(
        draws(1, 0),
        base + 1,
        "one draw for another player's attacker"
    );
    assert_eq!(draws(2, 0), base + 2);
    assert_eq!(draws(0, 1), base, "none for the new owner's own");
    assert_eq!(draws(2, 1), base + 2);
}

// MIL-ATK T55 (MIL-ATK-4.4): an attacker reaching the flag of a building his
// side has taken, with no room for him and no home link left, is sent home by
// the whole of going home: he is put in the going-home state, with no draw and
// no wander step then; his home search comes in T + 3 (TRN-FREE-6.4a). That
// update is the one after his refusal (MIL-CON-3.1a, T37).
// spec: MIL-ATK-4.4 (MIL-ATK T55), MIL-CON-3.1, MIL-CON-3.1a, TRN-FREE-6.4a
#[test]
fn atk_t55_sent_home_from_a_taken_building_goes_by_the_whole_of_going_home() {
    let (mut world, attacker, door) = refused_without_home();
    let before = world.rng.draws();
    take_now(&mut world, attacker, (40, 20));
    world.tick += 1;
    let sent = world.tick();
    world.update_settler(attacker);
    assert_eq!(world.rng.draws(), before, "no draw when he is sent home");
    let s = world.settlers[attacker].as_ref().unwrap();
    assert_eq!(s.walker.at, door);
    assert!(!s.walker.is_walking(), "no wander step");
    match s.job {
        SettlerJob::Leaving { step, at, .. } => {
            assert_eq!(step, crate::LeavingStep::Wait);
            assert_eq!(at, sent);
        }
        ref j => panic!("{j:?}"),
    }
}

/// An attacker of P0 waiting on the flag of P0's full barracks on `TARGET`,
/// released by his own home (no home link left); his id and the flag.
fn refused_without_home() -> (World, usize, Point) {
    let mut world = scene();
    fill(&mut world, P0, BARRACKS, TARGET, &privates(1));
    for _ in 1..world.wanted_soldiers(TARGET) {
        garrison(&mut world, TARGET, 0, 3);
    }
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let door = world.flag_of(TARGET);
    let attacker = waiting_attacker(&mut world, (40, 20), door);
    world
        .military
        .get_mut(&(40, 20))
        .unwrap()
        .soldiers
        .retain(|&s| s != attacker);
    (world, attacker, door)
}

// MIL-CON T37 (MIL-CON-3.1a): an attacker refused at a building of his own
// side for want of room loses his attack errand in the capture update. With a
// home building he walks back to it in that update; with none nothing moves
// for him there, and he is sent home in his next update (the T of
// TRN-FREE-6.4a), so his search comes one update later than a sending in the
// refusal update would put it.
// spec: MIL-CON-3.1a (MIL-CON T37), MIL-CON-3.1, MIL-ATK-4.4, TRN-FREE-6.4a
#[test]
fn con_t37_a_refused_joiner_without_a_home_leaves_one_update_later() {
    let (mut world, attacker, door) = refused_without_home();
    take_now(&mut world, attacker, (40, 20));
    assert!(
        world.attackers.iter().all(|r| r.soldier != attacker),
        "his errand ends"
    );
    let s = world.settlers[attacker].as_ref().unwrap();
    assert!(
        !matches!(s.job, SettlerJob::Leaving { .. }),
        "not sent home in the refusal update: {:?}",
        s.job
    );
    assert_eq!(s.walker.at, door);
    assert!(!s.walker.is_walking());
    world.tick += 1;
    let next = world.tick();
    world.update_settler(attacker);
    match world.settlers[attacker].as_ref().unwrap().job {
        SettlerJob::Leaving { at, .. } => assert_eq!(at, next, "T is his next update"),
        ref j => panic!("{j:?}"),
    }

    // With a home building he turns back to it in the refusal update.
    let mut world = scene();
    fill(&mut world, P0, BARRACKS, TARGET, &privates(1));
    for _ in 1..world.wanted_soldiers(TARGET) {
        garrison(&mut world, TARGET, 0, 3);
    }
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let attacker = waiting_attacker(&mut world, (40, 20), door);
    take_now(&mut world, attacker, (40, 20));
    let s = world.settlers[attacker].as_ref().unwrap();
    assert!(
        matches!(
            s.job,
            SettlerJob::Attack {
                step: AttackStep::Home,
                ..
            }
        ),
        "{:?}",
        s.job
    );
    assert!(s.walker.is_walking(), "on his walk back in that update");
}

/// A site of the costly hut (frame 2 planks; main 3 planks, 4 stones) with
/// `units` units of work done and nothing lying on it; its flag.
fn costly_site(units: u32) -> (World, Point) {
    let mut world = owned_world(40, 40);
    let hut = world.building_types.get_mut(&HUT).unwrap();
    hut.frame_costs = vec![(PLANK, 2)];
    hut.costs = vec![(PLANK, 3), (STONE, 4)];
    let placed = Command::PlaceBuilding {
        player: P0,
        building: HUT,
        at: (20, 20),
    };
    assert_eq!(apply(&mut world, placed), Ok(()));
    let site = world.sites.get_mut(&(20, 20)).unwrap();
    site.work_done = units * site.unit_ticks;
    let flag = world.flag_of((20, 20));
    (world, flag)
}

// A site's remains follow the shares of work done. One unit of two in the
// frame: round(0.5 x 2) = 1 plank, halved 1, and no main material. Four
// units: the frame's 2 planks and round(2/7 x 7) = 2 of the main list's
// planks (its stones get nothing), 4 halved: 2 planks.
// spec: MIL-CON-4.4, ECO-HQ-4.7
#[test]
fn a_sites_remains_follow_the_work_done() {
    let (mut world, flag) = costly_site(1);
    world.remove_with_remains((20, 20));
    assert_eq!(goods_at(&world, flag), [PLANK]);
    let (mut world, flag) = costly_site(4);
    world.remove_with_remains((20, 20));
    assert_eq!(goods_at(&world, flag), [PLANK, PLANK]);
}

/// An attacker of P0 taken in at P0's barracks on `TARGET`, which wants 9
/// soldiers and holds `9 - short` and `open` open soldier requests.
fn joiner(short: u32, open: usize) -> (World, usize) {
    let mut world = scene();
    world
        .building_types
        .get_mut(&BARRACKS)
        .unwrap()
        .soldier_limit = 9;
    world.submit(Command::MilitaryAllocation {
        player: P0,
        class: 2,
        thousandths: 1000,
    });
    fill(&mut world, P0, BARRACKS, TARGET, &privates(1));
    assert_eq!(world.wanted_soldiers(TARGET), 9);
    for _ in 1 + short..world.wanted_soldiers(TARGET) {
        garrison(&mut world, TARGET, 0, 3);
    }
    let target = world.target_of(TARGET).unwrap();
    for _ in 0..open {
        world.queue.push(crate::requests::Request {
            player: P0,
            requester: crate::Requester::Military(target),
            profession: RANK[0],
            harbour: None,
        });
    }
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let door = world.flag_of(TARGET);
    let attacker = waiting_attacker(&mut world, (40, 20), door);
    take_now(&mut world, attacker, (40, 20));
    (world, attacker)
}

// An attacker reaching a taken building of his own joins it when there is
// room for him after cancelling open requests one at a time, and only as
// many as make that room.
// spec: MIL-CON-3.1, MIL-SOL-4.4
#[test]
fn a_joiner_makes_room_by_cancelling_open_requests() {
    let open = |w: &World| w.linked_requests(P0, w.target_of(TARGET).unwrap());
    let joined = |w: &World, id: usize| w.military[&TARGET].soldiers.contains(&id);
    // (short, open requests) -> (joins, requests left)
    for (short, requests, joins, left) in [
        (2, 1, true, 1),
        (1, 0, true, 0),
        (1, 1, true, 0),
        (1, 2, true, 0),
        (0, 0, false, 0),
        (0, 1, false, 0),
    ] {
        let (world, id) = joiner(short, requests);
        let case = format!("short {short}, {requests} open");
        assert_eq!(joined(&world, id), joins, "{case}");
        assert_eq!(open(&world), left, "{case}");
    }
}

// MIL-CON T38 (MIL-CON-5.2b): the catapult's cycle runs in its operator's
// update, in the settlers' part of the tick, not in the building's update:
// the search due in a tick has not run after the buildings' part and has run
// after the settlers'. Without an operator inside nothing of it runs.
// spec: MIL-CON-5.2b (MIL-CON T38)
#[test]
fn con_t38_the_catapult_works_in_its_operators_update() {
    let mut world = catapult_scene(&[(50, 20)]);
    run_until(&mut world, 400, |w| {
        phase(w) == CatapultPhase::Searching { counter: 300 }
    });
    let ruins = world.ruins.len();
    world.update_players(ruins);
    assert_eq!(
        phase(&world),
        CatapultPhase::Searching { counter: 300 },
        "not in the building's update"
    );
    world.update_settler_lists();
    assert!(
        matches!(phase(&world), CatapultPhase::Turning { .. }),
        "in the operator's: {:?}",
        phase(&world)
    );

    // A catapult counted as manned but with no operator inside stays idle.
    let mut world = owned_world(100, 50);
    occupied(&mut world, P1, BARRACKS, (50, 20));
    finished(&mut world, P0, CATAPULT, CATAPULT_AT);
    let index = world.terrain().index(CATAPULT_AT);
    let b = world.buildings[index].as_mut().unwrap();
    b.workers = 1;
    b.active = true;
    world.inputs.insert(CATAPULT_AT, vec![(STONE, 1)]);
    run(&mut world, 10);
    assert_eq!(phase(&world), CatapultPhase::Idle);
}

// The aim draw is taken mod 19 (12 / 2 + 1 + 12): below 6 + d the shot
// misses and a second draw mod 6 moves the landing one step. Over many
// generator states the landing is the one those two draws give, and both
// hits and misses occur.
// spec: MIL-CON-5.4
#[test]
fn the_catapults_aim_follows_its_draws() {
    let aim = (50, 20);
    let d = grid::distance(CATAPULT_AT, aim);
    let (mut hits, mut misses) = (0, 0);
    // A second building beside the aim field, where a miss can land.
    let beside = (51, 20);
    assert_eq!(grid::distance(beside, aim), 1);
    for seed in 1..=60 {
        let mut world = catapult_scene(&[aim, beside]);
        run_until(&mut world, 400, |w| {
            phase(w) == CatapultPhase::Searching { counter: 300 }
        });
        world.rng = crate::Rng::new(seed);
        let mut rng = world.rng.clone();
        let draw = rng.draw() % 19;
        let expected = if catapult_misses(12, d, draw) {
            misses += 1;
            let direction = (rng.draw() % 6) as usize;
            world.terrain().neighbours(aim)[direction].unwrap()
        } else {
            hits += 1;
            aim
        };
        world.step();
        let CatapultPhase::Turning { landing, .. } = phase(&world) else {
            panic!("seed {seed}: {:?}", phase(&world));
        };
        assert_eq!(landing, expected, "seed {seed}, draw {draw}");
        // Only a stone landing on the aim field kills a soldier, not one
        // landing on the building beside it.
        run_until(&mut world, 1000, |w| {
            matches!(phase(w), CatapultPhase::TurningBack { .. })
        });
        let kills = u32::from(landing == aim);
        assert_eq!(world.catapult_kills(P0), kills, "seed {seed}");
    }
    assert!(hits > 0 && misses > 0, "hits {hits}, misses {misses}");
}

// The stone flies 11 updates a field; after the impact the catapult turns
// back to its rest facing for (steps + 1) x 11 updates and is idle in the
// last of them, not before.
// spec: MIL-CON-5.4
#[test]
fn the_catapult_turns_back_for_its_steps() {
    let mut world = catapult_scene(&[(50, 20)]);
    run_until(&mut world, 1000, |w| {
        matches!(phase(w), CatapultPhase::Flying { .. })
    });
    let CatapultPhase::Flying { landing, .. } = phase(&world) else {
        unreachable!()
    };
    let flight = run_until(&mut world, 1000, |w| {
        matches!(phase(w), CatapultPhase::TurningBack { .. })
    });
    assert_eq!(flight, u64::from(grid::distance(CATAPULT_AT, landing) * 11));
    let facing = world.catapult_at(CATAPULT_AT).unwrap().facing;
    let CatapultPhase::TurningBack { left } = phase(&world) else {
        unreachable!()
    };
    assert_eq!(left, (turn_steps(facing, 1) + 1) * 11);
    let back = run_until(&mut world, 200, |w| phase(w) == CatapultPhase::Idle);
    assert_eq!(back, u64::from(left));
}

// An enemy headquarters within reach is no target: the catapult keeps
// searching and keeps its stone.
// spec: MIL-CON-5.3
#[test]
fn a_catapult_never_aims_at_a_headquarters() {
    let enemy = (52, 20);
    let mut world = game(100, 50, &[(P0, (34, 20)), (P1, enemy)]);
    finished(&mut world, P0, CATAPULT, CATAPULT_AT);
    let operator = world.building_types[&CATAPULT].worker.unwrap_or(0);
    world.seat_worker(P0, operator, CATAPULT_AT);
    world.inputs.insert(CATAPULT_AT, vec![(STONE, 1)]);
    assert!(world.military_at(enemy).unwrap().applied);
    assert_eq!(grid::distance(CATAPULT_AT, enemy), 12);
    run_until(&mut world, 10, |w| {
        matches!(phase(w), CatapultPhase::Searching { .. })
    });
    run(&mut world, 700);
    assert!(world.building_at(CATAPULT_AT).is_some());
    assert!(matches!(phase(&world), CatapultPhase::Searching { .. }));
    assert_eq!(world.catapult_stones(CATAPULT_AT), 1);
}

// Of two targets at the same distance the first in the list is aimed at.
// spec: MIL-CON-5.3
#[test]
fn of_two_equally_near_targets_the_first_is_aimed_at() {
    for (first, second) in [((50, 20), (30, 20)), ((30, 20), (50, 20))] {
        let mut world = catapult_scene(&[first, second]);
        assert_eq!(grid::distance(CATAPULT_AT, first), 10);
        assert_eq!(grid::distance(CATAPULT_AT, second), 10);
        run_until(&mut world, 400, |w| {
            matches!(phase(w), CatapultPhase::Turning { .. })
        });
        let CatapultPhase::Turning { aim, .. } = phase(&world) else {
            unreachable!()
        };
        assert_eq!(aim, first);
    }
}

// A building that is finished but has not had its first soldier is no
// catapult target.
// spec: MIL-CON-5.3
#[test]
fn a_catapult_never_aims_at_an_unoccupied_building() {
    let enemy = (50, 20);
    let mut world = game(100, 50, &[(P0, (34, 20)), (P1, (58, 20))]);
    finished(&mut world, P0, CATAPULT, CATAPULT_AT);
    let operator = world.building_types[&CATAPULT].worker.unwrap_or(0);
    world.seat_worker(P0, operator, CATAPULT_AT);
    world.inputs.insert(CATAPULT_AT, vec![(STONE, 1)]);
    finished(&mut world, P1, BARRACKS, enemy);
    assert_eq!(world.field_owner(enemy), Some(P1));
    run_until(&mut world, 10, |w| {
        matches!(phase(w), CatapultPhase::Searching { .. })
    });
    run(&mut world, 700);
    assert!(!world.military_at(enemy).unwrap().applied);
    assert!(matches!(phase(&world), CatapultPhase::Searching { .. }));
    assert_eq!(world.catapult_stones(CATAPULT_AT), 1);
}

// An attacker reaching a building that an ally holds does not join it: only
// his own player's buildings take him in; he turns back home.
// spec: MIL-CON-3.1
#[test]
fn an_attacker_does_not_join_an_allys_building() {
    let mut world = scene();
    world.teams.insert(P0, 1);
    world.teams.insert(P1, 1);
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    fill(&mut world, P0, GUARD, (40, 20), &privates(2));
    let door = world.flag_of(TARGET);
    let attacker = waiting_attacker(&mut world, (40, 20), door);
    take_now(&mut world, attacker, (40, 20));
    assert!(!world.military[&TARGET].soldiers.contains(&attacker));
    let s = world.settlers[attacker].as_ref().unwrap();
    assert!(
        matches!(
            s.job,
            SettlerJob::Attack {
                step: AttackStep::Home,
                ..
            }
        ),
        "{:?}",
        s.job
    );
}

// The take-over's new fight record for another player's re-linked attacker
// starts its round counter at `draw mod 2`: 0 or 1, both seen over the seeds.
// spec: MIL-CON-2.2, MIL-ATK-6.2
#[test]
fn a_relinked_enemys_round_counter_is_drawn_mod_2() {
    let mut seen = [false; 2];
    for seed in 1..=12 {
        let mut world = scene();
        world.rng = crate::Rng::new(seed);
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        kill_defenders(&mut world, TARGET);
        fill(&mut world, P0, GUARD, (40, 20), &privates(4));
        fill(&mut world, P2, GUARD, (50, 40), &privates(4));
        let door = world.flag_of(TARGET);
        let taker = waiting_attacker(&mut world, (40, 20), door);
        let enemy = waiting_attacker_of(&mut world, P2, (50, 40), (52, 24));
        take_now(&mut world, taker, (40, 20));
        let record = world.attackers.iter().find(|r| r.soldier == enemy).unwrap();
        assert!(record.counter < 2, "seed {seed}: {}", record.counter);
        seen[record.counter as usize] = true;
    }
    assert_eq!(seen, [true; 2]);
}

// MIL-CON-4.3: a fallen storehouse's donkey walks out of its ruin, found by
// its door, even when another building of his player fell after it.
// spec: MIL-CON-4.3
#[test]
fn a_storehouses_donkey_walks_out_of_its_own_ruin() {
    const DONKEY: u32 = 0x2740_0001;
    let mut world = owned_world(60, 50);
    finished(&mut world, P0, CASTLE, (20, 25));
    world.building_types.get_mut(&HUT).unwrap().warehouse = true;
    let store = (36, 25);
    finished(&mut world, P0, HUT, store);
    road_between(&mut world, (20, 25), store);
    let other = (28, 31);
    finished(&mut world, P0, BARRACKS, other);
    world.roles.donkey = Some(DONKEY);
    let settler = world.goods[&WOODCUTTER].clone();
    world.goods.insert(DONKEY, settler);
    run(&mut world, 3);
    world.warehouses.get_mut(&store).unwrap().stock = vec![(DONKEY, 1)];
    let flag = world.flag_of(store);
    world.remove_with_remains_as(store, true);
    world.remove_with_remains_as(other, true);
    world.step();
    let donkey = world
        .settlers()
        .find(|(_, s)| s.profession == DONKEY)
        .map(|(_, s)| s.walker.clone())
        .expect("the donkey");
    assert!(donkey.has_walk());
    assert_eq!(donkey.destination(), flag);
}
