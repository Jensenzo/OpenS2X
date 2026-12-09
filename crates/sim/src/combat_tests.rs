//! Tests of `specs/MIL-attack-combat.md`, on the small rule set of
//! `military_tests`.

use crate::combat::{dialog_count, AttackStep, DefendStep, UNDER_ATTACK};
use crate::grid::Point;
use crate::military_tests::*;
use crate::movement::Walker;
use crate::test_support::P0;
use crate::{Command, PlayerId, Settler, SettlerJob, World};

pub(crate) const TARGET: Point = (50, 20);

/// Two headquarters far apart on a flat 100 x 50 map.
pub(crate) fn scene() -> World {
    game(100, 50, &[(P0, (10, 20)), (P1, (85, 20))])
}

/// A finished, occupied building of `kind` with soldiers `(rank, health)`.
pub(crate) fn fill(
    world: &mut World,
    player: PlayerId,
    kind: u32,
    at: Point,
    soldiers: &[(usize, u32)],
) {
    finished(world, player, kind, at);
    for &(rank, health) in soldiers {
        garrison(world, at, rank, health);
    }
    world.step();
}

pub(crate) fn privates(n: usize) -> Vec<(usize, u32)> {
    vec![(0, 3); n]
}

pub(crate) fn attack(world: &mut World, count: u32, strong_first: bool) {
    world.submit(Command::Attack {
        player: P0,
        target: TARGET,
        count,
        strong_first,
    });
    world.step();
    assert_eq!(world.last_results()[0].outcome, Ok(()));
}

/// The home building field and (rank, health) of every attacker, in record
/// order.
fn attackers(world: &World) -> Vec<(Point, usize, u32)> {
    world
        .attack_records()
        .iter()
        .map(|r| {
            let s = world.settlers[r.soldier].as_ref().expect("a soldier");
            let SettlerJob::Attack { home, health, .. } = s.job else {
                panic!("not an attacker: {:?}", s.job);
            };
            (home.at, world.soldier_rank(s.profession).unwrap(), health)
        })
        .collect()
}

fn interceptors(world: &World) -> Vec<usize> {
    world
        .settlers()
        .filter(|(_, s)| {
            matches!(
                s.job,
                SettlerJob::Defend {
                    intercept: true,
                    ..
                }
            )
        })
        .map(|(id, _)| id)
        .collect()
}

/// A guard house of player 0 ten fields from a barracks of player 1.
pub(crate) fn standard(attackers: usize, defenders: usize) -> World {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(defenders));
    fill(&mut world, P0, GUARD, (40, 20), &privates(attackers));
    world
}

// spec: MIL-ATK-1.1, MIL-ATK-1.2 (MIL-ATK T1)
#[test]
fn atk_t1_available_attackers() {
    let world = standard(3, 1);
    assert_eq!(world.attack_available(P0, TARGET), 2);
    // Only the enemy can be attacked, and a ring field must be ours.
    assert_eq!(world.attack_available(P1, TARGET), 0);
}

// MIL-ATK T23 (MIL-ATK-1.1 item 7): a building's share is trunc((n - 1) x
// attackStrength x f(d)), f(d) = min(36 - d, 24) / 24: full up to 12 fields,
// 1/24 less per field beyond. R6's first attack: d 12 with 2 soldiers -> 1, d
// 17 with 6 -> trunc(5 x 19/24) = 3, d 22 with 3 -> trunc(2 x 14/24) = 1: 5
// available, 5 sent by distance (MIL-ATK-2.1), five records and five draws (8
// without the factor).
// spec: MIL-ATK-1.1 (MIL-ATK T23), MIL-ATK-1.2, MIL-ATK-2.1, MIL-ATK-2.3
#[test]
fn atk_t23_the_share_falls_with_the_distance() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    fill(&mut world, P0, GUARD, (38, 20), &privates(2));
    fill(&mut world, P0, TOWER, (33, 20), &privates(6));
    fill(&mut world, P0, GUARD, (28, 20), &privates(3));
    assert_eq!(world.attack_available(P0, TARGET), 5);
    let draws = world.rng.draws();
    attack(&mut world, 8, false);
    let homes: Vec<Point> = attackers(&world).into_iter().map(|a| a.0).collect();
    assert_eq!(
        homes,
        vec![(38, 20), (33, 20), (33, 20), (33, 20), (28, 20)]
    );
    assert!(world.rng.draws() >= draws + 5);
    // The factor alone: 13/24 at d 23, and a hair above each fraction.
    for (d, n, k) in [
        (12, 25, 24),
        (13, 25, 23),
        (23, 25, 13),
        (17, 6, 3),
        (22, 3, 1),
    ] {
        let f = (36u32 - d).min(24) as f32 * (1.0f32 / 24.0);
        assert_eq!(((n as f64 - 1.0) * f64::from(f)) as u32, k, "d {d}");
    }
}

// MIL-ATK T1 (ring): without a field of ours on the ring around the target
// nothing can be sent, however close the building.
// spec: MIL-ATK-1.2 (MIL-ATK T1)
#[test]
fn atk_1_2_needs_a_field_on_the_ring() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    fill(&mut world, P0, GUARD, (40, 20), &privates(3));
    assert_eq!(world.attack_available(P0, TARGET), 2);
    for field in crate::grid::ring(TARGET, 9, 100, 50) {
        let index = world.terrain().index(field);
        if world.owners[index] == Some(P0) {
            world.owners[index] = None;
        }
    }
    assert_eq!(world.attack_available(P0, TARGET), 0);
}

// spec: MIL-ATK-1.2, MIL-SOL-7.1 (T2)
#[test]
fn atk_t2_weak_attack_strength_sends_nobody() {
    let mut world = standard(3, 1);
    world.submit(Command::MilitaryAttackStrength {
        player: P0,
        thousandths: 300,
    });
    world.step();
    assert_eq!(world.attack_available(P0, TARGET), 0);
    attack(&mut world, 2, false);
    assert!(world.attack_records().is_empty());
}

// MIL-ATK-1.1 (3, 5, 7): the headquarters, buildings out of reach and a
// lone soldier send nobody.
// spec: MIL-ATK-1.1
#[test]
fn atk_1_1_who_cannot_send() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    // A lone soldier stays home; 23 away is in reach, 24 is not.
    fill(&mut world, P0, GUARD, (40, 20), &privates(1));
    fill(&mut world, P0, TOWER, (27, 20), &privates(4));
    fill(&mut world, P0, TOWER, (26, 20), &privates(4));
    assert_eq!(crate::grid::distance((27, 20), TARGET), 23);
    assert_eq!(crate::grid::distance((26, 20), TARGET), 24);
    // The headquarters stands within 40 of nothing here, but never sends.
    // Item 7's distance factor (MIL-ATK T23): at 23 the tower's share is
    // trunc(3 x 13/24) = 1.
    assert_eq!(world.attack_available(P0, TARGET), 1);
}

// spec: MIL-ATK-1.4 (MIL-ATK T3)
#[test]
fn atk_t3_dialog_counts() {
    let counts = crate::combat::COUNT_FRACTIONS.map(|s| dialog_count(7, s));
    assert_eq!(counts, [3, 4, 6, 7]);
    assert_eq!(dialog_count(1, 0.25), 1);
    assert_eq!(dialog_count(2, 0.25), 1);
    let world = standard(3, 1);
    assert_eq!(world.attack_counts(P0, TARGET), [1, 2, 2, 2]);
}

// spec: MIL-ATK-2.1 (MIL-ATK T4)
#[test]
fn atk_t4_buildings_by_distance_then_list_order() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    fill(&mut world, P0, GUARD, (42, 20), &privates(3)); // X: d 8, k 2
    fill(&mut world, P0, GUARD, (45, 20), &privates(2)); // Y: d 5, k 1
    fill(&mut world, P0, TOWER, (58, 20), &privates(4)); // Z: d 8, k 3
    assert_eq!(world.attack_available(P0, TARGET), 6);
    attack(&mut world, 4, false);
    let homes: Vec<Point> = attackers(&world).into_iter().map(|a| a.0).collect();
    assert_eq!(homes, vec![(45, 20), (42, 20), (42, 20), (58, 20)]);
}

fn fortress_world(soldiers: &[(usize, u32)]) -> World {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    fill(&mut world, P0, FORTRESS, (40, 20), soldiers);
    world
}

// spec: MIL-ATK-2.2 (MIL-ATK T5)
#[test]
fn atk_t5_weak_first() {
    let mut world = fortress_world(&[(0, 3), (2, 5), (2, 2), (4, 7), (0, 1)]);
    attack(&mut world, 3, false);
    let sent: Vec<(usize, u32)> = attackers(&world).iter().map(|a| (a.1, a.2)).collect();
    assert_eq!(sent, vec![(0, 3), (0, 1), (2, 5)]);
}

// spec: MIL-ATK-2.2 (MIL-ATK T6)
#[test]
fn atk_t6_strong_first() {
    let mut world = fortress_world(&[(0, 3), (2, 5), (2, 2), (4, 7), (0, 1)]);
    attack(&mut world, 3, true);
    let sent: Vec<(usize, u32)> = attackers(&world).iter().map(|a| (a.1, a.2)).collect();
    assert_eq!(sent, vec![(4, 7), (2, 5), (2, 2)]);
}

// MIL-ATK-2.3: the soldier sent stays on his home building's soldier list,
// where he counts but is not present (MIL-SOL-2.4), and one random number per
// record is drawn.
// spec: MIL-ATK-2.3, MIL-SOL-2.4
#[test]
fn atk_2_3_sending_keeps_him_on_his_homes_list_and_draws_once() {
    let mut world = standard(4, 1);
    let before = world.rng.clone();
    let listed = world.military_at((40, 20)).unwrap().soldiers.clone();
    attack(&mut world, 2, false);
    let m = world.military_at((40, 20)).unwrap();
    assert_eq!(m.soldiers, listed, "nobody leaves the list");
    assert_eq!(world.attack_records().len(), 2);
    let sent: Vec<usize> = world.attack_records().iter().map(|r| r.soldier).collect();
    assert!(sent.iter().all(|s| listed.contains(s)));
    assert_eq!(world.present_soldiers((40, 20)), 2);
    let away: Vec<usize> = world
        .garrison((40, 20))
        .iter()
        .filter(|s| !s.present)
        .map(|s| s.id)
        .collect();
    assert_eq!(away.len(), 2);
    assert!(away.iter().all(|s| sent.contains(s)));
    // The commands of a step come first: one draw per record.
    let mut expected = before;
    for r in world.attack_records() {
        assert_eq!(u64::from(r.counter), u64::from(expected.draw()) % 2);
    }
}

fn military_requests(world: &World) -> usize {
    world
        .requests(P0)
        .iter()
        .filter(|r| matches!(r.requester, crate::requests::Requester::Military(_)))
        .count()
}

/// The building on `at` lists the settler `id` among its soldiers.
fn listed(world: &World, at: Point, id: usize) -> bool {
    world
        .military_at(at)
        .is_some_and(|m| m.soldiers.contains(&id))
}

// MIL-SOL-4.2 with MIL-ATK-2.3: the attackers out still count in S, so their
// home asks for no replacement while they are away.
// spec: MIL-SOL-4.2, MIL-SOL-4.3, MIL-ATK-2.3
#[test]
fn sol_4_2_attackers_out_count_and_bring_no_replacement() {
    let mut world = standard(3, 1);
    assert_eq!(world.wanted_soldiers((40, 20)), 3);
    attack(&mut world, 2, false);
    // The passes in ticks 20, 41 and 62.
    crate::military_tests::run_to(&mut world, 63);
    assert_eq!(world.attack_records().len(), 2);
    assert_eq!(world.military_at((40, 20)).unwrap().soldiers.len(), 3);
    assert_eq!(military_requests(&world), 0);
}

// MIL-SOL-4.4 step 2: a building with one soldier too many releases a soldier
// that is not present first, in list order, so an attacker out goes before
// anyone inside. He keeps his errand; when it ends (here: his target gone) he
// has no home and goes to a warehouse (MIL-ATK-4.4, TRN-FREE-6.4). The one
// still kept walks back and is present again on arrival, with no test of the
// wanted number.
// spec: MIL-SOL-4.4, MIL-ATK-2.3, MIL-ATK-4.4, MIL-SOL-2.4
#[test]
fn sol_4_4_an_attacker_out_is_released_and_goes_to_a_warehouse() {
    let home = (40, 20);
    let mut world = standard(3, 1);
    // A second enemy building near, so that the guard house still wants 3
    // when the target is gone (MIL-SOL-3.2); with one soldier it sends no
    // interceptor (MIL-ATK-3.1).
    fill(&mut world, P1, GUARD, (56, 20), &privates(1));
    attack(&mut world, 2, false);
    let sent: Vec<usize> = world.attack_records().iter().map(|r| r.soldier).collect();
    let list = world.military_at(home).unwrap().soldiers.clone();
    // One soldier more than the 3 wanted.
    let extra = garrison(&mut world, home, 0, 3);
    let first_out = *list.iter().find(|s| sent.contains(s)).unwrap();
    let kept = *sent.iter().find(|&&s| s != first_out).unwrap();
    crate::military_tests::run_to(&mut world, 21);
    assert!(!listed(&world, home, first_out), "released by step 2");
    assert!(listed(&world, home, kept));
    assert!(listed(&world, home, extra), "nobody inside goes");
    assert_eq!(world.present_soldiers(home), 2);
    // He fights on: still an attacker with his record.
    assert!(matches!(
        world.settlers[first_out].as_ref().unwrap().job,
        SettlerJob::Attack { .. }
    ));
    assert!(world
        .attack_records()
        .iter()
        .any(|r| r.soldier == first_out));
    // The target goes: their errands end (MIL-ATK-4.4).
    world.submit(Command::RemoveBuilding {
        player: P1,
        at: TARGET,
    });
    let job = |world: &World, id: usize| world.settlers[id].as_ref().map(|s| s.job.clone());
    let mut gone = false;
    for _ in 0..800 {
        world.step();
        match job(&world, first_out) {
            Some(SettlerJob::Attack {
                step: AttackStep::Home,
                ..
            })
            | Some(SettlerJob::Garrison { .. }) => panic!("the released one went back"),
            Some(SettlerJob::Attack { .. }) => {}
            _ => {
                gone = true;
                break;
            }
        }
    }
    assert!(gone, "the released one goes to a warehouse");
    assert!(!listed(&world, home, first_out));
    // The kept one is back inside and present, now one more than wanted.
    for _ in 0..800 {
        if matches!(job(&world, kept), Some(SettlerJob::Garrison { .. })) {
            break;
        }
        world.step();
    }
    assert!(matches!(
        job(&world, kept),
        Some(SettlerJob::Garrison { .. })
    ));
    assert!(listed(&world, home, kept));
    assert!(!listed(&world, home, first_out));
}

// MIL-SOL-4.4 step 2: a defender out in a fight is not present either:
// released, he fights on, and when his fight ends he goes to a warehouse
// instead of back to the building.
// spec: MIL-SOL-4.4, MIL-SOL-2.4, MIL-ATK-6.6
#[test]
fn sol_4_4_a_released_defender_fights_on_then_goes_to_a_warehouse() {
    let (mut world, attacker, defender, _) = pair_on_field(0, 1, 4, 7);
    // The barracks (wanted 2) lists one soldier inside and the defender:
    // a third one makes one too many.
    let extra = garrison(&mut world, TARGET, 0, 3);
    let inside = world.military_at(TARGET).unwrap().soldiers[0];
    crate::military_tests::run_to(&mut world, 21);
    assert!(!listed(&world, TARGET, defender), "released by step 2");
    assert!(listed(&world, TARGET, inside) && listed(&world, TARGET, extra));
    let mut ended = None;
    for _ in 0..3000 {
        if fallen(&world, attacker) {
            ended = Some(world.tick());
            break;
        }
        assert!(
            matches!(
                world.settlers[defender].as_ref().unwrap().job,
                SettlerJob::Defend { .. }
            ),
            "he fights on"
        );
        world.step();
    }
    assert!(ended.is_some(), "the attacker fell");
    world.step();
    // MIL-ATK T32: he acts in his update after the one that saw the pair gone.
    while matches!(
        world.settlers[defender].as_ref().unwrap().job,
        SettlerJob::Defend {
            step: DefendStep::Ended,
            ..
        }
    ) {
        world.step();
    }
    let job = &world.settlers[defender].as_ref().unwrap().job;
    assert!(
        !matches!(job, SettlerJob::Defend { .. } | SettlerJob::Garrison { .. }),
        "to a warehouse, not back: {job:?}"
    );
    assert!(!listed(&world, TARGET, defender));
}

// MIL-ATK-2.3, docs/snapshot.md: a game saved before format 84 had its
// attackers out off their homes' lists; loaded, each is put back at the end of
// its list, so his home counts him and he comes back to it.
// spec: MIL-ATK-2.3, MIL-SOL-4.2
#[test]
fn atk_2_3_an_older_games_attackers_go_back_on_their_lists() {
    let mut world = standard(4, 1);
    attack(&mut world, 2, false);
    let sent: Vec<usize> = world.attack_records().iter().map(|r| r.soldier).collect();
    let mut older = world.clone();
    let list = &mut older.military.get_mut(&(40, 20)).unwrap().soldiers;
    list.retain(|s| !sent.contains(s));
    let inside = list.clone();
    older.attackers_back_on_their_lists();
    let mut expected = inside;
    let mut by_id = sent.clone();
    by_id.sort_unstable();
    expected.extend(by_id);
    assert_eq!(older.military_at((40, 20)).unwrap().soldiers, expected);
    // A game of this format is read as it was.
    let loaded = World::from_snapshot(&world.snapshot()).unwrap();
    assert_eq!(
        loaded.military_at((40, 20)).unwrap().soldiers,
        world.military_at((40, 20)).unwrap().soldiers
    );
}

