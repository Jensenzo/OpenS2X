//! Tests of `specs/TER-territory.md`, `specs/MIL-soldiers.md` and
//! `specs/MIL-coins-promotion.md`, on a small synthetic rule set.

use crate::float::Bits;
use crate::grid::{self, Point};
use crate::map::state;
use crate::movement::Walker;
use crate::test_support::*;
use crate::{
    BuildingSize, BuildingType, Command, GameSetup, GoodKind, GoodRules, MilitaryRules, PlayerId,
    Rules, Settler, SettlerJob, World,
};

pub(crate) const CASTLE: u32 = 100;
pub(crate) const BARRACKS: u32 = 101;
pub(crate) const GUARD: u32 = 102;
pub(crate) const TOWER: u32 = 103;
pub(crate) const FORTRESS: u32 = 104;
pub(crate) const HUT: u32 = 105;
/// The five soldier professions.
pub(crate) const RANK: [u32; 5] = [50, 51, 52, 53, 54];
pub(crate) const HELPER: u32 = 60;
pub(crate) const SWORD: u32 = 61;
pub(crate) const SHIELD: u32 = 62;
pub(crate) const BEER: u32 = 63;
pub(crate) const COIN: u32 = 64;
pub(crate) const STONE: u32 = 65;
pub(crate) const WOODCUTTER: u32 = 66;
pub(crate) const PLANK: u32 = 67;
pub(crate) const CATAPULT: u32 = 106;
pub(crate) const P1: PlayerId = PlayerId(1);
pub(crate) const P2: PlayerId = PlayerId(2);

pub(crate) fn rules() -> Rules {
    let building = |id, size, range, radius, limit| {
        let mut t = BuildingType::new(id, size);
        t.territory_range = range;
        t.explore_radius = radius;
        t.soldier_limit = limit;
        t.worker_limit = 0;
        t
    };
    let mut castle = building(CASTLE, BuildingSize::Large, 9, 12, 0);
    castle.warehouse = true;
    let mut barracks = building(BARRACKS, BuildingSize::Medium, 8, 11, 2);
    barracks.stock_limit = Some(2);
    let mut guard = building(GUARD, BuildingSize::Medium, 9, 12, 3);
    guard.stock_limit = Some(2);
    let mut tower = building(TOWER, BuildingSize::Medium, 10, 13, 6);
    tower.stock_limit = Some(4);
    let mut fortress = building(FORTRESS, BuildingSize::Large, 11, 14, 9);
    fortress.stock_limit = Some(6);
    let hut = BuildingType::new(HUT, BuildingSize::Small);
    let mut catapult = BuildingType::new(CATAPULT, BuildingSize::Medium);
    catapult.catapult = true;
    catapult.stock_limit = Some(4);
    catapult.working_radius = 12;
    catapult.worker = Some(HELPER);
    let good = |kind, costs: Vec<(u32, u32)>| GoodRules {
        costs,
        kind,
        ..Default::default()
    };
    let mut goods = std::collections::BTreeMap::new();
    goods.insert(
        RANK[0],
        good(
            GoodKind::Settler,
            vec![(HELPER, 1), (SWORD, 1), (SHIELD, 1), (BEER, 1)],
        ),
    );
    for &r in &RANK[1..] {
        goods.insert(r, good(GoodKind::Settler, vec![]));
    }
    goods.insert(HELPER, good(GoodKind::Settler, vec![]));
    goods.insert(WOODCUTTER, good(GoodKind::Settler, vec![]));
    for g in [SWORD, SHIELD, BEER, COIN, STONE, PLANK] {
        goods.insert(g, good(GoodKind::Ware, vec![]));
    }
    let mut priorities = std::collections::BTreeMap::new();
    for g in [SWORD, SHIELD, BEER, COIN] {
        priorities.insert(g, 1);
    }
    Rules {
        building_types: vec![castle, barracks, guard, tower, fortress, hut, catapult],
        stone: Some(STONE),
        headquarters: Some(CASTLE),
        start_stock: vec![(RANK[0], 10), (HELPER, 20)],
        goods,
        transport_priorities: priorities,
        roles: crate::Roles {
            helper: Some(HELPER),
            coin: Some(COIN),
            ..Default::default()
        },
        military: MilitaryRules {
            soldiers: RANK.map(Some),
            max_health: [3, 4, 5, 6, 7],
            fighting_ticks: 17,
        },
        ..Rules::empty()
    }
}

/// A game on a flat map with one headquarters per entry.
pub(crate) fn game(width: u32, height: u32, players: &[(PlayerId, Point)]) -> World {
    let setup = GameSetup {
        players: players.to_vec(),
        local_player: P0,
        ..Default::default()
    };
    World::new_game(5, flat(width, height), rules(), &setup)
}

/// A world in which player 0 owns every field and nothing is Border, as
/// the test worlds of ECO-PLACE.
pub(crate) fn owned_world(width: u32, height: u32) -> World {
    World::with_map(5, flat(width, height), rules(), P0)
}

/// A finished building of `kind`, not occupied.
pub(crate) fn finished(world: &mut World, player: PlayerId, kind: u32, at: Point) {
    let size = world.building_types[&kind].size;
    world.put_building(player, kind, size, at, false);
    world.complete(at);
}

/// A soldier of `rank` linked to the building on `at` and present.
pub(crate) fn garrison(world: &mut World, at: Point, rank: usize, health: u32) -> usize {
    let target = world.target_of(at).expect("a building");
    let owner = world.building_at(at).expect("a building").owner;
    let id = world.add_settler(Settler {
        number: 0,
        player: owner,
        profession: RANK[rank],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(at),
        job: SettlerJob::Garrison {
            target,
            health,
            heal: 0,
        },
        timer: 0,
        carrying: None,
    });
    world
        .military
        .get_mut(&at)
        .expect("military")
        .soldiers
        .push(id);
    id
}

/// A finished building with one private present, occupied in the next
/// step's building update.
pub(crate) fn occupied(world: &mut World, player: PlayerId, kind: u32, at: Point) {
    finished(world, player, kind, at);
    garrison(world, at, 0, 3);
    world.step();
}

pub(crate) fn run(world: &mut World, ticks: u64) {
    for _ in 0..ticks {
        world.step();
    }
}

pub(crate) fn run_to(world: &mut World, tick: u64) {
    while world.tick() < tick {
        world.step();
    }
}

pub(crate) fn road_between(world: &mut World, a: Point, b: Point) {
    let (from, to) = (world.flag_of(a), world.flag_of(b));
    world.submit(Command::BuildRoad {
        player: world.building_at(a).expect("a building").owner,
        from,
        to,
    });
    world.step();
    assert!(
        world.last_results()[0].outcome.is_ok(),
        "{:?}",
        world.last_results()
    );
}

fn lost_territory(world: &World, player: PlayerId) -> usize {
    world
        .messages()
        .iter()
        .filter(|m| m.player == player && m.text == "Lost Territory.")
        .count()
}

fn occupied_messages(world: &World) -> usize {
    world
        .messages()
        .iter()
        .filter(|m| m.text == "Military building occupied!")
        .count()
}

fn owned_within(world: &World, at: Point, range: u32) -> usize {
    world
        .terrain()
        .fields()
        .filter(|&f| grid::distance(at, f) <= range && world.field_owner(f) == Some(P0))
        .count()
}

// ---- TER-territory.md ----

// TER T1: the claim comes in the first tick a soldier is present.
// spec: TER-2.1, TER-3.2, TER-3.3 (TER T1)
#[test]
fn ter_t1_claim_in_the_first_tick_a_soldier_is_present() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    finished(&mut world, P0, BARRACKS, at);
    run(&mut world, 5);
    assert_eq!(world.field_owner((35, 20)), None);
    assert!(!world.is_explored(P0, (37, 20)));
    assert_eq!(occupied_messages(&world), 0);
    garrison(&mut world, at, 0, 3);
    world.step();
    assert_eq!(occupied_messages(&world), 1);
    // Range 8 claimed, radius 11 explored.
    assert_eq!(world.field_owner((35, 20)), Some(P0));
    assert_eq!(world.field_owner((36, 20)), None);
    assert!(world.is_explored(P0, (38, 20)));
    assert!(!world.is_explored(P0, (39, 20)));
    assert!(world.military_at(at).unwrap().applied);
}

// TER T2: a second soldier changes nothing.
// spec: TER-2.1 (TER T2)
#[test]
fn ter_t2_second_soldier_claims_nothing() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    occupied(&mut world, P0, BARRACKS, at);
    let owners = world.owners.clone();
    let messages = world.messages().len();
    garrison(&mut world, at, 1, 4);
    run(&mut world, 3);
    assert_eq!(world.owners, owners);
    assert_eq!(world.messages().len(), messages);
}

// TER-2.5: a military building's construction site claims nothing and
// explores nothing.
// spec: TER-2.5
#[test]
fn a_construction_site_does_not_claim() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    let size = world.building_types[&BARRACKS].size;
    world.put_building(P0, BARRACKS, size, at, true);
    run(&mut world, 50);
    assert_eq!(world.field_owner((35, 20)), None);
    assert!(!world.is_explored(P0, (37, 20)));
    assert_eq!(occupied_messages(&world), 0);
}

// TER-1.2, 3.4: a claim takes every field within its range by lattice
// distance, its own field included, and touches nothing beyond: the enemy's
// field one step outside keeps its owner, unowned land beyond stays unowned.
// spec: TER-1.2, TER-3.4
#[test]
fn a_claim_reaches_exactly_its_range() {
    // 18 fields between the barracks and the enemy's headquarters: their
    // ranges 8 and 9 meet on the barracks' ninth ring.
    let mut world = game(80, 50, &[(P0, (20, 20)), (P1, (45, 20))]);
    let at = (27, 20);
    occupied(&mut world, P0, BARRACKS, at);
    let mut beyond_enemy = 0;
    for field in world.terrain().fields() {
        let d = grid::distance(at, field);
        if d <= 8 {
            assert_eq!(world.field_owner(field), Some(P0), "{field:?} at {d}");
        } else if d == 9 && grid::distance((20, 20), field) > 9 {
            let enemy = grid::distance((45, 20), field) <= 9;
            let expected = enemy.then_some(P1);
            assert_eq!(world.field_owner(field), expected, "{field:?}");
            beyond_enemy += usize::from(enemy);
        }
    }
    assert!(beyond_enemy > 0);
}

// TER-8.1: ownership changes only at the events of TER-2 and TER-4; no
// periodic pass recomputes it. A field taken out of the headquarters' land
// by hand stays unowned while the game runs on.
// spec: TER-8.1
#[test]
fn ownership_is_not_recomputed_on_a_timer() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let field = (24, 20);
    assert_eq!(world.field_owner(field), Some(P0));
    let index = world.terrain().index(field);
    world.owners[index] = None;
    run(&mut world, 2000);
    assert_eq!(world.field_owner(field), None);
}

// TER-4.2: what a military building explored stays explored after it is
// gone, while its land is released.
// spec: TER-4.2, TER-4.1
#[test]
fn exploration_is_not_undone() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    occupied(&mut world, P0, BARRACKS, at);
    assert!(world.is_explored(P0, (38, 20)));
    world.submit(Command::RemoveBuilding { player: P0, at });
    run(&mut world, 3);
    assert!(world.building_at(at).is_none());
    assert_eq!(world.field_owner((35, 20)), None);
    assert!(world.is_explored(P0, (38, 20)));
}

/// Two players: headquarters at (22, 20) and (50, 20); returns the world.
fn two_players() -> World {
    game(80, 50, &[(P0, (22, 20)), (P1, (50, 20))])
}

// TER T3: the weaker claim keeps the field the stronger one has.
// spec: TER-3.1, TER-3.2, TER-3.3 (TER T3)
#[test]
fn ter_t3_strength_rule_keeps_the_field() {
    let mut world = two_players();
    occupied(&mut world, P0, GUARD, (30, 20));
    assert_eq!(world.field_owner((36, 20)), Some(P0));
    occupied(&mut world, P1, BARRACKS, (42, 20));
    // Distance 6 from both: 9/36 against 8/36.
    assert_eq!(world.field_owner((36, 20)), Some(P0));
    // Nearer to the barracks: 8/25 against 9/49.
    assert_eq!(world.field_owner((37, 20)), Some(P1));
    assert_eq!(lost_territory(&world, P0), 1);
}

// TER T4: within 2 of the claiming building the field is taken outright.
// spec: TER-3.2, TER-3.3 (TER T4)
#[test]
fn ter_t4_outright_within_two() {
    let mut world = two_players();
    // Guard house range 9 from (32, 20) reaches (41, 20).
    occupied(&mut world, P0, GUARD, (32, 20));
    assert_eq!(world.field_owner((41, 20)), Some(P0));
    assert_eq!(lost_territory(&world, P0), 0);
    occupied(&mut world, P1, BARRACKS, (43, 20));
    assert_eq!(world.field_owner((41, 20)), Some(P1));
    assert!(lost_territory(&world, P0) >= 1);
}

// TER T5: the only claimant burns: its land is released without messages.
// spec: TER-4.1, TER-5.1 (TER T5)
#[test]
fn ter_t5_release_of_the_only_claimant() {
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    assert_eq!(owned_within(&world, at, 8), 217);
    world.submit(Command::RemoveBuilding { player: P0, at });
    world.step();
    assert_eq!(owned_within(&world, at, 8), 0);
    assert_eq!(lost_territory(&world, P0), 0);
    // Border on the ring of owned fields around the hole, inside the
    // recomputed 21 x 21 square.
    for field in world.terrain().fields() {
        let d = grid::distance(at, field);
        assert_eq!(
            world.terrain().has(field, state::BORDER),
            d == 9,
            "{field:?} at {d}"
        );
    }
}

// TER T6: with a second claimant the shared fields stay.
// spec: TER-4.1 (TER T6)
#[test]
fn ter_t6_release_recomputes_over_the_others() {
    let mut world = owned_world(60, 50);
    let (a, b) = ((26, 25), (32, 25));
    occupied(&mut world, P0, BARRACKS, a);
    occupied(&mut world, P0, BARRACKS, b);
    world.submit(Command::RemoveBuilding { player: P0, at: a });
    world.step();
    for field in world.terrain().fields() {
        if grid::distance(a, field) <= 8 {
            let expected = grid::distance(b, field) <= 8;
            assert_eq!(world.field_owner(field) == Some(P0), expected, "{field:?}");
        }
    }
}

