//! Tests of `specs/ECO-food-mining.md` ECO-FOOD-5.7 to 5.11 (animals roam).

use crate::float::Bits;
use crate::grid::{self, Point};
use crate::test_support::*;
use crate::{AnimalKind, AnimalState, BuildingSize, BuildingType, Command, Rng, Rules, World};

const DEER: u32 = 1;
const RABBIT: u32 = 2;

fn animal_world() -> World {
    animal_world_of(40, 40)
}

fn animal_world_of(width: u32, height: u32) -> World {
    let mut deer = AnimalKind::new(DEER);
    deer.range = 6;
    deer.move_distance = 2;
    deer.speed = 45_000;
    let mut rabbit = AnimalKind::new(RABBIT);
    rabbit.range = 8;
    rabbit.move_distance = 4;
    rabbit.speed = 70_000;
    let rules = Rules {
        building_types: vec![BuildingType::new(SMALL, BuildingSize::Small)],
        animals: vec![deer, rabbit],
        ..Rules::empty()
    };
    World::with_map(7, flat(width, height), rules, P0)
}

fn state(world: &World, id: usize) -> AnimalState {
    world.animal(id).unwrap().state
}

// ECO-FOOD T24: a wait of 5 lasts 6 updates; the 2nd choosing update chooses.
// spec: ECO-FOOD-5.8, ECO-FOOD-5.9 (ECO-FOOD T24)
#[test]
fn food_t24_waiting_then_choosing() {
    let mut world = animal_world();
    let id = world.add_animal(DEER, (20, 20));
    world.animals[id].as_mut().unwrap().state = AnimalState::Waiting { left: 5 };
    for left in (0..5).rev() {
        world.step();
        assert_eq!(state(&world, id), AnimalState::Waiting { left });
    }
    world.step();
    assert_eq!(state(&world, id), AnimalState::Choosing { ticket: -1 });
    world.step();
    assert_eq!(state(&world, id), AnimalState::Choosing { ticket: 0 });
    world.step();
    assert!(matches!(state(&world, id), AnimalState::Walking { .. }));
}

// ECO-FOOD T25: at most two animals start per tick; the third uses `top` next
// tick.
// spec: ECO-FOOD-5.9 (ECO-FOOD T25)
#[test]
fn food_t25_two_starts_per_tick() {
    let mut world = animal_world();
    let ids: Vec<usize> = [(10, 10), (20, 20), (30, 30)]
        .into_iter()
        .map(|at| world.add_animal(DEER, at))
        .collect();
    world.step();
    for &id in &ids {
        assert_eq!(state(&world, id), AnimalState::Choosing { ticket: -1 });
    }
    world.step();
    for &id in &ids {
        assert_eq!(state(&world, id), AnimalState::Choosing { ticket: 0 });
    }
    world.step();
    assert!(matches!(state(&world, ids[0]), AnimalState::Walking { .. }));
    assert!(matches!(state(&world, ids[1]), AnimalState::Walking { .. }));
    assert_eq!(state(&world, ids[2]), AnimalState::Choosing { ticket: 1 });
    world.step();
    assert!(matches!(state(&world, ids[2]), AnimalState::Walking { .. }));
    assert_eq!(world.animal_top, 1);
}

/// A seed whose next draw gives `wanted` modulo `modulus`.
fn rng_giving(wanted: u64, modulus: u64) -> Rng {
    (1..)
        .map(Rng::new)
        .find(|r| u64::from(r.clone().draw()) % modulus == wanted)
        .unwrap()
}

/// The animal chooses in the next step: its destination.
fn chosen(world: &mut World, id: usize) -> Point {
    world.animals[id].as_mut().unwrap().state = AnimalState::Choosing { ticket: 0 };
    world.step();
    let animal = world.animal(id).unwrap();
    assert!(
        matches!(animal.state, AnimalState::Walking { .. }),
        "{:?}",
        animal.state
    );
    animal.walker.destination()
}