// MIL-SOL-4.4: an attacker released while still inside, waiting to walk out, no
// longer waits for his home's release cooldown: he walks out in his next update
// and sets none.
// spec: MIL-SOL-4.4, MIL-ATK-4.1
#[test]
fn sol_4_4_released_inside_he_walks_out_without_the_cooldown() {
    let home = (40, 20);
    let mut world = standard(4, 1);
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 0,
    });
    world.step();
    attack(&mut world, 3, false);
    for _ in 0..3 {
        world.step();
    }
    let step_of = |world: &World, id: usize| match world.settlers[id].as_ref().unwrap().job {
        SettlerJob::Attack { step, .. } => Some(step),
        _ => None,
    };
    let waiting: Vec<usize> = world
        .attack_records()
        .iter()
        .map(|r| r.soldier)
        .filter(|&id| step_of(&world, id) == Some(AttackStep::Leaving))
        .collect();
    assert_eq!(waiting.len(), 2, "one walked out, two wait");
    let cooldown = world.military_at(home).unwrap().cooldown;
    assert!(cooldown > 0);
    // Released, as MIL-SOL-4.4 step 2 does: off the list.
    let id = waiting[1];
    world
        .military
        .get_mut(&home)
        .unwrap()
        .soldiers
        .retain(|&s| s != id);
    world.step();
    assert_eq!(step_of(&world, id), Some(AttackStep::Walking));
    assert_eq!(step_of(&world, waiting[0]), Some(AttackStep::Leaving));
    assert!(
        world.military_at(home).unwrap().cooldown <= cooldown,
        "none set"
    );
}

// MIL-SOL-4.4: an attacker whose walk home has ended on his building's field is
// in only in his next update. Released by step 2 in between, he is not let in:
// with no home link he goes on to a warehouse.
// spec: MIL-SOL-4.4, MIL-ATK-4.4
#[test]
fn an_attacker_released_on_his_step_in_is_not_let_in() {
    let home = (40, 20);
    let mut world = standard(3, 1);
    // A second enemy building near, so that the guard house still wants 3
    // when the target is gone (MIL-SOL-3.2).
    fill(&mut world, P1, GUARD, (56, 20), &privates(1));
    attack(&mut world, 1, false);
    let id = world.attack_records()[0].soldier;
    while world.settlers[id].as_ref().unwrap().walker.at.0 < 44 {
        world.step();
        assert!(world.tick() < 900);
    }
    world.remove_building(P1, TARGET).unwrap();
    let job = |world: &World| world.settlers[id].as_ref().map(|s| s.job.clone());
    while !matches!(
        job(&world),
        Some(SettlerJob::Attack {
            step: AttackStep::In,
            ..
        })
    ) {
        world.step();
        assert!(world.tick() < 2000, "he steps in");
    }
    // Released, as MIL-SOL-4.4 step 2 does: off the list.
    world
        .military
        .get_mut(&home)
        .unwrap()
        .soldiers
        .retain(|&s| s != id);
    for _ in 0..20 {
        world.step();
        assert!(
            !matches!(job(&world), Some(SettlerJob::Garrison { .. })),
            "let in"
        );
    }
    assert!(!listed(&world, home, id));
    assert!(!matches!(job(&world), Some(SettlerJob::Attack { .. })));
}

// MIL-SOL-4.4: when a soldier's home building goes, an interceptor in a fight
// loses only his home link: he fights on, and when his fight is over and the
// building he defends has no attackers left he goes to a warehouse.
// spec: MIL-SOL-4.4, MIL-ATK-4.4, MIL-ATK-3.4 (MIL-ATK T49)
#[test]
fn sol_4_4_a_defender_whose_home_goes_fights_on() {
    let (mut world, attacker, defender, _) = pair_on_field(0, 1, 4, 7);
    let d_at = (56, 20);
    fill(&mut world, P1, GUARD, d_at, &privates(1));
    let target = world.target_of(TARGET).unwrap();
    let d = world.target_of(d_at).unwrap();
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .retain(|&s| s != defender);
    world
        .military
        .get_mut(&d_at)
        .unwrap()
        .soldiers
        .push(defender);
    if let SettlerJob::Defend {
        home,
        intercept,
        defends,
        ..
    } = &mut world.settlers[defender].as_mut().unwrap().job
    {
        *home = d;
        *intercept = true;
        *defends = Some(target);
    }
    world.submit(Command::RemoveBuilding {
        player: P1,
        at: d_at,
    });
    world.step();
    assert!(world.building_at(d_at).is_none_or(|b| b.serial != d.serial));
    let fights = |world: &World| {
        matches!(
            world.settlers[defender].as_ref().unwrap().job,
            SettlerJob::Defend { opponent: Some(a), .. } if a == attacker
        )
    };
    assert!(fights(&world), "he fights on");
    for _ in 0..3000 {
        if fallen(&world, attacker) {
            break;
        }
        assert!(fights(&world));
        world.step();
    }
    assert!(fallen(&world, attacker), "the attacker fell");
    world.step();
    // MIL-ATK T32: he acts in his update after the one that saw the pair gone.
    while matches!(
        world.settlers[defender].as_ref().unwrap().job,
        SettlerJob::Defend {
            step: DefendStep::Ended,
            ..
        }
    ) {
        world.step();
    }
    // MIL-ATK T49: the update he turns to defense wait he only stands.
    assert!(matches!(
        world.settlers[defender].as_ref().unwrap().job,
        SettlerJob::Defend {
            step: DefendStep::Waiting,
            ..
        }
    ));
    // MIL-ATK T57: the return to his building, one update.
    world.step();
    world.step();
    let job = &world.settlers[defender].as_ref().unwrap().job;
    assert!(
        !matches!(job, SettlerJob::Defend { .. } | SettlerJob::Garrison { .. }),
        "to a warehouse: {job:?}"
    );
}

// MIL-ATK T56, T57 (MIL-ATK-4.4, the interceptor sentence): an interceptor
// whose fight and defense wait are over and whose home building is gone is
// sent home by the whole of going home. The end of his wait first takes the
// return to his building for one update, which does nothing without a home;
// the update after it puts him in the going-home state (T), with no draw
// then; his warehouse search comes in T + 3 (TRN-FREE-6.4a).
// spec: MIL-ATK-4.4 (MIL-ATK T56, T57), MIL-SOL-4.4, TRN-FREE-6.4a
#[test]
fn atk_t56_t57_an_interceptor_without_a_home_returns_one_update_then_goes_home() {
    let (mut world, attacker, defender, _) = pair_on_field(0, 1, 4, 7);
    let d_at = (56, 20);
    fill(&mut world, P1, GUARD, d_at, &privates(1));
    let target = world.target_of(TARGET).unwrap();
    let d = world.target_of(d_at).unwrap();
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .retain(|&s| s != defender);
    world
        .military
        .get_mut(&d_at)
        .unwrap()
        .soldiers
        .push(defender);
    if let SettlerJob::Defend {
        home,
        intercept,
        defends,
        ..
    } = &mut world.settlers[defender].as_mut().unwrap().job
    {
        *home = d;
        *intercept = true;
        *defends = Some(target);
    }
    world.submit(Command::RemoveBuilding {
        player: P1,
        at: d_at,
    });
    world.step();
    for _ in 0..3000 {
        if fallen(&world, attacker) {
            break;
        }
        world.step();
    }
    assert!(fallen(&world, attacker), "the attacker fell");
    let step = |world: &World| match world.settlers[defender].as_ref().unwrap().job {
        SettlerJob::Defend { step, .. } => Some(step),
        _ => None,
    };
    world.step();
    while step(&world) == Some(DefendStep::Ended) {
        world.step();
    }
    assert_eq!(step(&world), Some(DefendStep::Waiting), "his defense wait");
    let at = world.settlers[defender].as_ref().unwrap().walker.at;
    world.step();
    assert_eq!(
        step(&world),
        Some(DefendStep::Back),
        "the return, one update"
    );
    assert_eq!(world.settlers[defender].as_ref().unwrap().walker.at, at);
    let sent = world.tick();
    world.step();
    let s = world.settlers[defender].as_ref().unwrap();
    match s.job {
        SettlerJob::Leaving { step, at, .. } => {
            assert_eq!(step, crate::LeavingStep::Wait);
            assert_eq!(at, sent);
        }
        ref j => panic!("the going-home state, not {j:?}"),
    }
    assert!(!s.walker.is_walking(), "he stands");
}

// MIL-ATK-2.3, MIL-ATK-6.6: an attacker who falls leaves his home's list.
// spec: MIL-ATK-2.3, MIL-ATK-6.6
#[test]
fn atk_2_3_a_fallen_attacker_leaves_his_homes_list() {
    let (mut world, attacker, _, _) = pair_on_field(0, 1, 4, 7);
    assert!(listed(&world, (40, 20), attacker));
    for _ in 0..3000 {
        if world.settlers[attacker].is_none() {
            break;
        }
        world.step();
    }
    assert!(world.settlers[attacker].is_none(), "the attacker fell");
    assert!(!listed(&world, (40, 20), attacker));
    assert_eq!(world.military_at((40, 20)).unwrap().soldiers.len(), 2);
}

// spec: MIL-ATK-3.1, MIL-ATK-3.2 (MIL-ATK T7)
#[test]
fn atk_t7_interceptors_need_an_attacker_to_pair() {
    let mut world = standard(3, 4);
    attack(&mut world, 2, false);
    // The barracks has 4 present, defend outside 1.0: 3, but there are two
    // attackers only.
    let out = interceptors(&world);
    assert_eq!(out.len(), 2);
    for r in world.attack_records() {
        assert!(r.field.is_some());
        assert!(r.opponent.is_some_and(|o| out.contains(&o)));
    }
    // Both pairs have their own meeting field, next to the target (the
    // second one the first free field from the best one).
    let fields: Vec<Point> = world
        .attack_records()
        .iter()
        .map(|r| r.field.unwrap())
        .collect();
    assert_ne!(fields[0], fields[1]);
    for f in fields {
        assert!(crate::grid::distance(f, TARGET) <= 2);
    }
    // The barracks keeps one soldier inside.
    assert_eq!(world.present_soldiers(TARGET), 2);
}

// spec: MIL-ATK-3.1 (MIL-ATK T39)
#[test]
fn atk_t39_the_interceptors_fall_with_the_distance() {
    use crate::combat::interceptor_count;
    // Six present, the setting 0.5: 2 up to 16 fields, 1 from 17 (the
    // recording's (47, 19) at 17 sent one).
    for e in 0..=16 {
        assert_eq!(interceptor_count(6, 0.5, e), 2, "e {e}");
    }
    for e in 17..24 {
        assert_eq!(interceptor_count(6, 0.5, e), 1, "e {e}");
    }
    // Up to 12 fields as before: trunc((m - 1) x setting).
    assert_eq!(interceptor_count(3, 0.5, 12), 1);
    assert_eq!(interceptor_count(4, 1.0, 0), 3);
    assert_eq!(interceptor_count(4, 0.34, 3), 1);
    // The last soldier stays, a setting of 0 sends none.
    assert_eq!(interceptor_count(1, 1.0, 0), 0);
    assert_eq!(interceptor_count(0, 1.0, 0), 0);
    assert_eq!(interceptor_count(5, 0.0, 0), 0);
    // 23 fields away: 13/24 of it.
    assert_eq!(interceptor_count(5, 1.0, 23), 2);
}

// MIL-ATK-3.1: a smaller "Intercepting Defenders" setting sends fewer.
#[test]
fn atk_3_1_defend_outside_scales_the_interceptors() {
    let mut world = standard(3, 4);
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 340,
    });
    world.step();
    attack(&mut world, 2, false);
    // trunc(3 x 0.34) = 1
    assert_eq!(interceptors(&world).len(), 1);
}

// MIL-ATK-3.1: other buildings of the target's owner intercept too, and
// those already out are counted.
#[test]
fn atk_3_1_other_buildings_intercept() {
    let mut world = standard(4, 2);
    fill(&mut world, P1, GUARD, (60, 20), &privates(3));
    attack(&mut world, 3, false);
    // The barracks: trunc(1 x 1.0) = 1; the guard house: trunc(2 x 1.0) = 2.
    let homes: Vec<Point> = world
        .settlers()
        .filter_map(|(_, s)| match s.job {
            SettlerJob::Defend {
                home,
                intercept: true,
                ..
            } => Some(home.at),
            _ => None,
        })
        .collect();
    assert_eq!(homes.iter().filter(|&&h| h == TARGET).count(), 1);
    assert_eq!(homes.iter().filter(|&&h| h == (60, 20)).count(), 2);
    // A second order adds none: they are all out already.
    let out = interceptors(&world).len();
    attack(&mut world, 1, false);
    assert_eq!(interceptors(&world).len(), out);
}

// MIL-ATK T44 (MIL-ATK-3.1 "already out"): a building subtracts the
// interceptors out defending it, not those sent from it. The target last in the
// list after another building sent two for this attack sends none.
// spec: MIL-ATK-3.1 (MIL-ATK T44), MIL-ATK-3.2
#[test]
fn atk_t44_already_out_counts_those_defending_the_building() {
    let mut world = scene();
    // List order: the guard house first, then the target.
    fill(&mut world, P1, GUARD, (60, 20), &privates(3));
    fill(&mut world, P1, BARRACKS, TARGET, &privates(2));
    fill(&mut world, P0, FORTRESS, (40, 20), &privates(9));
    attack(&mut world, 3, false);
    let homes: Vec<Point> = world
        .settlers()
        .filter_map(|(_, s)| match s.job {
            SettlerJob::Defend {
                home,
                intercept: true,
                ..
            } => Some(home.at),
            _ => None,
        })
        .collect();
    // The guard house: trunc(2 x 1.0) = 2; the target: j = 1, but two
    // already defend it, so none (sent-from counting would send one).
    assert_eq!(homes, vec![(60, 20), (60, 20)]);
    assert_eq!(world.present_soldiers(TARGET), 2);
    assert_eq!(world.interceptors_defending(TARGET), 2);
    assert_eq!(world.interceptors_defending((60, 20)), 0);
}

// MIL-ATK T45 (MIL-ATK-1.1 item 3): a building that is itself the target of an
// attack sends no attackers; one whose own soldiers are out intercepting still
// sends.
// spec: MIL-ATK-1.1 (MIL-ATK T45), MIL-ATK-3.1
#[test]
fn atk_t45_a_building_under_attack_sends_none() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &privates(2));
    let tower = (44, 20);
    fill(&mut world, P0, TOWER, tower, &privates(6));
    let guard = (40, 20);
    fill(&mut world, P0, GUARD, guard, &privates(3));
    // Player 1 attacks the guard house; the tower (first in the list)
    // intercepts for it.
    world.submit(Command::Attack {
        player: P1,
        target: guard,
        count: 1,
        strong_first: false,
    });
    world.step();
    assert_eq!(world.last_results()[0].outcome, Ok(()));
    assert_eq!(world.attack_records().len(), 1);
    assert_eq!(world.interceptors_defending(guard), 1);
    let SettlerJob::Defend { home, .. } = world.settlers[interceptors(&world)[0]]
        .as_ref()
        .unwrap()
        .job
    else {
        panic!("an interceptor");
    };
    assert_eq!(home.at, tower);
    // The guard house is attacked: it sends none. The tower, its own
    // interceptor out, sends trunc((5 - 1) x 1.0) = 4 (d = 6).
    assert_eq!(crate::grid::distance(tower, TARGET), 6);
    assert_eq!(world.attack_available(P0, TARGET), 4);
    attack(&mut world, 9, false);
    let homes: Vec<Point> = attackers(&world)
        .into_iter()
        .filter(|a| a.0 != TARGET)
        .map(|a| a.0)
        .collect();
    assert_eq!(homes, vec![tower; 4]);
}

// MIL-ATK T46 (MIL-ATK-3.3 "where the first search stops"): the meeting search
// judges each field when it reaches it and ends at the first field 20 or more
// from D. With a wall between D and the target the search touches the ring 20
// on the open side before it gets round the wall, so the best field stays in
// front of the wall (searching every field under 20 would find the target's
// neighbour behind it).
// spec: MIL-ATK-3.3 (MIL-ATK T46), MIL-ATK-4.3
#[test]
fn atk_t46_the_meeting_search_stops_at_the_ring_20() {
    let mut world = scene();
    let d = (30, 20);
    let target = (48, 20);
    assert_eq!(crate::grid::distance(d, target), 18);
    for y in 4..=36 {
        let i = world.terrain.index((40, y));
        world.terrain.states[i] |= crate::map::state::BLOCKED;
    }
    let field = world.meeting_field(d, target).expect("a field");
    assert!(field.0 < 40, "{field:?} in front of the wall");
    assert!(crate::grid::distance(field, target) > 1, "{field:?}");
    // Without the wall the target's neighbour towards D is reached first.
    let open = scene();
    let field = open.meeting_field(d, target).expect("a field");
    assert_eq!(crate::grid::distance(field, target), 1, "{field:?}");
}

// MIL-ATK T13: one soldier leaves a building per 40 ticks.
// spec: MIL-ATK-4.1 (MIL-ATK T13)
#[test]
fn atk_t13_departures_every_40_ticks() {
    let mut world = standard(4, 1);
    // No defenders come out: the interceptors would leave through the
    // target's own door.
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 0,
    });
    world.step();
    let c = world.tick();
    attack(&mut world, 3, false);
    let walking = |w: &World| {
        w.settlers()
            .filter(|(_, s)| {
                matches!(
                    s.job,
                    SettlerJob::Attack {
                        step: AttackStep::Walking,
                        ..
                    }
                )
            })
            .count()
    };
    assert_eq!(walking(&world), 0);
    let mut left = Vec::new();
    let mut seen = 0;
    for _ in 0..90 {
        let t = world.tick();
        world.step();
        if walking(&world) > seen {
            seen = walking(&world);
            left.push(t - c);
        }
    }
    assert_eq!(left, vec![1, 41, 81]);
}

// MIL-ATK T24 (MIL-ATK-4.1a): attackers and interceptors walk out through their
// own building's flag: one step from the building's field to the flag at
// progress 0 in the tick they leave; on its point, in that arrival tick, the
// next walk starts from the flag (the attacker towards the target or his
// meeting field, the interceptor to his meeting field).
// spec: MIL-ATK-4.1a (MIL-ATK T24), MIL-ATK-4.1, MIL-ATK-4.2, MIL-ATK-3.3
#[test]
fn atk_t24_out_through_the_own_flag() {
    let mut world = standard(3, 4);
    attack(&mut world, 1, false);
    let attacker = world.attack_records()[0].soldier;
    let interceptor = interceptors(&world)[0];
    let soldiers = [(attacker, (40, 20)), (interceptor, TARGET)];
    // Per soldier: seen leaving, seen walking on from the flag.
    let mut seen = [(false, false); 2];
    for _ in 0..200 {
        world.step();
        for (i, &(id, home)) in soldiers.iter().enumerate() {
            let flag = world.flag_of(home);
            let k = world.settlers[id].as_ref().unwrap().walker.clone();
            if !seen[i].0 && k.is_walking() {
                // Leaving: the walk is the one step to the flag, at 0.
                assert_eq!(k.at, home, "{id}");
                assert_eq!(k.destination(), flag, "{id}: to his own flag first");
                assert_eq!(k.progress(), 0.0, "{id}");
                seen[i].0 = true;
            } else if seen[i].0 && !seen[i].1 && k.at == flag {
                // On the flag, in the arrival tick: the next walk, from
                // the flag, at progress 0.
                assert!(k.is_walking(), "{id}: walks on in the arrival tick");
                assert_ne!(k.destination(), flag, "{id}");
                assert_eq!(k.progress(), 0.0, "{id}");
                seen[i].1 = true;
            }
        }
        if seen.iter().all(|s| s.1) {
            break;
        }
    }
    assert_eq!(seen, [(true, true); 2]);
}