// TER T7: buildings on land that is lost or becomes Border are removed.
// spec: TER-6.1, TER-6.2 (TER T7)
#[test]
fn ter_t7_buildings_on_lost_land_are_removed() {
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    finished(&mut world, P0, HUT, (35, 25));
    // Distance 9 from the barracks: the new Border ring.
    finished(&mut world, P0, HUT, (39, 25));
    // Distance 12: stays.
    finished(&mut world, P0, HUT, (42, 25));
    run(&mut world, 3);
    assert!(world.building_at((35, 25)).is_some());
    world.submit(Command::RemoveBuilding { player: P0, at });
    run(&mut world, 3);
    assert!(world.building_at((35, 25)).is_none());
    assert!(world.building_at((39, 25)).is_none());
    assert!(world.building_at((42, 25)).is_some());
}

// TRN-FREE T49 (TRN-FREE-6.4a): a building removed because its land is lost
// (TER-6.2, before the settlers' part of the tick) sends its worker home from
// the removal tick R itself: the going-home state from R, standing R, R + 1 and
// R + 2, the walk home at progress 0 in R + 3. (A removal after the settlers'
// part, the computer player's, gives the tick after, TRN-FREE T28.)
// spec: TRN-FREE-6.4a (TRN-FREE T49), TER-6.2
#[test]
fn trn_free_t49_a_worker_of_lost_land_goes_home_from_the_removal_tick() {
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker: Walker::new(hut),
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::Off,
        },
        timer: 0,
        carrying: None,
    });
    run(&mut world, 3);
    world.submit(Command::RemoveBuilding { player: P0, at });
    let mut removed = None;
    for _ in 0..10 {
        world.step();
        if world.building_at(hut).is_none() {
            // The tick just run (the counter is raised after it).
            removed = Some(world.tick() - 1);
            break;
        }
    }
    let r = removed.expect("the hut goes with the land");
    let s = world.settlers[worker].as_ref().expect("the worker");
    assert!(
        matches!(s.job, SettlerJob::Leaving { at, .. } if at == r),
        "going home from R = {r}: {:?}",
        s.job
    );
    for tick in ["R + 1", "R + 2"] {
        world.step();
        let s = world.settlers[worker].as_ref().unwrap();
        assert!(!s.walker.has_walk(), "it stands in {tick}");
    }
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "R + 3: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
}

// TRN-FREE T50 (TRN-FREE-6.4a): a worker on a free walk (back to his building's
// flag from his work) when he is sent home does not stop after the step in
// progress: he walks every step of it, and from its arrival tick A stands in A
// and A + 1 and orders his walk home in A + 2.
// spec: TRN-FREE-6.4a (TRN-FREE T50)
#[test]
fn trn_free_t50_a_worker_on_a_free_walk_completes_it() {
    let mut world = owned_world(60, 50);
    occupied(&mut world, P0, BARRACKS, (30, 25));
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let mut walker = Walker::new((30, 28));
    let path = [(31, 28), (32, 28), (33, 28), (34, 28)];
    walker.walk(path);
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker,
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::Back { score: 0 },
        },
        timer: 0,
        carrying: None,
    });
    world.step();
    world.step();
    let w = &world.settlers[worker].as_ref().unwrap().walker;
    assert!(
        w.next.is_some() && !w.path.is_empty(),
        "a step in progress, more to go"
    );
    world.submit(Command::RemoveBuilding {
        player: P0,
        at: hut,
    });
    let mut arrival = None;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[worker].as_ref().expect("the worker");
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
        if !s.walker.is_walking() {
            arrival = Some(s.walker.at);
            break;
        }
    }
    assert_eq!(arrival, Some((34, 28)), "the whole walk, A");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(!s.walker.has_walk(), "it stands in A + 1");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "A + 2: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
}

// TRN-FREE T70 (TRN-FREE-6.4a (a)): a worker standing at his work off his
// field's point when his hut goes with the land: going home from T, the fine
// walk back to his field's point at progress 0 in T + 1, then the walk home in
// the tick after its arrival; not from the point at once.
// spec: TRN-FREE-6.4a (TRN-FREE T70)
#[test]
fn trn_free_t70_a_worker_at_his_work_walks_back_to_the_point_first() {
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let field = (34, 28);
    let point = grid::field_sample(field);
    let stand = (point.0 - 3, point.1);
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker: Walker::new(field),
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::TakeWare {
                second: false,
                stand: Some(stand),
            },
        },
        timer: 10_000,
        carrying: None,
    });
    world.submit(Command::RemoveBuilding { player: P0, at });
    while world.building_at(hut).is_some() {
        world.step();
        assert!(world.tick() < 10);
    }
    let fine = |w: &World| {
        let s = w.settlers[worker].as_ref().unwrap();
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
        w.fine_position(s).map(|f| (f.at, f.next, f.progress_bits))
    };
    // T: standing at his work.
    assert_eq!(fine(&world), Some((stand, None, 0)));
    // T + 1: the fine walk, at progress 0.
    world.step();
    let first = (stand.0 + 1, stand.1);
    assert_eq!(fine(&world), Some((stand, Some(first), 0)));
    // On the point, then the walk home from the tick after.
    for _ in 0..200 {
        world.step();
        assert!(!world.settlers[worker].as_ref().unwrap().walker.has_walk());
        if fine(&world).is_none_or(|f| f.1.is_none()) {
            break;
        }
    }
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "the walk home ordered");
    assert_eq!((s.walker.at, s.walker.progress_bits), (field, 0));
}

// TRN-FREE T74 (TRN-FREE-6.4b): a worker on his fine approach when his hut goes
// with the land: going home from then on, he walks the approach to its end,
// then back to his field's point, each walk starting at progress 0, and the
// walk home follows in the tick after his arrival.
// spec: TRN-FREE-6.4b (TRN-FREE T74)
#[test]
fn trn_free_t74_a_worker_on_his_approach_walks_it_to_its_end() {
    use crate::movement::LatticeWalk;
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let field = (34, 28);
    let point = grid::field_sample(field);
    let end = (point.0 - 2, point.1);
    let speed = world.settings.settler_speed;
    let mut walk = LatticeWalk::new(&world.terrain, speed, point, end);
    for _ in 0..5 {
        walk.advance(&world.terrain, speed);
    }
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker: Walker::new(field),
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::Approach {
                spot: (33, 28),
                walk: Some(walk),
            },
        },
        timer: 10_000,
        carrying: None,
    });
    world.delete_building_as(hut, true);
    // The ticks he is on each sample, while walking out and back.
    let mut path = vec![point];
    let mut turn = None;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[worker].as_ref().unwrap();
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
        let Some(f) = world.fine_position(s) else {
            path.push(point);
            break;
        };
        if path.last() != Some(&f.at) {
            path.push(f.at);
            if f.at == end {
                turn = Some((f.next, f.progress_bits));
            }
        }
    }
    let middle = (point.0 - 1, point.1);
    assert_eq!(path, [point, middle, end, middle, point]);
    assert_eq!(turn, Some((Some(middle), 0)), "back at progress 0");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "the walk home");
    assert_eq!((s.walker.at, s.walker.progress_bits), (field, 0));
}

// TRN-FREE T77 (TRN-FREE-6.4b): a worker on his fine walk back to his field's
// point when his hut goes with the land walks it on to its end without a
// break, arrives on the point in A, stands in A and A + 1 and walks home at
// progress 0 in A + 2.
// spec: TRN-FREE-6.4b (TRN-FREE T77)
#[test]
fn trn_free_t77_a_worker_on_his_walk_back_walks_it_to_its_end() {
    use crate::movement::LatticeWalk;
    let mut world = owned_world(60, 50);
    occupied(&mut world, P0, BARRACKS, (30, 25));
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let field = (34, 28);
    let point = grid::field_sample(field);
    let start = (point.0 - 2, point.1);
    let speed = world.settings.settler_speed;
    let mut walk = LatticeWalk::new(&world.terrain, speed, start, point);
    for _ in 0..5 {
        walk.advance(&world.terrain, speed);
    }
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker: Walker::new(field),
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::Return {
                stand: start,
                score: 0,
                walk: Some(walk),
            },
        },
        timer: 0,
        carrying: None,
    });
    world.delete_building_as(hut, true);
    let middle = (point.0 - 1, point.1);
    let mut path = vec![start];
    let mut arrived = false;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[worker].as_ref().unwrap();
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
        assert!(!s.walker.has_walk(), "no walk home before A + 2");
        let f = world.fine_position(s);
        let at = f.map_or(point, |f| f.at);
        if path.last() != Some(&at) {
            path.push(at);
        }
        if f.is_none_or(|f| f.at == point && f.next.is_none()) {
            arrived = true;
            break;
        }
    }
    assert!(arrived);
    assert_eq!(
        path,
        [start, middle, point],
        "on along the walk, no restart"
    );
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(!s.walker.has_walk(), "standing in A + 1");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "the walk home in A + 2");
    assert_eq!((s.walker.at, s.walker.progress_bits), (field, 0));
}

// TRN-FREE T55 (TRN-FREE-6.4a, a walk ordered, not yet begun): a worker whose
// walk was ordered in an earlier tick (its first step set, at progress 0, not
// yet advanced) when he is sent home counts as moving: he finishes that first
// step, and only that step, stands in its arrival tick A and A + 1 and orders
// his walk home in A + 2; he is not taken as standing (R6: player 2's farmer
// 21749, his walk out ordered in counter 23684, the farm gone in 23685; on (40,
// 19) in 23707, home from 23709).
// spec: TRN-FREE-6.4a (TRN-FREE T55)
#[test]
fn trn_free_t55_a_walk_ordered_not_begun_counts_as_moving() {
    let mut world = owned_world(60, 50);
    occupied(&mut world, P0, BARRACKS, (30, 25));
    let hut = (35, 25);
    finished(&mut world, P0, HUT, hut);
    let target = world.target_of(hut).unwrap();
    let mut walker = Walker::new((30, 28));
    walker.walk([(31, 28), (32, 28), (33, 28), (34, 28)]);
    let worker = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Workers,
        walker,
        job: SettlerJob::Worker {
            target,
            work: crate::production::Work::Back { score: 0 },
        },
        timer: 0,
        carrying: None,
    });
    let w = &world.settlers[worker].as_ref().unwrap().walker;
    assert!(
        w.next.is_none() && w.first_step().is_some(),
        "ordered, not begun"
    );
    world.submit(Command::RemoveBuilding {
        player: P0,
        at: hut,
    });
    let mut arrival = None;
    for _ in 0..200 {
        world.step();
        let s = world.settlers[worker].as_ref().expect("the worker");
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
        if !s.walker.is_walking() {
            arrival = Some(s.walker.at);
            break;
        }
    }
    assert_eq!(arrival, Some((31, 28)), "the first step only, A");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(!s.walker.has_walk(), "it stands in A + 1");
    world.step();
    let s = world.settlers[worker].as_ref().unwrap();
    assert!(s.walker.has_walk(), "A + 2: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
    assert_eq!(s.walker.at, (31, 28), "from the first step's field");
}

// TER T8: a flag on a field that becomes Border goes with its roads.
// spec: TER-6.3, TER-6.4 (TER T8)
#[test]
fn ter_t8_flags_on_border_fields_are_removed() {
    let mut world = owned_world(60, 50);
    let at = (30, 25);
    occupied(&mut world, P0, BARRACKS, at);
    assert_eq!(flag(&mut world, (39, 25)), Ok(()));
    assert_eq!(flag(&mut world, (42, 25)), Ok(()));
    road(&mut world, (39, 25), (42, 25)).unwrap();
    assert!(world.roads().count() == 1);
    world.submit(Command::RemoveBuilding { player: P0, at });
    run(&mut world, 2);
    assert_eq!(world.flag_at((39, 25)), None);
    assert_eq!(world.roads().count(), 0);
    assert_eq!(world.flag_at((42, 25)), Some(P0));
    assert!(!world.terrain().has((40, 25), state::STREET));
}

// TER T9: a road over land that becomes foreign is removed during the claim.
// spec: TER-5.3, TER-5.4, TER-6.3 (TER T9)
#[test]
fn ter_t9_roads_over_foreign_land_are_removed() {
    let mut world = owned_world(60, 50);
    assert_eq!(flag(&mut world, (22, 25)), Ok(()));
    assert_eq!(flag(&mut world, (28, 25)), Ok(()));
    road(&mut world, (22, 25), (28, 25)).unwrap();
    assert_eq!(world.roads().count(), 1);
    // Player 1 occupies a barracks 5 fields east of the road's end.
    occupied(&mut world, P1, BARRACKS, (33, 25));
    assert_eq!(world.field_owner((25, 25)), Some(P1));
    assert_eq!(world.roads().count(), 0);
    assert!(!world.terrain().has((25, 25), state::STREET));
    // The flag on foreign land goes in the roads update.
    assert_eq!(world.flag_at((28, 25)), None);
    assert!(world.have_met(P0, P1));
}

// TER T10, T11: the Border bit.
// spec: TER-5.1 (TER T10, T11)
#[test]
fn ter_t10_t11_border_state() {
    let mut world = owned_world(40, 40);
    let at = (6, 20);
    occupied(&mut world, P0, BARRACKS, at);
    // All of the map is player 0's: only the outer ring of the map is
    // Border by the off-map neighbour rule, inside the recomputed square.
    assert!(world.terrain().has((0, 20), state::BORDER));
    assert!(!world.terrain().has((4, 20), state::BORDER));
    assert!(!world.terrain().has((14, 20), state::BORDER));
    let mut world = game(60, 50, &[(P0, (30, 25))]);
    assert!(world.terrain().has((39, 25), state::BORDER));
    assert!(!world.terrain().has((38, 25), state::BORDER));
    let _ = &mut world;
}

// TER T12: an upgrade claims again with the new range at once.
// spec: TER-2.3 (TER T12)
#[test]
fn ter_t12_upgrade_claims_again() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    occupied(&mut world, P0, BARRACKS, at);
    assert_eq!(world.field_owner((36, 20)), None);
    world.change_building_type(at, GUARD);
    assert_eq!(world.field_owner((36, 20)), Some(P0));
    assert!(world.is_explored(P0, (39, 20)));
}