// ECO-FOOD T26: draw N = 8 gives the 8th acceptable field of the search from
// home. A choosing animal is registered on its own field, so home is not
// acceptable (5.10a; the measured ECO-FOOD T31 needs it): the six neighbours, the first
// field of ring 2, then the second field of ring 2.
// spec: ECO-FOOD-5.10 (ECO-FOOD T26), ECO-FOOD-5.10a, ECO-FOOD-5.13 (ECO-FOOD
// ECO-FOOD T31)
#[test]
fn food_t26_the_nth_acceptable_field() {
    let mut world = animal_world();
    let home = (20, 20);
    let id = world.add_animal(DEER, home);
    // md 2: draw mod 18 + 1 = 8.
    world.rng = rng_giving(7, 18);
    // The step's own draws come after: the animal's choice is the first.
    let target = chosen(&mut world, id);
    let order = [5u8, 0, 1, 2, 3, 4];
    let ring1: Vec<Point> = order
        .iter()
        .map(|&d| world.terrain().neighbour(home, d).unwrap())
        .collect();
    let first = ring1[0];
    let expected = order
        .iter()
        .map(|&d| world.terrain().neighbour(first, d).unwrap())
        .filter(|q| *q != home && !ring1.contains(q))
        .nth(1)
        .unwrap();
    assert_eq!(target, expected);
    assert_eq!(grid::distance(home, target), 2);
}

// ECO-FOOD T48 (5.10): a field with a flag on it is not acceptable, for
// every kind, the flag counting on its own field only: with N = 1 the first
// acceptable field from home is its first neighbour in ring order; with a
// flag there it is the second, right beside the flag.
// spec: ECO-FOOD-5.10 (ECO-FOOD T48)
#[test]
fn food_t48_a_field_with_a_flag_is_no_target() {
    let mut world = animal_world();
    let home = (20, 20);
    let id = world.add_animal(DEER, home);
    let ring1: Vec<Point> = [5u8, 0, 1, 2, 3, 4]
        .iter()
        .map(|&d| world.terrain().neighbour(home, d).unwrap())
        .collect();
    // md 2: draw mod 18 + 1 = 1.
    world.rng = rng_giving(0, 18);
    assert_eq!(chosen(&mut world, id), ring1[0]);
    let id = world.add_animal(DEER, home);
    let index = world.terrain().index(ring1[0]);
    world.flags[index] = Some(P0);
    world.rng = rng_giving(0, 18);
    assert_eq!(chosen(&mut world, id), ring1[1]);
}

// ECO-FOOD T27 (5.10): 9 fields from home with range 6, the search is centred
// on home; with N = 1 home itself, free, is the target.
// spec: ECO-FOOD-5.10 (ECO-FOOD T27)
#[test]
fn food_t27_far_from_home_the_search_is_centred_on_home() {
    let mut world = animal_world();
    let home = (10, 20);
    let id = world.add_animal(DEER, home);
    let away = (19, 20);
    assert_eq!(grid::distance(home, away), 9);
    {
        let a = world.animals[id].as_mut().unwrap();
        a.at = away;
        a.walker = crate::movement::Walker::new(away);
    }
    world.rng = rng_giving(0, 18);
    assert_eq!(chosen(&mut world, id), home);
}

// ECO-FOOD T37: a deer at its home (48, 60), an even row, N = 1: the first
// neighbour in ring order, direction 5, (48, 61).
// spec: ECO-FOOD-5.10 (ECO-FOOD T37)
#[test]
fn food_t37_the_first_neighbour_in_ring_order() {
    let mut world = animal_world_of(70, 80);
    let id = world.add_animal(DEER, (48, 60));
    world.rng = rng_giving(0, 18);
    assert_eq!(chosen(&mut world, id), (48, 61));
}

// ECO-FOOD T38: 3 fields from home (range 6) the search is centred on the
// current field and bound to the fields within 6 of home.
// spec: ECO-FOOD-5.10 (ECO-FOOD T38)
#[test]
fn food_t38_near_home_the_search_is_centred_on_the_animal() {
    let mut world = animal_world();
    let home = (20, 20);
    let id = world.add_animal(DEER, home);
    let away = (23, 20);
    {
        let a = world.animals[id].as_mut().unwrap();
        a.at = away;
        a.walker = crate::movement::Walker::new(away);
    }
    world.rng = rng_giving(0, 18);
    let first = world.terrain().neighbour(away, 5).unwrap();
    assert_eq!(chosen(&mut world, id), first);
    // N = 18 counts only fields within 6 of home.
    for seed in 1..30 {
        let mut world = animal_world();
        let id = world.add_animal(DEER, home);
        let a = world.animals[id].as_mut().unwrap();
        a.at = away;
        a.walker = crate::movement::Walker::new(away);
        world.rng = Rng::new(seed);
        let target = chosen(&mut world, id);
        assert!(grid::distance(home, target) <= 6, "{target:?}");
    }
}