// MIL-ATK T25 (MIL-ATK-3.3, 4.3): both searches test their start field first,
// then first in, first out, a field's neighbours in the ring order of
// MAP-GRID-3.2 (directions 5, 0, 1, 2, 3, 4). A target that defends itself
// meets its first attacker on its direction-5 neighbour when that is free (in
// the order 0 .. 5 it would be the direction-0 neighbour); the next pair gets
// the first free field from there, in the same order.
// spec: MIL-ATK-3.3 (T25), MIL-ATK-4.3, MAP-GRID-3.2
#[test]
fn atk_t25_the_searches_go_in_ring_order() {
    let mut world = standard(3, 4);
    attack(&mut world, 2, false);
    let ring = crate::grid::ring(TARGET, 1, 100, 50);
    let first = ring[0];
    assert!(world.flag_at(first).is_none());
    let fields: Vec<Point> = world
        .attack_records()
        .iter()
        .map(|r| r.field.unwrap())
        .collect();
    assert_eq!(fields[0], first, "the direction-5 neighbour");
    // The second: the free-field search from the same best field, taken
    // ring by ring from it: its own direction-5 neighbour first.
    let next = crate::grid::ring(first, 1, 100, 50)
        .into_iter()
        .find(|&f| {
            world.flag_at(f).is_none() && !world.terrain().has(f, crate::movement::NOT_WALKABLE)
        })
        .unwrap();
    assert_eq!(fields[1], next);
}

// MIL-ATK T27 (MIL-ATK-4.1a, 5.3): the target's own defender, paired with an
// attacker at its door, leaves through his building's flag as well: one step to
// the flag at progress 0, and on its point, in that tick, his walk to the
// attacker's waiting field from there.
// spec: MIL-ATK-4.1a (MIL-ATK T27), MIL-ATK-5.3
#[test]
fn atk_t27_the_targets_defender_out_through_his_flag() {
    let mut world = standard(3, 2);
    // No interceptors: the defender comes out when the attacker is at the
    // door.
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 0,
    });
    world.step();
    attack(&mut world, 1, false);
    let flag = world.flag_of(TARGET);
    let defender = |w: &World| {
        w.settlers().find_map(|(id, s)| {
            matches!(
                s.job,
                SettlerJob::Defend {
                    intercept: false,
                    ..
                }
            )
            .then_some(id)
        })
    };
    let mut seen = (false, false);
    for _ in 0..800 {
        world.step();
        let Some(id) = defender(&world) else {
            continue;
        };
        let k = world.settlers[id].as_ref().unwrap().walker.clone();
        if !seen.0 && k.is_walking() {
            assert_eq!(k.at, TARGET);
            assert_eq!(k.destination(), flag, "to his own flag first");
            assert_eq!(k.progress(), 0.0);
            seen.0 = true;
        } else if seen.0 && !seen.1 && k.at == flag {
            assert!(k.is_walking(), "walks on in the arrival tick");
            assert_ne!(k.destination(), flag);
            assert_eq!(k.progress(), 0.0);
            seen.1 = true;
            break;
        }
    }
    assert_eq!(seen, (true, true));
}

// MIL-ATK T51 (MIL-ATK-4.1a): a castle's soldier stands on its door field and
// goes out to a fight in two walks, each from progress 0: the door field to the
// castle's field, then to the flag; on the flag's point, in that update, his
// errand's walk.
// spec: MIL-ATK-4.1a (MIL-ATK T51), MIL-SOL-6.5
#[test]
fn atk_t51_out_of_a_castle_by_its_door() {
    let hq = (85, 20);
    let mut world = scene();
    let kind = world.building_at(hq).unwrap().building_type;
    world.building_types.get_mut(&kind).unwrap().doors = [Some(4); 3];
    let door = world.door_field(hq);
    assert_ne!(door, hq);
    fill(&mut world, P0, GUARD, (75, 20), &privates(3));
    let id = garrison(&mut world, hq, 0, 3);
    world.set_castle_soldiers(P1, hq, 0, 1).unwrap();
    let s = world.settlers[id].as_mut().unwrap();
    s.walker = Walker::new(door);
    world.submit(Command::Attack {
        player: P0,
        target: hq,
        count: 1,
        strong_first: false,
    });
    world.step();
    assert_eq!(world.last_results()[0].outcome, Ok(()));
    let flag = world.flag_of(hq);
    // The walks he starts, as (from, to), each at progress 0.
    let mut walks: Vec<(Point, Point)> = Vec::new();
    let mut last = None;
    for _ in 0..900 {
        world.step();
        // The castle's reserve brings out more than one: whoever is sent.
        let Some((_, s)) = world
            .settlers()
            .find(|(_, s)| matches!(s.job, SettlerJob::Defend { .. }))
        else {
            continue;
        };
        let k = &s.walker;
        if k.is_walking() && k.progress() == 0.0 && last != Some(k.at) {
            walks.push((k.at, k.destination()));
            last = Some(k.at);
        }
        if walks.len() == 3 {
            break;
        }
    }
    assert_eq!(walks.len(), 3, "{walks:?}");
    assert_eq!(walks[..2], [(door, hq), (hq, flag)]);
    assert_eq!(walks[2].0, flag, "his errand's walk from the flag");
}

// MIL-ATK T52 (MIL-ATK-4.4): an attacker whose target is gone walks home to his
// building's flag, in that update at progress 0, and steps in from there: not a
// free walk to the building's own field.
// spec: MIL-ATK-4.4 (MIL-ATK T52)
#[test]
fn atk_t52_home_by_the_flag_when_the_target_is_gone() {
    let mut world = standard(3, 1);
    // Another enemy near: the guard house keeps wanting its soldiers.
    fill(&mut world, P1, GUARD, (56, 20), &privates(1));
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 0,
    });
    world.step();
    attack(&mut world, 1, false);
    let id = world.attack_records()[0].soldier;
    let home = (40, 20);
    let flag = world.flag_of(home);
    while world.settlers[id].as_ref().unwrap().walker.at.0 < 44 {
        world.step();
        assert!(world.tick() < 900);
    }
    world.remove_building(P1, TARGET).unwrap();
    let mut stepped_in = false;
    let mut homeward = false;
    for _ in 0..600 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if !matches!(
            s.job,
            SettlerJob::Attack {
                step: AttackStep::Home,
                ..
            }
        ) {
            if homeward {
                break;
            }
            continue;
        }
        homeward = true;
        let k = &s.walker;
        if k.is_walking() && k.destination() == home {
            assert!([flag, home].contains(&k.at), "in from the flag only");
            stepped_in = true;
        } else if k.is_walking() {
            assert_eq!(k.destination(), flag, "home to the flag");
        }
    }
    assert!(homeward && stepped_in);
}

// MIL-ATK T28 (MIL-ATK-5.3, 6.1): a defender's walk ends on the waiting field's
// point in one update (A); his arrival (the pair fighting) counts in his next
// update (A + 1), when his job sees the movement stopped.
// spec: MIL-ATK-5.3 (MIL-ATK T28), MIL-ATK-6.1
#[test]
fn atk_t28_the_defenders_arrival_counts_in_his_next_update() {
    let mut world = standard(3, 2);
    world.submit(Command::MilitaryDefenders {
        player: P1,
        thousandths: 0,
    });
    world.step();
    attack(&mut world, 1, false);
    let defender = |w: &World| {
        w.settlers().find_map(|(id, s)| {
            matches!(
                s.job,
                SettlerJob::Defend {
                    intercept: false,
                    ..
                }
            )
            .then_some(id)
        })
    };
    let step = |w: &World, id: usize| match w.settlers[id].as_ref().unwrap().job {
        SettlerJob::Defend { step, .. } => step,
        ref job => panic!("{job:?}"),
    };
    let mut ended = None;
    for _ in 0..800 {
        world.step();
        let Some(id) = defender(&world) else {
            continue;
        };
        let r = world
            .attack_records()
            .iter()
            .find(|r| r.opponent == Some(id))
            .cloned();
        let Some(field) = r.and_then(|r| r.field) else {
            continue;
        };
        let k = &world.settlers[id].as_ref().unwrap().walker;
        if k.at == field && !k.is_walking() {
            ended = Some(id);
            break;
        }
    }
    let id = ended.expect("his walk ends on the waiting field");
    assert_eq!(step(&world, id), DefendStep::Out, "A: not arrived yet");
    world.step();
    assert_eq!(step(&world, id), DefendStep::Waiting, "A + 1: arrived");
}

// MIL-ATK T29 (MIL-ATK-6.1a): during his step off the waiting field's point the
// attacker's field (as the views show it) stays the waiting field; from the
// update the step ends it is the field his sample truncates to.
// spec: MIL-ATK-6.1a (T29), MAP-GRID-4.3
#[test]
fn atk_t29_the_attackers_field_after_his_step() {
    let mut world = standard(3, 4);
    attack(&mut world, 1, false);
    let attacker = world.attack_records()[0].soldier;
    let field = world.attack_records()[0].field.unwrap();
    let view = |w: &World| {
        w.settler_view(crate::view::SettlerRef::Settler(attacker))
            .expect("the attacker")
    };
    let mut during = false;
    for _ in 0..800 {
        world.step();
        let v = view(&world);
        let Some(f) = v.fine else {
            continue;
        };
        if f.step.next.is_some() {
            assert_eq!(v.walk.at, field, "during the step: the waiting field");
            during = true;
        } else if during {
            assert_eq!(
                v.walk.at,
                crate::grid::sample_field_truncating(f.step.at),
                "the step ended: his sample's field"
            );
            return;
        }
    }
    panic!("no step off the point seen (during: {during})");
}

// MIL-ATK T30 (MIL-ATK-3.4): an attacker pairing with a waiting interceptor
// only links the two; the interceptor's walk to the attacker's field starts in
// the interceptor's own update, not inside the attacker's.
// spec: MIL-ATK-3.4 (MIL-ATK T30), MIL-ATK-5.1
#[test]
fn atk_t30_the_pairing_only_links_the_waiting_interceptor() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let interceptor = garrison(&mut world, TARGET, 0, 3);
    let wait = (52, 21);
    {
        let s = world.settlers[interceptor].as_mut().unwrap();
        s.walker = Walker::new(wait);
        s.job = SettlerJob::Defend {
            home: target,
            health: 3,
            step: DefendStep::Waiting,
            opponent: None,
            intercept: true,
            defends: Some(target),
            meeting: None,
            sent: 0,
        };
    }
    let field = (48, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: crate::military_tests::RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home: world.target_of((40, 20)).unwrap(),
            health: 3,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&(40, 20))
        .unwrap()
        .soldiers
        .push(attacker);
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    // The attacker (made after him, so updated after him in a tick) pairs
    // in his waiting check: the interceptor is linked, not walking yet.
    world.step();
    assert_eq!(world.attack_records()[0].opponent, Some(interceptor));
    let k = world.settlers[interceptor].as_ref().unwrap().walker.clone();
    assert!(!k.is_walking(), "no walk inside the attacker's update");
    world.step();
    let k = world.settlers[interceptor].as_ref().unwrap().walker.clone();
    assert!(k.is_walking(), "his own update starts it");
    assert_eq!(k.destination(), field);
}

// MIL-ATK T40 (MIL-ATK-5.1 which interceptor): an attacker starting to wait at
// the target takes the first waiting interceptor that defends it, though he
// came out of another building, while that interceptor's partner from the
// pairing still walks to the meeting field; once the partner has arrived there
// he holds him, and the attacker takes the target's own soldier instead.
// spec: MIL-ATK-5.1 (MIL-ATK T40)
#[test]
fn atk_t40_which_interceptor() {
    for partner_step in [AttackStep::Meeting, AttackStep::Arrived] {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
        fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3), (0, 3)]);
        let target = world.target_of(TARGET).unwrap();
        let other = world.target_of((60, 20)).unwrap();
        let interceptor = garrison(&mut world, (60, 20), 0, 3);
        let wait = (52, 21);
        let home = world.target_of((40, 20)).unwrap();
        let soldier = |world: &mut World, at: Point, step| {
            let id = world.add_settler(Settler {
                number: 0,
                player: P0,
                profession: crate::military_tests::RANK[0],
                list: crate::SettlerList::Soldiers,
                walker: Walker::new(at),
                job: SettlerJob::Attack {
                    home,
                    health: 3,
                    step,
                },
                timer: 0,
                carrying: None,
            });
            world.military.get_mut(&(40, 20)).unwrap().soldiers.push(id);
            id
        };
        let field = (48, 20);
        let attacker = soldier(&mut world, field, AttackStep::Waiting);
        // The partner (updated after the attacker) towards the meeting
        // field, or standing on it.
        let meeting = (53, 22);
        let partner_at = if partner_step == AttackStep::Meeting {
            (45, 22)
        } else {
            meeting
        };
        let partner = soldier(&mut world, partner_at, partner_step);
        if partner_step == AttackStep::Meeting {
            let mut w = Walker::new(partner_at);
            w.walk((46..=53).map(|x| (x, 22)));
            world.settlers[partner].as_mut().unwrap().walker = w;
        }
        {
            let s = world.settlers[interceptor].as_mut().unwrap();
            s.walker = Walker::new(wait);
            s.job = SettlerJob::Defend {
                home: other,
                health: 3,
                step: DefendStep::Waiting,
                opponent: Some(partner),
                intercept: true,
                defends: Some(target),
                meeting: None,
                sent: 0,
            };
        }
        for (soldier, field, opponent) in [
            (attacker, field, None),
            (partner, meeting, Some(interceptor)),
        ] {
            world.attackers.push(crate::AttackRecord {
                soldier,
                target,
                counter: 0,
                field: Some(field),
                opponent,
                hit: false,
                offset: None,
                paired: 0,
            });
        }
        world.step();
        let taken = world.attack_records()[0].opponent;
        if partner_step == AttackStep::Meeting {
            assert_eq!(taken, Some(interceptor), "the other building's interceptor");
        } else {
            assert!(taken.is_some(), "the target's own soldier");
            assert_ne!(taken, Some(interceptor), "held by his arrived partner");
        }
    }
}

// MIL-ATK T47 (MIL-ATK-3.2 "the pairing gives no hold", 5.1): an attacker
// arriving on his meeting field looks for his opponent by 5.1: the first
// interceptor in the order they were sent that defends the target and that no
// attacker holds, still walking or not. (a) The interceptor sent first,
// waiting, his own partner still walking to the meeting field: the arriving
// attacker takes him, and his own partner (sent second, still walking out) is
// unlinked, his meeting field kept. (b) The interceptor sent first held by an
// attacker who waits: the arriving one keeps his partner. (c) The send order,
// not the settler order, decides.
// spec: MIL-ATK-3.2 (MIL-ATK T47), MIL-ATK-5.1
#[test]
#[expect(clippy::too_many_lines)]
fn atk_t47_the_pairing_gives_no_hold() {
    for case in ['a', 'b', 'c'] {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
        fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3), (0, 3)]);
        let target = world.target_of(TARGET).unwrap();
        let other = world.target_of((60, 20)).unwrap();
        let first = garrison(&mut world, (60, 20), 0, 3);
        let second = garrison(&mut world, (60, 20), 0, 3);
        let home = world.target_of((40, 20)).unwrap();
        let soldier = |world: &mut World, at: Point, step| {
            let id = world.add_settler(Settler {
                number: 0,
                player: P0,
                profession: crate::military_tests::RANK[0],
                list: crate::SettlerList::Soldiers,
                walker: Walker::new(at),
                job: SettlerJob::Attack {
                    home,
                    health: 3,
                    step,
                },
                timer: 0,
                carrying: None,
            });
            world.military.get_mut(&(40, 20)).unwrap().soldiers.push(id);
            id
        };
        // The arriving attacker on his meeting field, the first one's
        // partner walking (a, c) or waiting on his field (b).
        let arriving_field = (48, 20);
        let arriving = soldier(&mut world, arriving_field, AttackStep::Arrived);
        let (other_at, other_step) = if case == 'b' {
            ((53, 22), AttackStep::Waiting)
        } else {
            ((45, 22), AttackStep::Meeting)
        };
        let other_attacker = soldier(&mut world, other_at, other_step);
        if case != 'b' {
            let mut w = Walker::new(other_at);
            w.walk((46..=53).map(|x| (x, 22)));
            world.settlers[other_attacker].as_mut().unwrap().walker = w;
        }
        // In (c) the settler order is the other way round.
        let (sent_first, sent_second) = if case == 'c' { (2, 1) } else { (1, 2) };
        let (waiting_one, walking_one) = (first, second);
        let defend = |opponent, step, meeting, sent| SettlerJob::Defend {
            home: other,
            health: 3,
            step,
            opponent: Some(opponent),
            intercept: true,
            defends: Some(target),
            meeting: Some(meeting),
            sent,
        };
        {
            let s = world.settlers[waiting_one].as_mut().unwrap();
            s.walker = Walker::new((53, 22));
            s.job = defend(other_attacker, DefendStep::Waiting, (53, 22), sent_first);
        }
        let walking_meeting = (49, 21);
        {
            let s = world.settlers[walking_one].as_mut().unwrap();
            let mut w = Walker::new((56, 21));
            w.walk((49..=55).rev().map(|x| (x, 21)));
            s.walker = w;
            s.job = defend(arriving, DefendStep::Meeting, walking_meeting, sent_second);
        }
        for (soldier, field, opponent) in [
            (arriving, arriving_field, walking_one),
            (other_attacker, (53, 22), waiting_one),
        ] {
            world.attackers.push(crate::AttackRecord {
                soldier,
                target,
                counter: 0,
                field: Some(field),
                opponent: Some(opponent),
                hit: false,
                offset: None,
                paired: 0,
            });
        }
        world.step();
        let taken = world.attack_records()[0].opponent;
        let opponent_of = |world: &World, id: usize| match world.settlers[id].as_ref().unwrap().job
        {
            SettlerJob::Defend { opponent, .. } => opponent,
            ref job => panic!("{job:?}"),
        };
        match case {
            'a' => {
                assert_eq!(taken, Some(waiting_one), "the first sent, waiting");
                assert_eq!(opponent_of(&world, waiting_one), Some(arriving));
                assert_eq!(
                    opponent_of(&world, walking_one),
                    None,
                    "his partner unlinked"
                );
                assert!(matches!(
                    world.settlers[walking_one].as_ref().unwrap().job,
                    SettlerJob::Defend { meeting: Some(m), .. } if m == walking_meeting
                ));
            }
            'b' => {
                assert_eq!(taken, Some(walking_one), "his own partner, walking");
                assert_eq!(opponent_of(&world, walking_one), Some(arriving));
                assert_eq!(opponent_of(&world, waiting_one), Some(other_attacker));
            }
            _ => {
                assert_eq!(taken, Some(walking_one), "sent first, still walking");
                assert_eq!(opponent_of(&world, walking_one), Some(arriving));
            }
        }
    }
}