// TER-6.2: a construction site on lost land is removed as well.
#[test]
fn ter_6_2_a_site_on_foreign_land_is_removed() {
    let mut world = owned_world(40, 40);
    let site = (20, 20);
    world.put_building(P0, HUT, BuildingSize::Small, site, true);
    world.step();
    assert!(world.building_at(site).is_some());
    let index = world.terrain().index(site);
    world.owners[index] = Some(P1);
    world.step();
    assert!(world.building_at(site).is_none());
}

// ---- MIL-soldiers.md ----

use crate::{Requester, SOLDIER_RANKS};

const HQ: Point = (20, 20);

/// A game with one headquarters that keeps no soldiers outside its stock.
fn quiet_game() -> World {
    let mut world = game(80, 40, &[(P0, HQ)]);
    world.military.get_mut(&HQ).unwrap().castle = [0; SOLDIER_RANKS];
    world
}

fn military_requests(world: &World, player: PlayerId) -> usize {
    world
        .requests(player)
        .iter()
        .filter(|r| matches!(r.requester, Requester::Military(_)))
        .count()
}

fn ranks_of(world: &World, at: Point) -> Vec<usize> {
    world.garrison(at).iter().map(|s| s.rank).collect()
}

fn set_stock(world: &mut World, at: Point, goods: &[(u32, u32)]) {
    let warehouse = world.warehouses.get_mut(&at).unwrap();
    warehouse.stock = goods.to_vec();
}

fn stock_of(world: &World, at: Point, good: u32) -> u32 {
    world.warehouse(at).unwrap().count(good)
}

// MIL-SOL T1: far from enemies a guard house wants one soldier, once.
// spec: MIL-SOL-3.3, MIL-SOL-4.1, MIL-SOL-4.3, MIL-SOL-4.7 (MIL T1), ECO-REQ-1.5
#[test]
fn mil_t1_one_request_when_no_enemy() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    run_to(&mut world, 21);
    assert_eq!(military_requests(&world, P0), 1, "filed in tick 20");
    // The headquarters has just sent the road's carrier: its 30-tick
    // cooldown (ECO-REQ-3.7) holds the soldier back.
    run_to(&mut world, 60);
    assert_eq!(military_requests(&world, P0), 0, "served");
    assert_eq!(world.military_at(at).unwrap().soldiers.len(), 1);
    run_to(&mut world, 100);
    assert_eq!(military_requests(&world, P0), 0);
    assert_eq!(world.military_at(at).unwrap().soldiers.len(), 1);
}

// A soldier is linked to his building from the tick he is sent: the open
// request goes and the building lists him while he is still on the road,
// and it lists the same soldier once he has come in.
// spec: MIL-SOL-2.2, MIL-SOL-4.1
#[test]
fn a_sent_soldier_is_listed_on_his_way() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    run_to(&mut world, 21);
    assert_eq!(military_requests(&world, P0), 1);
    assert!(world.military_at(at).unwrap().soldiers.is_empty());
    while military_requests(&world, P0) == 1 {
        assert!(world.tick() < 100, "never served");
        world.step();
    }
    let listed = world.military_at(at).unwrap().soldiers.clone();
    assert_eq!(listed.len(), 1);
    let id = listed[0];
    assert_ne!(world.settlers[id].as_ref().unwrap().walker.at, at);
    run(&mut world, 600);
    assert_eq!(world.military_at(at).unwrap().soldiers, [id]);
    assert_eq!(world.settlers[id].as_ref().unwrap().walker.at, at);
}

// A destroyed building's soldier loses his link to it in the removal and goes
// home by road to the nearest warehouse that takes him: back in the
// headquarters' stock.
// spec: MIL-CON-4.2, TRN-FREE-6.4
#[test]
fn a_destroyed_buildings_soldier_goes_home() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    let id = garrison(&mut world, at, 0, 3);
    world.step();
    let before = stock_of(&world, HQ, RANK[0]);
    world.remove_with_remains(at);
    world.step();
    let s = world.settlers[id].as_ref().expect("still out");
    assert!(matches!(s.job, SettlerJob::Leaving { .. }), "{:?}", s.job);
    for _ in 0..600 {
        if world.settlers[id].is_none() {
            break;
        }
        world.step();
    }
    assert!(world.settlers[id].is_none(), "not home");
    assert_eq!(stock_of(&world, HQ, RANK[0]), before + 1);
}

// A professional keeps his profession: the woodcutter of a removed hut goes
// home and is stored again as a woodcutter, not turned back into a helper.
// spec: ECO-PROF-1.2, MIL-CON-4.2
#[test]
fn a_removed_huts_woodcutter_stays_a_woodcutter() {
    let mut world = quiet_game();
    let hut_type = world.building_types.get_mut(&HUT).unwrap();
    hut_type.worker = Some(WOODCUTTER);
    hut_type.worker_limit = 1;
    let hut = (26, 20);
    finished(&mut world, P0, HUT, hut);
    road_between(&mut world, hut, HQ);
    world.warehouses.get_mut(&HQ).unwrap().stock = vec![(WOODCUTTER, 1), (HELPER, 5)];
    for _ in 0..600 {
        if world.building_at(hut).unwrap().workers == 1 {
            break;
        }
        world.step();
    }
    assert_eq!(world.building_at(hut).unwrap().workers, 1, "never came");
    assert_eq!(stock_of(&world, HQ, WOODCUTTER), 0);
    let helpers = stock_of(&world, HQ, HELPER);
    world.remove_with_remains(hut);
    for _ in 0..600 {
        if stock_of(&world, HQ, WOODCUTTER) == 1 {
            break;
        }
        world.step();
    }
    assert_eq!(stock_of(&world, HQ, WOODCUTTER), 1, "not home");
    assert_eq!(stock_of(&world, HQ, HELPER), helpers);
}

// TRN-FREE T52 (TRN-FREE-6.4): all three tries also on a flag: a settler whose
// home search runs on a flag with no road finds no warehouse by the road try
// (1); try 2 or 3 follows in the same tick, a free walk to the warehouse's
// network flag at progress 0, and no wander step (no draw).
// spec: TRN-FREE-6.4 (TRN-FREE T52)
#[test]
fn trn_free_t52_on_a_flag_without_roads_the_free_walk_follows() {
    let mut world = quiet_game();
    let lone = (27, 22);
    world.submit(Command::PlaceFlag {
        player: P0,
        at: lone,
    });
    world.step();
    assert_eq!(world.flag_at(lone), Some(P0));
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(lone),
        job: SettlerJob::Leaving {
            step: crate::LeavingStep::Search,
            at: 0,
            stand: None,
            health: Some(3),
        },
        timer: 0,
        carrying: None,
    });
    let draws = world.rng().draws();
    world.step();
    let s = world.settlers[id].clone().expect("the settler");
    assert!(
        matches!(
            s.job,
            SettlerJob::Leaving {
                step: crate::LeavingStep::ToFlag,
                ..
            }
        ),
        "a free walk to the network flag: {:?}",
        s.job
    );
    assert_eq!(s.walker.destination(), world.flag_of(HQ));
    assert_eq!(s.walker.progress_bits, 0);
    assert!(
        world.rng().draws() > draws,
        "the free walk's draws (TRN-FREE-2), not a wander step"
    );
}

// TRN-FREE T67 (TRN-FREE-6.4): at the end of a walk home on a flag, only the
// building north-west and whether its type is a warehouse type count: a settler
// on the flag of a castle site steps into the site at once (no standing tick),
// and with no finished warehouse of his own within field distance 1 he dies on
// the site's field instead of being taken in.
// spec: TRN-FREE-6.4 (TRN-FREE T67), TRN-CARRY-7.1
#[test]
fn trn_free_t67_a_walk_home_ending_at_a_warehouse_site() {
    let mut world = quiet_game();
    let site = (26, 24);
    let size = world.building_types[&CASTLE].size;
    world.put_building(P0, CASTLE, size, site, true);
    let flag = world.flag_of(site);
    assert_eq!(world.flag_at(flag), Some(P0));
    let start = world.terrain.neighbour(flag, 0).unwrap();
    let mut walker = Walker::new(start);
    walker.walk([flag]);
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: HELPER,
        list: crate::SettlerList::Constructors,
        walker,
        job: SettlerJob::Leaving {
            step: crate::LeavingStep::ToFlag,
            at: 0,
            stand: None,
            health: None,
        },
        timer: 0,
        carrying: None,
    });
    let helpers = world.warehouse(HQ).unwrap().count(HELPER);
    let s = |world: &World| world.settlers[id].clone();
    while s(&world).unwrap().walker.at != flag {
        world.step();
        assert!(world.tick() < 200, "reaches the flag");
    }
    // His arrival tick: the step into the site is ordered at progress 0.
    let now = s(&world).unwrap();
    assert!(
        matches!(now.job, SettlerJob::Home { target } if target.at == site),
        "{:?}",
        now.job
    );
    assert_eq!(now.walker.destination(), site);
    let mut dying = None;
    for _ in 0..200 {
        world.step();
        match s(&world) {
            Some(now) if matches!(now.job, SettlerJob::Dying { .. }) => {
                assert_eq!(now.walker.at, site, "dies on the site's field");
                dying.get_or_insert(world.tick());
            }
            Some(_) => assert!(dying.is_none(), "dying to the end"),
            None => break,
        }
    }
    assert!(dying.is_some(), "he dies");
    assert!(s(&world).is_none(), "gone");
    assert_eq!(world.warehouse(HQ).unwrap().count(HELPER), helpers);
}

/// TRN-FREE T67's other cases: a helper of P0 walks home onto the flag of the
/// warehouse-type building on (26, 24) of `owner` (`done` or a site),
/// with a finished storehouse of his own on `near`; `released`: at the end
/// of a released carrier's free walk. Whether he stepped into the building
/// at once, whether he died, and the helpers his player's warehouses gained.
fn walk_home_onto(
    owner: PlayerId,
    done: bool,
    near: Option<Point>,
    released: bool,
) -> (bool, bool, i64) {
    let mut world = quiet_game();
    let site = (26, 24);
    let size = world.building_types[&CASTLE].size;
    world.put_building(owner, CASTLE, size, site, !done);
    if done {
        // On its owner's land, its field and its flag's.
        for f in [site, world.flag_of(site)] {
            let index = world.terrain.index(f);
            world.owners[index] = Some(owner);
        }
        world.put_flag(owner, world.flag_of(site));
        world.complete(site);
    }
    let flag = world.flag_of(site);
    if let Some(at) = near {
        finished(&mut world, P0, CASTLE, at);
    }
    let start = world.terrain.neighbour(flag, 0).unwrap();
    let mut walker = Walker::new(start);
    walker.walk([flag]);
    let job = if released {
        SettlerJob::Released {
            carrier: 0,
            step: crate::ReleasedStep::ToFlag,
        }
    } else {
        SettlerJob::Leaving {
            step: crate::LeavingStep::ToFlag,
            at: 0,
            stand: None,
            health: None,
        }
    };
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: HELPER,
        list: crate::SettlerList::Constructors,
        walker,
        job,
        timer: 0,
        carrying: None,
    });
    let helpers = |w: &World| -> i64 {
        let own = w.buildings().filter(|b| b.owner == P0);
        own.filter_map(|b| w.warehouse(b.at))
            .map(|h| i64::from(h.count(HELPER)))
            .sum()
    };
    let before = helpers(&world);
    let (mut stepped_in, mut died) = (false, false);
    for _ in 0..1_000 {
        world.step();
        let Some(s) = world.settlers[id].as_ref() else {
            break;
        };
        stepped_in |= matches!(s.job, SettlerJob::Home { target } if target.at == site);
        died |= matches!(s.job, SettlerJob::Dying { .. });
    }
    assert!(world.settlers[id].is_none(), "taken in or dead");
    (stepped_in, died, helpers(&world) - before)
}

// TRN-FREE T67 (TRN-FREE-6.4), the other cases: whose the building is is not
// asked either, so he steps into another player's finished storehouse and dies
// there; with a finished warehouse of his own on a neighbour of the building's
// field he is taken in (one helper more), whatever he entered; and the same at
// the end of a released carrier's free walk.
// spec: TRN-FREE-6.4 (TRN-FREE T67)
#[test]
fn trn_free_t67_another_players_storehouse_and_an_own_one_beside_it() {
    let beside = Some((25, 24));
    for released in [false, true] {
        let case = |owner, done, near| walk_home_onto(owner, done, near, released);
        assert_eq!(case(P1, true, None), (true, true, 0), "released {released}");
        assert_eq!(
            case(P0, false, None),
            (true, true, 0),
            "released {released}"
        );
        assert_eq!(
            case(P0, false, beside),
            (true, false, 1),
            "released {released}"
        );
        assert_eq!(
            case(P1, true, beside),
            (true, false, 1),
            "released {released}"
        );
    }
}

// TRN-FREE T51 (TRN-FREE-6.4a): a reinforcement still on his walk out of the
// warehouse (to its own flag) when the building he goes to is removed is not
// sent home then: he walks on to the flag; in the update that walk ends there
// (A) he finds his target gone and shows the going-home state; he stands in A
// .. A + 3 and starts home at progress 0 in A + 4 (built as going home from A,
// T = A; on the warehouse's own flag the home search of A + 3 orders a walk
// with no step, TRN-FREE-6.4c, which gives the fourth standing tick).
// spec: TRN-FREE-6.4a (TRN-FREE T51)
#[test]
fn trn_free_t51_a_reinforcement_walks_out_to_the_flag_first() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    let mut id = None;
    while id.is_none() {
        world.step();
        assert!(world.tick() < 100, "the soldier is sent");
        id = world
            .settlers()
            .find(|(_, s)| matches!(s.job, SettlerJob::ToMilitary { .. }))
            .map(|(i, _)| i);
    }
    let id = id.unwrap();
    world.submit(Command::RemoveBuilding { player: P0, at });
    let flag = world.flag_of(HQ);
    let s = |world: &World| world.settlers[id].clone().expect("the soldier");
    let mut a = false;
    for _ in 0..100 {
        world.step();
        let x = s(&world);
        if x.walker.at == flag {
            a = true;
            break;
        }
        assert!(
            matches!(x.job, SettlerJob::ToMilitary { .. }),
            "on his walk out: {:?}",
            x.job
        );
    }
    assert!(a, "he reaches the warehouse's flag");
    let x = s(&world);
    assert!(
        matches!(x.job, SettlerJob::Leaving { .. }),
        "A: {:?} {:?}",
        x.job,
        x.walker
    );
    assert!(!x.walker.has_walk(), "A: his walk stopped there");
    for tick in ["A + 1", "A + 2", "A + 3"] {
        world.step();
        let x = s(&world);
        assert_eq!(x.walker.at, flag);
        assert!(!x.walker.has_walk(), "he stands in {tick}");
    }
    world.step();
    let x = s(&world);
    assert!(x.walker.has_walk(), "A + 4: the walk home");
    assert_eq!(x.walker.progress_bits, 0);
}