// ECO-FOOD T28: after the walk the animal waits about three times as many
// updates as it walked.
// spec: ECO-FOOD-5.11, ECO-FOOD-5.8 (ECO-FOOD T28)
#[test]
fn food_t28_waits_three_times_as_long() {
    let mut world = animal_world();
    let id = world.add_animal(RABBIT, (20, 20));
    world.rng = rng_giving(30, 3 * 4 * 5);
    chosen(&mut world, id);
    let mut walked = 0u32;
    while matches!(state(&world, id), AnimalState::Walking { .. }) {
        world.step();
        walked += 1;
    }
    let AnimalState::Waiting { left } = state(&world, id) else {
        panic!()
    };
    // The walk lasted `walked` updates after the choosing one.
    assert!(
        left == 3 * walked as i32 || left == 3 * walked as i32 - 1,
        "waited {left} after {walked}"
    );
    assert!(walked > 10);
}

// ECO-FOOD-5.10: fields near a building are not chosen by a kind that
// avoids buildings; a reserved animal stands still.
#[test]
fn food_5_10_avoid_buildings_and_hunted() {
    let mut world = animal_world();
    let home = (20, 20);
    // A building right next to home: the whole neighbourhood within 2 of it
    // is out, home included.
    building(&mut world, SMALL, (21, 20)).unwrap();
    let id = world.add_animal(DEER, home);
    for seed in 1..40 {
        world.rng = Rng::new(seed);
        world.animals[id].as_mut().unwrap().state = AnimalState::Choosing { ticket: 0 };
        world.animals[id].as_mut().unwrap().walker = crate::movement::Walker::new(home);
        world.animals[id].as_mut().unwrap().at = home;
        world.step();
        let target = world.animal(id).unwrap().walker.destination();
        assert!(grid::distance(target, (21, 20)) > 2, "{target:?}");
    }
    let id = world.add_animal(DEER, (5, 5));
    world.animals[id].as_mut().unwrap().state = AnimalState::Choosing { ticket: 0 };
    world.animals[id].as_mut().unwrap().hunted_by = world.target_of((21, 20));
    world.step();
    assert_eq!(state(&world, id), AnimalState::Hunted { counter: 0 });
    assert_eq!(world.animal(id).unwrap().at, (5, 5));
}

// ECO-FOOD T47 (5.7): an animal reserved while waiting keeps its wait
// counter (546 throughout, no countdown); released, it is waiting with
// that counter in the release's tick and counts down from its next update,
// with no new wait drawn and no choosing.
// spec: ECO-FOOD-5.7 (ECO-FOOD T47)
#[test]
fn food_t47_a_reserved_waiting_animal_keeps_its_counter() {
    let mut world = animal_world();
    building(&mut world, SMALL, (21, 20)).unwrap();
    let id = world.add_animal(DEER, (5, 5));
    world.animals[id].as_mut().unwrap().state = AnimalState::Waiting { left: 546 };
    world.animals[id].as_mut().unwrap().hunted_by = world.target_of((21, 20));
    for _ in 0..10 {
        world.step();
        assert_eq!(state(&world, id), AnimalState::Waiting { left: 546 });
    }
    world.animals[id].as_mut().unwrap().hunted_by = None;
    let draws = world.rng.draws();
    world.step();
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 545 });
    world.step();
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 544 });
    assert_eq!(world.rng.draws(), draws, "no draw");
}

// ECO-FOOD T67 (5.7, reserved while choosing; the Paradise Island recording's
// rabbit 466484): one counter holds the wait and the ticket. An animal reserved
// while choosing with ticket 22 keeps 22 while hunted (it does not rise and the
// animal does not choose); released, it is waiting with 22 in the release's
// tick and counts down from its next update, drawing nothing.
// spec: ECO-FOOD-5.7 (ECO-FOOD T67), ECO-FOOD-5.8
#[test]
fn food_t67_reserved_while_choosing_keeps_its_ticket() {
    let mut world = animal_world();
    let hut = (21, 20);
    building(&mut world, SMALL, hut).unwrap();
    let id = world.add_animal(DEER, (5, 5));
    let target = world.target_of(hut);
    {
        let a = world.animals[id].as_mut().unwrap();
        a.state = AnimalState::Choosing { ticket: 22 };
        a.hunted_by = target;
    }
    world.hunted.insert(hut, id);
    let draws = world.rng.draws();
    for _ in 0..30 {
        world.step();
        assert!(!matches!(
            state(&world, id),
            AnimalState::Choosing { .. } | AnimalState::Walking { .. }
        ));
    }
    world.step_then(|_, _, _, _| {
        vec![Command::TearDown {
            player: P0,
            at: hut,
        }]
    });
    assert!(world.building_at(hut).is_none());
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 22 }, "R");
    world.step();
    assert_eq!(
        state(&world, id),
        AnimalState::Waiting { left: 21 },
        "R + 1"
    );
    assert_eq!(world.rng.draws(), draws, "no draw");
}