// MIL-ATK T41 (MIL-ATK-4.3 whose fields, 4.4): an attacker standing on the
// meeting field M an interception gave him is paired by the checks of 4.4 (with
// the target's own soldier: his interceptor has been taken by another
// attacker). His wait job's search starts on M, which the interceptor's record
// still keeps as its meeting field: M is taken, and he walks to another field.
// Without that meeting field kept he stays on M.
// spec: MIL-ATK-4.3 (MIL-ATK T41), MIL-ATK-4.4
#[test]
fn atk_t41_the_search_at_the_wait_start_counts_meeting_fields() {
    for kept in [true, false] {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
        fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3), (0, 3)]);
        let target = world.target_of(TARGET).unwrap();
        let other = world.target_of((60, 20)).unwrap();
        let interceptor = garrison(&mut world, (60, 20), 0, 3);
        let home = world.target_of((40, 20)).unwrap();
        let soldier = |world: &mut World, at: Point, step| {
            let id = world.add_settler(Settler {
                number: 0,
                player: P0,
                profession: crate::military_tests::RANK[0],
                list: crate::SettlerList::Soldiers,
                walker: Walker::new(at),
                job: SettlerJob::Attack {
                    home,
                    health: 3,
                    step,
                },
                timer: 0,
                carrying: None,
            });
            world.military.get_mut(&(40, 20)).unwrap().soldiers.push(id);
            id
        };
        let meeting = (53, 22);
        let wait = (52, 20);
        let attacker = soldier(&mut world, meeting, AttackStep::Arrived);
        let other_attacker = soldier(&mut world, wait, AttackStep::Waiting);
        {
            let s = world.settlers[interceptor].as_mut().unwrap();
            s.walker = Walker::new(wait);
            s.job = SettlerJob::Defend {
                home: other,
                health: 3,
                step: DefendStep::Waiting,
                opponent: Some(other_attacker),
                intercept: true,
                defends: Some(target),
                meeting: kept.then_some(meeting),
                sent: 0,
            };
        }
        for (soldier, field, opponent) in [
            (attacker, meeting, None),
            (other_attacker, wait, Some(interceptor)),
        ] {
            world.attackers.push(crate::AttackRecord {
                soldier,
                target,
                counter: 0,
                field: Some(field),
                opponent,
                hit: false,
                offset: None,
                paired: 0,
            });
        }
        world.step();
        let r = world.attack_records()[0].clone();
        assert!(r.opponent.is_some() && r.opponent != Some(interceptor));
        let s = world.settlers[attacker].as_ref().unwrap();
        let step = match s.job {
            SettlerJob::Attack { step, .. } => step,
            ref j => panic!("{j:?}"),
        };
        if kept {
            assert_ne!(r.field, Some(meeting), "M is taken");
            assert_eq!(step, AttackStep::Walking);
            assert_eq!(s.walker.destination(), r.field.unwrap());
            assert!(r.offset.is_none(), "no step on M");
        } else {
            assert_eq!(r.field, Some(meeting));
            assert_eq!(step, AttackStep::Waiting);
        }
    }
}

// MIL-ATK T42 (MIL-ATK-5.3 an interceptor's first walk): an interceptor's walk
// to his meeting field M ends in update U: he turns to defense wait and nothing
// more. With M his attacker's waiting field, his Defend job starts in U + 1 (a
// walk of no length), its end is seen in U + 2 and his arrival (the pair
// fighting) counts in U + 3. With another waiting field he walks on from M in U
// + 1.
// spec: MIL-ATK-5.3 (MIL-ATK T42)
#[test]
fn atk_t42_an_interceptors_first_walk() {
    for same in [true, false] {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
        fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
        fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
        let target = world.target_of(TARGET).unwrap();
        let other = world.target_of((60, 20)).unwrap();
        let interceptor = garrison(&mut world, (60, 20), 0, 3);
        let home = world.target_of((40, 20)).unwrap();
        let meeting = (53, 22);
        let field = if same { meeting } else { (52, 22) };
        let attacker = world.add_settler(Settler {
            number: 0,
            player: P0,
            profession: crate::military_tests::RANK[0],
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
        world
            .military
            .get_mut(&(40, 20))
            .unwrap()
            .soldiers
            .push(attacker);
        world.attackers.push(crate::AttackRecord {
            soldier: attacker,
            target,
            counter: 0,
            field: Some(field),
            opponent: Some(interceptor),
            hit: false,
            offset: None,
            paired: 1,
        });
        {
            let s = world.settlers[interceptor].as_mut().unwrap();
            // His walk to M has ended: his update U sees it.
            s.walker = Walker::new(meeting);
            s.job = SettlerJob::Defend {
                home: other,
                health: 3,
                step: DefendStep::Meeting,
                opponent: Some(attacker),
                intercept: true,
                defends: Some(target),
                meeting: Some(meeting),
                sent: 0,
            };
        }
        let step = |w: &World| match w.settlers[interceptor].as_ref().unwrap().job {
            SettlerJob::Defend { step, .. } => step,
            ref j => panic!("{j:?}"),
        };
        world.step();
        assert_eq!(step(&world), DefendStep::Out, "U: defense wait only");
        assert!(!world.settlers[interceptor]
            .as_ref()
            .unwrap()
            .walker
            .is_walking());
        if same {
            world.step();
            assert_eq!(step(&world), DefendStep::Out, "U + 1: the job starts");
            world.step();
            assert_eq!(step(&world), DefendStep::Out, "U + 2: its end seen");
            world.step();
            assert_eq!(step(&world), DefendStep::Waiting, "U + 3: arrival");
        } else {
            world.step();
            let s = world.settlers[interceptor].as_ref().unwrap();
            assert_eq!(s.walker.destination(), field, "U + 1: on from M");
        }
    }
}

// MIL-ATK T48 (MIL-ATK-3.4 "the arrival update"): an interceptor taken by an
// arriving attacker while still walking to his own meeting field (MIL-ATK-3.2,
// MIL-ATK T47) walks on to it; in the update his walk ends there he only stands
// (defense wait), and he starts towards the attacker's waiting field in his
// next update.
// spec: MIL-ATK-3.4 (MIL-ATK T48), MIL-ATK-3.2, MIL-ATK-5.1
#[test]
fn atk_t48_the_interceptor_stands_the_update_he_reaches_his_meeting_field() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let other = world.target_of((60, 20)).unwrap();
    let interceptor = garrison(&mut world, (60, 20), 0, 3);
    let home = world.target_of((40, 20)).unwrap();
    let field = (48, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: crate::military_tests::RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home,
            health: 3,
            step: AttackStep::Arrived,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&(40, 20))
        .unwrap()
        .soldiers
        .push(attacker);
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    let meeting = (53, 21);
    {
        let s = world.settlers[interceptor].as_mut().unwrap();
        // Unlinked from his partner, walking on to his meeting field.
        let mut w = Walker::new((56, 21));
        w.walk([(55, 21), (54, 21), meeting]);
        s.walker = w;
        s.job = SettlerJob::Defend {
            home: other,
            health: 3,
            step: DefendStep::Waiting,
            opponent: None,
            intercept: true,
            defends: Some(target),
            meeting: Some(meeting),
            sent: 1,
        };
    }
    world.step();
    assert_eq!(world.attack_records()[0].opponent, Some(interceptor));
    let walker = |w: &World| w.settlers[interceptor].as_ref().unwrap().walker.clone();
    let mut ticks = 0;
    while walker(&world).is_walking() {
        assert_eq!(walker(&world).destination(), meeting, "on to his own field");
        world.step();
        ticks += 1;
        assert!(ticks < 200);
    }
    // The update his walk ended: he stands on it.
    assert_eq!(walker(&world).at, meeting);
    world.step();
    let w = walker(&world);
    assert!(w.is_walking(), "the next update: towards his attacker");
    assert_eq!(w.destination(), field);
}

/// MIL-ATK T43's scene: an attacker waiting unpaired on (53, 22) for the target
/// (which has a soldier inside), then an interceptor of (60, 20) defending
/// it, updated after the attacker, whose fight job has just ended on
/// (52, 21) (`Ended`). Returns (world, attacker, interceptor).
fn t43_scene() -> (World, usize, usize) {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let other = world.target_of((60, 20)).unwrap();
    let home = world.target_of((40, 20)).unwrap();
    let field = (53, 22);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: crate::military_tests::RANK[0],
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
    world
        .military
        .get_mut(&(40, 20))
        .unwrap()
        .soldiers
        .push(attacker);
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    let interceptor = garrison(&mut world, (60, 20), 0, 3);
    assert!(interceptor > attacker, "updated after the attacker");
    let s = world.settlers[interceptor].as_mut().unwrap();
    s.walker = Walker::new((52, 21));
    s.job = SettlerJob::Defend {
        home: other,
        health: 3,
        step: DefendStep::Ended,
        opponent: None,
        intercept: true,
        defends: Some(target),
        meeting: Some((52, 21)),
        sent: 0,
    };
    (world, attacker, interceptor)
}

// MIL-ATK T43 (MIL-ATK-5.1 read from the records): the opponent search reads
// only the interceptors' records: one whose fight job has just ended counts as
// unpaired in that very update, and the attacker waiting for the same target
// takes him (not the target's own soldier).
// spec: MIL-ATK-5.1 (MIL-ATK T43)
#[test]
fn atk_t43_an_interceptor_whose_duel_just_ended_is_unpaired() {
    let (mut world, _, interceptor) = t43_scene();
    world.step();
    assert_eq!(world.attack_records()[0].opponent, Some(interceptor));
}

// MIL-ATK T49 (MIL-ATK-3.4 "the turn into defense wait"): an interceptor whose
// duel has ended, no attacker left for the building he defends: the update he
// turns to defense wait he only stands; he starts home in his next update.
// spec: MIL-ATK-3.4 (MIL-ATK T49), MIL-ATK-6.6
#[test]
fn atk_t49_the_turn_into_defense_wait_only_stands() {
    let (mut world, attacker, interceptor) = t43_scene();
    world.attackers.clear();
    world.settlers[attacker] = None;
    for m in world.military.values_mut() {
        m.soldiers.retain(|&s| s != attacker);
    }
    let state = |w: &World| {
        let s = w.settlers[interceptor].as_ref().unwrap();
        match s.job {
            SettlerJob::Defend { step, .. } => (step, s.walker.is_walking()),
            ref j => panic!("{j:?}"),
        }
    };
    world.step();
    assert_eq!(state(&world), (DefendStep::Waiting, false), "only standing");
    world.step();
    assert_eq!(state(&world), (DefendStep::Back, true), "home in the next");
}

// MIL-ATK T26 (MIL-ATK-6.1a): an attacker walking to the meeting field an
// interception gave him is not in his wait job: arriving (A) he only becomes
// waiting (no step); in A + 1 the checks of MIL-ATK-4.4 pair him (his wait job
// starts); in A + 2 the draw and his step off the point. (One paired at the
// door steps on arrival, MIL-ATK T19.)
// spec: MIL-ATK-6.1a (MIL-ATK T26), MIL-ATK-4.4, MIL-ATK-3.3
#[test]
fn atk_t26_the_interceptions_attacker_steps_two_updates_after_arriving() {
    let mut world = standard(3, 4);
    attack(&mut world, 1, false);
    let record = |w: &World| w.attack_records()[0].clone();
    let attacker = record(&world).soldier;
    let field = record(&world).field.expect("a meeting field");
    assert!(record(&world).opponent.is_some(), "the interceptor linked");
    let step = |w: &World| match w.settlers[attacker].as_ref().unwrap().job {
        SettlerJob::Attack { step, .. } => step,
        ref job => panic!("{job:?}"),
    };
    let mut arrived = None;
    for _ in 0..400 {
        world.step();
        let s = world.settlers[attacker].as_ref().unwrap();
        if s.walker.at == field && !s.walker.is_walking() {
            arrived = Some(world.tick());
            break;
        }
    }
    arrived.expect("on the meeting field");
    assert_eq!(step(&world), AttackStep::Arrived, "A: only waiting");
    assert!(record(&world).offset.is_none(), "A: no step");
    world.step();
    assert_eq!(step(&world), AttackStep::Waiting, "A + 1: his wait job");
    assert!(record(&world).offset.is_none(), "A + 1: no step yet");
    world.step();
    assert!(
        record(&world).offset.is_some(),
        "A + 2: the draw and the step"
    );
}

// ---- The duel, set up by hand ----

/// An attacker of rank `ra` (home: the guard house) and a defender of rank
/// `rd` (the barracks), both waiting on `field`, paired.
fn pair_on_field(ra: usize, ha: u32, rd: usize, hd: u32) -> (World, usize, usize, Point) {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let defender = garrison(&mut world, TARGET, rd, hd);
    let field = (49, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[ra],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home: world.target_of((40, 20)).unwrap(),
            health: ha,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    // MIL-ATK-2.3: he stays on his home's list.
    world
        .military
        .get_mut(&(40, 20))
        .unwrap()
        .soldiers
        .push(attacker);
    let target = world.target_of(TARGET).unwrap();
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: Some(defender),
        hit: false,
        // MIL-ATK-6.1a: his step off the point made (none here).
        offset: Some(crate::combat::OffsetStep {
            walk: crate::movement::LatticeWalk::standing(crate::grid::field_sample(field)),
            back: false,
        }),
        paired: 0,
    });
    let s = world.settlers[defender].as_mut().unwrap();
    s.walker = Walker::new(field);
    s.job = SettlerJob::Defend {
        home: target,
        health: hd,
        step: DefendStep::Waiting,
        opponent: Some(attacker),
        intercept: false,
        defends: None,
        meeting: None,
        sent: 0,
    };
    (world, attacker, defender, field)
}

/// MIL-ATK-6.6 (MIL-ATK T31): the soldier fell: dying on his spot, or gone.
pub(crate) fn fallen(world: &World, id: usize) -> bool {
    world.settlers[id]
        .as_ref()
        .is_none_or(|s| matches!(s.job, SettlerJob::Dying { .. }))
}

fn health(world: &World, id: usize) -> Option<u32> {
    match world.settlers[id].as_ref()?.job {
        SettlerJob::Attack { health, .. } | SettlerJob::Defend { health, .. } => Some(health),
        _ => None,
    }
}

// MIL-ATK T8: rounds are 17 ticks apart, the first by the record's counter.
// spec: MIL-ATK-6.2, MIL-ATK-6.4 (MIL-ATK T8)
#[test]
fn atk_t8_rounds_every_17_ticks() {
    // Generals with 7 health cannot die within 100 ticks.
    let (mut world, ..) = pair_on_field(4, 7, 4, 7);
    let mut rounds = Vec::new();
    let mut counter = 0;
    for _ in 0..100 {
        let t = world.tick();
        world.step();
        let now = world.attack_records()[0].counter;
        if now != counter {
            rounds.push(t);
            counter = now;
        }
    }
    assert_eq!(rounds.len(), 6);
    for (i, &t) in rounds.iter().enumerate() {
        assert_eq!(t, rounds[0] + 17 * i as u64);
    }
}

// GFX-ANIM-3.8 (Q-087): in each round's fight animation the soldier who struck
// plays WorkLoop0, the other Hit when the round's hit test scored, else
// WorkLoop1, both for the fighting time.
// spec: GFX-ANIM-3.8, GFX-ANIM-3.4, MIL-ATK-6.3
#[test]
fn a_rounds_clips_go_to_the_striker_and_the_struck() {
    use crate::trace::Action;
    use crate::view::SettlerRef;
    // Generals with 7 health cannot die within 600 ticks.
    let (mut world, attacker, defender, _) = pair_on_field(4, 7, 4, 7);
    let request = |w: &World, id| w.settler_view(SettlerRef::Settler(id)).unwrap().request;
    assert_eq!(request(&world, attacker), None, "before the first round");
    let (mut hits, mut misses, mut rounds) = (0, 0, 0);
    let mut counter = 0;
    for _ in 0..600 {
        world.step();
        let record = &world.attack_records()[0];
        let (a, d) = (request(&world, attacker), request(&world, defender));
        let attacker_struck = record.counter % 2 == 1;
        let (striker, other) = if attacker_struck { (a, d) } else { (d, a) };
        assert_eq!(striker, Some(Action::WorkLoop(0)), "tick {}", world.tick());
        let expected = if record.hit {
            Action::Hit
        } else {
            Action::WorkLoop(1)
        };
        assert_eq!(other, Some(expected), "tick {}", world.tick());
        if record.counter != counter {
            counter = record.counter;
            rounds += 1;
            if record.hit {
                hits += 1;
            } else {
                misses += 1;
            }
        }
    }
    assert!(
        rounds >= 30 && hits > 0 && misses > 0,
        "{rounds} {hits} {misses}"
    );
}

// MIL-ATK-6.3: the hit of the previous round lands on the soldier who
// strikes now: the attacker with an even counter, the defender with an odd.
#[test]
fn atk_6_3_the_hit_lands_on_the_next_striker() {
    let (mut world, attacker, defender, _) = pair_on_field(2, 5, 1, 4);
    world.attackers[0].hit = true;
    world.step();
    assert_eq!(health(&world, attacker), Some(4));
    assert_eq!(health(&world, defender), Some(4));
    assert_eq!(world.attack_records()[0].counter, 1);
    let (mut world, attacker, defender, _) = pair_on_field(2, 5, 1, 4);
    world.attackers[0].hit = true;
    world.attackers[0].counter = 1;
    world.step();
    assert_eq!(health(&world, attacker), Some(5));
    assert_eq!(health(&world, defender), Some(3));
}