// TRN-FREE T75 (6.5 (h), 6.3 soldier): a soldier on his road walk to a
// military building whose road is removed under his step finishes the step;
// the field reached has no road mark, so his walk ends there (A), and he goes
// home by 6.4a with T = A: standing in A, A + 1 and A + 2, his walk home at
// progress 0 in A + 3 (the catapult game's soldier 33046).
// spec: TRN-FREE-6.5 (TRN-FREE T75), TRN-FREE-6.3, TRN-FREE-6.4a
#[test]
fn trn_free_t75_a_road_walk_ends_on_a_field_without_its_road() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    let mut id = None;
    while id.is_none() {
        world.step();
        assert!(world.tick() < 100, "the soldier is sent");
        id = world
            .settlers()
            .find(|(_, s)| matches!(s.job, SettlerJob::ToMilitary { .. }))
            .map(|(i, _)| i);
    }
    let id = id.unwrap();
    let s = |world: &World| world.settlers[id].clone().expect("the soldier");
    // On a step onto an inner field of the road.
    let road = loop {
        world.step();
        assert!(world.tick() < 300, "on the road");
        let w = s(&world).walker;
        let inner = w
            .next
            .filter(|&f| world.flag_at(f).is_none())
            .and_then(|f| world.road_at(f).map(|_| f));
        if let Some(f) = inner {
            break world.streets[world.terrain.index(f)].unwrap();
        }
    };
    world.remove_road(road);
    while s(&world).walker.next.is_some() {
        world.step();
        assert!(world.tick() < 600, "he reaches a field");
    }
    let x = s(&world);
    assert!(
        matches!(x.job, SettlerJob::Leaving { .. }),
        "A: {:?} {:?}",
        x.job,
        x.walker
    );
    let a = x.walker.at;
    for tick in ["A + 1", "A + 2"] {
        world.step();
        let x = s(&world);
        assert_eq!(x.walker.at, a);
        assert!(!x.walker.has_walk(), "he stands in {tick}");
    }
    world.step();
    let x = s(&world);
    assert!(x.walker.has_walk(), "A + 3: the walk home");
    assert_eq!((x.walker.at, x.walker.progress_bits), (a, 0));
}

// AI-MIL T35, T36 (AI-MIL-5.4 "def as built, restated"): the computer player's
// def is the building's whole soldier list: one inside, one out attacking (he
// stays on the list), one still walking to the flag from a warehouse and one on
// his step in all count (AI-MIL T33's "from the arrival at the flag" is withdrawn).
// spec: AI-MIL-5.4 (AI-MIL T35, T36)
#[test]
fn ai_mil_t36_def_counts_the_whole_list() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    garrison(&mut world, at, 0, 3);
    let out = garrison(&mut world, at, 0, 3);
    let home = world.target_of(at).unwrap();
    world.settlers[out].as_mut().unwrap().job = SettlerJob::Attack {
        home,
        health: 3,
        step: crate::AttackStep::Walking,
    };
    assert_eq!(world.listed_soldiers(at), 2, "inside and out attacking");
    let flag = world.flag_of(at);
    let coming = |world: &mut World, walker: Walker| {
        let id = world.add_settler(Settler {
            number: 0,
            player: P0,
            profession: RANK[0],
            list: crate::SettlerList::Soldiers,
            walker,
            job: SettlerJob::ToMilitary {
                target: home,
                health: 3,
                returning: false,
            },
            timer: 0,
            carrying: None,
        });
        world.military.get_mut(&at).unwrap().soldiers.push(id);
        id
    };
    let mut to_flag = Walker::new((24, 19));
    to_flag.walk([(25, 19), flag, at]);
    to_flag.next = Some((25, 19));
    to_flag.path.pop_front();
    coming(&mut world, to_flag);
    assert_eq!(world.listed_soldiers(at), 3, "walking in counts (T36)");
    let mut stepping = Walker::new(flag);
    stepping.walk([at]);
    stepping.next = Some(at);
    stepping.path.clear();
    coming(&mut world, stepping);
    assert_eq!(world.listed_soldiers(at), 4, "on his step in");
}

// MIL-SOL-2.4: a soldier whose building no longer holds him when he steps onto
// its field is not let in; he looks for a warehouse at once, from that field,
// without the going-home steps of a walk that ended short (TRN-FREE-6.3).
// spec: MIL-SOL-2.4, TRN-FREE-6.3
#[test]
fn a_soldier_no_longer_listed_on_arrival_goes_home_at_once() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    let flag = world.flag_of(at);
    let coming = |world: &World| {
        world
            .settlers()
            .find(|(_, s)| matches!(s.job, SettlerJob::ToMilitary { .. }))
            .map(|(id, s)| (id, s.walker.clone()))
    };
    let id = loop {
        world.step();
        assert!(world.tick() < 1000, "the soldier comes");
        if let Some((id, w)) = coming(&world) {
            if w.at == flag && w.next == Some(at) {
                break id;
            }
        }
    };
    world
        .military
        .get_mut(&at)
        .unwrap()
        .soldiers
        .retain(|&s| s != id);
    let job = |world: &World| world.settlers[id].as_ref().map(|s| s.job.clone());
    while matches!(job(&world), Some(SettlerJob::ToMilitary { .. })) {
        world.step();
        assert!(world.tick() < 1100, "he arrives");
    }
    let s = world.settlers[id].as_ref().expect("still out");
    assert_eq!(s.walker.at, at);
    assert!(matches!(s.job, SettlerJob::Home { .. }), "{:?}", s.job);
    assert!(!world.military_at(at).unwrap().soldiers.contains(&id));
}

// MIL-SOL-4.7a: the soldier sent for the request stands in its creation
// tick on the headquarters' door field (its walk not started), takes its
// first step in the next tick, ends its road walk exactly on the guard
// house's flag and starts the step inside from there at progress 0.
// spec: MIL-SOL-4.7a, MIL-SOL-4.7, ECO-WORK-3.8a, ECO-WORK-3.8c
#[test]
fn the_soldier_stands_in_its_first_tick_and_stops_on_the_flag() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, GUARD, at);
    road_between(&mut world, at, HQ);
    let door = world.door_field(HQ);
    let soldier = |world: &World| {
        world
            .settlers()
            .find(|(_, s)| matches!(s.job, SettlerJob::ToMilitary { .. }))
            .map(|(_, s)| s.walker.clone())
    };
    while soldier(&world).is_none() {
        world.step();
        assert!(world.tick() < 100, "the soldier is sent");
    }
    let first = soldier(&world).unwrap();
    assert_eq!((first.at, first.next, first.progress()), (door, None, 0.0));
    world.step();
    let second = soldier(&world).unwrap();
    assert_eq!(second.at, door);
    assert!(second.next.is_some() && second.progress() > 0.0);
    // On the guard house's flag point, the step inside at progress 0.
    let flag = world.flag_of(at);
    let mut on_flag = None;
    while let Some(w) = soldier(&world) {
        if w.at == flag {
            on_flag = Some(w);
            break;
        }
        world.step();
        assert!(world.tick() < 1000, "the soldier arrives");
    }
    let on_flag = on_flag.expect("seen on the flag");
    assert_eq!((on_flag.next, on_flag.progress()), (Some(at), 0.0));
}

/// Player 1's headquarters 36 fields east of the player-0 one, with an
/// occupied barracks `gap` fields from the building at (28, 20).
fn with_enemy(gap: u32) -> (World, Point) {
    let mut world = game(100, 40, &[(P0, HQ), (P1, (50, 20))]);
    world.military.get_mut(&HQ).unwrap().castle = [0; SOLDIER_RANKS];
    let enemy = (27 + gap, 20);
    occupied(&mut world, P1, BARRACKS, enemy);
    (world, (27, 20))
}

// spec: MIL-SOL-3.1, MIL-SOL-3.2 (MIL T2)
#[test]
fn mil_t2_medium_distance() {
    let (mut world, at) = with_enemy(20);
    finished(&mut world, P0, TOWER, at);
    run_to(&mut world, 12);
    let m = world.military_at(at).unwrap();
    assert_eq!(m.enemy_distance, 20);
    // trunc(0.3 x 6 + 0.5)
    assert_eq!(world.wanted_soldiers(at), 2);
}

// MIL-SOL T3: near, a fortress wants all 9, one request per pass.
// spec: MIL-SOL-3.2, MIL-SOL-4.1, MIL-SOL-4.3 (MIL T3)
#[test]
fn mil_t3_near_one_request_per_pass() {
    let (mut world, at) = with_enemy(18);
    finished(&mut world, P0, FORTRESS, at);
    assert_eq!(world.wanted_soldiers(at), 9, "near while unset");
    run_to(&mut world, 12);
    assert_eq!(world.military_at(at).unwrap().enemy_distance, 18);
    assert_eq!(world.wanted_soldiers(at), 9);
    // No road: nothing is served. Passes at 20, 41, ..., 188.
    run_to(&mut world, 189);
    assert_eq!(military_requests(&world, P0), 9);
    run_to(&mut world, 300);
    assert_eq!(military_requests(&world, P0), 9, "never more than wanted");
}

// MIL-SOL T4, T5: the enemy is gone: the weakest (or, preferring weak, the
// strongest) present soldier leaves; only one.
// spec: MIL-SOL-4.4, MIL-SOL-4.5 (MIL T4, T5)
#[test]
fn mil_t4_t5_release_choice() {
    for (strong, left) in [(true, vec![3]), (false, vec![0])] {
        let mut world = quiet_game();
        let at = (26, 20);
        finished(&mut world, P0, BARRACKS, at);
        garrison(&mut world, at, 0, 3);
        garrison(&mut world, at, 3, 6);
        world.submit(Command::MilitaryDefenseType { player: P0, strong });
        run_to(&mut world, 22);
        assert_eq!(world.military_at(at).unwrap().enemy_distance, 1000);
        assert_eq!(ranks_of(&world, at), left, "strong {strong}");
        run_to(&mut world, 120);
        assert_eq!(ranks_of(&world, at), left);
    }
}

// MIL T19 (MIL-SOL-4.5, TRN-FREE-6.4a): a released soldier first takes
// the one step from the building's field to its flag; only on arriving
// there (tick T) is it sent home: it stands in T, T + 1 and T + 2, and its
// home search runs from the flag in T + 3.
// spec: MIL-SOL-4.5 (MIL T19), TRN-FREE-6.4a, TRN-FREE-6.4 (TRN-FREE T52)
#[test]
fn a_released_soldier_steps_out_to_the_flag_first() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    garrison(&mut world, at, 0, 3);
    garrison(&mut world, at, 3, 6);
    let flag = world.flag_of(at);
    let leaving = |world: &World| {
        world.settlers().find_map(|(id, s)| match s.job {
            SettlerJob::Leaving {
                step: crate::LeavingStep::StepOut,
                ..
            } => Some(id),
            _ => None,
        })
    };
    let mut id = None;
    for _ in 0..200 {
        world.step();
        id = leaving(&world);
        if id.is_some() {
            break;
        }
    }
    let id = id.expect("a soldier released");
    let soldier = |world: &World| world.settlers().find(|(n, _)| *n == id).unwrap().1.clone();
    assert_eq!(
        soldier(&world).walker.destination(),
        flag,
        "the step to its flag"
    );
    while soldier(&world).walker.at != flag {
        world.step();
        assert!(world.tick() < 400, "arrives");
    }
    let arrived = world.tick() - 1;
    for k in 0..3 {
        let s = soldier(&world);
        assert!(matches!(s.job, SettlerJob::Leaving { .. }), "T + {k}");
        assert!(!s.walker.has_walk(), "stands in T + {k}");
        world.step();
    }
    // T + 3: the home search from the flag (here no road home: the road
    // try fails, and tries 2 and 3 follow, TRN-FREE T52: a free walk to the
    // headquarters' flag).
    assert!(matches!(
        soldier(&world).job,
        SettlerJob::Leaving {
            step: crate::LeavingStep::ToFlag,
            ..
        }
    ));
    assert_eq!(world.tick() - 1, arrived + 3);
}

// TRN-FREE-6.4 step 4: a settler with no warehouse in reach does not die at
// once. After each failed search it takes one wander step to a neighbour that
// is walkable and explored by its player (one draw of the generator picks it in
// ring order), and searches again in the tick after the step ends, the failure
// count going up by one; at the end of the 52nd step (the count above 50) it
// dies (TRN-CARRY-7.1: 28 ticks, then gone).
// spec: TRN-FREE-6.4, TRN-CARRY-7.1
#[test]
fn a_homeless_settler_wanders_between_tries_then_dies() {
    let mut world = quiet_game();
    let profession = world.roles.helper.unwrap();
    let start = (50, 20);
    // Player 1 has no warehouse at all; the land about the settler is his.
    world.explore(P1, start, 2);
    let draws = world.rng.draws();
    world.send_home(P1, Some(profession), start, 777);
    assert_eq!(world.rng.draws(), draws + 1, "one draw for the step");
    let find = |world: &World| {
        world
            .settlers()
            .find(|(_, s)| s.number == 777)
            .map(|(_, s)| s.clone())
    };
    let s = find(&world).expect("alive");
    assert!(matches!(
        s.job,
        SettlerJob::Leaving {
            step: crate::LeavingStep::Wander { tries: 0 },
            ..
        }
    ));
    let mut steps = 1;
    let mut last = 0;
    let mut died = None;
    let mut stood = start;
    assert_eq!(s.walker.path.len(), 1);
    assert_eq!(grid::distance(stood, s.walker.path[0]), 1);
    for _ in 0..20_000 {
        world.step();
        let Some(s) = find(&world) else {
            break;
        };
        match s.job {
            SettlerJob::Leaving {
                step: crate::LeavingStep::Wander { tries },
                ..
            } if tries != last => {
                assert_eq!(tries, last + 1, "one more failure");
                assert_eq!(s.walker.path.len(), 1, "a single step");
                let to = s.walker.path[0];
                assert_eq!(grid::distance(stood, to), 1, "to a neighbour");
                assert!(world.is_explored(P1, to), "explored by his player");
                last = tries;
                steps += 1;
            }
            SettlerJob::Dying { .. } if died.is_none() => died = Some(world.tick()),
            _ => {}
        }
        if s.walker.next.is_none() {
            stood = s.walker.at;
        }
    }
    assert_eq!((steps, last), (52, 51), "52 searches and 52 wander steps");
    assert!(died.is_some(), "it dies after the 52nd step");
    assert!(find(&world).is_none(), "gone after dying");
}