// ECO-FOOD T68 (5.7, released while standing; the chinese recording's deer
// 90067): an animal that chose its walk with ticket 5, reserved on that walk,
// walks to its end and stands hunted with 5; released, it is waiting with 5 in
// the release's tick (not 0) and counts down from its next update.
// spec: ECO-FOOD-5.7 (ECO-FOOD T68), ECO-FOOD-5.9
#[test]
fn food_t68_released_at_its_walks_end_waits_its_ticket() {
    let mut world = animal_world();
    let hut = (21, 20);
    building(&mut world, SMALL, hut).unwrap();
    let id = world.add_animal(DEER, (5, 5));
    world.animals[id].as_mut().unwrap().state = AnimalState::Choosing { ticket: 5 };
    world.step();
    assert!(
        matches!(state(&world, id), AnimalState::Walking { .. }),
        "chose with 5: {:?}",
        state(&world, id)
    );
    let target = world.target_of(hut);
    world.animals[id].as_mut().unwrap().hunted_by = target;
    world.hunted.insert(hut, id);
    for _ in 0..400 {
        if !world.animal(id).unwrap().walker.is_walking() {
            break;
        }
        world.step();
    }
    world.step();
    assert!(!world.animal(id).unwrap().walker.is_walking());
    world.step_then(|_, _, _, _| {
        vec![Command::TearDown {
            player: P0,
            at: hut,
        }]
    });
    assert!(world.building_at(hut).is_none());
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 5 }, "R");
    world.step();
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 4 }, "R + 1");
}

// ECO-FOOD T62 (5.7, released while standing): an animal reserved by a
// hunter's hut and standing at its hunted walk's end is waiting with 0 in
// the tick its hut is removed (here by a computer player's command, the
// last part of tick R, AI-2.1a), choosing with ticket -1 in R + 1 and 0 in
// R + 2, and with no other animal choosing it chooses and walks in R + 3,
// drawing; it spends no update in the hunted state first (R6: player 2's
// hut torn down at 6631, its deer walking to (57, 18) at 6634).
// spec: ECO-FOOD-5.7 (ECO-FOOD T62), ECO-FOOD-5.8, ECO-FOOD-5.9
#[test]
fn food_t62_released_while_standing_waits_with_0_at_once() {
    let mut world = animal_world();
    let hut = (21, 20);
    building(&mut world, SMALL, hut).unwrap();
    let id = world.add_animal(DEER, (5, 5));
    let target = world.target_of(hut);
    {
        let a = world.animals[id].as_mut().unwrap();
        a.state = AnimalState::Hunted { counter: 0 };
        a.hunted_by = target;
    }
    world.hunted.insert(hut, id);
    world.step();
    assert_eq!(state(&world, id), AnimalState::Hunted { counter: 0 });
    world.step_then(|_, _, _, _| {
        vec![Command::TearDown {
            player: P0,
            at: hut,
        }]
    });
    assert!(world.building_at(hut).is_none());
    assert_eq!(state(&world, id), AnimalState::Waiting { left: 0 }, "R");
    world.step();
    assert_eq!(
        state(&world, id),
        AnimalState::Choosing { ticket: -1 },
        "R + 1"
    );
    world.step();
    assert_eq!(
        state(&world, id),
        AnimalState::Choosing { ticket: 0 },
        "R + 2"
    );
    let draws = world.rng.draws();
    world.step();
    assert!(
        matches!(state(&world, id), AnimalState::Walking { .. }),
        "R + 3: {:?}",
        state(&world, id)
    );
    assert!(world.rng.draws() > draws, "the choice draws");
}