// MIL-ATK T11: a killing hit ends the round; the soldier dies in its next update.
// spec: MIL-ATK-6.6 (MIL-ATK T11)
#[test]
fn atk_t11_death_comes_one_tick_after_the_hit() {
    let (mut world, attacker, defender, _) = pair_on_field(0, 3, 0, 1);
    world.attackers[0].hit = true;
    world.attackers[0].counter = 1;
    world.step();
    assert_eq!(health(&world, defender), Some(0));
    assert_eq!(world.attack_records()[0].counter, 1, "no new round");
    assert!(world.settlers[defender].is_some());
    world.step();
    // MIL-ATK T31: he dies on his spot (TRN-CARRY-7.1), in no pair.
    assert!(matches!(
        world.settlers[defender].as_ref().unwrap().job,
        SettlerJob::Dying { stand: None }
    ));
    assert!(!world
        .military_at(TARGET)
        .unwrap()
        .soldiers
        .contains(&defender));
    // The survivor takes the next opponent: the private inside.
    let next = world.attack_records()[0].opponent.expect("a new opponent");
    assert_ne!(next, defender);
    assert!(health(&world, attacker).is_some());
}

// MIL-ATK T31 (MIL-ATK-6.6): a soldier killed in a duel dies as every settler
// (TRN-CARRY-7.1): from his update that sees his health at 0 (tick t) he stands
// dying where he is, an attacker on his offset sample (his field the one it
// truncates to), for the 28 ticks of the dying and one more update: present in
// t .. t + 28, gone from t + 29. Meanwhile he is in no pair and on no soldier
// list.
// spec: MIL-ATK-6.6 (T31), TRN-CARRY-7.1, MIL-ATK-6.1a
#[test]
fn atk_t31_the_dead_soldier_dies_on_his_spot() {
    use crate::view::{Activity, SettlerRef};
    let (mut world, attacker, defender, field) = pair_on_field(0, 1, 0, 3);
    // His step off the point: one lattice step south-east of it.
    let point = crate::grid::field_sample(field);
    let (columns, rows) = world.terrain.sample_size();
    let off = crate::grid::neighbour(point, crate::grid::Direction::ALL[3], columns, rows).unwrap();
    assert_ne!(off, point);
    world.attackers[0].offset = Some(crate::combat::OffsetStep {
        walk: crate::movement::LatticeWalk::standing(off),
        back: false,
    });
    // The hit lands on the attacker, who strikes in this round.
    world.attackers[0].hit = true;
    world.attackers[0].counter = 0;
    world.step();
    assert_eq!(health(&world, attacker), Some(0));
    world.step();
    let t = world.tick();
    let view = |w: &World| w.settler_view(SettlerRef::Settler(attacker));
    let v = view(&world).expect("dying, not gone");
    assert_eq!(v.activity, Activity::Dying);
    assert_eq!(v.fine.expect("on his sample").step.at, off);
    assert_eq!(v.walk.at, crate::grid::sample_field_truncating(off));
    assert!(world.attack_records().iter().all(|r| r.soldier != attacker));
    assert!(!listed(&world, (40, 20), attacker));
    let _ = defender;
    let mut last = t;
    while view(&world).is_some() {
        let v = view(&world).unwrap();
        assert_eq!(v.activity, Activity::Dying, "tick {}", world.tick());
        assert_eq!(v.fine.unwrap().step.at, off, "he does not move");
        last = world.tick();
        world.step();
        assert!(world.tick() < t + 100, "never removed");
    }
    assert_eq!(last, t + 28, "28 ticks of dying and one more update");
}

// MIL-ATK T31a (MIL-ATK-6.6, TRN-CARRY-7.1): 14 ticks into a dying (dying from
// t, in t
// + 14) the skeleton doodad the config names is put on the dying settler's
// sample (an attacker's offset sample, a defender's field point) and takes the
// next object number; none when a doodad already stands on that sample, none
// when the config names none.
// spec: MIL-ATK-6.6 (MIL-ATK T31a), TRN-CARRY-7.1 (TRN-CARRY T62),
// SIM-START-4.2
#[test]
fn atk_t31a_the_skeleton_doodad_fourteen_ticks_into_the_dying() {
    const SKULL: u32 = 77;
    let kill_attacker = |skull: Option<u32>, lying: bool| {
        let (mut world, attacker, _, field) = pair_on_field(0, 1, 0, 3);
        world.settings.skeleton_doodad = skull;
        let point = crate::grid::field_sample(field);
        let (columns, rows) = world.terrain.sample_size();
        let off =
            crate::grid::neighbour(point, crate::grid::Direction::ALL[3], columns, rows).unwrap();
        world.attackers[0].offset = Some(crate::combat::OffsetStep {
            walk: crate::movement::LatticeWalk::standing(off),
            back: false,
        });
        if lying {
            world.skeletons.insert(
                off,
                crate::Skeleton {
                    doodad: SKULL,
                    number: 1,
                    field,
                },
            );
        }
        world.attackers[0].hit = true;
        world.attackers[0].counter = 0;
        world.step();
        world.step();
        assert!(matches!(
            world.settlers[attacker].as_ref().unwrap().job,
            SettlerJob::Dying { .. }
        ));
        (world, off, field)
    };
    let (mut world, off, field) = kill_attacker(Some(SKULL), false);
    for _ in 1..14 {
        world.step();
        assert!(world.skeletons().next().is_none(), "not before t + 14");
    }
    let before = world.next_object();
    world.step();
    let laid: Vec<_> = world.skeletons().map(|(at, s)| (at, *s)).collect();
    assert_eq!(laid.len(), 1, "one skeleton at t + 14");
    assert_eq!(laid[0].0, off, "on his sample");
    assert_eq!(laid[0].1.doodad, SKULL);
    // TRN-CARRY T62: the nearest field of his sample, here the field he waited on.
    assert_eq!(laid[0].1.field, field, "the nearest field of the sample");
    assert!(laid[0].1.number >= before, "a new object number");
    // TRN-CARRY T62: a removal on the field the sample truncates to leaves it; one on
    // its own field takes it.
    let truncated = crate::grid::sample_field_truncating(off);
    assert_ne!(truncated, field);
    world.remove_doodads(truncated, crate::DOODADS_ALL);
    assert_eq!(world.skeletons().count(), 1, "kept by the truncated field");
    world.remove_doodads(field, crate::DOODADS_ALL);
    assert_eq!(world.skeletons().count(), 0, "gone with its own field");
    // A skeleton already there: none made, no number taken by it.
    let (mut world, ..) = kill_attacker(Some(SKULL), true);
    for _ in 1..=14 {
        world.step();
    }
    assert_eq!(world.skeletons().count(), 1, "the one lying there only");
    // No skeleton doodad in the config: none.
    let (mut world, ..) = kill_attacker(None, false);
    for _ in 1..=30 {
        world.step();
    }
    assert_eq!(world.skeletons().count(), 0);
}

// TRN-CARRY T69 (TRN-CARRY-7.1, a map doodad on the sample): one of the map's
// own doodads stands on the sample a settler dies on: no skeleton is laid and
// no object number is taken. One the game removed for good (GFX-OBJ-1.4a, its
// field became a road field) does not count.
// spec: TRN-CARRY-7.1 (TRN-CARRY T69), GFX-OBJ-1.4a
#[test]
fn trn_carry_t69_no_skeleton_where_a_map_doodad_stands() {
    let dies_on_a_doodad = |removed: bool| {
        let (mut world, _, defender, field) = pair_on_field(0, 3, 0, 1);
        world.settings.skeleton_doodad = Some(5);
        let sample = crate::grid::field_sample(field);
        world.set_map_doodads([crate::MapDoodad {
            sample,
            by_street: true,
        }]);
        if removed {
            world.remove_doodads(field, crate::DOODADS_BY_STREET);
        }
        world.attackers[0].hit = true;
        world.attackers[0].counter = 1;
        world.step();
        world.step();
        assert!(matches!(
            world.settlers[defender].as_ref().unwrap().job,
            SettlerJob::Dying { stand: None }
        ));
        for _ in 1..14 {
            world.step();
        }
        let before = world.next_object();
        world.step();
        (world.skeletons().count(), world.next_object() - before)
    };
    assert_eq!(dies_on_a_doodad(false), (0, 0), "none laid, no number");
    assert_eq!(
        dies_on_a_doodad(true),
        (1, 1),
        "the removed one does not count"
    );
}

// MIL-ATK T31a: the number is the counter's value at that moment, as any object
// made then (SIM-START-4.2); a defender dying on the field's point lays it
// on that point.
// spec: MIL-ATK-6.6 (MIL-ATK T31a), TRN-CARRY-7.1, SIM-START-4.2
#[test]
fn atk_t31a_the_skeleton_takes_the_counters_number() {
    let (mut world, _, defender, field) = pair_on_field(0, 3, 0, 1);
    world.settings.skeleton_doodad = Some(5);
    world.attackers[0].hit = true;
    world.attackers[0].counter = 1;
    world.step();
    world.step();
    assert!(matches!(
        world.settlers[defender].as_ref().unwrap().job,
        SettlerJob::Dying { stand: None }
    ));
    for _ in 1..14 {
        world.step();
    }
    // Nothing else makes an object in this quiet scene at that tick: the
    // skeleton takes the counter's value and raises it by one.
    let before = world.next_object();
    world.step();
    let (at, s) = world.skeletons().next().expect("laid");
    assert_eq!(at, crate::grid::field_sample(field));
    assert_eq!(s.number, before);
    assert_eq!(world.next_object(), before + 1);
}

// GFX-OBJ-1.4a: a skeleton goes for good when its field becomes a road,
// flag or building field (its type deletes by street, as every doodad type
// the scripts leave so).
// spec: GFX-OBJ-1.4a, TRN-CARRY-7.1
#[test]
fn a_skeleton_goes_with_a_road_on_its_field() {
    let (mut world, ..) = pair_on_field(0, 3, 0, 3);
    world.skeletons.insert(
        (10, 10),
        crate::Skeleton {
            doodad: 5,
            number: 1,
            field: (2, 2),
        },
    );
    world.remove_doodads((3, 2), crate::DOODADS_BY_STREET);
    assert_eq!(world.skeletons().count(), 1);
    world.remove_doodads((2, 2), crate::DOODADS_BY_STREET);
    assert_eq!(world.skeletons().count(), 0);
}

// GFX-OBJ T51 (1.4a (iii)): a deposit made on exactly a skeleton's own sample
// removes it (a later death there lays a new one); a deposit of the same field
// on another sample leaves it.
// spec: GFX-OBJ-1.4a (GFX-OBJ T51)
#[test]
fn gfx_obj_t51_a_deposit_on_the_skeletons_sample_removes_it() {
    let (mut world, ..) = pair_on_field(0, 3, 0, 3);
    let field = (30, 10);
    let sample = crate::grid::field_sample(field);
    world.skeletons.insert(
        sample,
        crate::Skeleton {
            doodad: 5,
            number: 1,
            field,
        },
    );
    let deposit = |position| crate::Deposit {
        kind: 1,
        position,
        state: crate::DepositState::Sapling,
        reserved_by: None,
        life_left: None,
    };
    world.add_deposit(field, deposit((sample.0 + 1, sample.1)));
    assert_eq!(world.skeletons().count(), 1, "beside it");
    world.add_deposit(field, deposit(sample));
    assert_eq!(world.skeletons().count(), 0, "on it");
}

// MIL-ATK T32 (MIL-ATK-6.6): the target's defender whose attacker dies in tick
// t (the dead one's update) notices it in his first update after the dead one's
// and starts home in his update after that: t + 1 when he comes after the dead
// one in the settlers' order, t + 2 when before. His way home is the walk home
// of 4.4: a free walk to his building's flag, on its point in one update, and
// in that update the step into the building.
// spec: MIL-ATK-6.6 (MIL-ATK T32), MIL-ATK-4.4
#[test]
fn atk_t32_the_survivor_acts_two_updates_after_the_death_counted_from_his_own() {
    let run = |attacker_first: bool| {
        let (mut world, attacker, defender, _) = pair_on_field(0, 1, 0, 3);
        // ECO-REQ-0.2: the soldiers' list in number order.
        world.settlers[defender].as_mut().unwrap().number = 100;
        world.settlers[attacker].as_mut().unwrap().number = if attacker_first { 50 } else { 150 };
        world.attackers[0].hit = true;
        world.attackers[0].counter = 0;
        world.step();
        world.step();
        assert!(matches!(
            world.settlers[attacker].as_ref().unwrap().job,
            SettlerJob::Dying { .. }
        ));
        let t = world.tick();
        let walking_home = |w: &World| {
            matches!(
                w.settlers[defender].as_ref().unwrap().job,
                SettlerJob::Defend {
                    step: DefendStep::Back,
                    ..
                }
            )
        };
        assert!(!walking_home(&world));
        while !walking_home(&world) {
            world.step();
            assert!(world.tick() < t + 10);
        }
        let waited = world.tick() - t;
        (world, defender, waited)
    };
    // The defender after the dead attacker (a higher number): t + 1.
    let (_, _, after) = run(true);
    assert_eq!(after, 1, "after the dead one: t + 1");
    // Before him: t + 2.
    let (mut world, defender, before) = run(false);
    assert_eq!(before, 2, "before the dead one: t + 2");
    // Home through his flag: the walk ends on the flag, the step into the
    // building starts in that update.
    let flag = world.flag_of(TARGET);
    let s = world.settlers[defender].as_ref().unwrap();
    assert_eq!(s.walker.path.back(), Some(&flag), "a free walk to his flag");
    let mut on_flag = None;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[defender].as_ref().unwrap();
        if on_flag.is_none() && s.walker.at == flag {
            on_flag = Some(world.tick());
            assert_eq!(
                s.walker.path.iter().copied().collect::<Vec<_>>(),
                vec![TARGET],
                "the step in ordered at once"
            );
            assert!(
                s.walker.next.is_none(),
                "at progress 0, moving from the next tick"
            );
        }
        if !matches!(s.job, SettlerJob::Defend { .. }) {
            assert_eq!(s.walker.at, TARGET, "home");
            break;
        }
    }
    assert!(on_flag.is_some(), "he passed his flag");
}

// MIL-ATK T34 (MIL-ATK-5.3): the target's own soldier paired with an attacker
// stays idle inside (with his opponent, no candidate any more) until, in one of
// his updates, his attacker stands on the target's flag field or has arrived
// (the end of his offset step, 6.1a); he turns to wait-for-leave in that update
// and leaves in his next (under the cooldown, through his flag). (a) Paired by
// an attacker waiting on his field: held through the attacker's step,
// wait-for-leave in his first update after it ended. (b) Paired by an attacker
// at the door: at once.
// spec: MIL-ATK-5.3 (MIL-ATK T34), MIL-ATK-6.1a, MIL-ATK-4.1
#[test]
#[expect(clippy::too_many_lines)]
fn atk_t34_the_targets_defender_is_held_until_his_attacker_is_there() {
    let job = |w: &World, id: usize| w.settlers[id].as_ref().unwrap().job.clone();
    let left = |w: &World, id: usize| {
        let s = w.settlers[id].as_ref().unwrap();
        s.walker.at != TARGET || s.walker.is_walking()
    };
    // (a) The attacker waits unpaired on his field (49, 20), on its point.
    for attacker_first in [true, false] {
        let (mut world, attacker, defender, _) = pair_on_field(0, 3, 0, 3);
        // Undo the hand-made pairing: the defender inside, idle.
        world.attackers[0].opponent = None;
        world.attackers[0].offset = None;
        let home = world.target_of(TARGET).unwrap();
        {
            let s = world.settlers[defender].as_mut().unwrap();
            s.walker = Walker::new(TARGET);
            s.job = SettlerJob::Garrison {
                target: home,
                health: 3,
                heal: 0,
            };
        }
        // The barracks' other soldier leaves: he is the one to be paired.
        let other = world.military_at(TARGET).unwrap().soldiers[0];
        assert_ne!(other, defender);
        world
            .military
            .get_mut(&TARGET)
            .unwrap()
            .soldiers
            .retain(|&s| s != other);
        world.settlers[other] = None;
        world.settlers[defender].as_mut().unwrap().number = 100;
        world.settlers[attacker].as_mut().unwrap().number = if attacker_first { 50 } else { 150 };
        let mut paired = None;
        let mut step_ended = None;
        let mut turned = None;
        for _ in 0..200 {
            world.step();
            let t = world.tick();
            let record = world.attack_records()[0].clone();
            if paired.is_none() && record.opponent.is_some() {
                paired = Some(t);
            }
            if step_ended.is_none()
                && record
                    .offset
                    .is_some_and(|o| o.walk.is_done(&world.terrain) && !o.back)
                && record.opponent.is_some()
            {
                step_ended = Some(t);
            }
            match job(&world, defender) {
                SettlerJob::Defend {
                    step: DefendStep::Leaving,
                    ..
                } if turned.is_none() => {
                    turned = Some(t);
                    assert!(!left(&world, defender));
                }
                SettlerJob::Defend { .. } if turned.is_none() => {
                    assert!(!left(&world, defender), "held inside, tick {t}");
                    assert!(paired.is_some());
                }
                _ => {}
            }
            if left(&world, defender) {
                let (turned, step_ended) = (turned.unwrap(), step_ended.unwrap());
                // His first update after the step ended: the same tick when
                // he comes after the attacker, the next when before.
                let expect = if attacker_first {
                    step_ended
                } else {
                    step_ended + 1
                };
                assert_eq!(
                    turned, expect,
                    "wait-for-leave (attacker first: {attacker_first})"
                );
                assert_eq!(t, turned + 1, "the leave in his next update");
                assert!(paired.unwrap() + 2 < step_ended, "the step took its ticks");
                break;
            }
        }
        assert!(turned.is_some(), "he turned to wait-for-leave");
    }
    // (b) An attacker reaching the door (the target's flag) pairs there;
    // the defender, updated after him, turns in that same tick.
    let (mut world, attacker, defender, _) = pair_on_field(0, 3, 0, 3);
    world.attackers[0].opponent = None;
    world.attackers[0].offset = None;
    world.attackers[0].field = None;
    let home = world.target_of(TARGET).unwrap();
    let guard = world.target_of((40, 20)).unwrap();
    {
        let s = world.settlers[defender].as_mut().unwrap();
        s.walker = Walker::new(TARGET);
        s.number = 100;
        s.job = SettlerJob::Garrison {
            target: home,
            health: 3,
            heal: 0,
        };
    }
    let other = world.military_at(TARGET).unwrap().soldiers[0];
    world
        .military
        .get_mut(&TARGET)
        .unwrap()
        .soldiers
        .retain(|&s| s != other);
    world.settlers[other] = None;
    let door = world.flag_of(TARGET);
    {
        let s = world.settlers[attacker].as_mut().unwrap();
        s.number = 50;
        s.walker = Walker::new(door);
        s.job = SettlerJob::Attack {
            home: guard,
            health: 3,
            step: AttackStep::Walking,
        };
    }
    world.step();
    assert!(
        world.attack_records()[0].opponent.is_some(),
        "paired at the door"
    );
    assert!(matches!(
        job(&world, defender),
        SettlerJob::Defend {
            step: DefendStep::Leaving,
            ..
        }
    ));
    world.step();
    assert!(left(&world, defender), "out in the next update");
}