// TRN-FREE T44 (TRN-FREE-6.4 step 4, MIL-SOL-1.2): a homeless soldier makes no
// search for a military building. A private of health 3 with no warehouse in
// reach: after each 52nd failed search (the count 51 when the wander step ends)
// he loses 1 health and his count starts over at 0; at the 156th failure his
// health is 0 and he dies (TRN-CARRY-7.1). Nothing draws at those points: the
// only draws are the wander steps' (one each).
// spec: TRN-FREE-6.4, MIL-SOL-1.2, TRN-CARRY-7.1
#[test]
fn a_homeless_soldier_loses_health_every_52nd_failure() {
    let mut world = quiet_game();
    let start = (50, 20);
    world.explore(P1, start, 2);
    let tick = world.tick();
    world.add_settler(Settler {
        number: 778,
        player: P1,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(start),
        job: SettlerJob::Leaving {
            step: crate::LeavingStep::Search,
            at: tick,
            stand: None,
            health: Some(3),
        },
        timer: 0,
        carrying: None,
    });
    let find = |world: &World| {
        world
            .settlers()
            .find(|(_, s)| s.number == 778)
            .map(|(_, s)| s.clone())
    };
    let draws = world.rng.draws();
    let mut steps: Vec<(u8, Option<u32>)> = Vec::new();
    let mut wandering = false;
    let mut died = None;
    for _ in 0..60_000 {
        world.step();
        let Some(s) = find(&world) else {
            break;
        };
        match s.job {
            SettlerJob::Leaving {
                step: crate::LeavingStep::Wander { tries },
                health,
                ..
            } => {
                if !wandering {
                    steps.push((tries, health));
                }
                wandering = true;
            }
            SettlerJob::Dying { .. } if died.is_none() => {
                died = Some(world.tick());
                wandering = false;
            }
            _ => wandering = false,
        }
    }
    assert_eq!(steps.len(), 156, "52 x 3 searches and wander steps");
    for (k, &(tries, health)) in steps.iter().enumerate() {
        assert_eq!(usize::from(tries), k % 52, "step {k}");
        assert_eq!(health, Some(3 - (k / 52) as u32), "step {k}");
    }
    assert!(died.is_some(), "he dies after the 156th step");
    assert!(find(&world).is_none(), "gone after dying");
    assert_eq!(world.rng.draws(), draws + 156, "one draw per wander step");
}

// MIL-SOL T6: one departure per 42 ticks from a full fortress; each waits
// for the release cooldown to be 0 and sets it to 40.
// spec: MIL-SOL-4.4 (MIL T6), MIL-SOL-8.1
#[test]
fn mil_t6_release_cooldown() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, FORTRESS, at);
    for _ in 0..9 {
        garrison(&mut world, at, 1, 4);
    }
    let mut left = Vec::new();
    let mut before = 9;
    for _ in 0..140 {
        world.step();
        let now = world.military_at(at).unwrap().soldiers.len();
        if now < before {
            left.push(world.tick() - 1);
            before = now;
        }
    }
    assert_eq!(left, [20, 62, 104]);
}

// MIL-SOL T7: soldiers still walking are released at once when nothing is
// wanted.
// spec: MIL-SOL-4.4, MIL-SOL-4.6 (MIL T7)
#[test]
fn mil_t7_walking_soldiers_released_at_once() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    world.military.get_mut(&at).unwrap().applied = true;
    world.submit(Command::ToggleMoveOut { player: P0, at });
    let target = world.target_of(at).unwrap();
    for _ in 0..2 {
        let mut walker = Walker::new((30, 20));
        walker.walk((31..56).map(|x| (x, 20)));
        let id = world.add_settler(Settler {
            number: 0,
            player: P0,
            profession: RANK[0],
            list: crate::SettlerList::Soldiers,
            walker,
            job: SettlerJob::ToMilitary {
                target,
                health: 3,
                returning: false,
            },
            timer: 0,
            carrying: None,
        });
        world.military.get_mut(&at).unwrap().soldiers.push(id);
    }
    run_to(&mut world, 21);
    assert!(world.military_at(at).unwrap().soldiers.is_empty());
    assert_eq!(world.wanted_soldiers(at), 0);
}

// MIL-SOL T8: the warehouse sends its strongest soldier by default, its weakest
// when preferring weak; it never makes one.
// spec: MIL-SOL-4.7 (MIL T8)
#[test]
fn mil_t8_serving_picks_by_defense_type() {
    for (strong, sent) in [(true, RANK[4]), (false, RANK[0])] {
        let mut world = quiet_game();
        set_stock(&mut world, HQ, &[(RANK[0], 3), (RANK[4], 1), (HELPER, 5)]);
        let at = (26, 20);
        finished(&mut world, P0, BARRACKS, at);
        road_between(&mut world, at, HQ);
        world.submit(Command::MilitaryDefenseType { player: P0, strong });
        world.step();
        world.warehouses.get_mut(&HQ).unwrap().cooldown = 0;
        let target = world.target_of(at).unwrap();
        assert!(world.serve_soldier(P0, target, None));
        let id = world.military_at(at).unwrap().soldiers[0];
        assert_eq!(world.settlers[id].as_ref().unwrap().profession, sent);
    }
    // No soldier in stock: nothing is made from helper, sword and shield.
    let mut world = quiet_game();
    set_stock(
        &mut world,
        HQ,
        &[(HELPER, 5), (SWORD, 5), (SHIELD, 5), (BEER, 5)],
    );
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    road_between(&mut world, at, HQ);
    world.warehouses.get_mut(&HQ).unwrap().cooldown = 0;
    let target = world.target_of(at).unwrap();
    assert!(!world.serve_soldier(P0, target, None));
}

// MIL-SOL T9, T10: recruiting every 101 ticks, up to 10 per warehouse.
// spec: MIL-SOL-5.1, MIL-SOL-5.3 (MIL T9)
#[test]
fn mil_t9_recruiting_uses_the_cost_list() {
    let mut world = quiet_game();
    set_stock(
        &mut world,
        HQ,
        &[(HELPER, 12), (SWORD, 3), (SHIELD, 5), (BEER, 9)],
    );
    run_to(&mut world, 100);
    assert_eq!(stock_of(&world, HQ, RANK[0]), 0, "first run in tick 100");
    run_to(&mut world, 101);
    assert_eq!(stock_of(&world, HQ, RANK[0]), 3);
    assert_eq!(stock_of(&world, HQ, HELPER), 9);
    assert_eq!(stock_of(&world, HQ, SWORD), 0);
    assert_eq!(stock_of(&world, HQ, SHIELD), 2);
    assert_eq!(stock_of(&world, HQ, BEER), 6);
}

// spec: MIL-SOL-5.1, MIL-SOL-5.2 (MIL T10)
#[test]
fn mil_t10_at_most_ten_per_run() {
    let mut world = quiet_game();
    set_stock(
        &mut world,
        HQ,
        &[(HELPER, 30), (SWORD, 30), (SHIELD, 30), (BEER, 30)],
    );
    run_to(&mut world, 101);
    assert_eq!(stock_of(&world, HQ, RANK[0]), 10);
    run_to(&mut world, 201);
    assert_eq!(stock_of(&world, HQ, RANK[0]), 10);
    run_to(&mut world, 202);
    assert_eq!(stock_of(&world, HQ, RANK[0]), 20);
}

// MIL-SOL T11: the headquarters keeps one soldier of each rank outside its
// stock; MIL-SOL T20: one comes out at a time, every 30 ticks (the door wait).
// spec: MIL-SOL-6.1, MIL-SOL-6.2 (MIL T11, T20)
#[test]
fn mil_t11_headquarters_keeps_one_of_each_rank() {
    let mut world = game(60, 40, &[(P0, HQ)]);
    let stock: Vec<(u32, u32)> = RANK.iter().map(|&r| (r, 3)).collect();
    set_stock(&mut world, HQ, &stock);
    world.step();
    assert_eq!(ranks_of(&world, HQ), [0]);
    for _ in 0..4 * crate::requests::SEND_COOLDOWN {
        world.step();
    }
    for &r in &RANK {
        assert_eq!(stock_of(&world, HQ, r), 2);
    }
    assert_eq!(ranks_of(&world, HQ), [0, 1, 2, 3, 4]);
    assert_eq!(world.present_soldiers(HQ), 5);
    for _ in 0..crate::requests::SEND_COOLDOWN {
        world.step();
    }
    // Lowering the amount puts one back into the stock.
    world.submit(Command::SetCastleSoldiers {
        player: P0,
        at: HQ,
        rank: 2,
        amount: 0,
    });
    world.step();
    assert_eq!(stock_of(&world, HQ, RANK[2]), 3);
    assert_eq!(ranks_of(&world, HQ), [0, 1, 3, 4]);
}

// MIL-SOL T23 (MIL-SOL-6.6): a castle's released soldier is gone from the map
// in the release tick and counts in the stock only after that tick's settlers'
// part: a request whose turn comes in that tick does not find him, one of the
// next ticks does.
// spec: MIL-SOL-6.2, MIL-SOL-6.6 (MIL T23)
#[test]
fn mil_t23_a_released_castle_soldier_joins_the_stock_after_the_settlers() {
    let mut world = owned_world(60, 50);
    let hq = (30, 25);
    finished(&mut world, P0, CASTLE, hq);
    world.military.get_mut(&hq).unwrap().castle = [0; SOLDIER_RANKS];
    let id = garrison(&mut world, hq, 0, 3);
    let stock = |w: &World| w.warehouses[&hq].count(RANK[0]);
    assert_eq!(stock(&world), 0);
    // The buildings' part: the request queue runs in it, and finds no one.
    world.update_military_building(hq);
    assert_eq!(world.present_soldiers(hq), 0, "released");
    assert_eq!(stock(&world), 0, "not yet in the stock");
    // The settlers' part: gone, and in the stock.
    world.update_settler_lists();
    assert!(world.settlers[id].is_none());
    assert_eq!(stock(&world), 1);
}

// MIL-SOL T20 (MIL-SOL-6.2): a headquarters soldier comes out only while the
// warehouse's door is free, and coming out starts its 30-tick wait: with the
// reserve of privates raised to 4 they come out one every 30 ticks (R6: 599,
// 629, 659, 689), and the wait is the warehouse's send cooldown.
// spec: MIL-SOL-6.2 (MIL T20), ECO-REQ-3.7
#[test]
fn mil_t20_soldiers_come_out_one_every_30_ticks() {
    let mut world = game(60, 40, &[(P0, HQ)]);
    set_stock(&mut world, HQ, &[(RANK[0], 10)]);
    world.step();
    assert_eq!(world.present_soldiers(HQ), 1);
    for _ in 0..crate::requests::SEND_COOLDOWN {
        world.step();
    }
    world.submit(Command::SetCastleSoldiers {
        player: P0,
        at: HQ,
        rank: 0,
        amount: 4,
    });
    let mut came = Vec::new();
    for _ in 0..100 {
        let before = world.present_soldiers(HQ);
        world.step();
        if world.present_soldiers(HQ) > before {
            came.push(world.tick());
            assert_eq!(
                world.warehouses[&HQ].cooldown,
                crate::requests::SEND_COOLDOWN,
                "the door wait starts"
            );
        }
    }
    assert_eq!(came.len(), 3, "{came:?}");
    assert_eq!([came[1] - came[0], came[2] - came[1]], [30, 30]);
    assert_eq!(world.present_soldiers(HQ), 4);
}

// MIL-SOL T12: one health point per 602 ticks inside.
// spec: MIL-SOL-1.2 (MIL T12)
#[test]
fn mil_t12_healing() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    garrison(&mut world, at, 0, 1);
    run(&mut world, 601);
    assert_eq!(world.garrison(at)[0].health, 1);
    run(&mut world, 1);
    assert_eq!(world.garrison(at)[0].health, 2);
    run(&mut world, 602);
    assert_eq!(world.garrison(at)[0].health, 3);
    run(&mut world, 1204);
    assert_eq!(world.garrison(at)[0].health, 3, "not above the maximum");
}

// MIL-SOL T13, T14: the duel numbers of MIL-SOL-1.3 (the fight itself is tested with combat).
#[test]
fn mil_t13_t14_duel_hit_chance() {
    let hits = |s, o| {
        (0..49)
            .filter(|n| crate::military::duel_hit(s, o, n / 7, n % 7))
            .count()
    };
    assert_eq!(hits(0, 0), 12);
    assert_eq!(hits(4, 0), 24);
}

// MIL-SOL T15: teams.
// spec: MIL-SOL-3.1 (MIL T15)
#[test]
fn mil_t15_enemy_distance_counts_enemies_only() {
    let setup = GameSetup {
        players: vec![(P0, (20, 20)), (P1, (50, 20)), (P2, (80, 20))],
        local_player: P0,
        teams: vec![(P0, 0), (P1, 0), (P2, -1)],
        ..Default::default()
    };
    let mut world = World::new_game(5, flat(110, 40), rules(), &setup);
    assert!(!world.are_enemies(P0, P1));
    assert!(world.are_enemies(P0, P2));
    assert!(!world.are_enemies(P2, P2));
    // Nobody's team (-1) is not a team of its own.
    assert!(world.are_enemies(P2, PlayerId(3)));
    let at = (27, 20);
    finished(&mut world, P0, BARRACKS, at);
    run_to(&mut world, 12);
    // Player 1's headquarters at distance 23 is no enemy; player 2's
    // headquarters at 53 is.
    assert_eq!(world.military_at(at).unwrap().enemy_distance, 53);
}

// MIL-SOL T24a: a building finished between two 11-tick passes already has
// its distance from the pass before, made while it was a site, so a computer
// player's arrangement right after does not skip it.
// spec: MIL-SOL-3.1 (MIL T24a)
#[test]
fn mil_t24a_a_new_building_has_its_distance_from_the_pass_over_its_site() {
    let mut world = two_enemies();
    // The passes run in counters 10, 21, 32 (done when `tick()` is one more).
    run_to(&mut world, 15);
    let at = (27, 20);
    site(&mut world, P0, BARRACKS, at);
    run_to(&mut world, 24);
    world.finish_building_after(at, 0);
    let m = world.military_at(at).unwrap();
    assert_eq!(m.enemy_distance, 53);
    // MIL-PROM-3.3: the first pass starts the accumulator as well.
    assert_eq!(m.accumulator(), 0.0);
}