// Determinism with roaming animals.
// spec: none (determinism with roaming animals)
#[test]
fn animals_roam_deterministically() {
    let run = || {
        let mut world = animal_world();
        for i in 0..6 {
            world.add_animal(if i % 2 == 0 { DEER } else { RABBIT }, (10 + 3 * i, 20));
        }
        for _ in 0..2000 {
            world.step();
        }
        world
    };
    let (a, b) = (run(), run());
    assert_eq!(a.state_hash(), b.state_hash());
    // They have moved away from their homes.
    assert!(a.animals().any(|(_, x)| x.at != x.home));
    // And stay within their range of home.
    for (_, x) in a.animals() {
        let range = if x.kind == DEER { 6 } else { 8 };
        assert!(grid::distance(x.home, x.at) <= range + 1, "{:?}", x.at);
    }
}

// 5.13: a game's animals start as their map records hold them: waiting
// with the wait left, choosing with their ticket, or in mid-walk.
// spec: ECO-FOOD-5.13, FMT-S2M-5.4
#[test]
fn food_5_13_animals_start_as_saved() {
    let world = animal_world();
    let mut waiting = crate::MapAnimal::new(DEER, (10, 10));
    waiting.counter = 37;
    let mut choosing = crate::MapAnimal::new(DEER, (12, 10));
    choosing.state = 1;
    choosing.counter = 4;
    let mut walking = crate::MapAnimal::new(RABBIT, (14, 10));
    walking.home = (15, 12);
    walking.state = 2;
    walking.walk = Some(((15, 10), 0.3f32.bits(), vec![(16, 10)]));
    assert_eq!(
        world.map_animal(&waiting).state,
        AnimalState::Waiting { left: 37 }
    );
    assert_eq!(
        world.map_animal(&choosing).state,
        AnimalState::Choosing { ticket: 4 }
    );
    let a = world.map_animal(&walking);
    assert!(matches!(a.state, AnimalState::Walking { since: 0, .. }));
    assert_eq!((a.at, a.home), ((14, 10), (15, 12)));
    assert_eq!(a.walker.next, Some((15, 10)));
    assert_eq!(a.walker.progress(), 0.3);
    assert_eq!(a.walker.destination(), (16, 10));
}

// ECO-FOOD T72 (ECO-FOOD-5.13, a step in progress at the start): a deer whose
// record holds a step 0.26 done at 0.18 per tick finishes that step at 0.18,
// not at its kind's speed; the step after it goes at the kind's speed.
// spec: ECO-FOOD-5.13 (ECO-FOOD T72), FMT-S2M-5.4
#[test]
fn food_t72_a_step_in_progress_goes_on_at_the_records_rate() {
    let mut world = animal_world();
    let mut deer = crate::MapAnimal::new(DEER, (14, 10));
    deer.state = 2;
    deer.walk = Some(((15, 10), 0.26f32.bits(), vec![(16, 10)]));
    deer.step_rate = 0.18f32.bits();
    let animal = world.map_animal(&deer);
    assert_eq!(animal.walker.rate_bits, 0.18f32.bits());
    let id = world.animals.len();
    world.animals.push(Some(animal));
    world.step();
    let walker = &world.animals[id].as_ref().unwrap().walker;
    assert_eq!(walker.progress(), 0.26f32 + 0.18f32);
    let mut ticks = 1;
    while world.animals[id].as_ref().unwrap().at != (15, 10) {
        world.step();
        ticks += 1;
    }
    assert_eq!(ticks, 5, "0.26 + 4 x 0.18 > 1, so the fifth tick");
    let walker = &world.animals[id].as_ref().unwrap().walker;
    assert_ne!(
        walker.rate_bits,
        0.18f32.bits(),
        "the next step at its speed"
    );
    // A record without a rate (0.0) goes at the kind's speed.
    deer.step_rate = 0;
    let plain = world.map_animal(&deer);
    assert_ne!(plain.walker.rate_bits, 0);
    assert_ne!(plain.walker.rate_bits, 0.18f32.bits());
}