// MIL-ATK T33, T33a (MIL-ATK-4.4): a soldier walking home ends the walk with
// the step into the building in one update U; at a building that is no
// warehouse his return ends in his next update, and only then is he idle (a
// candidate). At a castle (a warehouse, its soldiers on its door field) the
// walk on to the door field is ordered in U itself (no standing tick), and he
// is idle in the update it ends.
// spec: MIL-ATK-4.4 (MIL-ATK T33, T33a), MIL-SOL-6.5
#[test]
fn atk_t33_home_one_update_after_the_step_in_but_not_at_a_castle() {
    let walking_in = |world: &mut World, at: Point| {
        let target = world.target_of(at).unwrap();
        let owner = world.building_at(at).unwrap().owner;
        let flag = world.flag_of(at);
        let mut walker = Walker::new(flag);
        walker.walk([at]);
        let id = world.add_settler(Settler {
            number: 1,
            player: owner,
            profession: RANK[0],
            list: crate::SettlerList::Soldiers,
            walker,
            job: SettlerJob::Defend {
                home: target,
                health: 3,
                step: DefendStep::Back,
                opponent: None,
                intercept: false,
                defends: None,
                meeting: None,
                sent: 0,
            },
            timer: 0,
            carrying: None,
        });
        world.military.get_mut(&at).unwrap().soldiers.push(id);
        id
    };
    let idle = |world: &World, id: usize| {
        matches!(
            world.settlers[id].as_ref().unwrap().job,
            SettlerJob::Garrison { .. }
        )
    };
    // A barracks: one update standing in it, then idle.
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    // An enemy near: the barracks wants all its soldiers (MIL-SOL-4.4).
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let id = walking_in(&mut world, TARGET);
    let mut stepped_in = None;
    for _ in 0..100 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if stepped_in.is_none() && s.walker.at == TARGET && !s.walker.is_walking() {
            stepped_in = Some(world.tick());
            assert!(
                !idle(&world, id),
                "still returning in the update the step ends"
            );
        } else if let Some(u) = stepped_in {
            assert!(idle(&world, id), "idle in the next update");
            assert_eq!(world.tick(), u + 1);
            break;
        }
    }
    assert!(stepped_in.is_some());
    // The castle (P1's headquarters): on to its door field at once, idle in
    // the update that walk ends.
    let hq = (85, 20);
    // ECO-CAT-2.4: the castle's door north-west (direction 4).
    let kind = world.building_at(hq).unwrap().building_type;
    world.building_types.get_mut(&kind).unwrap().doors = [Some(4); 3];
    let door = world.door_field(hq);
    assert_ne!(door, hq);
    let id = walking_in(&mut world, hq);
    let mut on_castle = None;
    for _ in 0..100 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if on_castle.is_none() && s.walker.at == hq && s.walker.next.is_none() {
            on_castle = Some(world.tick());
            assert_eq!(
                s.walker.path.iter().copied().collect::<Vec<_>>(),
                vec![door],
                "the walk on to the door field in the same update"
            );
            assert!(!idle(&world, id));
        }
        if s.walker.at == door && !s.walker.is_walking() {
            assert!(idle(&world, id), "idle in the update the walk ends");
            break;
        }
        assert!(!idle(&world, id), "not idle before the door field");
    }
    assert!(on_castle.is_some());
}

// MIL-ATK T35 (MIL-ATK-5.1): a reinforcement walking in from a warehouse ends
// his step onto the building's field in update U, standing there still walking
// in: no candidate of 5.1 in U; he is one from his next update (so an attacker
// updated before him pairs with him in U + 2).
// spec: MIL-ATK-5.1 (MIL-ATK T35), MIL-ATK-5.2
#[test]
fn atk_t35_a_reinforcement_is_a_candidate_one_update_after_his_step_in() {
    let mut world = scene();
    // A private inside, and an enemy near (the barracks keeps its soldiers).
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let private = world.military_at(TARGET).unwrap().soldiers[0];
    let target = world.target_of(TARGET).unwrap();
    let mut walker = Walker::new(world.flag_of(TARGET));
    walker.walk([TARGET]);
    // A general walking in: "prefer strong" picks him once he is a candidate.
    let id = world.add_settler(Settler {
        number: 1,
        player: P1,
        profession: RANK[4],
        list: crate::SettlerList::Soldiers,
        walker,
        job: SettlerJob::ToMilitary {
            target,
            health: 7,
            returning: false,
        },
        timer: 0,
        carrying: None,
    });
    world.military.get_mut(&TARGET).unwrap().soldiers.push(id);
    let mut step_ended = None;
    for _ in 0..100 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        let chosen = world.pick_defender(TARGET, true);
        if step_ended.is_none() && s.walker.at == TARGET && !s.walker.is_walking() {
            step_ended = Some(world.tick());
            assert_eq!(
                chosen,
                Some(private),
                "not a candidate in the update his step ends"
            );
        } else if let Some(u) = step_ended {
            assert_eq!(chosen, Some(id), "a candidate from his next update");
            assert_eq!(world.tick(), u + 1);
            return;
        } else {
            assert_eq!(chosen, Some(private), "walking in");
        }
    }
    panic!("he never stepped in");
}

// MIL-ATK T9, T10: hit chances.
// spec: MIL-ATK-6.5 (MIL-ATK T9, T10)
#[test]
fn atk_t9_t10_hit_chances() {
    let duel_hit_outcomes = |s, o| {
        (0..49)
            .filter(|n| crate::military::duel_hit(s, o, n / 7, n % 7))
            .count() as u32
    };
    assert_eq!(duel_hit_outcomes(4, 0), 24);
    assert_eq!(duel_hit_outcomes(0, 4), 6);
    let table: [[u32; 5]; 5] = [
        [12, 12, 12, 9, 6],
        [12, 12, 12, 9, 6],
        [16, 16, 16, 12, 8],
        [20, 20, 20, 20, 15],
        [24, 24, 24, 24, 18],
    ];
    for (s, row) in table.iter().enumerate() {
        for (o, &n) in row.iter().enumerate() {
            assert_eq!(duel_hit_outcomes(s, o), n, "{s} against {o}");
        }
    }
}

// The hit test of a round draws r1 then r2, each mod 7.
// spec: MIL-ATK-6.3
#[test]
fn atk_6_3_a_round_draws_two_numbers() {
    let (mut world, ..) = pair_on_field(0, 3, 0, 3);
    let mut rng = world.rng.clone();
    let r1 = rng.draw() % 7;
    let r2 = rng.draw() % 7;
    world.step();
    assert_eq!(world.attack_records()[0].hit, r1 <= 2 && r2 > 2);
}

// The game's own round (not a copy of its formula) at every pair of ranks,
// in both strike orders: over all 49 pairs (r1, r2) the round's two draws
// can give, it scores exactly the hits of MIL-SOL-1.3 (r1 <= a, r2 > b), so
// MIL-ATK T9/T10's table of hit chances holds for the round the game runs.
// spec: MIL-ATK-6.3, MIL-ATK-6.5 (T9, T10), MIL-SOL-1.3
#[test]
fn atk_6_3_the_round_hits_by_rank_at_every_pair() {
    // MIL-ATK-6.5: hits of 49 by striker (row) and other (column).
    let table: [[u32; 5]; 5] = [
        [12, 12, 12, 9, 6],
        [12, 12, 12, 9, 6],
        [16, 16, 16, 12, 8],
        [20, 20, 20, 20, 15],
        [24, 24, 24, 24, 18],
    ];
    for ra in 0..5 {
        for rd in 0..5 {
            // counter 0: the attacker strikes; 1: the defender.
            for counter in 0..2u32 {
                let (base, ..) = pair_on_field(ra, 3, rd, 3);
                let (striker, other) = if counter == 0 { (ra, rd) } else { (rd, ra) };
                let a = (striker as u32 + 1).max(2);
                let b = (other as i32 + 1 - (a / 2) as i32).max(2) as u32;
                let mut seen = [[None; 7]; 7];
                // Every position of one generator's stream in turn.
                let mut stream = base.rng.clone();
                let mut tries = 0;
                while seen.iter().flatten().any(Option::is_none) {
                    tries += 1;
                    assert!(tries < 5000, "the draws never gave every pair");
                    let mut world = base.clone();
                    world.rng = stream.clone();
                    stream.draw();
                    world.attackers[0].counter = counter;
                    let mut rng = world.rng.clone();
                    let r1 = (rng.draw() % 7) as usize;
                    let r2 = (rng.draw() % 7) as usize;
                    if seen[r1][r2].is_some() {
                        continue;
                    }
                    world.step();
                    let record = &world.attack_records()[0];
                    assert_eq!(record.counter, counter + 1, "one round in the tick");
                    let hit = record.hit;
                    assert_eq!(
                        hit,
                        r1 as u32 <= a && r2 as u32 > b,
                        "striker rank {striker} against {other}, r1 {r1}, r2 {r2}"
                    );
                    seen[r1][r2] = Some(hit);
                }
                let hits = seen.iter().flatten().filter(|h| **h == Some(true)).count();
                assert_eq!(
                    hits as u32, table[striker][other],
                    "striker rank {striker} against {other}"
                );
            }
        }
    }
}

// ---- The whole way ----

fn walkers_out(world: &World) -> usize {
    world
        .settlers()
        .filter(|(_, s)| matches!(s.job, SettlerJob::Attack { .. } | SettlerJob::Defend { .. }))
        .count()
}

// MIL-ATK-4, 5, 6: attacker and defender meet and fight to the end; the
// target's owner is told.
// spec: MIL-ATK-4, MIL-ATK-5, MIL-ATK-6, MIL-CON-6
#[test]
fn atk_full_duel_with_message() {
    let mut world = standard(2, 2);
    attack(&mut world, 1, false);
    let mut fought = false;
    for _ in 0..4000 {
        world.step();
        fought |= world.attack_records().iter().any(|r| r.counter > 0);
        if fought && walkers_out(&world) < 2 {
            break;
        }
    }
    assert!(fought, "a duel was fought");
    let alerts: Vec<_> = world
        .messages()
        .iter()
        .filter(|m| m.text == UNDER_ATTACK)
        .collect();
    assert!(!alerts.is_empty());
    assert!(alerts.iter().all(|m| m.player == P1 && m.at == TARGET));
}

// MIL-ATK-6.1, UI-GAME T36a: the attack message's timer is in timer units
// (1/60 a tick): an event while the newest message within one field has at
// least 540 of its 600 units (at most 3600 ticks old) resets it to 600;
// later a second message is added and the first left as it is.
#[test]
fn under_attack_refresh_in_timer_units() {
    let alerts = |w: &World| -> Vec<(u64, u64)> {
        w.messages()
            .iter()
            .filter(|m| m.text == UNDER_ATTACK)
            .map(|m| (m.tick, m.until))
            .collect()
    };
    let mut world = standard(2, 2);
    let target = world.target_of(TARGET).unwrap();
    for (tick, until) in [(0, 36_000), (3000, 39_000), (6500, 42_500), (6700, 42_700)] {
        world.tick = tick;
        world.under_attack(target);
        assert_eq!(alerts(&world), [(0, until)], "tick {tick}");
    }
    let mut world = standard(2, 2);
    let target = world.target_of(TARGET).unwrap();
    world.tick = 0;
    world.under_attack(target);
    // At exactly 3600 ticks the timer is 540: still refreshed.
    world.tick = 3600;
    world.under_attack(target);
    assert_eq!(alerts(&world), [(0, 39_600)]);
    let mut world = standard(2, 2);
    let target = world.target_of(TARGET).unwrap();
    world.tick = 0;
    world.under_attack(target);
    world.tick = 3601;
    world.under_attack(target);
    assert_eq!(alerts(&world), [(0, 36_000), (3601, 39_601)]);
    // Only the newest is looked at: the next event within its window
    // refreshes M2, never M1.
    world.tick = 4000;
    world.under_attack(target);
    assert_eq!(alerts(&world), [(0, 36_000), (3601, 40_000)]);
}

// MIL-ATK-5.2: the defender that comes out: the strongest with "prefer
// strong soldiers", the weakest otherwise.
#[test]
fn atk_5_2_defender_choice() {
    for (strong, expected) in [(true, 3), (false, 1)] {
        let mut world = scene();
        fill(
            &mut world,
            P1,
            TOWER,
            TARGET,
            &[(1, 4), (3, 6), (1, 2), (3, 3)],
        );
        fill(&mut world, P0, GUARD, (40, 20), &privates(3));
        world.submit(Command::MilitaryDefenseType { player: P1, strong });
        world.submit(Command::MilitaryDefenders {
            player: P1,
            thousandths: 0,
        });
        world.step();
        // One attacker reaches the door (found by running until it waits).
        attack(&mut world, 1, false);
        for _ in 0..600 {
            world.step();
            if world.attack_records()[0].opponent.is_some() {
                break;
            }
        }
        let opponent = world.attack_records()[0].opponent.expect("a defender");
        let s = world.settlers[opponent].as_ref().unwrap();
        let rank = world.soldier_rank(s.profession).unwrap();
        assert_eq!(rank, expected, "strong: {strong}");
        // On equal rank the healthier one.
        let SettlerJob::Defend { health, .. } = s.job else {
            panic!()
        };
        assert_eq!(health, if strong { 6 } else { 4 });
    }
}