// MIL-SOL T24b: the 11-tick pass covers a military building from its
// placement as a site and is the only setter: -1 until the first pass after
// the placement; a building finished between two passes keeps the site's
// value to the next pass, though an enemy building was occupied nearer in
// between.
// spec: MIL-SOL-3.1 (MIL T24b)
#[test]
fn mil_t24b_the_pass_sets_a_sites_distance_and_the_building_keeps_it() {
    // `tick()` after a step is the number of ticks run: counter c is done at
    // c + 1. The passes run in counters 10, 21, 32.
    let done = |counter: u64| counter + 1;
    let mut world = two_enemies();
    run_to(&mut world, done(14));
    let at = (27, 20);
    site(&mut world, P0, BARRACKS, at);
    let site_distance = |w: &World| w.sites[&at].enemy_distance;
    while world.tick() < done(20) {
        world.step();
        assert_eq!(site_distance(&world), -1, "tick {}", world.tick());
    }
    world.step();
    assert_eq!(site_distance(&world), 53, "the pass of counter 21");
    run_to(&mut world, done(24));
    occupied(&mut world, P1, BARRACKS, (45, 20));
    run_to(&mut world, done(27));
    world.finish_building_after(at, 0);
    while world.tick() < done(31) {
        assert_eq!(world.military_at(at).unwrap().enemy_distance, 53);
        world.step();
    }
    assert_eq!(
        world.military_at(at).unwrap().enemy_distance,
        53,
        "counter 31"
    );
    world.step();
    assert_eq!(
        world.military_at(at).unwrap().enemy_distance,
        18,
        "the pass of counter 32"
    );
}

/// Players 0 and 1, enemies, their headquarters 60 fields apart.
fn two_enemies() -> World {
    let setup = GameSetup {
        players: vec![(P0, (20, 20)), (P1, (80, 20))],
        local_player: P0,
        ..Default::default()
    };
    World::new_game(5, flat(110, 40), rules(), &setup)
}

/// A construction site of `kind` placed on `at`.
fn site(world: &mut World, player: PlayerId, kind: u32, at: Point) {
    let size = world.building_types[&kind].size;
    world.put_building(player, kind, size, at, true);
    world.start_construction(at);
}

// The whole way: a request is filed, served, the soldier walks, arrives
// and the building claims its land (MIL-SOL-4.7, TER-2.1).
#[test]
fn mil_soldier_walks_in_and_claims() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    road_between(&mut world, at, HQ);
    assert_eq!(world.field_owner((34, 20)), None);
    run_to(&mut world, 500);
    assert!(world.military_at(at).unwrap().applied);
    assert_eq!(world.field_owner((34, 20)), Some(P0));
    assert_eq!(world.present_soldiers(at), 1);
    assert_eq!(occupied_messages(&world), 1);
    // A private left the stock for it.
    assert_eq!(stock_of(&world, HQ, RANK[0]), 9);
}

// ---- MIL-coins-promotion.md ----

fn coins(world: &mut World, at: Point, n: u32) {
    world.inputs.insert(at, vec![(COIN, n)]);
}

fn coins_in(world: &World, at: Point) -> u32 {
    world
        .inputs
        .get(&at)
        .map_or(0, |l| l.iter().map(|&(_, n)| n).sum())
}

/// A barracks that keeps as many soldiers as the test puts in (the limit
/// and the "far" factor are raised so that the allocation lets none go).
fn barracks_with(world: &mut World, ranks: &[usize]) -> Point {
    let at = (26, 20);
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
    finished(world, P0, BARRACKS, at);
    for &r in ranks {
        garrison(world, at, r, 3);
    }
    at
}

// MIL-ATK-7.1: a promotion changes the rank only; the health stays, and the
// healing then goes on up to the new rank's maximum (4), not the old one's.
// spec: MIL-ATK-7.1, MIL-SOL-1.2
#[test]
fn a_promoted_soldier_keeps_his_health() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[]);
    garrison(&mut world, at, 0, 1);
    coins(&mut world, at, 1);
    run_to(&mut world, 301);
    assert_eq!(ranks_of(&world, at), [1]);
    assert_eq!(world.garrison(at)[0].health, 1);
    run_to(&mut world, 301 + 602 * 5);
    assert_eq!(world.garrison(at)[0].health, 4);
}

// MIL-ATK-7.2: a warehouse keeps soldiers as counts per rank; one that
// leaves it is made with his rank's full health.
// spec: MIL-ATK-7.2
#[test]
fn a_soldier_from_the_stock_has_full_health() {
    let mut world = quiet_game();
    set_stock(&mut world, HQ, &[(RANK[3], 1)]);
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    road_between(&mut world, at, HQ);
    run_to(&mut world, 500);
    assert_eq!(world.present_soldiers(at), 1);
    let soldier = &world.garrison(at)[0];
    assert_eq!((soldier.rank, soldier.health), (3, 6));
}

// spec: MIL-PROM-4.1, MIL-PROM-4.2 (PROM T1)
#[test]
fn prom_t1_one_coin_promotes_one_private() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0, 0]);
    coins(&mut world, at, 1);
    run_to(&mut world, 301);
    assert_eq!(ranks_of(&world, at), [1, 0]);
    assert_eq!(coins_in(&world, at), 0);
}

// spec: MIL-PROM-4.2, MIL-PROM-4.3 (PROM T2)
#[test]
fn prom_t2_one_per_rank_with_one_coin() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0, 1, 2, 3, 4]);
    coins(&mut world, at, 1);
    run_to(&mut world, 301);
    assert_eq!(ranks_of(&world, at), [1, 2, 3, 4, 4]);
    assert_eq!(coins_in(&world, at), 0);
}

// spec: MIL-PROM-4.1, MIL-PROM-4.2 (PROM T3)
#[test]
fn prom_t3_three_runs() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0, 0, 0]);
    coins(&mut world, at, 3);
    run_to(&mut world, 301);
    assert_eq!(ranks_of(&world, at), [1, 0, 0]);
    run_to(&mut world, 602);
    assert_eq!(ranks_of(&world, at), [2, 1, 0]);
    run_to(&mut world, 903);
    assert_eq!(ranks_of(&world, at), [3, 2, 1]);
    assert_eq!(coins_in(&world, at), 0);
}

// spec: MIL-PROM-4.2 (PROM T4)
#[test]
fn prom_t4_generals_keep_their_coins() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[4, 4]);
    coins(&mut world, at, 2);
    run_to(&mut world, 310);
    assert_eq!(ranks_of(&world, at), [4, 4]);
    assert_eq!(coins_in(&world, at), 2);
}

// spec: MIL-PROM-3.2, MIL-SOL-7.2 (PROM T5)
#[test]
fn prom_t5_switch_off_cancels_orders() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0]);
    world.order(at, COIN);
    world.order(at, COIN);
    world.submit(Command::ToggleCoinSupply { player: P0, at });
    run(&mut world, 34);
    assert!(!world.military_at(at).unwrap().coin_switch);
    assert_eq!(world.orders.iter().filter(|o| o.good == COIN).count(), 0);
}

// spec: MIL-PROM-3.1, MIL-PROM-3.2 (PROM T6, T7), ECO-REQ-4.4
#[test]
fn prom_t6_t7_orders_to_the_stock_limit() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0]);
    run(&mut world, 34);
    assert_eq!(world.orders.iter().filter(|o| o.good == COIN).count(), 2);
    let mut world = quiet_game();
    let at2 = barracks_with(&mut world, &[0]);
    assert_eq!(at, at2);
    world.order(at, COIN);
    run(&mut world, 34);
    assert_eq!(world.orders.iter().filter(|o| o.good == COIN).count(), 1);
}

// PROM T13 (MIL-PROM-3.2 clarified): "no open order" is the building's own
// order list empty; a served order stays on it until its ware is delivered
// (ECO-REQ-5.3f). While its coins are on their way (with the warehouse helper,
// then on the roads) the barracks orders none at its next checks, although none
// has arrived; it orders again only when all are in.
// spec: MIL-PROM-3.2 (PROM T13), ECO-REQ-5.3f
#[test]
fn prom_t13_a_coin_on_its_way_still_counts() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0]);
    road_between(&mut world, HQ, at);
    world.warehouses.get_mut(&HQ).unwrap().stock = vec![(COIN, 10), (HELPER, 5)];
    let open = |w: &World| w.orders.iter().filter(|o| o.target.at == at).count();
    // The first check orders the stock limit's coins; then they are served.
    let mut served = false;
    for _ in 0..300 {
        world.step();
        // The coin check's test stops at the first order it finds; it says
        // what the count says.
        assert_eq!(
            world.any_order_filed_for(at),
            world.orders_filed_for(at) > 0
        );
        if open(&world) == 0 && world.orders_filed_for(at) > 0 {
            served = true;
            break;
        }
    }
    assert!(served, "the coins are on their way");
    let filed = world.orders_filed_for(at);
    // The next checks (every 33 ticks) order nothing while any is on its way.
    for _ in 0..70 {
        world.step();
        assert_eq!(
            world.any_order_filed_for(at),
            world.orders_filed_for(at) > 0
        );
        if coins_in(&world, at) > 0 || world.orders_filed_for(at) < filed {
            break;
        }
        assert_eq!(open(&world), 0, "tick {}", world.tick());
    }
}

// spec: MIL-PROM-2.1, MIL-SOL-6.4 (PROM T8)
#[test]
fn prom_t8_headquarters_does_not_promote() {
    let mut world = game(60, 40, &[(P0, HQ)]);
    let stock: Vec<(u32, u32)> = RANK.iter().map(|&r| (r, 3)).collect();
    set_stock(&mut world, HQ, &stock);
    coins(&mut world, HQ, 3);
    run_to(&mut world, 310);
    assert_eq!(ranks_of(&world, HQ), [0, 1, 2, 3, 4]);
    assert_eq!(coins_in(&world, HQ), 3);
}

// spec: MIL-PROM-4.1 (PROM T9)
#[test]
fn prom_t9_promotion_ticks() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0, 0, 0]);
    coins(&mut world, at, 5);
    let mut seen = Vec::new();
    let mut before = 5;
    for _ in 0..910 {
        world.step();
        let now = coins_in(&world, at);
        if now < before {
            seen.push(world.tick() - 1);
            before = now;
        }
    }
    assert_eq!(seen, [300, 601, 902]);
}

// spec: MIL-PROM-3.1 (PROM T10)
#[test]
fn prom_t10_coin_check_is_phased_by_the_object_number() {
    let mut world = quiet_game();
    world.next_object = 5;
    let at = barracks_with(&mut world, &[0]);
    assert_eq!(world.building_at(at).unwrap().serial, 5);
    let mut seen = Vec::new();
    while seen.len() < 3 {
        world.step();
        if !world.orders.is_empty() {
            seen.push(world.tick() - 1);
            world.orders.clear();
        }
    }
    assert_eq!(seen, [28, 61, 94]);
}

// MIL-PROM T11: the coin goes to the building with the nearer enemy, by
// accumulator.
// spec: MIL-PROM-3.3 (PROM T11)
#[test]
fn prom_t11_accumulators() {
    let mut world = quiet_game();
    let a = (26, 20);
    let b = (26, 24);
    for at in [a, b] {
        finished(&mut world, P0, BARRACKS, at);
        garrison(&mut world, at, 0, 3);
    }
    for (at, n) in [(a, 10), (b, 30)] {
        let m = world.military.get_mut(&at).unwrap();
        m.enemy_distance = n;
        m.accumulator = 0.0f32.bits();
        world.order(at, COIN);
    }
    let acc = |w: &World, at| w.military_at(at).unwrap().accumulator();
    // 0.1 against 0.0333: the first; its accumulator is reset.
    assert_eq!(world.pick_coin_order(&[0, 1]), Some(0));
    assert_eq!(acc(&world, a), 0.0);
    assert!((acc(&world, b) - 1.0 / 30.0).abs() < 1e-6);
    assert_eq!(world.pick_coin_order(&[0, 1]), Some(0));
    assert!((acc(&world, b) - 2.0 / 30.0).abs() < 1e-6);
    // ECO-TIME-5.1: 3 x (1/30) summed in float32 is 0.10000001, above 0.1, so
    // the second building is served and reset; the first stays at 0.1.
    assert_eq!(world.pick_coin_order(&[0, 1]), Some(1));
    assert_eq!(acc(&world, b), 0.0);
    assert_eq!(acc(&world, a), 0.1f32);
}

// MIL-PROM T14 (as the original's player 1 at counter 19 536): the open coin orders are
// gone through in list order and each raises its building's accumulator by 1 /
// n, so a building with k open orders rises k times in one choice; an order
// wins only when its building's value is strictly higher than the best order's
// building's as it stands, so the best building's first order is served. Four
// orders of a building at distance 22 (4/22) beat two at distance 14 (2/14);
// one raise per building would pick the nearer one (1/14 against 1/22).
// spec: MIL-PROM-3.3 (PROM T14)
#[test]
fn prom_t14_one_raise_per_coin_order() {
    let mut world = quiet_game();
    let places = [
        ((26, 20), 22, 4),
        ((26, 24), 26, 2),
        ((22, 20), 14, 2),
        ((22, 24), 22, 1),
    ];
    let mut group = Vec::new();
    for &(at, n, orders) in &places {
        finished(&mut world, P0, BARRACKS, at);
        garrison(&mut world, at, 0, 3);
        let m = world.military.get_mut(&at).unwrap();
        m.enemy_distance = n;
        m.accumulator = 0.0f32.bits();
        for _ in 0..orders {
            group.push(world.orders.len());
            world.order(at, COIN);
        }
    }
    let acc = |w: &World, at| w.military_at(at).unwrap().accumulator();
    let raised = |n: u32, k: u32| (0..k).fold(0.0f32, |a, _| a + 1.0f32 / n as f32);
    assert_eq!(world.pick_coin_order(&group), Some(group[0]));
    assert_eq!(acc(&world, places[0].0), 0.0);
    assert_eq!(acc(&world, places[1].0), raised(26, 2));
    assert_eq!(acc(&world, places[2].0), raised(14, 2));
    assert_eq!(acc(&world, places[3].0), raised(22, 1));
}