// ECO-FOOD T65 (ECO-FOOD-5.14a): an animal placed in mid-walk counts its walk
// from the record's start clock: 0.0 (the shipped maps) is the game's start;
// another value, as a save holds it, is the walk's start, and the wait when the
// walk ends is computed from it.
// spec: ECO-FOOD-5.14a (ECO-FOOD T65), ECO-FOOD-5.11, FMT-S2M-5.4
#[test]
fn food_t65_the_walk_counts_from_the_records_start_clock() {
    let walking = |start: f32| {
        let mut a = crate::MapAnimal::new(DEER, (14, 10));
        a.state = 2;
        a.walk = Some(((15, 10), 0.9f32.bits(), vec![]));
        a.walk_start = start.bits();
        a
    };
    let mut waits = Vec::new();
    for start in [0.0f32, 0.5] {
        let mut world = animal_world();
        let animal = world.map_animal(&walking(start));
        assert!(
            matches!(animal.state, AnimalState::Walking { since, .. } if since == start.bits())
        );
        let id = world.animals.len();
        world.animals.push(Some(animal));
        let mut read = world.game_seconds();
        while matches!(state(&world, id), AnimalState::Walking { .. }) {
            read = world.game_seconds();
            world.step();
        }
        let AnimalState::Waiting { left } = state(&world, id) else {
            panic!("waiting after the walk");
        };
        assert_eq!(left, crate::hunting::animal_wait(start, read, 3000));
        waits.push(left);
    }
    // Half a second later started: 0.5 x 3.0 x 10 = 15 updates less.
    assert_eq!(waits[0] - waits[1], 15);
}

/// ECO-FOOD-5.11b: the tick clock in trace tick `t`, the float32 sum of
/// `t` terms of 0.1.
fn clock(t: u32) -> f32 {
    (0..t).fold(0.0f32, |c, _| c + 0.1f32)
}

// ECO-FOOD T36: the clock the animals read in trace tick T is the float32 sum
// of T - 1 terms; the world's clock after tick T (the recorded `next` column)
// holds T terms.
// spec: ECO-FOOD-5.11b (ECO-FOOD T36)
#[test]
fn food_t36_the_tick_clock() {
    let mut world = animal_world();
    for t in 1..=74 {
        world.step();
        assert_eq!(world.game_seconds(), clock(t), "{t}");
    }
    let read = |t: u32| clock(t - 1);
    assert_eq!(
        [read(2), read(8), read(11), read(69), read(73), read(74)],
        [0.1, 0.70000005, 1.0000001, 6.799996, 7.1999955, 7.2999954]
    );
}

// ECO-FOOD T35: the wait from the clock values the animal read when it chose
// (trace tick s) and when its last step completed (e): those of s - 1 and e -
// 1, idle factor 3.0, in single precision.
// spec: ECO-FOOD-5.11, ECO-FOOD-5.11b (ECO-FOOD T35)
#[test]
fn food_t35_the_wait_from_the_float_clock() {
    let cases = [
        ((13, 28), 44),
        ((11, 26), 44),
        ((21, 36), 44),
        ((4, 19), 45),
        ((2, 17), 45),
        ((5, 20), 45),
        ((4, 27), 68),
        ((2, 25), 69),
        ((2, 26), 72),
        ((2, 27), 74),
        ((31, 54), 68),
        ((45, 60), 44),
        ((45, 90), 134),
        ((28, 95), 200),
    ];
    for ((s, e), wait) in cases {
        assert_eq!(
            crate::hunting::animal_wait(clock(s - 1), clock(e - 1), 3000),
            wait,
            "{s} {e}"
        );
    }
}

// 5.11b in the world: an animal that chose in the update with clock c0 and
// whose step completes in the update with clock c1 waits by those values.
// spec: ECO-FOOD-5.11, ECO-FOOD-5.11b, ECO-FOOD-5.12
#[test]
fn food_5_11b_wait_in_the_world() {
    let mut world = animal_world();
    let id = world.add_animal(DEER, (20, 20));
    world.animals[id].as_mut().unwrap().state = AnimalState::Hunted { counter: 0 };
    // As if it had chosen in this update, which reads the clock before
    // its 0.1: it advances from the next update on.
    let chose = world.game_seconds();
    world.step();
    world.animals[id].as_mut().unwrap().walker.walk([(21, 20)]);
    world.animals[id].as_mut().unwrap().state = AnimalState::Walking {
        since: chose.bits(),
        speed: 45_000,
        idle_thousandths: 3000,
        ticket: 0,
    };
    // The step completes in an update that reads the clock before its 0.1.
    let mut read = chose;
    while matches!(state(&world, id), AnimalState::Walking { .. }) {
        read = world.game_seconds();
        world.step();
    }
    // 45 000 a tick exceeds a whole step in the 23rd update.
    assert_eq!(world.animal(id).unwrap().at, (21, 20));
    let wait = crate::hunting::animal_wait(chose, read, 3000);
    assert_eq!(state(&world, id), AnimalState::Waiting { left: wait });
    assert!(wait == 69 || wait == 68, "{wait}");
}