// MIL-ATK-4.3: a waiting field is no road field and no flag field.
#[test]
fn atk_4_3_free_field_avoids_flags_and_roads() {
    let mut world = standard(2, 1);
    let flag = world.flag_of(TARGET);
    let start = flag;
    let field = world.free_field(start, None);
    assert_ne!(field, Some(flag));
    // And not a field another waits on.
    let taken = field.unwrap();
    let target = world.target_of(TARGET).unwrap();
    world.attackers.push(crate::AttackRecord {
        soldier: 0,
        target,
        counter: 0,
        field: Some(taken),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    assert_ne!(world.free_field(start, None), Some(taken));
}

// MIL-SOL-6.3: a headquarters with attackers and no soldier present brings
// one soldier of each rank out of the stock, general first, each only while
// the door is free (6.2, MIL-SOL T20): in one tick only the general.
// spec: MIL-SOL-6.3, MIL-SOL-6.2 (MIL T20)
#[test]
fn atk_5_4_headquarters_brings_defenders_from_stock() {
    let mut world = scene();
    fill(&mut world, P0, GUARD, (76, 20), &privates(3));
    let hq = (85, 20);
    world.military.get_mut(&hq).unwrap().castle = [0; 5];
    for g in &RANK {
        world.warehouses.get_mut(&hq).unwrap().add(*g, 2);
    }
    // The HQ's soldiers all went back to stock; none is present, and the
    // door's wait from the start is over.
    run(&mut world, 3);
    assert_eq!(world.present_soldiers(hq), 0);
    while world.warehouses[&hq].cooldown > 0 {
        run(&mut world, 1);
    }
    world.submit(Command::Attack {
        player: P0,
        target: hq,
        count: 1,
        strong_first: false,
    });
    run(&mut world, 3);
    assert_eq!(world.last_results().len(), 0);
    assert!(
        !world.attack_records().is_empty(),
        "the order was given: {:?}",
        world.attack_available(P0, hq)
    );
    let ranks: Vec<usize> = world.present_ranks(hq).iter().map(|&(_, r)| r).collect();
    assert_eq!(ranks, [4]);
}

// Fights, conquest and the catapult are deterministic: the same seed and
// commands give the same state, tick by tick.
// spec: none (determinism of fights, conquest and catapults: same seed, same state)
#[test]
fn atk_runs_are_deterministic() {
    let run = |seed: u64| {
        let mut world = scene();
        world.rng = crate::Rng::new(seed as u32);
        fill(&mut world, P1, TOWER, TARGET, &privates(4));
        fill(&mut world, P1, GUARD, (60, 20), &privates(3));
        fill(&mut world, P0, FORTRESS, (40, 20), &privates(9));
        fill(&mut world, P0, GUARD, (44, 24), &privates(3));
        let mut hashes = Vec::new();
        let mut fought = false;
        for t in 0..6000 {
            if t == 10 || t == 1500 {
                world.submit(Command::Attack {
                    player: P0,
                    target: TARGET,
                    count: 20,
                    strong_first: t == 1500,
                });
            }
            world.step();
            fought |= world.attack_records().iter().any(|r| r.counter > 0);
            if t % 250 == 0 {
                hashes.push(world.state_hash());
            }
        }
        (hashes, world, fought)
    };
    let (a, wa, fought) = run(11);
    let (b, wb, _) = run(11);
    assert_eq!(a, b);
    assert_eq!(wa, wb);
    let (c, ..) = run(12);
    assert_ne!(a, c);
    assert!(fought, "duels were fought");
}

// FMT-SAV-3.7a (T17's restore, on our rules): a save's fights go on where
// they stood. A duel (the save's second list) between attacker 501 of the
// guard house and defender 601 of the target, round counter 3 with a hit
// pending, and attacker 502 waiting at his field without an opponent (state
// 20, counter 9): both attackers leave their home's soldiers, the defender
// stays among the target's; the pair stands on the record's field and
// fights its next round there at once: counter 3 is odd, so the defender
// strikes and the pending hit costs him his point first (MIL-ATK-6.3 step 1).
// spec: FMT-SAV-3.7a (T17), MIL-ATK-6.2, MIL-ATK-6.3, MIL-ATK-2.3
#[test]
#[expect(clippy::too_many_lines)]
fn a_saves_fights_go_on_where_they_stood() {
    let mut world = standard(2, 2);
    let home = (40, 20);
    let number = |world: &mut World, at: Point, i: usize, n: u32| {
        let id = world.military[&at].soldiers[i];
        world.settlers[id].as_mut().unwrap().number = n;
        id
    };
    let a = number(&mut world, home, 0, 501);
    let b = number(&mut world, home, 1, 502);
    let d = number(&mut world, TARGET, 0, 601);
    // The defender at 2 of 3.
    if let SettlerJob::Garrison { health, .. } = &mut world.settlers[d].as_mut().unwrap().job {
        *health = 2;
    }
    let (duel, waiting) = ((47, 20), (46, 22));
    // MIL-ATK-6.1a, FMT-SAV-3.7a: the duel's attacker one lattice step west
    // of the duel field's point.
    let duel_sample_off = {
        let (x, y) = crate::grid::field_sample(duel);
        (x - 1, y)
    };
    let fights = [
        crate::RestoredFight {
            attacker: 501,
            attacker_home: home,
            attacker_at: (46, 20),
            attacker_sample: Some(duel_sample_off),
            attacker_state: 18,
            target: TARGET,
            counter: 3,
            field: Some(duel),
            hit: true,
            fighting: true,
            opponent: Some(crate::RestoredOpponent {
                number: 601,
                home: TARGET,
                at: (48, 20),
                intercept: false,
            }),
        },
        crate::RestoredFight {
            attacker: 502,
            attacker_home: home,
            attacker_at: waiting,
            attacker_sample: Some(crate::grid::field_sample(waiting)),
            attacker_state: 20,
            target: TARGET,
            counter: 9,
            field: Some(waiting),
            hit: false,
            fighting: false,
            opponent: None,
        },
        // A soldier the save names but the building does not hold.
        crate::RestoredFight {
            attacker: 777,
            attacker_home: home,
            attacker_at: waiting,
            attacker_sample: None,
            attacker_state: 20,
            target: TARGET,
            counter: 0,
            field: Some(waiting),
            hit: false,
            fighting: false,
            opponent: None,
        },
    ];
    let mut report = crate::RestoreReport::default();
    world.restore_fights(&fights, &mut report);
    assert_eq!((report.fights, report.fights_skipped), (2, 1));
    let records: Vec<_> = world
        .attack_records()
        .iter()
        .map(|r| {
            (
                r.soldier,
                r.target.at,
                r.counter,
                r.field,
                r.opponent,
                r.hit,
            )
        })
        .collect();
    assert_eq!(
        records,
        [
            (a, TARGET, 3, Some(duel), Some(d), true),
            (b, TARGET, 9, Some(waiting), None, false),
        ]
    );
    // MIL-ATK-2.3: the attackers stay on their home's list.
    assert!(world.military[&home].soldiers.contains(&a));
    assert!(world.military[&home].soldiers.contains(&b));
    assert!(world.military[&TARGET].soldiers.contains(&d));
    let job = |world: &World, id: usize| {
        let s = world.settlers[id].as_ref().unwrap();
        (s.job.clone(), s.walker.at)
    };
    assert!(matches!(
        job(&world, a),
        (
            SettlerJob::Attack {
                step: AttackStep::Waiting,
                health: 3,
                ..
            },
            at
        ) if at == duel
    ));
    assert!(matches!(
        job(&world, d),
        (
            SettlerJob::Defend {
                step: DefendStep::Waiting,
                opponent: Some(o),
                intercept: false,
                health: 2,
                ..
            },
            at
        ) if at == duel && o == a
    ));
    assert!(matches!(
        job(&world, b),
        (
            SettlerJob::Attack {
                step: AttackStep::Waiting,
                ..
            },
            at
        ) if at == waiting
    ));
    assert_eq!(world.duels().len(), 1);
    // MIL-ATK-6.1a: the duel's attacker on his saved sample, his step made
    // for this opponent; the waiting one on his field's point, no step yet.
    let offsets: Vec<_> = world.attack_records().iter().map(|r| r.offset).collect();
    let made = offsets[0].expect("a step made");
    assert_eq!(made.walk.to, duel_sample_off);
    assert!(!made.back);
    assert_eq!(offsets[1], None);
    let fine = world
        .fine_position(world.settlers[a].as_ref().unwrap())
        .expect("off the point");
    assert_eq!((fine.at, fine.next), (duel_sample_off, None));
    world.step();
    let r = &world.attack_records()[0];
    assert_eq!((r.soldier, r.counter), (a, 4));
    assert!(matches!(
        job(&world, d).0,
        SettlerJob::Defend { health: 1, .. }
    ));
}

// FMT-SAV-3.7a: fights of a save that are not being fought yet. Attacker 502,
// listed second, walks on to his new waiting field (state 18, no opponent)
// from where he stands; the save names him by his number, not his place in the
// list. Attacker 501 and defender 601 are paired but not fighting: each stands
// on his own field and walks to the attacker's waiting field, the attacker in
// his walk and the defender out of his building.
// spec: FMT-SAV-3.7a, MIL-ATK-4.3, MIL-ATK-5.3
#[test]
fn a_saves_unfought_fights_walk_on_to_their_fields() {
    let mut world = standard(3, 2);
    let home = (40, 20);
    let number = |world: &mut World, at: Point, i: usize, n: u32| {
        let id = world.military[&at].soldiers[i];
        world.settlers[id].as_mut().unwrap().number = n;
        id
    };
    let a = number(&mut world, home, 0, 501);
    let b = number(&mut world, home, 1, 502);
    let d = number(&mut world, TARGET, 0, 601);
    let (walks_from, walks_to) = ((45, 22), (46, 22));
    let (a_at, field, d_at) = ((44, 20), (47, 20), (49, 20));
    let fights = [
        crate::RestoredFight {
            attacker: 502,
            attacker_home: home,
            attacker_at: walks_from,
            attacker_sample: Some(crate::grid::field_sample(walks_from)),
            attacker_state: 18,
            target: TARGET,
            counter: 0,
            field: Some(walks_to),
            hit: false,
            fighting: false,
            opponent: None,
        },
        crate::RestoredFight {
            attacker: 501,
            attacker_home: home,
            attacker_at: a_at,
            attacker_sample: Some(crate::grid::field_sample(a_at)),
            attacker_state: 18,
            target: TARGET,
            counter: 0,
            field: Some(field),
            hit: false,
            fighting: false,
            opponent: Some(crate::RestoredOpponent {
                number: 601,
                home: TARGET,
                at: d_at,
                intercept: false,
            }),
        },
    ];
    let mut report = crate::RestoreReport::default();
    world.restore_fights(&fights, &mut report);
    assert_eq!((report.fights, report.fights_skipped), (2, 0));
    let soldiers: Vec<_> = world.attack_records().iter().map(|r| r.soldier).collect();
    assert_eq!(soldiers, [b, a]);
    let state = |id: usize| {
        let s = world.settlers[id].as_ref().unwrap();
        (
            s.job.clone(),
            s.walker.at,
            s.walker.is_walking(),
            s.walker.destination(),
        )
    };
    let (job, at, walking, to) = state(b);
    assert!(
        matches!(
            job,
            SettlerJob::Attack {
                step: AttackStep::Walking,
                ..
            }
        ),
        "{job:?}"
    );
    assert_eq!((at, walking, to), (walks_from, true, walks_to));
    let (job, at, walking, to) = state(a);
    assert!(
        matches!(
            job,
            SettlerJob::Attack {
                step: AttackStep::Walking,
                ..
            }
        ),
        "{job:?}"
    );
    assert_eq!((at, walking, to), (a_at, true, field));
    let (job, at, walking, to) = state(d);
    assert!(
        matches!(job, SettlerJob::Defend { step: DefendStep::Out, opponent: Some(o), .. } if o == a),
        "{job:?}"
    );
    assert_eq!((at, walking, to), (d_at, true, field));
    assert!(world.duels().is_empty());
    // The third soldier of the guard house stays inside.
    let c = world.military[&home].soldiers[2];
    assert!(matches!(
        world.settlers[c].as_ref().unwrap().job,
        SettlerJob::Garrison { .. }
    ));
}

// MIL-ATK T19 (MIL-ATK-6.1a): attacker A paired and on his waiting field W, the
// defender on W's point: A takes the next draw r and walks one lattice step
// from W's point in lattice direction r mod 6, 12 ticks on level ground; the
// defender makes no step and no draw; the first round comes when A's step has
// ended.
// spec: MIL-ATK-6.1a (T19), MIL-ATK-6.1, TRN-FREE-5.3, TRN-FREE-5.4
#[test]
fn atk_t19_the_attacker_steps_off_the_point_and_arrives_after_it() {
    let (mut world, attacker, defender, field) = pair_on_field(4, 7, 4, 7);
    world.attackers[0].offset = None;
    let sample = crate::grid::field_sample(field);
    let mut rng = world.rng().clone();
    let d = (rng.draw() % 6) as usize;
    let (columns, rows) = world.terrain.sample_size();
    let off = crate::grid::neighbour(sample, crate::grid::Direction::ALL[d], columns, rows)
        .expect("on the map");
    let draws = world.rng().draws();
    let start = world.tick();
    let mut first_round = None;
    let mut arrived = None;
    for _ in 0..40 {
        world.step();
        let r = &world.attack_records()[0];
        let o = r.offset.expect("a step");
        assert_eq!((o.walk.from, o.walk.to), (sample, off));
        if arrived.is_none() && o.walk.is_done(&world.terrain) {
            arrived = Some(world.tick());
        }
        if first_round.is_none() && r.counter > 0 {
            first_round = Some(world.tick());
            // Only his draw before the round's two.
            assert_eq!(world.rng().draws(), draws + 3);
        }
    }
    let (arrived, first_round) = (arrived.unwrap(), first_round.unwrap());
    // Ordered in the first tick (start + 1), 12 ticks on level ground.
    assert_eq!(arrived - (start + 1), 12, "12 ticks on level ground");
    assert_eq!(first_round, arrived, "the round in the tick he arrives");
    let fine = world
        .fine_position(world.settlers[attacker].as_ref().unwrap())
        .expect("off the point");
    assert_eq!(fine.at, off);
    // The defender stands on the point.
    let def = world.settlers[defender].as_ref().unwrap();
    assert_eq!(def.walker.at, field);
    assert!(world.fine_position(def).is_none());
}

// MIL-ATK T21 (MIL-ATK-6.1a): attacker A waits on his field W unpaired: on W's
// point, no draw; paired with defender D at tick t, one draw and the step at t
// + 1; after D's death A walks the step back to W's point (12 ticks, no draw)
// and only then starts for the door of the target, which can now be taken.
// spec: MIL-ATK-6.1a (MIL-ATK T21), MIL-ATK-4.4, MIL-ATK-5.1
#[test]
fn atk_t21_unpaired_no_step_and_back_to_the_point_before_the_door() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 1)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3)]);
    let field = (48, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[4],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home: world.target_of((40, 20)).unwrap(),
            health: 7,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    let target = world.target_of(TARGET).unwrap();
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    let sample = crate::grid::field_sample(field);
    // Tick t: paired, no draw, no step.
    let draws = world.rng().draws();
    world.step();
    let r = world.attack_records()[0].clone();
    assert!(r.opponent.is_some(), "paired");
    assert_eq!(r.offset, None);
    assert_eq!(world.rng().draws(), draws);
    // t + 1: the draw and the step.
    world.step();
    let o = world.attack_records()[0].offset.expect("the step");
    assert_eq!(o.walk.from, sample);
    assert!(!o.back);
    assert_eq!(world.rng().draws(), draws + 1);
    let off = o.walk.to;
    // The duel to D's death; then the walk back, then the door.
    let mut back_from = None;
    let mut before = world.rng().draws();
    for _ in 0..3000 {
        let draws_before = before;
        world.step();
        before = world.rng().draws();
        let s = world.settlers[attacker].as_ref().unwrap();
        let walking = matches!(
            s.job,
            SettlerJob::Attack {
                step: AttackStep::Walking,
                ..
            }
        );
        let r = world
            .attack_records()
            .iter()
            .find(|r| r.soldier == attacker)
            .unwrap();
        match (back_from, r.offset) {
            (None, Some(o)) if o.back => {
                assert_eq!((o.walk.from, o.walk.to), (off, sample));
                back_from = Some((world.tick(), world.rng().draws()));
            }
            (Some((t, d)), _) if walking => {
                // MIL-ATK T36: 12 ticks back to the point; the door in the update
                // after the step's end.
                assert_eq!(world.tick() - t, 13, "12 ticks back, then one update");
                // The draws of this tick are the door walk's (TRN-FREE).
                assert_eq!(draws_before, d, "no draw on the way back");
                assert_eq!(r.field, None, "for the door");
                return;
            }
            // MIL-ATK T36: on the point (no offset) in the step's end update.
            (Some(_), o) => assert!(o.is_none_or(|o| o.back), "nothing before the point"),
            _ => {}
        }
    }
    panic!("never started for the door");
}

// MIL-ATK T36 (MIL-ATK-6.1a (b)): in the update the step back ends the attacker
// only becomes a waiting attacker on the field's point; his choice (here the
// door of the target, which can be taken) comes in his next update, the door
// walk at progress 0 there.
// spec: MIL-ATK-6.1a (MIL-ATK T36), MIL-ATK-4.4
#[test]
fn atk_t36_the_step_backs_end_does_nothing_more() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 1)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3)]);
    let field = (48, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[4],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home: world.target_of((40, 20)).unwrap(),
            health: 7,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    let target = world.target_of(TARGET).unwrap();
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    let step_of = |w: &World| match w.settlers[attacker].as_ref().unwrap().job {
        SettlerJob::Attack { step, .. } => Some(step),
        _ => None,
    };
    let mut backing = false;
    for _ in 0..3000 {
        world.step();
        let r = world
            .attack_records()
            .iter()
            .find(|r| r.soldier == attacker)
            .cloned()
            .expect("his record");
        if r.offset.is_some_and(|o| o.back) {
            backing = true;
            continue;
        }
        if backing {
            // The update the step ended: waiting on the point, no walk.
            assert_eq!(step_of(&world), Some(AttackStep::Waiting));
            let s = world.settlers[attacker].as_ref().unwrap();
            assert!(!s.walker.is_walking(), "nothing more in the step's end");
            assert_eq!(r.field, Some(field));
            world.step();
            assert_eq!(step_of(&world), Some(AttackStep::Walking), "the door next");
            let s = world.settlers[attacker].as_ref().unwrap();
            assert!(s.walker.is_walking());
            assert_eq!(s.walker.progress(), 0.0, "at progress 0 in that update");
            return;
        }
    }
    panic!("no step back seen");
}

// MIL-ATK T37 (MIL-ATK-6.1a): during the step back to the waiting field's point
// the attacker's field (as the views show it) is the field his offset sample
// truncates to, the sample the step started from; from the update the step ends
// it is the waiting field.
// spec: MIL-ATK-6.1a (MIL-ATK T37), MAP-GRID-4.3
#[test]
fn atk_t37_the_field_during_the_step_back() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 1)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3)]);
    let field = (48, 20);
    let attacker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[4],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(field),
        job: SettlerJob::Attack {
            home: world.target_of((40, 20)).unwrap(),
            health: 7,
            step: AttackStep::Waiting,
        },
        timer: 0,
        carrying: None,
    });
    let target = world.target_of(TARGET).unwrap();
    world.attackers.push(crate::AttackRecord {
        soldier: attacker,
        target,
        counter: 0,
        field: Some(field),
        opponent: None,
        hit: false,
        offset: None,
        paired: 0,
    });
    let view = |w: &World| {
        w.settler_view(crate::view::SettlerRef::Settler(attacker))
            .expect("the attacker")
    };
    let mut seen_back = false;
    for _ in 0..3000 {
        world.step();
        let Some(r) = world
            .attack_records()
            .iter()
            .find(|r| r.soldier == attacker)
            .cloned()
        else {
            break;
        };
        match r.offset {
            Some(o) if o.back && !o.walk.is_done(&world.terrain) => {
                seen_back = true;
                assert_eq!(
                    view(&world).walk.at,
                    crate::grid::sample_field_truncating(o.walk.from),
                    "during the step back: the field of the sample it started from"
                );
            }
            _ if seen_back => {
                assert_eq!(
                    view(&world).walk.at,
                    field,
                    "the step ended: the waiting field"
                );
                return;
            }
            _ => {}
        }
    }
    panic!("no step back seen (seen: {seen_back})");
}

// MIL-ATK T20, T17 (MIL-ATK-6.1a, 3.4, 5.1): interceptor I of the target wins
// his duel against A1 on his meeting field M; the target still has attacker A2
// waiting on W != M, whom no idle soldier can meet: I waits where he stands
// (defense wait), is A2's opponent (5.1: the target's waiting interceptor
// first), walks to W's point and fights there; once the target has no attackers
// left he walks home.
// spec: MIL-ATK-6.1a (MIL-ATK T20), MIL-ATK-3.4, MIL-ATK-5.1 (MIL-ATK T17)
#[test]
fn atk_t20_the_interceptor_waits_and_fights_on_the_next_attackers_field() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(4, 7)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let home = world.target_of((40, 20)).unwrap();
    let (m, w) = ((47, 20), (48, 22));
    let interceptor = world.military_at(TARGET).unwrap().soldiers[0];
    let add_attacker = |world: &mut World, at: Point, opponent: Option<usize>| {
        let id = world.add_settler(Settler {
            number: 0,
            player: P0,
            profession: RANK[0],
            list: crate::SettlerList::Soldiers,
            walker: Walker::new(at),
            job: SettlerJob::Attack {
                home,
                health: 1,
                step: AttackStep::Waiting,
            },
            timer: 0,
            carrying: None,
        });
        world.attackers.push(crate::AttackRecord {
            soldier: id,
            target,
            counter: 0,
            field: Some(at),
            opponent,
            hit: false,
            offset: opponent.map(|_| crate::combat::OffsetStep {
                walk: crate::movement::LatticeWalk::standing(crate::grid::field_sample(at)),
                back: false,
            }),
            paired: 0,
        });
        id
    };
    let a1 = add_attacker(&mut world, m, Some(interceptor));
    let a2 = add_attacker(&mut world, w, None);
    {
        let s = world.settlers[interceptor].as_mut().unwrap();
        s.walker = Walker::new(m);
        s.job = SettlerJob::Defend {
            home: target,
            health: 7,
            step: DefendStep::Waiting,
            opponent: Some(a1),
            intercept: true,
            defends: Some(target),
            meeting: None,
            sent: 0,
        };
    }
    let job = |world: &World| world.settlers[interceptor].as_ref().unwrap().job.clone();
    let alive = |world: &World, id: usize| !fallen(world, id);
    let mut waited = false;
    let mut fought_on_w = false;
    for _ in 0..4000 {
        world.step();
        let s = world.settlers[interceptor].as_ref().unwrap();
        match s.job {
            SettlerJob::Defend {
                step: DefendStep::Back,
                ..
            } => assert!(!alive(&world, a2), "home only once A2 is gone"),
            SettlerJob::Defend {
                opponent: Some(o), ..
            } if o == a2 => {
                // Paired with A2 from where he stood (M), not from home.
                if !waited {
                    assert_eq!(s.walker.at, m, "from where he stood");
                    waited = true;
                }
                // (His job names A2 until his next update after A2 fell.)
                if let Some(r) = world.attack_records().iter().find(|r| r.soldier == a2) {
                    assert_eq!(r.field, Some(w), "the duel on A2's waiting field");
                    fought_on_w |= r.counter > 0 && s.walker.at == w;
                }
            }
            _ => {}
        }
        if !alive(&world, a2) && matches!(job(&world), SettlerJob::Garrison { .. }) {
            break;
        }
    }
    assert!(waited, "paired with A2 after his first duel");
    assert!(fought_on_w, "a duel with A2 on W");
    assert!(!alive(&world, a1) && !alive(&world, a2));
    assert!(
        matches!(job(&world), SettlerJob::Garrison { .. }),
        "home again: {:?}",
        job(&world)
    );
}