// spec: MIL-PROM-2.1, MIL-SOL-7.2 (PROM T12)
#[test]
fn prom_t12_coin_switch_is_on_for_a_new_building() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[]);
    assert!(world.military_at(at).unwrap().coin_switch);
    assert!(!world.military_at(at).unwrap().move_out);
}

// The index of building fields that replaced the per-tick map pass lists
// exactly the fields the pass would find, in the same order.
// spec: none (an index of the simulation's own: the building fields kept in map order)
#[test]
fn building_index_matches_a_map_pass() {
    let mut world = owned_world(40, 40);
    let scan = |w: &World| -> Vec<u32> {
        w.buildings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.is_some())
            .map(|(i, _)| i as u32)
            .collect()
    };
    for at in [(30, 10), (10, 20), (20, 5), (15, 30)] {
        finished(&mut world, P0, HUT, at);
        assert_eq!(world.building_index, scan(&world));
    }
    world.submit(Command::RemoveBuilding {
        player: P0,
        at: (10, 20),
    });
    world.step();
    assert_eq!(world.building_index.len(), 3);
    assert_eq!(world.building_index, scan(&world));
}

// TRN-FREE-6.3, 6.3a (T45): a soldier whose walk to his building ended
// elsewhere (here on the building's flag, a road walk that ended short)
// counts as arrived there; not standing on the building's field he does
// not enter and goes home, still linked: the building (a guard house that
// wants 1) counts him and asks for nobody while he walks. He is unlinked
// when his object goes, taken into the warehouse's stock in the tick after
// his walk home ends; the first allocation pass after that files one
// soldier request.
// spec: TRN-FREE-6.3, TRN-FREE-6.3a (TRN-FREE T45), MIL-SOL-4.1, MIL-SOL-4.2
#[test]
fn a_soldier_whose_walk_ended_short_stays_linked_until_he_goes() {
    let mut world = quiet_game();
    let at = (26, 20);
    world
        .building_types
        .get_mut(&BARRACKS)
        .unwrap()
        .soldier_limit = 1;
    finished(&mut world, P0, BARRACKS, at);
    road_between(&mut world, at, HQ);
    assert_eq!(world.wanted_soldiers(at), 1);
    let target = world.target_of(at).unwrap();
    let flag = world.flag_of(at);
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: RANK[0],
        list: crate::SettlerList::Soldiers,
        walker: Walker::new(flag),
        job: SettlerJob::ToMilitary {
            target,
            health: 3,
            returning: false,
        },
        timer: 0,
        carrying: None,
    });
    world.military.get_mut(&at).unwrap().soldiers.push(id);
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(s.job, SettlerJob::Home { .. } | SettlerJob::Leaving { .. }),
        "{:?}",
        s.job
    );
    let stock = stock_of(&world, HQ, RANK[0]);
    // While he walks home: linked, counted, nobody asked for (the
    // allocation passes every 21 ticks meanwhile).
    let mut walked = 0;
    while world.settlers[id].is_some() {
        assert!(world.military_at(at).unwrap().soldiers.contains(&id));
        assert_eq!(military_requests(&world, P0), 0);
        world.step();
        walked += 1;
        assert!(walked < 2000, "he never got home");
    }
    assert!(
        walked > 21,
        "the test needs an allocation pass on his way: {walked}"
    );
    // Gone into the stock, and unlinked with it.
    assert_eq!(stock_of(&world, HQ, RANK[0]), stock + 1);
    assert!(!world.military_at(at).unwrap().soldiers.contains(&id));
    // The first allocation pass after that files one request.
    for _ in 0..21 {
        if military_requests(&world, P0) > 0 {
            break;
        }
        world.step();
    }
    assert_eq!(military_requests(&world, P0), 1);
}

// TRN-FREE T53 (TRN-FREE-6.4b, a work walk that ends in T): a removed site's
// builder whose work walk under way ends in the removal tick T itself stands on
// its position in T; the line to his field's point is ordered at progress 0 in
// T + 1 and he moves from T + 2. (A walk ending after T orders the line in the
// tick he reaches it, TRN-FREE T34.)
// spec: TRN-FREE-6.4b (TRN-FREE T53), ECO-WORK-2.2
#[test]
fn trn_free_t53_a_work_walk_ending_in_t_orders_the_line_in_t_plus_1() {
    use crate::movement::LatticeWalk;
    let mut world = quiet_game();
    let field = (27, 22);
    let point = grid::field_sample(field);
    let speed = world.settings.settler_speed;
    let (from, to) = ((point.0 - 4, point.1), (point.0 - 2, point.1));
    let mut walk = LatticeWalk::new(&world.terrain, speed, from, to);
    while walk.ticks_left(&world.terrain, speed) > 1 {
        walk.advance(&world.terrain, speed);
    }
    let t = world.tick();
    let through = |walk| SettlerJob::Leaving {
        step: crate::LeavingStep::Through { walk, home: false },
        at: t,
        stand: Some(from),
        health: None,
    };
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: HELPER,
        list: crate::SettlerList::Carriers,
        walker: Walker::new(field),
        job: through(walk),
        timer: 0,
        carrying: None,
    });
    let line = |w: &World| match w.settlers[id].as_ref().unwrap().job {
        SettlerJob::Leaving {
            step: crate::LeavingStep::Through { walk, home },
            ..
        } => (walk, home),
        ref j => panic!("{j:?}"),
    };
    // T: he reaches his position; no line yet.
    world.step();
    let (walk, home) = line(&world);
    assert!(walk.is_done(&world.terrain) && !home);
    assert_eq!(walk.to, to);
    // T + 1: the line to his field's point at progress 0.
    world.step();
    let (walk, home) = line(&world);
    assert!(home);
    assert_eq!((walk.from, walk.to, walk.done), (to, point, 0));
    assert_eq!(walk.progress_bits, 0);
    // T + 2: he moves.
    world.step();
    let (walk, _) = line(&world);
    assert!(walk.done > 0 || walk.progress_bits != 0);
}

// TRN-FREE T59 (TRN-FREE-6.4b, a worker still walking to his building): his
// building removed with lost land while he road-walks to it, he shows the
// going-home state from the removal tick, walks on without a stop to the next
// flag he reaches (A), not to the building's field, stands in A and A + 1 and
// orders his walk home at progress 0 in A + 2.
// spec: TRN-FREE-6.4b (TRN-FREE T59), TRN-FREE-6.4a
#[test]
fn trn_free_t59_a_worker_walking_to_his_removed_building() {
    let mut world = owned_world(60, 50);
    let castle = (20, 25);
    finished(&mut world, P0, CASTLE, castle);
    let hut_type = world.building_types.get_mut(&HUT).unwrap();
    hut_type.worker = Some(WOODCUTTER);
    hut_type.worker_limit = 1;
    let hut = (40, 25);
    finished(&mut world, P0, HUT, hut);
    road_between(&mut world, castle, hut);
    let middle = (31, 24);
    assert_eq!(flag(&mut world, middle), Ok(()));
    world.warehouses.get_mut(&castle).unwrap().stock = vec![(WOODCUTTER, 1)];
    let walking = |w: &World| -> Option<usize> {
        w.settlers()
            .find(|(_, s)| {
                matches!(s.job, SettlerJob::ToBuilding { .. })
                    && s.walker.next.is_some_and(|n| w.flag_at(n).is_none())
                    && w.flag_at(s.walker.at).is_none()
                    && s.walker.at.0 < middle.0 - 2
            })
            .map(|(id, _)| id)
    };
    for _ in 0..2000 {
        if walking(&world).is_some() {
            break;
        }
        world.step();
    }
    let id = walking(&world).expect("the worker on his walk");
    world.remove_with_remains_as(hut, true);
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(s.job, SettlerJob::Leaving { .. }),
        "going home from the removal tick: {:?}",
        s.job
    );
    assert!(s.walker.is_walking(), "his walk goes on");
    let mut a = None;
    for _ in 0..400 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if !s.walker.has_walk() {
            a = Some(world.tick() - 1);
            break;
        }
    }
    a.expect("he stops");
    let s = world.settlers[id].as_ref().unwrap();
    assert_eq!(s.walker.at, middle, "on the next flag, not the building's");
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(!s.walker.has_walk(), "he stands in A + 1");
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(s.walker.has_walk(), "A + 2: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
}

// TRN-FREE T60 (TRN-FREE-6.4b, a soldier released on his way): a soldier
// road-walking to a barracks is released when it wants fewer (MIL-SOL-4.4 step
// 2, no building removed). He shows the going-home state from the release,
// walks on without a stop to the next flag he reaches (A), stands in A and A +
// 1 and orders his walk home at progress 0 in A + 2; he does not turn back on
// the step under way.
// spec: TRN-FREE-6.4b (TRN-FREE T60), MIL-SOL-4.4, TRN-FREE-6.4a
#[test]
fn trn_free_t60_a_soldier_released_on_his_way() {
    let mut world = owned_world(60, 50);
    let castle = (20, 25);
    finished(&mut world, P0, CASTLE, castle);
    let at = (40, 25);
    finished(&mut world, P0, BARRACKS, at);
    road_between(&mut world, castle, at);
    let middle = (31, 24);
    assert_eq!(flag(&mut world, middle), Ok(()));
    world.warehouses.get_mut(&castle).unwrap().stock = vec![(RANK[0], 1)];
    world.military.get_mut(&castle).unwrap().castle = [0; SOLDIER_RANKS];
    let walking = |w: &World| -> Option<usize> {
        w.settlers()
            .find(|(_, s)| {
                matches!(s.job, SettlerJob::ToMilitary { .. })
                    && s.walker.next.is_some_and(|n| w.flag_at(n).is_none())
                    && w.flag_at(s.walker.at).is_none()
                    && s.walker.at.0 < middle.0 - 3
            })
            .map(|(id, _)| id)
    };
    for _ in 0..2000 {
        if walking(&world).is_some() {
            break;
        }
        world.step();
    }
    let id = walking(&world).expect("the soldier on his walk");
    let heading = world.settlers[id].as_ref().unwrap().walker.next;
    // Nothing wanted any more: the next allocation pass releases him.
    world.military.get_mut(&at).unwrap().applied = true;
    world.submit(Command::ToggleMoveOut { player: P0, at });
    for _ in 0..40 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if !matches!(s.job, SettlerJob::ToMilitary { .. }) {
            break;
        }
    }
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(s.job, SettlerJob::Leaving { .. }),
        "going home from the release: {:?}",
        s.job
    );
    assert!(s.walker.is_walking(), "his walk goes on");
    assert!(
        s.walker.next.is_some_and(|n| n.0 >= heading.unwrap().0),
        "not turned back on his step: {:?}",
        s.walker.next
    );
    let mut a = None;
    for _ in 0..400 {
        world.step();
        let s = world.settlers[id].as_ref().unwrap();
        if !s.walker.has_walk() {
            a = Some(world.tick() - 1);
            break;
        }
    }
    a.expect("he stops");
    let s = world.settlers[id].as_ref().unwrap();
    assert_eq!(s.walker.at, middle, "on the next flag");
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(!s.walker.has_walk(), "he stands in A + 1");
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(s.walker.has_walk(), "A + 2: the walk home ordered");
    assert_eq!(s.walker.progress_bits, 0);
}

/// A castle on (20, 25), its flag unconnected, and a lone flag on `lone`
/// within reach of a free walk: no road walk from `lone` reaches a
/// warehouse.
fn lone_flag_world(lone: Point) -> World {
    let mut world = owned_world(60, 50);
    finished(&mut world, P0, CASTLE, (20, 25));
    assert_eq!(flag(&mut world, lone), Ok(()));
    world
}

// TRN-CARRY T66 (TRN-CARRY-7.1a 'its way home is TRN-FREE-6.4's three tries'):
// a released carrier standing on a flag from which no road walk reaches a
// warehouse goes on in the same tick to tries 2 and 3: a free walk towards the
// warehouse's network flag, not the wander step.
// spec: TRN-CARRY-7.1a (TRN-CARRY T66), TRN-FREE-6.4
#[test]
fn trn_carry_t66_a_released_carriers_failed_road_try_goes_on_to_2_and_3() {
    let lone = (30, 24);
    let mut world = lone_flag_world(lone);
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: HELPER,
        list: crate::SettlerList::Carriers,
        walker: Walker::new(lone),
        job: SettlerJob::Released {
            carrier: 0,
            step: crate::ReleasedStep::Standing,
        },
        timer: 0,
        carrying: None,
    });
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(
            s.job,
            SettlerJob::Released {
                step: crate::ReleasedStep::ToFlag,
                ..
            }
        ),
        "the free walk of tries 2 and 3: {:?}",
        s.job
    );
    assert!(s.walker.path.len() > 1, "a walk to the flag, not one step");
}

// TRN-FREE T69 (TRN-CARRY-7.1b, TRN-FREE-6.4 'all three'): a released carrier
// whose free walk to a network flag ends where that flag was removed meanwhile
// (his field holds no flag, road or building) makes all three home tries in the
// arrival tick: (1) finds nothing, (2) and (3) give a new free walk to a
// network flag at progress 0; not the wander step.
// spec: TRN-CARRY-7.1b (TRN-FREE T69), TRN-FREE-6.4
#[test]
fn trn_free_t69_a_released_carriers_walk_ending_on_a_removed_flag() {
    let mut world = lone_flag_world((30, 24));
    let gone = (30, 28);
    assert!(world.flag_at(gone).is_none() && world.road_at(gone).is_none());
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: HELPER,
        list: crate::SettlerList::Carriers,
        walker: Walker::new(gone),
        job: SettlerJob::Released {
            carrier: 0,
            step: crate::ReleasedStep::ToFlag,
        },
        timer: 0,
        carrying: None,
    });
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(
            s.job,
            SettlerJob::Leaving {
                step: crate::LeavingStep::ToFlag,
                ..
            }
        ),
        "a new free walk of tries 2 and 3, not the wander step: {:?}",
        s.job
    );
    assert!(s.walker.path.len() > 1, "a walk to the flag, not one step");
    assert_eq!(s.walker.progress_bits, 0, "ordered at progress 0");
}