// ---- Respawn (ECO-FOOD-5.15) ----

const TREE: u32 = 300;
const WOOD: u32 = 30;

/// A flat map of `width` x `height` with a tree kind yielding wood and the
/// respawn record `rate`, cursor (9, 9).
fn respawn_world(width: u32, height: u32, rate: u32) -> World {
    let mut world = animal_world_of(width, height);
    world.deposit_kinds.insert(
        TREE,
        crate::DepositKind {
            id: TREE,
            good: Some(WOOD),
            next: None,
            elevation: 1,
            grow_ticks: 1001,
            blocking: false,
            life_time: None,
            needs_plantable: false,
            random_offset: false,
        },
    );
    world.default_tree = Some(TREE);
    world.respawn = crate::Respawn {
        accumulator: 0,
        rate,
        cursor: (9, 9),
    };
    world
}

fn plant(world: &mut World, fields: impl IntoIterator<Item = Point>) {
    for f in fields {
        world.add_deposit(
            f,
            crate::Deposit {
                kind: TREE,
                position: grid::field_sample(f),
                state: crate::production::DepositState::Growing { ripe_at: 0 },
                reserved_by: None,
                life_left: None,
            },
        );
    }
}

/// The fields of the square of `side` from `corner`.
fn square(corner: Point, side: u32) -> Vec<Point> {
    (corner.1..corner.1 + side)
        .flat_map(|y| (corner.0..corner.0 + side).map(move |x| (x, y)))
        .collect()
}

// 5.15: on a 170 map (11 x 11 cells of 16) at rate 40 from the record's
// (9, 9), the first check is in trace tick 25, on cell (10, 9); the next,
// in tick 50, on (0, 10).
// spec: ECO-FOOD-5.15, FMT-S2M-5.5
#[test]
fn food_5_15_the_respawn_cursor() {
    let mut world = respawn_world(170, 170, 40);
    for _ in 0..24 {
        world.step();
    }
    assert_eq!(world.respawn.cursor, (9, 9));
    assert_eq!(world.respawn.accumulator, 960);
    world.step();
    assert_eq!(
        (world.respawn.cursor, world.respawn.accumulator),
        ((10, 9), 0)
    );
    for _ in 0..25 {
        world.step();
    }
    assert_eq!(world.respawn.cursor, (0, 10));
}

// 5.15 rules 2 to 4: a cell with more than 30 trees whose first sub-cell
// holds more than 12 and a field that, with its six neighbours, carries
// trees, gets one animal there: two draws, the kind (script order) and the
// wait (deer: 0 .. 132). Rule 1: more than 4 animals homed in the cell, no
// check; 30 trees or fewer, no check; neither draws.
// spec: ECO-FOOD-5.15 (ECO-FOOD T34)
#[test]
fn food_5_15_a_check_places_one_animal() {
    // A 32 x 32 map: 2 x 2 cells. The cursor from (9, 9) wraps to (0, 0)
    // at the first check... set it to the cell before (0, 0).
    let fresh = |trees: Vec<Point>, homes: usize| {
        let mut world = respawn_world(32, 32, 1000);
        world.respawn.cursor = (1, 1);
        plant(&mut world, trees);
        for i in 0..homes {
            world.add_animal(DEER, (14, 2 + 2 * i as u32));
            world.animals[i].as_mut().unwrap().state = AnimalState::Waiting { left: 1000 };
        }
        world
    };
    let forest = square((0, 0), 6);
    let mut world = fresh(forest.clone(), 0);
    let before = world.rng.draws();
    let animals = world.animals().count();
    world.step();
    assert_eq!(world.respawn.cursor, (0, 0));
    assert_eq!(world.animals().count(), animals + 1);
    assert_eq!(world.rng.draws() - before, 2);
    let (_, placed) = world.animals().last().unwrap();
    // The first field of the flood from (0, 0) with trees on it and around.
    assert!(world.tree_on(placed.at));
    assert!(world
        .terrain()
        .neighbours(placed.at)
        .iter()
        .all(|n| n.is_some_and(|n| world.tree_on(n))));
    assert_eq!(placed.home, placed.at);
    match placed.state {
        AnimalState::Waiting { left } if placed.kind == DEER => assert!((0..133).contains(&left)),
        AnimalState::Waiting { left } => assert!((0..171).contains(&left)),
        other => panic!("{other:?}"),
    }
    // Five animals homed in the cell: nothing, no draw.
    let mut world = fresh(forest.clone(), 5);
    let before = world.rng.draws();
    world.step();
    assert_eq!(world.animals().count(), 5);
    assert_eq!(world.rng.draws() - before, 0);
    // 30 trees: nothing.
    let mut world = fresh(forest[..30].to_vec(), 0);
    let before = world.rng.draws();
    world.step();
    assert_eq!(world.animals().count(), 0);
    assert_eq!(world.rng.draws() - before, 0);
}