// MIL-ATK T22 (MIL-ATK-4.2, 4.3): an attacker without a meeting field walks to
// the target's flag, the door; there he gets his waiting field from the search
// started on the flag (not free), which never enters a building's footprint
// (MovementBlocked) nor takes a road or flag field.
// spec: MIL-ATK-4.2 (MIL-ATK T22), MIL-ATK-4.3
#[test]
fn atk_t22_the_door_is_the_flag_and_no_building_field_is_a_waiting_field() {
    let mut world = standard(2, 1);
    attack(&mut world, 1, false);
    let target = world.target_of(TARGET).unwrap();
    let flag = world.target_flag(target).expect("a flag");
    let soldier = world.attack_records()[0].soldier;
    for _ in 0..3000 {
        world.step();
        let Some(r) = world.attack_records().iter().find(|r| r.soldier == soldier) else {
            break;
        };
        if let Some(field) = r.field {
            let s = world.settlers[soldier].as_ref().unwrap();
            assert_eq!(s.walker.at, flag, "his walk ended on the target's flag");
            assert_ne!(field, flag);
            assert_ne!(field, TARGET);
            let terrain = world.terrain();
            assert!(
                !terrain.has(field, crate::movement::NOT_WALKABLE),
                "{field:?}"
            );
            assert!(world.streets[terrain.index(field)].is_none(), "not a road");
            return;
        }
    }
    panic!("no waiting field");
}

// MIL-ATK T38 (MIL-ATK-6.3b): two pairs fight a round in one tick; the
// pair complete earlier (MIL-ATK T53) runs its round first and takes the first two draws,
// whatever the records' order (the second record here was paired first).
// spec: MIL-ATK-6.3b (MIL-ATK T38), MIL-ATK-6.3
#[test]
fn atk_t38_rounds_in_the_order_of_the_pairs() {
    let (mut world, a1, _, field) = pair_on_field(0, 3, 0, 3);
    // A second pair on the field next to it, the same ranks.
    let field2 = (49, 22);
    let d2 = garrison(&mut world, TARGET, 0, 3);
    let a2 = world.add_settler(Settler {
        number: 0,
        walker: Walker::new(field2),
        ..world.settlers[a1].clone().unwrap()
    });
    let mut record = world.attackers[0].clone();
    record.soldier = a2;
    record.field = Some(field2);
    record.opponent = Some(d2);
    world.attackers.push(record);
    let home = world.target_of(TARGET).unwrap();
    let s = world.settlers[d2].as_mut().unwrap();
    s.walker = Walker::new(field2);
    s.job = SettlerJob::Defend {
        home,
        health: 3,
        step: DefendStep::Waiting,
        opponent: Some(a2),
        intercept: false,
        defends: None,
        meeting: None,
        sent: 0,
    };
    // The second record's pair was complete first.
    world.attackers[0].paired = 2;
    world.attackers[1].paired = 1;
    let _ = field;
    // Rank 0 against rank 0: a = 2, b = 2; a hit when r1 <= 2 and r2 > 2.
    let hit = |r1: u32, r2: u32| r1 % 7 <= 2 && r2 % 7 > 2;
    // Burn draws until the two orders give different results.
    loop {
        let mut probe = world.rng.clone();
        let d: Vec<u32> = (0..4).map(|_| probe.draw()).collect();
        if hit(d[0], d[1]) != hit(d[2], d[3]) {
            world.fight_rounds();
            assert_eq!(world.attackers[1].hit, hit(d[0], d[1]), "complete first");
            assert_eq!(world.attackers[0].hit, hit(d[2], d[3]));
            assert_eq!(world.attackers[0].counter, 1);
            assert_eq!(world.attackers[1].counter, 1);
            break;
        }
        world.rng.draw();
    }
}

// MIL-ATK T53 (6.3b): the rounds go in the order the pairs became complete, not
// in the order they were made. The first pair's defender is still on his way
// when the second, made later, is complete.
// spec: MIL-ATK-6.3b (MIL-ATK T53)
#[test]
fn atk_t53_the_pair_complete_first_strikes_first() {
    let (mut world, a1, d1, field) = pair_on_field(0, 3, 0, 3);
    let field2 = (49, 22);
    let home = world.target_of(TARGET).unwrap();
    let d2 = garrison(&mut world, TARGET, 0, 3);
    let a2 = world.add_settler(Settler {
        number: 1,
        walker: Walker::new(field2),
        ..world.settlers[a1].clone().unwrap()
    });
    world.military.get_mut(&(40, 20)).unwrap().soldiers.push(a2);
    let mut record = world.attackers[0].clone();
    record.soldier = a2;
    record.field = Some(field2);
    record.offset = Some(crate::combat::OffsetStep {
        walk: crate::movement::LatticeWalk::standing(crate::grid::field_sample(field2)),
        back: false,
    });
    world.attackers.push(record);
    // Both pairs made, the first record's first.
    world.pair(0, d1, home, false, None);
    world.pair(1, d2, home, false, None);
    for (d, a, from, to, step) in [
        (d1, a1, (50, 20), field, DefendStep::Out),
        (d2, a2, field2, field2, DefendStep::Waiting),
    ] {
        let s = world.settlers[d].as_mut().unwrap();
        s.walker = Walker::new(from);
        if from != to {
            s.walker.walk([to]);
        }
        s.job = SettlerJob::Defend {
            home,
            health: 3,
            step,
            opponent: Some(a),
            intercept: false,
            defends: None,
            meeting: None,
            sent: 0,
        };
    }
    let counters = |w: &World| {
        let of = |a| w.attackers.iter().find(|r| r.soldier == a).unwrap().counter;
        (of(a1), of(a2))
    };
    for _ in 0..60 {
        world.step();
        if counters(&world).0 == 1 {
            break;
        }
    }
    assert!(
        counters(&world).1 >= 1,
        "the second fights before the first"
    );
    let mark = |a| {
        world
            .attackers
            .iter()
            .find(|r| r.soldier == a)
            .unwrap()
            .paired
    };
    assert!(
        0 < mark(a2) && mark(a2) < mark(a1),
        "{} before {}",
        mark(a2),
        mark(a1)
    );
}

// MIL-ATK T54 (4.3): an interception pairs nobody. An attacker standing on a
// field is paired with an interceptor who was sent for another attacker, still
// walking to the meeting field: that attacker's record is no part of his pair,
// so the field it holds is taken, and he goes elsewhere.
// spec: MIL-ATK-4.3 (MIL-ATK T54)
#[test]
fn atk_t54_an_interceptions_field_stays_taken() {
    let (mut world, a1, d1, _) = pair_on_field(0, 3, 0, 3);
    let meeting = (52, 20);
    // The other attacker, on his way to the meeting field of d1.
    let mut walker = Walker::new((47, 20));
    walker.walk([(48, 20)]);
    let mut other = world.settlers[a1].clone().unwrap();
    other.walker = walker;
    if let SettlerJob::Attack { step, .. } = &mut other.job {
        *step = AttackStep::Meeting;
    }
    let other = world.add_settler(other);
    let mut record = world.attackers[0].clone();
    record.soldier = other;
    record.field = Some(meeting);
    record.opponent = Some(d1);
    record.offset = None;
    world.attackers.push(record);
    assert_ne!(world.free_field(meeting, Some(a1)), Some(meeting), "taken");
    // Named by a pairing (he stands on it) it is the pair's own record.
    if let Some(SettlerJob::Attack { step, .. }) =
        world.settlers[other].as_mut().map(|s| &mut s.job)
    {
        *step = AttackStep::Waiting;
    }
    assert_eq!(world.free_field(meeting, Some(a1)), Some(meeting));
}

// MIL-ATK T43 (MIL-ATK-6.6 an interceptor paired in the update his fight job
// ends): taken in that update, he still runs through the end of his fight job:
// his next update is defense wait and nothing more, and his walk to the new
// attacker's field starts (progress 0) in the update after. One paired while
// already in defense wait starts that walk in his first update after the
// pairing.
// spec: MIL-ATK-6.6 (MIL-ATK T43), MIL-ATK-5.1
#[test]
fn atk_t43_paired_as_his_fight_job_ends_he_walks_one_update_later() {
    for ended in [true, false] {
        let (mut world, _, interceptor) = t43_scene();
        if !ended {
            if let SettlerJob::Defend { step, .. } =
                &mut world.settlers[interceptor].as_mut().unwrap().job
            {
                *step = DefendStep::Waiting;
            }
        }
        let walking = |w: &World| {
            let s = w.settlers[interceptor].as_ref().unwrap();
            s.walker.is_walking() && s.walker.destination() == (53, 22)
        };
        // T: the attacker takes him; his own update follows.
        world.step();
        assert_eq!(world.attack_records()[0].opponent, Some(interceptor));
        if ended {
            assert!(!walking(&world), "T: defense wait only");
            world.step();
            assert!(walking(&world), "T + 1: the walk");
            let s = world.settlers[interceptor].as_ref().unwrap();
            assert_eq!(s.walker.progress_bits, 0, "at progress 0");
        } else {
            assert!(walking(&world), "T: the walk at once");
        }
    }
}

// MIL-ATK T50 (MIL-ATK-5.1 'the pair is gone in the dead one's own update'): an
// interceptor I fights attacker D on D's field; D is at 0 health and dies in
// his own update; attacker W waits unpaired for the same target. Settlers'
// order I, D, W. In tick T: I's fight job still holds D (D's record is there),
// D dies (his record goes), W's search reads the records and takes I at once. I
// still runs through his fight job: its end in T + 1, defense wait in T + 2,
// his walk to W's field at progress 0 in T + 3. W's draw and offset step come
// in T + 1.
// spec: MIL-ATK-5.1 (MIL-ATK T50), MIL-ATK-6.6, MIL-ATK-6.1a
#[test]
fn atk_t50_the_pair_is_gone_in_the_dead_ones_own_update() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
    fill(&mut world, P0, GUARD, (40, 20), &[(0, 3), (0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let other = world.target_of((60, 20)).unwrap();
    let home = world.target_of((40, 20)).unwrap();
    let interceptor = garrison(&mut world, (60, 20), 0, 3);
    let (fight, wait) = ((52, 21), (53, 22));
    let attacker = |world: &mut World, at: Point, health: u32, opponent: Option<usize>| {
        let id = world.add_settler(Settler {
            number: 0,
            player: P0,
            profession: crate::military_tests::RANK[0],
            list: crate::SettlerList::Soldiers,
            walker: Walker::new(at),
            job: SettlerJob::Attack {
                home,
                health,
                step: AttackStep::Waiting,
            },
            timer: 0,
            carrying: None,
        });
        world.military.get_mut(&(40, 20)).unwrap().soldiers.push(id);
        world.attackers.push(crate::AttackRecord {
            soldier: id,
            target,
            counter: 0,
            field: Some(at),
            opponent,
            hit: false,
            offset: None,
            paired: 0,
        });
        id
    };
    let dead = attacker(&mut world, fight, 0, Some(interceptor));
    let waiter = attacker(&mut world, wait, 3, None);
    assert!(
        interceptor < dead && dead < waiter,
        "the settlers' order I, D, W"
    );
    {
        let s = world.settlers[interceptor].as_mut().unwrap();
        s.walker = Walker::new(fight);
        s.job = SettlerJob::Defend {
            home: other,
            health: 3,
            step: DefendStep::Waiting,
            opponent: Some(dead),
            intercept: true,
            defends: Some(target),
            meeting: Some((52, 21)),
            sent: 0,
        };
    }
    let record = |w: &World| {
        w.attack_records()
            .iter()
            .find(|r| r.soldier == waiter)
            .unwrap()
            .clone()
    };
    let walking = |w: &World| {
        let s = w.settlers[interceptor].as_ref().unwrap();
        s.walker.is_walking() && s.walker.destination() == wait
    };
    // T
    world.step();
    assert!(
        matches!(
            world.settlers[dead].as_ref().unwrap().job,
            SettlerJob::Dying { .. }
        ),
        "D died in his update"
    );
    assert_eq!(record(&world).opponent, Some(interceptor), "T: W takes I");
    assert!(record(&world).offset.is_none(), "no step yet");
    assert!(!walking(&world));
    // T + 1: I's fight job ends; W's draw and offset step.
    world.step();
    assert!(record(&world).offset.is_some(), "T + 1: W's offset step");
    assert!(!walking(&world), "T + 1: the fight job's end");
    // T + 2: defense wait.
    world.step();
    assert!(!walking(&world), "T + 2: defense wait");
    // T + 3: the walk at progress 0.
    world.step();
    assert!(walking(&world), "T + 3: the walk");
    let s = world.settlers[interceptor].as_ref().unwrap();
    assert_eq!(s.walker.progress_bits, 0, "at progress 0");
}

// MIL-ATK-5.1 "one search everywhere": the waiting check, the pairing after it
// and the take-over test (MIL-CON-1.1 condition 2) run the arrival's search
// (MIL-ATK T47): the interceptors in the order they were sent, one still walking out
// counting while no attacker holds him. Here the interceptor sent first is
// still walking to his meeting field and the one sent second (earlier in the
// settler order) waits: the first is found, and while only the walking one is
// left the building cannot be taken.
// spec: MIL-ATK-5.1 (MIL-ATK T47), MIL-CON-1.1
#[test]
fn atk_5_1_one_search_everywhere() {
    let mut world = scene();
    fill(&mut world, P1, BARRACKS, TARGET, &[(0, 3)]);
    fill(&mut world, P1, BARRACKS, (60, 20), &[(0, 3)]);
    let target = world.target_of(TARGET).unwrap();
    let other = world.target_of((60, 20)).unwrap();
    let waiting = garrison(&mut world, (60, 20), 0, 3);
    let walking = garrison(&mut world, (60, 20), 0, 3);
    assert!(waiting < walking, "the waiting one first in settler order");
    let defend = |step, meeting, sent| SettlerJob::Defend {
        home: other,
        health: 3,
        step,
        opponent: None,
        intercept: true,
        defends: Some(target),
        meeting: Some(meeting),
        sent,
    };
    {
        let s = world.settlers[waiting].as_mut().unwrap();
        s.walker = Walker::new((53, 22));
        s.job = defend(DefendStep::Waiting, (53, 22), 2);
    }
    {
        let s = world.settlers[walking].as_mut().unwrap();
        let mut w = Walker::new((56, 21));
        w.walk((49..=55).rev().map(|x| (x, 21)));
        s.walker = w;
        s.job = defend(DefendStep::Meeting, (49, 21), 1);
    }
    assert_eq!(
        world.waiting_interceptor(target),
        Some(walking),
        "sent first"
    );
    // Only the walking one left: still an opponent, no take-over.
    // (The target's own soldier taken off its list: none at home.)
    world.military.get_mut(&TARGET).unwrap().soldiers.clear();
    world.settlers[waiting] = None;
    assert_eq!(world.waiting_interceptor(target), Some(walking));
    assert!(!world.can_take(target, P0), "an opponent is out");
    world.settlers[walking] = None;
    assert!(world.can_take(target, P0), "no opponent left");
}

// Only the attacker's own finished military buildings that are no warehouse
// send: another player's barracks beside the target, an own guard house
// back under construction and an own headquarters in reach send nobody,
// though each holds four idle soldiers.
// spec: MIL-ATK-1.1, MIL-ATK-1.2
#[test]
fn only_own_finished_military_buildings_send() {
    let mut world = game(100, 50, &[(P0, (32, 20)), (P1, (85, 20))]);
    fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
    // The lone soldier owns the ring around the target and sends nobody.
    fill(&mut world, P0, GUARD, (40, 20), &privates(1));
    fill(&mut world, P1, BARRACKS, (56, 20), &privates(4));
    fill(&mut world, P0, GUARD, (44, 22), &privates(4));
    for _ in 0..4 {
        garrison(&mut world, (32, 20), 0, 3);
    }
    assert_eq!(world.attack_available(P0, TARGET), 3, "the guard house");
    let i = world.terrain.index((44, 22));
    world.buildings[i].as_mut().unwrap().under_construction = true;
    assert_eq!(world.attack_available(P0, TARGET), 0);
}

// The free path from the target must be shorter than twice the distance: a
// wall that makes it exactly 2 x d long stops the building sending, one
// that leaves it shorter does not.
// spec: MIL-ATK-1.1
#[test]
fn the_path_round_a_wall_must_be_shorter_than_twice_the_distance() {
    let at = (40, 21);
    for (h, steps, available) in [(8, 18, 3), (9, 20, 0), (10, 22, 0)] {
        let mut world = scene();
        fill(&mut world, P1, BARRACKS, TARGET, &privates(1));
        fill(&mut world, P0, GUARD, at, &privates(4));
        for y in 20 - h..=20 + h {
            let i = world.terrain.index((45, y));
            world.terrain.states[i] |= crate::map::state::BLOCKED;
        }
        assert_eq!(crate::grid::distance(at, TARGET), 10);
        assert_eq!(
            crate::movement::free_walk_steps(&world.terrain, TARGET, at),
            Some(steps)
        );
        assert_eq!(world.attack_available(P0, TARGET), available, "wall {h}");
    }
}

// Within a rank the healthiest goes first and, of two equally healthy, the
// one first in the building's soldier list.
// spec: MIL-ATK-2.2
#[test]
fn of_equally_healthy_soldiers_the_first_listed_goes() {
    let mut world = fortress_world(&[(0, 2), (0, 3), (0, 3), (1, 1)]);
    let list = world.military[&(40, 20)].soldiers.clone();
    attack(&mut world, 1, false);
    let sent: Vec<usize> = world.attack_records().iter().map(|r| r.soldier).collect();
    assert_eq!(sent, [list[1]]);
    attack(&mut world, 1, false);
    let sent: Vec<usize> = world.attack_records().iter().map(|r| r.soldier).collect();
    assert_eq!(sent, [list[1], list[2]]);
}