// TRN-FREE T61 (TRN-FREE-6.5 (e) for a settler going home): a settler going
// home whose road walk ends short on a flag (no route on from there) treats it
// as his walk's end and chooses again in that tick by tries 1 to 3: a free walk
// towards the warehouse's network flag, not the wander step.
// spec: TRN-FREE-6.5 (TRN-FREE T61), TRN-FREE-6.4
#[test]
fn trn_free_t61_a_walk_home_ending_short_chooses_again_by_the_three_tries() {
    let lone = (30, 24);
    let mut world = lone_flag_world(lone);
    let castle_flag = world.flag_of((20, 25));
    let target = world.target_of((20, 25)).unwrap();
    let mut walker = Walker::new(lone);
    walker.held = true;
    walker.road_to = Some(castle_flag);
    assert!(walker.ended_short());
    let id = world.add_settler(Settler {
        number: 0,
        player: P0,
        profession: WOODCUTTER,
        list: crate::SettlerList::Workers,
        walker,
        job: SettlerJob::Home { target },
        timer: 0,
        carrying: None,
    });
    world.step();
    let s = world.settlers[id].as_ref().unwrap();
    assert!(
        matches!(
            s.job,
            SettlerJob::Leaving {
                step: crate::LeavingStep::ToFlag,
                ..
            }
        ),
        "the free walk of tries 2 and 3: {:?}",
        s.job
    );
    assert!(s.walker.path.len() > 1, "a walk to the flag, not one step");
}

// A walking soldier on a field his player has not explored uncovers the
// fields within 2 of it, and no more.
// spec: MIL-SOL-1.4, ECO-HQ-3.3
#[test]
fn a_walking_soldier_explores_around_him() {
    let mut world = quiet_game();
    let at = (60, 20);
    assert!(!world.explored(P0, at));
    world.soldier_explores(P0, at);
    for k in 0..=4 {
        let ring = grid::ring(at, k, 80, 40);
        assert!(
            ring.iter().all(|&f| world.explored(P0, f) == (k <= 2)),
            "ring {k}"
        );
    }
}

// The far class begins one step above its boundary: there a tower wants
// trunc(0.1 x 6 + 0.5) = 1 soldier, at the boundary the medium class's 2.
// spec: MIL-SOL-3.2
#[test]
fn the_far_class_begins_above_its_boundary() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, TOWER, at);
    let mut wanted = |n| {
        world.military.get_mut(&at).unwrap().enemy_distance = n;
        world.wanted_soldiers(at)
    };
    assert_eq!(
        [wanted(18), wanted(19), wanted(24), wanted(25)],
        [6, 2, 2, 1]
    );
}

// Each military setting takes a factor from 0 to 1 (0 to 1000
// thousandths); above that, or for a fourth distance class, the command is
// refused and the setting kept.
// spec: MIL-SOL-7.1, MIL-ATK-7.3
#[test]
fn military_settings_hold_factors_up_to_one() {
    let mut world = quiet_game();
    assert_eq!(world.set_attack_strength(P0, 1000), Ok(()));
    assert_eq!(world.set_defenders(P0, 1000), Ok(()));
    assert_eq!(world.set_allocation(P0, 2, 1000), Ok(()));
    assert_eq!(world.set_attack_strength(P0, 400), Ok(()));
    assert_eq!(world.set_defenders(P0, 400), Ok(()));
    let refused = Err(crate::Rejection::NoSuchSetting);
    assert_eq!(world.set_attack_strength(P0, 1001), refused);
    assert_eq!(world.set_defenders(P0, 1001), refused);
    assert_eq!(world.set_allocation(P0, 1, 1001), refused);
    assert_eq!(world.set_allocation(P0, 3, 500), refused);
    let settings = world.military_settings(P0);
    assert_eq!(settings.attack_strength(), 0.4);
    assert_eq!(settings.defenders(), 0.4);
    assert_eq!(settings.allocation(2), 1.0);
}

// Players whose land has never touched have not met.
// spec: TER-5.4
#[test]
fn players_far_apart_have_not_met() {
    let world = two_players();
    assert!(!world.have_met(P0, P1));
    assert!(!world.have_met(P1, P0));
}

// With one soldier too many and one request still open, the request is
// cancelled first and then one present soldier is let go in the same pass.
// spec: MIL-SOL-4.4, MIL-SOL-4.5
#[test]
fn surplus_cancels_the_open_request_then_releases_a_soldier() {
    let mut world = quiet_game();
    let at = (26, 20);
    finished(&mut world, P0, BARRACKS, at);
    run_to(&mut world, 21);
    assert_eq!(military_requests(&world, P0), 1, "no road: never served");
    garrison(&mut world, at, 0, 3);
    garrison(&mut world, at, 0, 3);
    assert_eq!(world.wanted_soldiers(at), 1);
    run_to(&mut world, 42);
    assert_eq!(ranks_of(&world, at), [0], "one of the two is let go");
}

// A promotion run uses up a coin of the building's inputs, never another
// good listed before it.
// spec: MIL-PROM-4.2
#[test]
fn a_promotion_uses_a_coin_not_another_input() {
    let mut world = quiet_game();
    let at = barracks_with(&mut world, &[0]);
    world.inputs.insert(at, vec![(BEER, 2), (COIN, 1)]);
    run_to(&mut world, 301);
    assert_eq!(ranks_of(&world, at), [1]);
    assert_eq!(world.inputs[&at], [(BEER, 2), (COIN, 0)]);
}

// A building with no soldier limit but a territory or explore radius, such
// as the lookout tower, is occupied in the first update in which it is
// active with a worker type and a worker limit: it explores its radius and
// says "Watchtower occupied!"; it is never occupied before that, nor with a
// worker limit of 0.
// spec: TER-2.1, MIL-SOL-2.1, ECO-HQ-3.3
#[test]
fn a_lookout_is_occupied_when_its_worker_makes_it_active() {
    const LOOKOUT: u32 = 107;
    const IDLE_LOOKOUT: u32 = 108;
    let mut world = quiet_game();
    for (id, limit) in [(LOOKOUT, 1), (IDLE_LOOKOUT, 0)] {
        let mut kind = BuildingType::new(id, BuildingSize::Small);
        kind.explore_radius = 15;
        kind.worker = Some(HELPER);
        kind.worker_limit = limit;
        world.building_types.insert(id, kind);
    }
    let (at, idle) = ((26, 20), (20, 26));
    finished(&mut world, P0, LOOKOUT, at);
    finished(&mut world, P0, IDLE_LOOKOUT, idle);
    let far = (40, 20);
    let messages = |w: &World| {
        w.messages()
            .iter()
            .filter(|m| m.text == "Watchtower occupied!")
            .count()
    };
    run(&mut world, 3);
    assert!(!world.military_at(at).unwrap().applied, "not active yet");
    assert!(!world.explored(P0, far));
    for field in [at, idle] {
        let i = world.terrain().index(field);
        world.buildings[i].as_mut().unwrap().active = true;
    }
    run(&mut world, 3);
    assert!(world.military_at(at).unwrap().applied);
    assert!(world.explored(P0, far));
    assert_eq!(messages(&world), 1);
    assert!(!world.military_at(idle).unwrap().applied, "worker limit 0");
}

// A military building that has not been occupied takes no part in a claim:
// fields within 2 of an enemy's unoccupied barracks go to the claiming tower.
// spec: TER-3.1, TER-3.2
#[test]
fn an_unoccupied_building_is_no_claimant() {
    let mut world = game(80, 40, &[(P0, (20, 20)), (P1, (46, 20))]);
    finished(&mut world, P1, BARRACKS, (38, 20));
    assert_eq!(world.field_owner((38, 20)), Some(P1));
    assert_eq!(world.field_owner((36, 20)), None);
    occupied(&mut world, P0, TOWER, (28, 20));
    assert!(!world.military_at((38, 20)).unwrap().applied);
    assert_eq!(world.field_owner((36, 20)), Some(P0));
    assert_eq!(
        world.field_owner((38, 20)),
        Some(P1),
        "the headquarters' claim"
    );
}

/// Fields from `from` to `to`, each a neighbour of the one before, always
/// stepping closer.
fn steps_towards(world: &World, from: Point, to: Point) -> Vec<Point> {
    let mut path = vec![from];
    let mut at = from;
    while at != to {
        at = world
            .terrain()
            .neighbours(at)
            .into_iter()
            .flatten()
            .min_by_key(|&n| grid::distance(n, to))
            .unwrap();
        path.push(at);
    }
    path
}

// A road whose flags stay on inner land is still removed when a claim turns
// one of its fields into Border, as far out as the claim's new border.
// spec: TER-5.3, TER-5.1
#[test]
fn a_claim_removes_a_road_that_crosses_its_new_border() {
    let mut world = owned_world(60, 50);
    let enemy = (40, 25);
    let (a, w, b) = ((28, 21), (31, 25), (28, 29));
    assert_eq!(grid::distance(enemy, w), 9);
    let mut path = steps_towards(&world, a, w);
    path.extend(steps_towards(&world, w, b).into_iter().skip(1));
    assert!(path.iter().all(|&f| grid::distance(enemy, f) >= 9));
    assert!(grid::distance(enemy, a) >= 11 && grid::distance(enemy, b) >= 11);
    assert_eq!(flag(&mut world, a), Ok(()));
    assert_eq!(flag(&mut world, b), Ok(()));
    world.add_road(P0, path, false);
    assert_eq!(world.roads().count(), 1);
    occupied(&mut world, P1, BARRACKS, enemy);
    assert!(world.terrain().has(w, state::BORDER));
    assert_eq!(world.roads().count(), 0);
    assert_eq!(world.flag_at(a), Some(P0));
    assert_eq!(world.flag_at(b), Some(P0));
}

// A building made finished claims at once, and Border and the placement
// classes follow the new land right away.
// spec: TER-2.2, TER-5.1, TER-5.2
#[test]
fn a_building_made_finished_moves_the_border_at_once() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    assert!(world.terrain().has((29, 20), state::BORDER));
    finished(&mut world, P0, BARRACKS, at);
    world.claim_now(at);
    assert_eq!(world.field_owner((35, 20)), Some(P0));
    assert!(world.terrain().has((35, 20), state::BORDER));
    assert!(!world.terrain().has((34, 20), state::BORDER));
    assert!(!world.terrain().has((29, 20), state::BORDER));
    assert_ne!(world.placement_at((33, 20)), crate::Placement::Nothing);
    assert_eq!(world.placement_at((35, 20)), crate::Placement::Nothing);
}

// An upgrade's new range moves Border out by one and opens the old Border
// ring for building at once.
// spec: TER-2.3, TER-5.1, TER-5.2
#[test]
fn an_upgrade_moves_the_border_at_once() {
    let mut world = game(70, 50, &[(P0, (20, 20))]);
    let at = (27, 20);
    occupied(&mut world, P0, BARRACKS, at);
    assert!(world.terrain().has((35, 20), state::BORDER));
    assert_eq!(world.placement_at((35, 20)), crate::Placement::Nothing);
    world.change_building_type(at, GUARD);
    assert!(world.terrain().has((36, 20), state::BORDER));
    assert!(!world.terrain().has((35, 20), state::BORDER));
    assert_ne!(world.placement_at((35, 20)), crate::Placement::Nothing);
}

// A lookout claims no land, so even once occupied it is no claimant: the
// fields within 2 of an enemy's lookout go to the claiming tower.
// spec: TER-3.1, TER-3.2, TER-1.1
#[test]
fn an_occupied_lookout_is_no_claimant() {
    const LOOKOUT: u32 = 107;
    let mut world = game(80, 40, &[(P0, (20, 20)), (P1, (46, 20))]);
    let mut kind = BuildingType::new(LOOKOUT, BuildingSize::Small);
    kind.explore_radius = 15;
    kind.worker = Some(HELPER);
    kind.worker_limit = 1;
    world.building_types.insert(LOOKOUT, kind);
    let lookout = (38, 20);
    finished(&mut world, P1, LOOKOUT, lookout);
    world.military.get_mut(&lookout).unwrap().applied = true;
    assert_eq!(world.field_owner((36, 20)), None);
    occupied(&mut world, P0, TOWER, (28, 20));
    assert_eq!(world.field_owner((36, 20)), Some(P0));
    assert_eq!(world.field_owner(lookout), Some(P1));
}

// Inner land is owned land that is neither Border, Water, ElevationBlocked
// nor DoodadBlocked.
// spec: TER-6.1
#[test]
fn inner_land_is_none_of_border_water_or_blocked() {
    let mut world = owned_world(30, 30);
    let field = (15, 15);
    assert!(world.is_inner_land(P0, field));
    assert!(!world.is_inner_land(P1, field));
    for bit in [
        state::BORDER,
        state::WATER,
        state::ELEVATION_BLOCKED,
        state::DOODAD_BLOCKED,
    ] {
        world.set_bits(field, bit, true);
        assert!(!world.is_inner_land(P0, field), "{bit:#x}");
        world.set_bits(field, bit, false);
        assert!(world.is_inner_land(P0, field));
    }
}

// MIL-PROM-3.3: a building whose enemy distance is not set yet (before its
// first distance update) gets no raise; the coin goes to the other building,
// and the first keeps its accumulator.
// spec: MIL-PROM-3.3
#[test]
fn a_building_with_no_enemy_distance_yet_is_not_raised() {
    let mut world = quiet_game();
    let a = (26, 20);
    let b = (26, 24);
    for at in [a, b] {
        finished(&mut world, P0, BARRACKS, at);
        garrison(&mut world, at, 0, 3);
    }
    for (at, n) in [(a, 0), (b, 30)] {
        let m = world.military.get_mut(&at).unwrap();
        m.enemy_distance = n;
        m.accumulator = 0.0f32.bits();
        world.order(at, COIN);
    }
    assert_eq!(world.pick_coin_order(&[0, 1]), Some(1));
    assert_eq!(world.military_at(a).unwrap().accumulator(), 0.0);
}

// MIL-SOL-6.4: the headquarters files no soldier request, even with a soldier
// limit on its type.
// spec: MIL-SOL-6.4, MIL-SOL-4.3
#[test]
fn the_headquarters_asks_for_no_soldier() {
    let mut world = quiet_game();
    let kind = world.building_at(HQ).unwrap().building_type;
    world.building_types.get_mut(&kind).unwrap().soldier_limit = 3;
    let hq = world.target_of(HQ).unwrap();
    for _ in 0..300 {
        world.step();
        assert!(!world
            .queue
            .iter()
            .any(|r| r.requester == Requester::Military(hq)));
    }
}