// ECO-FOOD-5.15 T69 (step 2, the map's wood): the check reads the cell's wood
// from the computer players' resource map as it stands, refreshed one cell
// coordinate every 16 counts, not the trees standing now. A cell of 36 trees is
// counted; six are felled; before the cell's coordinate is refreshed again the
// check still sees 36 and places an animal, though only 30 trees stand.
// Counting the trees standing refuses the cell.
// spec: ECO-FOOD-5.15 (T69), AI-CON-1.1c
#[test]
fn food_5_15_t69_the_check_reads_the_lagging_map() {
    let mut world = respawn_world(32, 32, 0);
    world.respawn.cursor = (1, 1);
    let forest = square((0, 0), 6);
    plant(&mut world, forest.clone());
    world.step();
    for y in 0..6 {
        world.deposits.remove(&(5, y));
    }
    let standing = forest.iter().filter(|&&f| world.tree_on(f)).count();
    assert_eq!(standing, 30);
    world.respawn.rate = 1000;
    let animals = world.animals().count();
    world.step();
    assert_eq!(world.respawn.cursor, (0, 0));
    assert_eq!(world.animals().count(), animals + 1, "the map's 36 counted");
}

// ECO-FOOD-5.15 T69, AI-CON-1.1c (AI-CON T116): the map's own refresh. On 32 x
// 32 fields (64 squares of 4, n = 1; 4 cell coordinates) one square a tick is
// counted again in block order (a cell's 16 squares row by row, then the next
// cell's), and one coordinate when the count c is a multiple of 16. Trees
// felled in cell (0, 0) are still counted until their square and then the
// cell's coordinate have had their turn; after that the check refuses the cell.
// spec: ECO-FOOD-5.15 (T69), AI-CON-1.1c
#[test]
fn food_5_15_t69_the_map_is_refreshed_square_by_square() {
    let mut world = respawn_world(32, 32, 0);
    plant(&mut world, square((0, 0), 6));
    plant(&mut world, [(8, 0), (0, 8)]);
    world.step();
    assert_eq!(world.respawn_wood.coordinates, [38, 0, 0, 0]);
    // Everything but 30 trees of the 6 x 6 forest is felled.
    for f in (0..6).map(|y| (5, y)).chain([(8, 0), (0, 8)]) {
        world.deposits.remove(&f);
    }
    // The count c of the tick each square, and the coordinate, was counted
    // anew.
    let mut seen = std::collections::BTreeMap::new();
    let mut coordinate = None;
    let old = world.respawn_wood.squares.clone();
    while world.tick() < 200 {
        let c = world.tick() + 1;
        world.step();
        for (i, (new, old)) in world.respawn_wood.squares.iter().zip(&old).enumerate() {
            if new != old {
                seen.entry(i).or_insert(c);
            }
        }
        if coordinate.is_none() && world.respawn_wood.coordinates[0] == 30 {
            coordinate = Some(c);
        }
    }
    // c = 1 counted the first of the block order, c the (c - 1)th after it:
    // in a row of 8 squares, (1, 0) is the second of the block, (2, 0) the
    // third, (1, 1) the sixth, (0, 2) the ninth.
    let expected = [(1, 2), (2, 3), (8 + 1, 6), (16, 9)];
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), expected);
    // The first multiple of 16 is cell (0, 0)'s.
    assert_eq!(coordinate, Some(16));
    world.respawn.cursor = (1, 1);
    world.respawn.accumulator = 0;
    world.respawn.rate = 1000;
    let animals = world.animals().count();
    world.step();
    assert_eq!(world.respawn.cursor, (0, 0));
    assert_eq!(world.animals().count(), animals, "30 is not enough");
}
