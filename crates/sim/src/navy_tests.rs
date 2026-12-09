//! Tests of `specs/SHIP-ships-expeditions.md`.
//!
//! The map is 40 x 30 of building ground with a sea between x = 14 and
//! x = 25; the land at 9..=13 and 26..=30 is harbour ground. Player 0 owns
//! and has explored everything unless a test says otherwise.

use std::collections::BTreeMap;

use crate::grid::{self, Point};
use crate::map::{state, Terrain};
use crate::military_tests::{road_between, run};
use crate::movement;
use crate::navy::{ExpeditionState, ShipState, Vessel};
use crate::test_support::{apply, flat, set, world, HARBOR, P0};
use crate::{
    BuildingSize, Command, GoodKind, GoodRules, PlayerId, Rejection, Requester, Ship, World,
};

const PLANK: u32 = 0x10;
const STONE: u32 = 0x12;
const BUILDER: u32 = 0x20;
const HELPER: u32 = 0x21;
const WAREHOUSE: u32 = 6;
const P1: PlayerId = PlayerId(1);

const WEST_HARBOUR: Point = (11, 10);
const EAST_HARBOUR: Point = (28, 10);

fn sea_terrain() -> Terrain {
    let mut terrain = flat(40, 30);
    for field in terrain.fields().collect::<Vec<_>>() {
        let (x, _) = field;
        if (14..=25).contains(&x) {
            set(&mut terrain, field, state::WATER);
        } else if (9..=13).contains(&x) || (26..=30).contains(&x) {
            set(&mut terrain, field, state::FOR_BUILDING | state::FOR_HARBOR);
        }
    }
    terrain
}

fn sea_world() -> World {
    let mut w = world(sea_terrain());
    let building_types = [
        crate::BuildingType {
            frame_costs: vec![(PLANK, 4)],
            costs: vec![(STONE, 6)],
            ..crate::BuildingType::new(HARBOR, BuildingSize::Harbor)
        },
        crate::BuildingType {
            warehouse: true,
            ..crate::BuildingType::new(WAREHOUSE, BuildingSize::Large)
        },
    ];
    for t in building_types {
        w.building_types.insert(t.id, t);
    }
    w.priorities = BTreeMap::from([(PLANK, 7), (STONE, 8)]);
    w.roles.builder = Some(BUILDER);
    w.roles.helper = Some(HELPER);
    for settler in [BUILDER, HELPER] {
        w.goods.insert(
            settler,
            GoodRules {
                kind: GoodKind::Settler,
                ..GoodRules::default()
            },
        );
    }
    w.ship_rules.speed = 180_000;
    w.ship_rules.stock_limit = 12;
    w
}

fn harbour(w: &mut World, player: PlayerId, at: Point) {
    w.put_building(player, HARBOR, BuildingSize::Harbor, at, false);
    w.complete(at);
}

fn warehouse(w: &mut World, at: Point) {
    w.put_building(P0, WAREHOUSE, BuildingSize::Large, at, false);
    w.complete(at);
}

/// A finished ship of `owner` on the water field `at`.
fn ship(w: &mut World, owner: PlayerId, at: Point) -> usize {
    w.ships.push(Ship {
        owner,
        at,
        water: None,
        frame_work: 0,
        main_work: 0,
        step_amount: None,
        name: None,
        vessel: Vessel::new(at),
    });
    w.ships.len() - 1
}

fn stock(w: &mut World, at: Point, good: u32, n: u32) {
    w.warehouses.get_mut(&at).expect("a warehouse").add(good, n);
}

fn count(w: &World, at: Point, good: u32) -> u32 {
    w.warehouses[&at].count(good)
}

fn state_of(w: &World, ship: usize) -> ShipState {
    w.ships()[ship].vessel.state
}

fn step_until(w: &mut World, limit: u32, done: impl Fn(&World) -> bool) -> u32 {
    for n in 0..limit {
        if done(w) {
            return n;
        }
        w.step();
    }
    panic!("not reached in {limit} ticks");
}

// SHIP-1.2, SHIP T3: docking places of a harbour whose ring has water at the
// positions 1, 2, 3: positions 1 and 3 only.
#[test]
fn ship_t3_docking_places_do_not_touch() {
    let mut terrain = flat(40, 30);
    let at = (20, 15);
    let ring = grid::ring(at, 3, 40, 30);
    for &f in &ring[0..3] {
        set(&mut terrain, f, state::WATER);
    }
    let mut w = world(terrain);
    harbour(&mut w, P0, at);
    let docks: Vec<Point> = w
        .harbour_at(at)
        .unwrap()
        .docks
        .iter()
        .map(|d| d.field)
        .collect();
    assert_eq!(docks, [ring[0], ring[2]]);
    assert!(w.terrain().has(ring[0], state::LANDING_POSITION));
    assert!(!w.terrain().has(ring[1], state::LANDING_POSITION));
    // A second harbour next to it makes no docking place touching these.
    assert!(w.warehouses.contains_key(&at), "a harbour is a warehouse");
}

// SHIP-1.2: water that is DoodadBlocked, or already a landing position, or
// next to one, is no docking place.
#[test]
fn ship_docks_skip_blocked_water() {
    let mut terrain = flat(40, 30);
    let at = (20, 15);
    let ring = grid::ring(at, 3, 40, 30);
    for &f in &ring[0..2] {
        set(&mut terrain, f, state::WATER | state::DOODAD_BLOCKED);
    }
    set(&mut terrain, ring[5], state::WATER);
    let mut w = world(terrain);
    harbour(&mut w, P0, at);
    let docks: Vec<Point> = w
        .harbour_at(at)
        .unwrap()
        .docks
        .iter()
        .map(|d| d.field)
        .collect();
    assert_eq!(docks, [ring[5]]);
}

// SHIP T43 (SHIP-1.2, the start first): the docking-place walk tests the
// ring's start field (3 steps in direction 4) first, then the field after each
// of the 18 steps, and does not test the start again; with the start and the
// field after the first step both Water, the start becomes the docking place.
// spec: SHIP-1.2 (SHIP T43)
#[test]
fn ship_t43_the_dock_walk_tests_its_start_first() {
    let mut terrain = flat(40, 30);
    let at = (20, 15);
    let ring = grid::ring(at, 3, 40, 30);
    let start = ring[17];
    for f in [start, ring[0]] {
        set(&mut terrain, f, state::WATER);
    }
    let mut w = world(terrain);
    harbour(&mut w, P0, at);
    let docks: Vec<Point> = w
        .harbour_at(at)
        .unwrap()
        .docks
        .iter()
        .map(|d| d.field)
        .collect();
    assert_eq!(docks, [start]);
}

// SHIP T44 (SHIP-2.1, ECO-FOOD-7.3b): a finished ship starts on the water
// field it was started over, not on a Water field searched again around its
// Coast field.
// spec: SHIP-2.1 (SHIP T44), ECO-FOOD-7.3b
#[test]
fn ship_t44_the_ship_starts_on_its_water_field() {
    let mut w = sea_world();
    let water_around = |w: &World, coast| -> Vec<Point> {
        grid::ring(coast, 1, 40, 30)
            .into_iter()
            .filter(|&f| w.terrain().has(f, state::WATER))
            .collect()
    };
    let coast = [(13, 10), (13, 11)]
        .into_iter()
        .find(|&c| water_around(&w, c).len() > 1)
        .expect("a Coast field with two Water neighbours");
    let water = water_around(&w, coast);
    let s = ship(&mut w, P0, coast);
    w.ships[s].water = Some(water[water.len() - 1]);
    w.ships[s].vessel.launched = false;
    w.step();
    assert!(w.ships()[s].vessel.launched);
    assert_eq!(w.ships()[s].vessel.walker.at, water[water.len() - 1]);
}

// SHIP T1: the ship starts Idle, searches, and docks at the harbour. SHIP-2.7 (SHIP
// SHIP T17): its route start cleared its last port position; docked, it is the
// harbour's own field, not the docking place.
// spec: SHIP-2.1, SHIP-2.3, SHIP-2.4, SHIP-2.5, SHIP-2.6, SHIP-2.7 (SHIP T1,
// SHIP T17)
#[test]
fn ship_t01_launch_search_dock() {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (20, 10));
    w.step();
    // The first update: Idle, then search.
    assert_eq!(state_of(&w, s), ShipState::Search);
    // The first try comes 101 updates after the first.
    for n in 0..100 {
        w.step();
        assert_eq!(state_of(&w, s), ShipState::Search, "update {n}");
    }
    w.step();
    assert_eq!(state_of(&w, s), ShipState::ToHarbour);
    let v = &w.ships()[s].vessel;
    assert_eq!(v.harbour, Some(WEST_HARBOUR));
    assert_eq!(v.port, None, "cleared at the route start");
    let dock = w.harbour_at(WEST_HARBOUR).unwrap().docks[0].clone();
    assert_eq!(dock.reserved, Some(s));
    assert!(w.terrain().has(dock.field, state::LANDING_POSITION));
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Docked);
    let dock = &w.harbour_at(WEST_HARBOUR).unwrap().docks[0];
    assert_eq!(dock.docked, Some(s));
    assert_eq!(dock.reserved, None);
    assert_eq!(w.ships()[s].vessel.walker.at, dock.field);
    assert_ne!(dock.field, WEST_HARBOUR);
    assert_eq!(w.ships()[s].vessel.port, Some(WEST_HARBOUR));
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Idle);
}

// SHIP T25 (SHIP-2.3 5, SHIP-2.4a): a ship docked at its harbour with nothing
// to do lies idle there (no search, its counter kept); a second ship called to
// that harbour finds no free docking place and pushes the idle one out: its
// counter the recorded 90, its link and berth dropped; it then searches and
// tries in the twelfth update after its turn.
// spec: SHIP-2.3, SHIP-2.4, SHIP-2.4a (SHIP T25)
#[test]
fn ship_t25_an_idle_ship_stays_until_pushed_out() {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (20, 10));
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Docked);
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Idle);
    let counter = w.ships()[s].vessel.counter;
    // Idle for longer than a search's period, its counter as it was.
    for _ in 0..300 {
        w.step();
        assert_eq!(state_of(&w, s), ShipState::Idle);
    }
    assert_eq!(w.ships()[s].vessel.counter, counter);
    assert_eq!(w.ships()[s].vessel.harbour, Some(WEST_HARBOUR));
    // Every other docking place taken: the idle ship's is the only one.
    let berth = w
        .harbour_at(WEST_HARBOUR)
        .unwrap()
        .docks
        .iter()
        .position(|d| d.docked == Some(s))
        .expect("docked");
    for (k, d) in w
        .harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .docks
        .iter_mut()
        .enumerate()
    {
        if k != berth {
            d.reserved = Some(99);
        }
    }
    let caller = ship(&mut w, P0, (22, 12));
    w.ships[caller].vessel.state = ShipState::Idle;
    w.ships[caller].vessel.called = Some(WEST_HARBOUR);
    // Its first update launches it; the call is taken in its idle update.
    step_until(&mut w, 10, |w| state_of(w, caller) == ShipState::ToHarbour);
    let pushed = w.ships()[s].vessel.clone();
    assert_eq!(pushed.harbour, None);
    let dock = &w.harbour_at(WEST_HARBOUR).unwrap().docks[berth];
    assert_eq!(dock.docked, None);
    assert_eq!(dock.reserved, Some(caller));
    assert_eq!(state_of(&w, caller), ShipState::ToHarbour);
    // The recorded 90 is ours' 89 (SHIP-2.4, the counter as an
    // implementation sees it, (iv)): the next update turns it to searching,
    // and it tries in the twelfth update after that one.
    assert_eq!(pushed.counter, 89);
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Search);
    for _ in 0..11 {
        w.step();
        assert_eq!(state_of(&w, s), ShipState::Search);
    }
    assert_eq!(w.ships()[s].vessel.counter, 100);
    w.step();
    assert_eq!(
        w.ships()[s].vessel.counter,
        0,
        "the try in the twelfth update"
    );
}

// SHIP-2.4: a ship picks the nearest harbour, the first in the list on a tie.
#[test]
fn ship_search_takes_the_nearest_harbour() {
    let mut w = sea_world();
    harbour(&mut w, P0, EAST_HARBOUR);
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (16, 10));
    step_until(&mut w, 400, |w| state_of(w, s) == ShipState::ToHarbour);
    assert_eq!(w.ships()[s].vessel.harbour, Some(WEST_HARBOUR));
}

// A harbour counts as reachable by sea only with a docking place free of both
// a reservation and a docked ship: with the near harbour's one place docked
// at, or reserved, the searching ship sails for the far harbour.
// spec: SHIP-1.3, SHIP-2.4
#[test]
fn a_harbour_with_every_dock_taken_is_not_reachable() {
    for docked in [true, false] {
        let mut w = sea_world();
        harbour(&mut w, P0, EAST_HARBOUR);
        harbour(&mut w, P0, WEST_HARBOUR);
        let west = w
            .harbours
            .iter()
            .position(|h| h.at == WEST_HARBOUR)
            .expect("the west harbour");
        for dock in &mut w.harbours[west].docks {
            if docked {
                dock.docked = Some(99);
            } else {
                dock.reserved = Some(99);
            }
        }
        let s = ship(&mut w, P0, (16, 10));
        step_until(&mut w, 400, |w| state_of(w, s) == ShipState::ToHarbour);
        assert_eq!(w.ships()[s].vessel.harbour, Some(EAST_HARBOUR), "{docked}");
    }
}

// SHIP T2: a ship standing on a docking place with no harbour of its own to go
// to moves to a free neighbour.
// spec: SHIP-3.3 (SHIP T2)
#[test]
fn ship_t02_making_room() {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    let dock = w.harbour_at(WEST_HARBOUR).unwrap().docks[0].field;
    let s = ship(&mut w, P1, dock);
    step_until(&mut w, 400, |w| state_of(w, s) == ShipState::MakingRoom);
    let to = w.ships()[s].vessel.walker.destination();
    assert_ne!(to, dock);
    assert!(grid::distance(dock, to) == 1);
    assert!(w.terrain().has(to, state::WATER));
    assert!(!w.terrain().has(to, state::LANDING_POSITION));
    step_until(&mut w, 400, |w| state_of(w, s) == ShipState::Search);
    assert_eq!(w.ships()[s].vessel.walker.at, to);
}

// SHIP-3.4: a moving ship explores radius 3 around fields not yet explored.
#[test]
fn ship_explores_while_sailing() {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    for e in w.explored.iter_mut() {
        *e = 0;
    }
    let s = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| state_of(w, s) == ShipState::ToHarbour);
    run(&mut w, 60);
    let now = w.ships()[s].vessel.walker.at;
    assert_ne!(now, (24, 10));
    assert!(w.is_explored(P0, now));
    assert!(w.is_explored(P0, (now.0, now.1 + 3)));
    assert!(!w.is_explored(P0, (24, 20)));
}

fn gather_world() -> (World, usize) {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (20, 10));
    (w, s)
}

// SHIP T4: preparing an expedition with 2 planks, 6 stones and no builder.
// spec: SHIP-5.1, SHIP-5.2 (SHIP T4)
#[test]
fn ship_t04_gathering() {
    let (mut w, _) = gather_world();
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStart {
                player: P0,
                at: WEST_HARBOUR
            }
        ),
        Ok(())
    );
    // Starting again changes nothing.
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStart {
                player: P0,
                at: WEST_HARBOUR
            }
        ),
        Ok(())
    );
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStart {
                player: P1,
                at: WEST_HARBOUR
            }
        ),
        Err(Rejection::NotAHarbour)
    );
    // Three commands took the ticks 0 to 2; the pass is in the 101st update
    // of the expedition, tick 100.
    run(&mut w, 97);
    assert!(w.orders().is_empty());
    run(&mut w, 4);
    let h = w.harbour_at(WEST_HARBOUR).unwrap();
    assert_eq!(h.expedition, ExpeditionState::Gathering);
    assert_eq!(h.aside, [(PLANK, 2), (STONE, 6)]);
    assert_eq!(count(&w, WEST_HARBOUR, PLANK), 0);
    let planks = w.orders().iter().filter(|o| o.good == PLANK).count();
    assert_eq!(planks, 2);
    let builders = w
        .requests(P0)
        .iter()
        .filter(|r| matches!(r.requester, Requester::Harbour(_)) && r.profession == BUILDER)
        .count();
    assert_eq!(builders, 1);
    // The next pass changes neither the orders nor the request.
    run(&mut w, 101);
    assert_eq!(w.orders().iter().filter(|o| o.good == PLANK).count(), 2);
    assert_eq!(w.requests(P0).len(), 1);
}

// SHIP T14 (SHIP-5.2): the gathering pass counts all the harbour's orders of a
// good, the served ones whose ware is on its way too, also in a warehouse
// helper's hands; only open ones are cancelled. One of the two plank orders
// served (its plank still with the helper at the door): the next pass files
// none (four missing: three open, one on its way); a storage trip to the
// harbour does not count.
// spec: SHIP-5.2 (SHIP T14)
#[test]
fn ship_t14_served_orders_on_their_way_count() {
    let (mut w, _) = gather_world();
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStart {
                player: P0,
                at: WEST_HARBOUR
            }
        ),
        Ok(())
    );
    run(&mut w, 101);
    let planks = |w: &World| w.orders().iter().filter(|o| o.good == PLANK).count();
    assert_eq!(planks(&w), 4, "the first pass: four missing");
    // One is served: its order goes with the helper carrying the plank out.
    let i = w.orders.iter().position(|o| o.good == PLANK).unwrap();
    let order = w.orders.remove(i);
    let warehouse = w.target_of(WEST_HARBOUR).unwrap();
    let number = w.new_number();
    w.add_settler(crate::Settler {
        number,
        player: P0,
        profession: w.roles.helper.unwrap_or(0),
        list: crate::SettlerList::Carriers,
        walker: crate::movement::Walker::new(w.door_field(WEST_HARBOUR)),
        job: crate::SettlerJob::CarryOut {
            warehouse,
            destination: Some(w.flag_of(WEST_HARBOUR)),
            target: Some(order.target),
            order: Some(order),
            step: crate::settlers::CarryOutStep::Door { score: 0 },
        },
        timer: 1000,
        carrying: Some(PLANK),
    });
    // A plank on a storage trip to the harbour is no order of it.
    let mut storage = warehouse;
    storage.storage = true;
    let flag = w.flag_of(WEST_HARBOUR);
    w.new_ware_at(PLANK, flag, Some(flag), Some(storage));
    // The next pass, run at once.
    let h = w
        .harbours
        .iter()
        .position(|h| h.at == WEST_HARBOUR)
        .unwrap();
    w.gather_expedition(h);
    assert_eq!(planks(&w), 3, "3 open + 1 on its way: none filed");
    // With all four open again (the served one back), one is too many: an
    // open one is cancelled, not the one on its way.
    w.order(WEST_HARBOUR, PLANK);
    w.gather_expedition(h);
    assert_eq!(planks(&w), 3);
}

// SHIP T29a: a harbour gathering with every material, no builder set aside, one
// builder in its stock and two open builder requests: at pass P the stock
// builder is set aside, the earlier-filed open request cancelled (the other
// kept, the queue's turn on the same request), the state stays Gathering; at P
// + 101 Getting ship, nothing requested. With no builder in stock and one
// request open, nothing is requested.
// spec: SHIP-5.2a (SHIP T29a)
#[test]
fn ship_t29a_a_stock_builder_waits_for_the_next_pass() {
    use crate::requests::{Request, Requester};
    let (mut w, _) = gather_world();
    stock(&mut w, WEST_HARBOUR, PLANK, 4);
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    stock(&mut w, WEST_HARBOUR, BUILDER, 1);
    w.submit(Command::ExpeditionStart {
        player: P0,
        at: WEST_HARBOUR,
    });
    w.step();
    let h = w
        .harbours
        .iter()
        .position(|h| h.at == WEST_HARBOUR)
        .unwrap();
    assert_eq!(w.harbours[h].expedition, ExpeditionState::Gathering);
    let target = w.target_of(WEST_HARBOUR).unwrap();
    let builder = |harbour: Option<Point>| Request {
        player: P0,
        requester: Requester::Harbour(target),
        profession: BUILDER,
        harbour,
    };
    let other = Request {
        player: P0,
        requester: Requester::Unlinked,
        profession: BUILDER,
        harbour: None,
    };
    // Filed at the two passes before, another request between them; the
    // two are told apart by an attachment the test gives the second.
    let second = builder(Some((0, 0)));
    w.queue = vec![builder(None), other, second];
    w.queue_cursor = 2;
    // Pass P.
    w.gather_expedition(h);
    assert!(w.harbours[h].builder_aside);
    assert_eq!(count(&w, WEST_HARBOUR, BUILDER), 0);
    assert_eq!(w.queue, [other, second], "the first open one cancelled");
    assert_eq!(w.queue_cursor, 1, "still on the second");
    assert_eq!(w.harbours[h].expedition, ExpeditionState::Gathering);
    // Pass P + 101.
    w.gather_expedition(h);
    assert_eq!(w.harbours[h].expedition, ExpeditionState::GettingShip);
    assert_eq!(w.queue, [other, second], "nothing requested");
    // No builder in stock, one request open: nothing requested.
    let (mut w, _) = gather_world();
    stock(&mut w, WEST_HARBOUR, PLANK, 4);
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    w.submit(Command::ExpeditionStart {
        player: P0,
        at: WEST_HARBOUR,
    });
    w.step();
    w.queue = vec![builder(None)];
    w.gather_expedition(h);
    assert_eq!(w.queue, [builder(None)]);
    assert_eq!(w.harbours[h].expedition, ExpeditionState::Gathering);
    // And with none open, one is filed.
    w.queue.clear();
    w.gather_expedition(h);
    assert_eq!(w.queue, [builder(None)]);
}

// SHIP T33 (SHIP-5.2a 'no material was missing in this pass'): an expedition
// with its builder set aside, its 4 planks and 4 of its 6 stones; the last two
// stones are in the harbour's stock. The pass takes both and sets them aside,
// but stays in Gathering (they were missing at its start); the next pass, with
// nothing to set aside, goes to Getting ship.
// spec: SHIP-5.2a (SHIP T33)
#[test]
fn ship_t33_the_pass_that_sets_aside_the_last_stones_waits() {
    let (mut w, _) = gather_world();
    w.submit(Command::ExpeditionStart {
        player: P0,
        at: WEST_HARBOUR,
    });
    w.step();
    let h = w
        .harbours
        .iter()
        .position(|h| h.at == WEST_HARBOUR)
        .unwrap();
    assert_eq!(w.harbours[h].expedition, ExpeditionState::Gathering);
    w.harbours[h].builder_aside = true;
    w.harbours[h].aside = vec![(PLANK, 4), (STONE, 4)];
    stock(&mut w, WEST_HARBOUR, STONE, 2);
    w.gather_expedition(h);
    assert_eq!(count(&w, WEST_HARBOUR, STONE), 0);
    assert_eq!(w.harbours[h].aside, [(PLANK, 4), (STONE, 6)]);
    assert_eq!(w.harbours[h].expedition, ExpeditionState::Gathering);
    w.gather_expedition(h);
    assert_eq!(w.harbours[h].expedition, ExpeditionState::GettingShip);
}

// SHIP T5, T6: with everything there the next pass gets a ship; when it is
// docked the goods and the builder go aboard.
// spec: SHIP-5.3, SHIP-5.4, SHIP-5.5, UI-GAME-11.1 (T5, T6)
#[test]
fn ship_t05_t06_getting_the_ship_and_loading() {
    let (mut w, s) = gather_world();
    stock(&mut w, WEST_HARBOUR, PLANK, 4);
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    stock(&mut w, WEST_HARBOUR, BUILDER, 1);
    w.submit(Command::ExpeditionStart {
        player: P0,
        at: WEST_HARBOUR,
    });
    // First pass: everything is set aside, then the ship is looked for.
    step_until(&mut w, 300, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().expedition == ExpeditionState::GettingShip
    });
    let h = w.harbour_at(WEST_HARBOUR).unwrap();
    assert!(h.builder_aside);
    assert_eq!(count(&w, WEST_HARBOUR, BUILDER), 0);
    assert!(w.requests(P0).is_empty());
    // The next pass calls the nearest free ship.
    step_until(&mut w, 300, |w| {
        matches!(
            w.harbour_at(WEST_HARBOUR).unwrap().expedition,
            ExpeditionState::WaitingForShip(_)
        )
    });
    assert_eq!(
        w.harbour_at(WEST_HARBOUR).unwrap().expedition,
        ExpeditionState::WaitingForShip(s)
    );
    assert_eq!(w.ships()[s].vessel.expedition_call, Some(WEST_HARBOUR));
    // SHIP T6: the tick the ship is docked there the transfer is done.
    step_until(&mut w, 3000, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().expedition == ExpeditionState::Inactive
    });
    let v = &w.ships()[s].vessel;
    assert!(v.expedition);
    let mut aboard = v.aboard.clone();
    aboard.sort_unstable();
    assert_eq!(aboard, [(PLANK, 4), (STONE, 6), (BUILDER, 1)]);
    assert_eq!(v.harbour, None);
    assert_eq!((v.called, v.expedition_call), (None, None));
    assert!(w.harbour_at(WEST_HARBOUR).unwrap().aside.is_empty());
    assert!(w
        .harbour_at(WEST_HARBOUR)
        .unwrap()
        .docks
        .iter()
        .all(|d| d.docked.is_none()));
    run(&mut w, 2);
    assert_eq!(state_of(&w, s), ShipState::Waiting);
    // UI-GAME-11.1, 4.5 c: the message names the ship, whose name follows its
    // text in the row ("Ship is awaiting orders (Aurora)").
    assert!(w.messages().iter().any(|m| m.player == P0
        && m.text == "Ship waiting for Orders"
        && m.ship == Some(s as u32)));
}

/// A ship of player 0 on an expedition, waiting at (22, 12), with the
/// harbour spots A (30, 12), B (28, 12) and C (11, 12) on the west land.
fn voyage_world() -> (World, usize) {
    let mut w = sea_world();
    let s = ship(&mut w, P0, (22, 12));
    w.set_harbour_spots(vec![(30, 12), (28, 12), (11, 12)]);
    let v = &mut w.ships[s].vessel;
    v.launched = true;
    v.expedition = true;
    v.aboard = vec![(PLANK, 4), (STONE, 6), (BUILDER, 1)];
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Waiting);
    (w, s)
}

fn direction(w: &World, s: usize, spot: Point) -> usize {
    usize::from(movement::direction_toward(
        w.ships()[s].vessel.walker.at,
        spot,
    ))
}

// SHIP T7: of two spots in one direction the nearer is the option; a spot on
// enemy land gives none.
// spec: SHIP-6.1 (SHIP T7)
#[test]
fn ship_t07_landing_options() {
    let (mut w, s) = voyage_world();
    let (a, b, c) = ((30, 12), (28, 12), (11, 12));
    assert_eq!(direction(&w, s, a), direction(&w, s, b));
    // Enemy land around C.
    for f in grid::area(c, 3, 40, 30) {
        let i = w.terrain().index(f);
        w.owners[i] = Some(P1);
    }
    let options = w.landing_options(s);
    let d = direction(&w, s, b);
    assert_eq!(options[d].map(|l| l.spot), Some(b));
    // Its landing field is the first field of the ship's sea around it.
    let landing = options[d].unwrap().field;
    assert_eq!(w.region_of(landing), w.region_of((22, 12)));
    assert!(grid::distance(landing, b) <= 3);
    assert_eq!(options.iter().flatten().count(), 1, "C is on enemy land");
}

// SHIP T8, T9: go; arrive; found the harbour.
// spec: SHIP-6.2, SHIP-6.3, SHIP-6.4, SHIP-7.1, SHIP-7.2 (SHIP T8, T9)
#[test]
fn ship_t08_t09_go_and_found() {
    let (mut w, s) = voyage_world();
    // The east land is unowned and unexplored.
    for x in 26..40 {
        for y in 0..30 {
            let i = w.terrain().index((x, y));
            w.owners[i] = None;
            w.explored[i] = 0;
        }
    }
    let b = (28, 12);
    w.ships[s].vessel.options = w.landing_options(s);
    let d = direction(&w, s, b);
    let landing = w.ships()[s].vessel.options[d].expect("option B");
    assert_eq!(landing.spot, b);
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionGo {
                player: P0,
                ship: s as u32,
                direction: 7
            }
        ),
        Err(Rejection::NoSuchDirection)
    );
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionGo {
                player: P0,
                ship: s as u32,
                direction: d as u8
            }
        ),
        Ok(())
    );
    // A second go is refused while there is a target.
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionGo {
                player: P0,
                ship: s as u32,
                direction: d as u8
            }
        ),
        Err(Rejection::NotOnExpedition)
    );
    step_until(&mut w, 100, |w| state_of(w, s) == ShipState::Sailing);
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Waiting);
    let v = &w.ships()[s].vessel;
    assert_eq!(v.walker.at, landing.field);
    assert_eq!(v.target, None);
    assert!(v.port.is_some());
    assert!(!w.terrain().has(v.port.unwrap(), state::WATER));
    // Radius 6 explored around the landing field.
    assert!(w.is_explored(P0, (landing.field.0 + 5, landing.field.1)));
    // Arriving again sent the message.
    assert!(
        w.messages()
            .iter()
            .filter(|m| m.text == "Ship waiting for Orders")
            .count()
            >= 1
    );
    // SHIP T9: the ship is closer than 5 fields to the spot.
    assert!(grid::distance(landing.field, b) < 5);
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionBuildHarbor {
                player: P0,
                ship: s as u32
            }
        ),
        Ok(())
    );
    let site = w.site(b).expect("a harbour site");
    // SHIP T22: the builder walks from the site's field to its flag first.
    assert!(site.builder_on_way);
    assert_eq!(site.delivered, [(PLANK, 4), (STONE, 6)]);
    assert_eq!(w.building_at(b).unwrap().owner, P0);
    // Range 4 claimed, radius 6 explored at once.
    for f in grid::area(b, 4, 40, 30) {
        assert_eq!(w.field_owner(f), Some(P0), "{f:?}");
    }
    assert!(w.is_explored(P0, (b.0 + 6, b.1)));
    // The expedition is over; the empty ship searches; no material orders.
    let v = &w.ships()[s].vessel;
    assert!(!v.expedition && v.aboard.is_empty());
    assert_eq!(v.options, [None; 6]);
    run(&mut w, 400);
    assert!(w
        .orders()
        .iter()
        .all(|o| o.target.at != b || (o.good != PLANK && o.good != STONE)));
    assert!(w.site(b).is_some());
}

// SHIP T20, T21 (SHIP-7.2, SHIP-2.4; Q-1073): the ship of a founding keeps
// waiting in the founding's update (F, never set idle); in F + 1 it turns to
// returning, in F + 2, standing still, to searching; the search's first try
// comes in its second update after that (F + 4), and it sails for the nearest
// finished harbour.
// spec: SHIP-7.2 (SHIP T20, SHIP T22), SHIP-2.4 (SHIP T21), SHIP-6.5, SIM-START-4.4 (T16)
#[test]
fn ship_t20_t21_the_founded_ship_searches_from_returning() {
    let (mut w, s) = voyage_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    for x in 26..40 {
        for y in 0..30 {
            let i = w.terrain().index((x, y));
            w.owners[i] = None;
            w.explored[i] = 0;
        }
    }
    let b = (28, 12);
    // Rough ground around the spot (SHIP T22: levelled at the founding anyway).
    for (k, n) in w.terrain().neighbours(b).into_iter().flatten().enumerate() {
        crate::test_support::set_height(&mut w.terrain, n, 1500 * (k as i32 % 2));
    }
    assert!(w.needs_levelling(b, crate::BuildingSize::Harbor));
    w.ships[s].vessel.options = w.landing_options(s);
    let d = direction(&w, s, b);
    let go = Command::ExpeditionGo {
        player: P0,
        ship: s as u32,
        direction: d as u8,
    };
    assert_eq!(apply(&mut w, go), Ok(()));
    step_until(&mut w, 100, |w| state_of(w, s) == ShipState::Sailing);
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Waiting);
    // Founded in the late part of tick F, as the computer player does
    // (AI-2.1a; a command at a tick's start meets the ship's update after
    // it in the same tick), with one record of its (SIM-START T16).
    let before = w.next_object();
    w.step_then(move |_, _, _, _| {
        vec![Command::PlanHarbour {
            player: P0,
            ship: s as u32,
            records: 1,
        }]
    });
    assert!(w.late_results().iter().all(|r| r.outcome.is_ok()));
    assert!(w.site(b).is_some(), "founded");
    // SIM-START-4.4 b (SIM-START T16): the site, its record, its flag and the
    // flag's three ids, then the builder.
    assert_eq!(w.building_at(b).unwrap().serial, before);
    let (id, builder) = w
        .settlers()
        .find(|(_, x)| matches!(x.job, crate::SettlerJob::ToSite { .. }))
        .map(|(i, x)| (i, x.clone()))
        .expect("the builder walks to the flag");
    assert_eq!(builder.number, before + 6);
    assert_eq!(w.next_object(), before + 7);
    assert_eq!(builder.walker.at, b);
    assert_eq!(builder.walker.destination(), w.flag_of(b));
    assert_eq!(state_of(&w, s), ShipState::Waiting, "F: still waiting");
    // SHIP T22: the site levelled from its creation, though its ground is not
    // level.
    let site = w.site(b).unwrap();
    assert!(
        site.levelled() && !site.levelling_needed,
        "levelled at once"
    );
    assert!(site.leveller.is_none());
    let expected = [
        ShipState::Returning,
        ShipState::Search,
        ShipState::Search,
        ShipState::ToHarbour,
    ];
    for (k, state) in expected.into_iter().enumerate() {
        w.step();
        assert_eq!(state_of(&w, s), state, "F + {}", k + 1);
    }
    // SHIP T22: on the flag in A he stands one tick; the site has him as its builder
    // from A + 1 (his first work step in A + 2).
    let flag = w.flag_of(b);
    for _ in 0..200 {
        let x = w.settlers[id].as_ref().expect("still walking");
        if x.walker.at == flag && !x.walker.is_walking() {
            break;
        }
        w.step();
    }
    assert!(
        w.site(b).unwrap().builder.is_none(),
        "A: standing on the flag"
    );
    w.step();
    assert!(w.settlers[id].is_none(), "A + 1: on the site");
    assert!(w.site(b).unwrap().builder.is_some());
}

// SHIP T40 (SHIP-7.2): the founded site's ground is levelled with it: after the
// site's own height (ECO-HQ-4.8a) and its flag's ring (4.8b), each of the six
// neighbours takes the site's height as one levelling step (4.8), in the
// levelling order 2, 3, 4, 5, 0, 1 (ECO-HQ-4.3).
// spec: SHIP-7.2 (SHIP T40), ECO-HQ-4.8, ECO-HQ-4.8a, ECO-HQ-4.8b
#[test]
fn ship_t40_the_founded_sites_ground_is_levelled_in_the_levelling_order() {
    let (mut w, s) = voyage_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    for x in 26..40 {
        for y in 0..30 {
            let i = w.terrain().index((x, y));
            w.owners[i] = None;
            w.explored[i] = 0;
        }
    }
    let b = (28, 12);
    // A sample grid at the spot's height, then rough ground around the
    // spot, each neighbour at its own height.
    let (columns, rows) = w.terrain.sample_size();
    let base = w.terrain.height_at(b);
    w.terrain.samples = vec![base; (columns * rows) as usize];
    for (k, n) in w.terrain().neighbours(b).into_iter().flatten().enumerate() {
        let sample = grid::field_sample(n);
        w.terrain
            .set_sample_height(sample, base + 300 * (k as i32 + 1));
    }
    w.ships[s].vessel.options = w.landing_options(s);
    let d = direction(&w, s, b);
    let go = Command::ExpeditionGo {
        player: P0,
        ship: s as u32,
        direction: d as u8,
    };
    assert_eq!(apply(&mut w, go), Ok(()));
    step_until(&mut w, 100, |w| state_of(w, s) == ShipState::Sailing);
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Waiting);
    // The expected ground, made by hand on a copy: 4.8a, 4.8b, then the six
    // levelling steps in the given direction order.
    let levelled = |order: [u8; 6]| {
        let mut c = w.clone();
        c.level_site_height(b);
        let flag = c.flag_of(b);
        c.flag_height_ring(flag);
        let height = c.terrain.height_at(b);
        for d in order {
            let n = c.terrain.neighbour(b, d).expect("inside the map");
            c.set_field_height(n, height);
        }
        c.terrain.samples.clone()
    };
    let expected = levelled([2, 3, 4, 5, 0, 1]);
    assert_ne!(
        expected,
        levelled([0, 1, 2, 3, 4, 5]),
        "the order matters on this ground"
    );
    w.step_then(move |_, _, _, _| {
        vec![Command::PlanHarbour {
            player: P0,
            ship: s as u32,
            records: 1,
        }]
    });
    assert!(w.late_results().iter().all(|r| r.outcome.is_ok()));
    assert!(w.site(b).is_some(), "founded");
    let height = w.terrain.height_at(b);
    for n in w.terrain().neighbours(b).into_iter().flatten() {
        assert_eq!(w.terrain.height_at(n), height, "{n:?} levelled");
    }
    assert!(
        w.terrain.samples == expected,
        "every sample as the order 2..1"
    );
    // SHIP T22 stands: no leveller, the site levelled.
    let site = w.site(b).unwrap();
    assert!(site.levelled() && site.leveller.is_none());
}

// SHIP T17: a ship docked at a harbour, then loaded for an expedition: its
// options skip the spots of the harbour's continent within 3 fields of the
// ship, not the others.
// spec: SHIP-2.5, SHIP-2.7, SHIP-6.1 (SHIP T17)
#[test]
fn ship_t17_the_harbour_field_is_the_port() {
    let mut w = sea_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (20, 10));
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Docked);
    assert_eq!(w.ships()[s].vessel.port, Some(WEST_HARBOUR));
    // Two spots on the west land where a harbour fits: one within 3 fields
    // of the ship, one farther; one on the east land.
    let at = w.ships()[s].vessel.walker.at;
    let near = (0..30)
        .map(|y| (13, y))
        .find(|&f| grid::distance(at, f) <= 3 && w.harbour_site_for(P0, f))
        .expect("a free spot near the ship");
    let far = (0..30)
        .rev()
        .map(|y| (13, y))
        .find(|&f| grid::distance(at, f) > 6 && w.harbour_site_for(P0, f))
        .expect("a free spot far from the ship");
    w.set_harbour_spots(vec![near, far, (28, 12)]);
    let options = w.landing_options(s);
    let spots: Vec<Point> = options.iter().flatten().map(|l| l.spot).collect();
    assert!(!spots.contains(&near), "{spots:?}");
    assert!(
        spots.contains(&far) && spots.contains(&(28, 12)),
        "{spots:?}"
    );
    // Without a port none is skipped.
    w.ships[s].vessel.port = None;
    let spots: Vec<Point> = w
        .landing_options(s)
        .iter()
        .flatten()
        .map(|l| l.spot)
        .collect();
    assert!(spots.contains(&near), "{spots:?}");
}

// SHIP T18: an expedition ship's arrival: its port is the first land neighbour
// of the stop field in the order of directions 4, 5, 0, 1, 2, 3; a field
// with six Water neighbours gives none, and no harbour can be founded.
// spec: SHIP-2.7, SHIP-6.4, SHIP-7.1 (T18), UI-GAME-4.5
#[test]
fn ship_t18_the_first_land_neighbour() {
    let mut terrain = sea_terrain();
    // The stop field F (25, 10) on the sea's east shore: its neighbours in
    // directions 4 and 5 made Water, the one in direction 0 is land.
    let f = (25, 10);
    let n = |d: u8| terrain.neighbour(f, d).unwrap();
    let (n4, n5, n0) = (n(4), n(5), n(0));
    set(&mut terrain, n4, state::WATER);
    set(&mut terrain, n5, state::WATER);
    assert!(!terrain.has(n0, state::WATER));
    let mut w = world(terrain);
    assert_eq!(w.first_land_neighbour(f), Some(n0));
    // Direction 4 tested first: from (14, 10) its land wins over the land
    // in direction 3, (13, 10).
    assert_eq!(
        w.first_land_neighbour((14, 10)),
        w.terrain().neighbour((14, 10), 4)
    );
    assert_eq!(w.first_land_neighbour((20, 10)), None);
    // The arrival sets it: an expedition ship sails to (25, 10)'s field.
    w.set_harbour_spots(vec![(28, 10)]);
    let s = ship(&mut w, P0, (20, 10));
    let v = &mut w.ships[s].vessel;
    v.launched = true;
    v.expedition = true;
    v.port = Some((11, 10));
    v.target = Some(crate::navy::Landing {
        spot: (28, 10),
        field: f,
    });
    v.state = ShipState::Sailing;
    v.walker = movement::Walker::new(f);
    w.step();
    let v = &w.ships()[s].vessel;
    assert_eq!(state_of(&w, s), ShipState::Waiting);
    assert_eq!(v.port, Some(n0));
    // Stopping in open water: no port, Build harbour not possible.
    let v = &mut w.ships[s].vessel;
    v.target = Some(crate::navy::Landing {
        spot: (28, 10),
        field: (20, 10),
    });
    v.state = ShipState::Sailing;
    v.walker = movement::Walker::new((20, 10));
    w.step();
    assert_eq!(w.ships()[s].vessel.port, None);
    assert!(!w.can_found_harbour(P0, s));
}

// SHIP T10: five fields away is too far.
// spec: SHIP-7.1 (T10), UI-GAME-4.5
#[test]
fn ship_t10_too_far_to_found() {
    let (mut w, s) = voyage_world();
    let b = (28, 12);
    let v = &mut w.ships[s].vessel;
    v.port = Some((26, 12));
    v.walker = movement::Walker::new((23, 12));
    assert_eq!(grid::distance((23, 12), b), 5);
    // UI-GAME-4.5 (f): the window's view says the same as the command.
    assert!(!w.can_found_harbour(P0, s));
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionBuildHarbor {
                player: P0,
                ship: s as u32
            }
        ),
        Err(Rejection::NoHarbourSpot)
    );
    w.ships[s].vessel.walker = movement::Walker::new((24, 12));
    assert_eq!(grid::distance((24, 12), b), 4);
    assert!(w.can_found_harbour(P0, s));
    assert!(!w.can_found_harbour(P1, s));
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionBuildHarbor {
                player: P0,
                ship: s as u32
            }
        ),
        Ok(())
    );
}

// SHIP T11: cancelling a waiting expedition: the ship goes back to the nearest
// reachable harbour and gives the goods to its stock.
// spec: SHIP-6.5 (SHIP T11)
#[test]
fn ship_t11_cancel() {
    let (mut w, s) = voyage_world();
    harbour(&mut w, P0, WEST_HARBOUR);
    harbour(&mut w, P0, EAST_HARBOUR);
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStop {
                player: P1,
                ship: s as u32
            }
        ),
        Err(Rejection::NoSuchShip)
    );
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStop {
                player: P0,
                ship: s as u32
            }
        ),
        Ok(())
    );
    assert_eq!(
        apply(
            &mut w,
            Command::ExpeditionStop {
                player: P0,
                ship: s as u32
            }
        ),
        Err(Rejection::NotOnExpedition)
    );
    let v = &w.ships()[s].vessel;
    assert!(!v.expedition);
    assert_eq!(v.options, [None; 6]);
    // (22, 12) is nearer to the west harbour.
    let nearer = if grid::distance((22, 12), WEST_HARBOUR) < grid::distance((22, 12), EAST_HARBOUR)
    {
        WEST_HARBOUR
    } else {
        EAST_HARBOUR
    };
    step_until(&mut w, 3000, |w| w.ships()[s].vessel.aboard.is_empty());
    assert_eq!(count(&w, nearer, PLANK), 4);
    assert_eq!(count(&w, nearer, STONE), 6);
    assert_eq!(count(&w, nearer, BUILDER), 1);
}

/// A small building whose site needs two planks (SHIP T19).
const HUT: u32 = 7;
/// Its field on island B, east of H2.
const HUT_AT: Point = (28, 16);

/// SHIP T19's set-up: island A (the west) with a warehouse holding planks
/// and helpers, its road to harbour H1, and a finished ship of player 0 on
/// the sea; island B (the east) with harbour H2 (two helpers in stock, no
/// planks) and a hut's site needing two planks, its flag on a road to H2.
/// The site's orders are filed; no pass has run.
fn t19_world() -> World {
    t19_world_with(2)
}

/// SHIP T19's world with `helpers` helpers in H2's stock.
fn t19_world_with(helpers: u32) -> World {
    t19_world_of(helpers, 3, 2)
}

/// SHIP T19's world with `helpers` helpers in H2's stock, `planks` planks in
/// H1's warehouse and a hut needing `hut_planks` planks.
fn t19_world_of(helpers: u32, planks: u32, hut_planks: u32) -> World {
    let mut w = sea_world();
    w.building_types.insert(
        HUT,
        crate::BuildingType {
            frame_costs: vec![(PLANK, hut_planks)],
            ..crate::BuildingType::new(HUT, BuildingSize::Small)
        },
    );
    warehouse(&mut w, (4, 10));
    harbour(&mut w, P0, WEST_HARBOUR);
    harbour(&mut w, P0, EAST_HARBOUR);
    stock(&mut w, (4, 10), PLANK, planks);
    stock(&mut w, (4, 10), HELPER, 10);
    stock(&mut w, EAST_HARBOUR, HELPER, helpers);
    road_between(&mut w, (4, 10), WEST_HARBOUR);
    assert_eq!(
        apply(
            &mut w,
            Command::PlaceBuilding {
                player: P0,
                building: HUT,
                at: HUT_AT,
            }
        ),
        Ok(())
    );
    road_between(&mut w, HUT_AT, EAST_HARBOUR);
    w
}

/// H2's need of `good`: its count of attached requesters (0: no entry).
fn need(w: &World, good: u32) -> u32 {
    w.harbour_at(EAST_HARBOUR)
        .unwrap()
        .needs
        .iter()
        .find(|n| n.good == good)
        .map_or(0, |n| n.count)
}

/// The hut site's open plank orders and the harbour each is attached to.
fn hut_orders(w: &World) -> Vec<Option<Point>> {
    w.orders()
        .iter()
        .filter(|o| o.target.at == HUT_AT && o.good == PLANK)
        .map(|o| o.harbour)
        .collect()
}

// SHIP T12: a harbour whose island needs planks gets them from another harbour's
// network by ship: the hut's two plank orders attach to H2 (SHIP-4.1), H2
// asks H1, the planks are gathered, shipped and unloaded into H2, and the
// next passes serve the orders from H2's stock, which detaches them: the
// need is gone and the hut gets its planks. The planks reach H1 one at a
// time, so the one ship makes two trips: after the first unloading it lies
// idle at H2 with no transfer-call link and H1 calls it back (SHIP-4.4 'which
// link, exactly', SHIP T34).
// spec: SHIP-4.1, SHIP-4.2, SHIP-4.3, SHIP-4.4, SHIP-4.6 (SHIP T12)
#[test]
fn ship_t12_transfer_between_harbours() {
    let mut w = t19_world();
    let s = ship(&mut w, P0, (20, 10));
    // H2 asks H1 in its first pass.
    run(&mut w, 102);
    assert_eq!(
        w.harbour_at(WEST_HARBOUR).unwrap().transfers,
        [crate::Transfer {
            good: PLANK,
            count: 2,
            destination: EAST_HARBOUR
        }]
    );
    // (The site's builder request is attached too: no warehouse on either
    // island has a builder.)
    let planks = |w: &World| {
        w.harbour_at(EAST_HARBOUR)
            .unwrap()
            .needs
            .iter()
            .find(|n| n.good == PLANK)
            .cloned()
    };
    assert_eq!(planks(&w).unwrap().supplier, Some(WEST_HARBOUR));
    assert_eq!(need(&w, BUILDER), 1);
    // Within a while: the planks arrive at H1, the ship is called, loads,
    // sails and unloads at H2, twice; the passes send them on to the hut.
    let mut loads = Vec::new();
    let mut aboard = false;
    for _ in 0..12_000 {
        if hut_orders(&w).is_empty() {
            break;
        }
        w.step();
        let now = !w.ships()[s].vessel.cargo.is_empty();
        if now && !aboard {
            loads.push(w.ships()[s].vessel.cargo.clone());
        }
        aboard = now;
    }
    assert!(hut_orders(&w).is_empty(), "the hut's orders are served");
    let one = vec![crate::navy::Cargo {
        destination: EAST_HARBOUR,
        goods: vec![(PLANK, 1)],
    }];
    assert_eq!(loads, [one.clone(), one], "one plank per trip, one ship");
    assert_eq!(need(&w, PLANK), 0);
    assert_eq!(count(&w, WEST_HARBOUR, PLANK), 0);
    assert_eq!(count(&w, (4, 10), PLANK), 1);
    assert!(w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty());
    assert!(w.ships()[s].vessel.cargo.is_empty());
}

// SHIP T26 (SHIP-4 the passes' ticks, SHIP-4.2 a held good, SHIP-4.4
// corrections): harbours finished before the first tick make their first pass
// in the 102nd (no update in the finishing tick, the pass 101 updates later);
// H2 holds helpers, so its helper need is not asked; a ship lying docked at H1
// is called in the pass in which a plank is ready, and nothing is loaded in
// that pass; the next pass loads as many planks as H2's plank need counts then
// (one requester detached in between: one plank).
// spec: SHIP-4, SHIP-4.2, SHIP-4.4 (SHIP T26)
#[test]
fn ship_t26_passes_held_goods_and_the_call() {
    let mut w = t19_world();
    w.attach_need(EAST_HARBOUR, HELPER);
    let s = ship(&mut w, P0, (16, 10));
    // (The harbours were finished before the world's first tick.)
    step_until(&mut w, 200, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    assert_eq!(
        w.tick(),
        102,
        "the first update in the tick after the finishing, the first pass 101 later"
    );
    let transfers = &w.harbour_at(WEST_HARBOUR).unwrap().transfers;
    assert!(transfers.iter().any(|t| t.good == PLANK && t.count == 2));
    assert!(
        transfers.iter().all(|t| t.good != HELPER),
        "H2 holds helpers: its helper need is skipped"
    );
    // The ship searches, docks at H1 and lies idle there.
    step_until(&mut w, 2000, |w| {
        state_of(w, s) == ShipState::Idle && w.ships()[s].vessel.harbour == Some(WEST_HARBOUR)
    });
    // (A second docking place on the sea: the map's harbour has only the
    // one the ship lies at, and a call needs one free there.)
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .docks
        .push(crate::navy::Dock {
            field: (15, 14),
            reserved: None,
            docked: None,
        });
    // The call: in the pass a plank is ready; it ends the pass.
    step_until(&mut w, 4000, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().called.is_some()
    });
    assert!(count(&w, WEST_HARBOUR, PLANK) >= 1);
    assert!(
        w.ships()[s].vessel.cargo.is_empty(),
        "nothing loaded in the calling pass"
    );
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().called, Some(s));
    w.detach_need(EAST_HARBOUR, PLANK);
    assert_eq!(need(&w, PLANK), 1);
    let calling = w.harbour_at(WEST_HARBOUR).unwrap().counter;
    assert_eq!(calling, 0);
    run(&mut w, 100);
    assert!(w.ships()[s].vessel.cargo.is_empty());
    w.step();
    assert_eq!(
        w.ships()[s].vessel.cargo,
        [crate::navy::Cargo {
            destination: EAST_HARBOUR,
            goods: vec![(PLANK, 1)]
        }],
        "the destination's need as it is at the loading"
    );
}

// SHIP T32 (SHIP-4.4 'which ship, exactly', narrowed by 'which link, exactly'):
// (a) ship A sails to H1 after its own search when H1's pass finds a plank
// ready for H2: A has no transfer-call link and is moving, so it is not called;
// once it lies docked at H1 the next pass calls it (it stays) and a later one
// loads it. (a') A ship sailing to H1 that already holds H1's transfer-call
// link is called and keeps its route (no new route, the walk's goal unchanged).
// (b) Ship B lies idle at H2 after its search, free, with no transfer-call
// link: H1 calls it and it sails to H1.
// spec: SHIP-4.4 (SHIP T32)
#[test]
fn ship_t32_which_ship_a_transfer_calls() {
    let set_pass = |w: &mut World| {
        w.harbours
            .iter_mut()
            .find(|h| h.at == WEST_HARBOUR)
            .unwrap()
            .counter = 100;
    };
    // (a)
    let mut w = t19_world();
    let a = ship(&mut w, P0, (16, 10));
    step_until(&mut w, 400, |w| {
        state_of(w, a) == ShipState::ToHarbour && w.ships()[a].vessel.walker.is_walking()
    });
    assert_eq!(w.ships()[a].vessel.harbour, Some(WEST_HARBOUR));
    assert!(!w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty());
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    set_pass(&mut w);
    w.step();
    assert_eq!(
        w.harbour_at(WEST_HARBOUR).unwrap().called,
        None,
        "a ship sailing after its own search is no candidate"
    );
    assert_eq!(w.ships()[a].vessel.called, None);
    step_until(&mut w, 400, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().called == Some(a)
    });
    assert_eq!(state_of(&w, a), ShipState::Idle, "lies docked at H1");
    assert_eq!(w.ships()[a].vessel.harbour, Some(WEST_HARBOUR));
    step_until(&mut w, 400, |w| !w.ships()[a].vessel.cargo.is_empty());

    // (a')
    let mut w = t19_world();
    let a = ship(&mut w, P0, (16, 10));
    step_until(&mut w, 400, |w| {
        state_of(w, a) == ShipState::ToHarbour && w.ships()[a].vessel.walker.is_walking()
    });
    w.ships[a].vessel.called = Some(WEST_HARBOUR);
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    let goal = w.ships()[a].vessel.walker.destination();
    set_pass(&mut w);
    w.step();
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().called, Some(a));
    w.step();
    assert_eq!(state_of(&w, a), ShipState::ToHarbour, "keeps sailing here");
    assert_eq!(
        w.ships()[a].vessel.walker.destination(),
        goal,
        "no new route"
    );
    step_until(&mut w, 400, |w| !w.ships()[a].vessel.cargo.is_empty());

    // (b)
    let mut w = t19_world();
    let b = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| {
        state_of(w, b) == ShipState::Idle && w.ships()[b].vessel.harbour == Some(EAST_HARBOUR)
    });
    step_until(&mut w, 400, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    step_until(&mut w, 300, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().called.is_some()
    });
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().called, Some(b));
    assert_eq!(w.ships()[b].vessel.called, Some(WEST_HARBOUR));
    w.step();
    assert_eq!(state_of(&w, b), ShipState::ToHarbour, "sails to H1");
    assert_eq!(w.ships()[b].vessel.harbour, Some(WEST_HARBOUR));
    step_until(&mut w, 600, |w| !w.ships()[b].vessel.cargo.is_empty());
}

// SHIP T38 (SHIP-4.4 'the call only sets the two links'): a searching ship that
// a transfer calls is not made idle and gets no route: it keeps counting to its
// try (counter 100), sails then to the nearest harbour (here the calling one),
// lies there with the call's link and is loaded by a later pass.
// spec: SHIP-4.4 (SHIP T38), SHIP-2.3, SHIP-2.4
#[test]
fn ship_t38_a_searching_ship_that_is_called_keeps_searching() {
    let mut w = t19_world();
    let s = ship(&mut w, P0, (16, 10));
    step_until(&mut w, 200, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    // Searching, as a ship just finished (counter 9 at the call, as
    // measured).
    assert_eq!(state_of(&w, s), ShipState::Search);
    assert!(!w.ships()[s].vessel.walker.is_walking());
    w.ships[s].vessel.counter = 8;
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .counter = 100;
    w.step();
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().called, Some(s));
    let v = &w.ships()[s].vessel;
    assert_eq!(v.called, Some(WEST_HARBOUR));
    assert_eq!(
        state_of(&w, s),
        ShipState::Search,
        "the call leaves the state"
    );
    assert_eq!(v.counter, 9, "it counts on");
    assert!(!v.walker.is_walking(), "no route at the call");
    // It counts on to its try: still searching, standing, for 91 updates.
    for _ in 0..91 {
        w.step();
        assert_eq!(state_of(&w, s), ShipState::Search);
        assert!(!w.ships()[s].vessel.walker.is_walking());
    }
    assert_eq!(w.ships()[s].vessel.counter, 100);
    w.step();
    assert_eq!(
        state_of(&w, s),
        ShipState::ToHarbour,
        "the try at counter 100"
    );
    assert_eq!(w.ships()[s].vessel.harbour, Some(WEST_HARBOUR));
    step_until(&mut w, 400, |w| {
        state_of(w, s) == ShipState::Idle && w.ships()[s].vessel.harbour == Some(WEST_HARBOUR)
    });
    assert_eq!(
        w.ships()[s].vessel.called,
        Some(WEST_HARBOUR),
        "the link kept"
    );
    step_until(&mut w, 400, |w| !w.ships()[s].vessel.cargo.is_empty());
}

// SHIP T39 (SHIP-5.3 (5)): a searching ship called by an expedition keeps
// searching: the call sets only its expedition-call link (the harbour waits for
// the ship); the ship counts on to its try, sails then to the nearest harbour N
// (not the calling H), and lying idle there its expedition-call link sends it
// on to H.
// spec: SHIP-5.3 (SHIP T39), SHIP-2.3, SHIP-2.4
#[test]
fn ship_t39_a_searching_ship_called_by_an_expedition_keeps_searching() {
    let mut w = t19_world();
    let s = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 200, |w| state_of(w, s) == ShipState::Search);
    assert!(!w.ships()[s].vessel.walker.is_walking());
    w.ships[s].vessel.counter = 10;
    let h = w
        .harbours
        .iter()
        .position(|x| x.at == WEST_HARBOUR)
        .unwrap();
    w.harbours[h].expedition = ExpeditionState::GettingShip;
    w.get_ship(h);
    assert_eq!(w.harbours[h].expedition, ExpeditionState::WaitingForShip(s));
    let v = &w.ships()[s].vessel;
    assert_eq!(v.expedition_call, Some(WEST_HARBOUR));
    assert_eq!(
        state_of(&w, s),
        ShipState::Search,
        "the call leaves the state"
    );
    assert_eq!(v.counter, 10);
    assert!(!v.walker.is_walking(), "no route at the call");
    for k in 0..90 {
        w.step();
        assert_eq!(state_of(&w, s), ShipState::Search, "counting ({k})");
        assert!(!w.ships()[s].vessel.walker.is_walking());
    }
    assert_eq!(w.ships()[s].vessel.counter, 100);
    w.step();
    assert_eq!(state_of(&w, s), ShipState::ToHarbour, "the try");
    assert_eq!(
        w.ships()[s].vessel.harbour,
        Some(EAST_HARBOUR),
        "the nearest harbour, not the calling one"
    );
    step_until(&mut w, 600, |w| {
        state_of(w, s) == ShipState::ToHarbour && w.ships()[s].vessel.harbour == Some(WEST_HARBOUR)
    });
    assert_eq!(w.ships()[s].vessel.expedition_call, Some(WEST_HARBOUR));
}

// SHIP T34 (SHIP-4.4 'which link, exactly'): one ship nearer to H2 than to H1,
// a hut on H2's island needing 4 planks, H1's warehouse holding 1 plank at the
// start and getting 1 more after each unloading at H2. The ship's search docks
// it at H2; each of H1's calls takes it from there (free, no transfer-call
// link, though docked at H2): 4 deliveries of one plank, one after another, and
// the hut's orders are served.
// spec: SHIP-4.4 (SHIP T34)
#[test]
fn ship_t34_one_ship_four_deliveries() {
    let mut w = t19_world_of(2, 1, 4);
    let s = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| {
        state_of(w, s) == ShipState::Idle && w.ships()[s].vessel.harbour == Some(EAST_HARBOUR)
    });
    let mut deliveries = 0;
    let mut called_at_h2 = 0;
    let mut aboard = false;
    let mut was_called = false;
    for _ in 0..20_000 {
        if hut_orders(&w).is_empty() {
            break;
        }
        let lying = w.ships()[s].vessel.harbour;
        w.step();
        let v = &w.ships()[s].vessel;
        let called = v.called == Some(WEST_HARBOUR);
        if called && !was_called && lying == Some(EAST_HARBOUR) {
            called_at_h2 += 1;
        }
        was_called = called;
        let now = !v.cargo.is_empty();
        if aboard && !now {
            deliveries += 1;
            if deliveries < 4 {
                stock(&mut w, (4, 10), PLANK, 1);
            }
        }
        aboard = now;
    }
    assert!(hut_orders(&w).is_empty(), "the hut's 4 orders are served");
    assert_eq!(deliveries, 4);
    assert_eq!(called_at_h2, 4, "each call takes the ship lying at H2");
    assert_eq!(count(&w, (4, 10), PLANK), 0);
}

/// SHIP-4.3: the planks H1 has gathered or ordered: in stock, on their way
/// for an order, and the open orders.
fn gathered(w: &World) -> u32 {
    count(w, WEST_HARBOUR, PLANK)
        + w.on_the_way(WEST_HARBOUR, PLANK)
        + w.open_orders(WEST_HARBOUR, PLANK)
}

// SHIP T28 (SHIP-4.3 what an order wants): H2 asks H1 for 2 planks in its first
// pass (tick 102, after H1's pass in the list order: nothing gathered yet).
// H2's plank need then grows to 4 (H2 is not asked again, SHIP-4.2 (a)); at its
// next pass H1 gathers for the need as it counts then: 4 (the order's own count
// would gather 2).
// spec: SHIP-4.3 (SHIP T28)
#[test]
fn ship_t28_an_order_wants_the_destinations_need_now() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    run(&mut w, 102);
    let t = &w.harbour_at(WEST_HARBOUR).unwrap().transfers;
    assert_eq!((t.len(), t[0].count), (1, 2));
    assert_eq!(gathered(&w), 0);
    w.attach_need(EAST_HARBOUR, PLANK);
    w.attach_need(EAST_HARBOUR, PLANK);
    assert_eq!(need(&w, PLANK), 4);
    step_until(&mut w, 102, |w| gathered(w) > 0);
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().counter, 0, "H1's pass");
    assert_eq!(gathered(&w), 4);
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().transfers[0].count, 2);
}

// SHIP T28 (SHIP-4.3 when the pass runs within the tick): the harbour's pass is
// its building's own update, before the tick's transport jobs. H1's pass is put
// on tick 110, a matching tick (ECO-REQ-5.1, t mod 11 = 0): the plank orders it
// files there are matched in that same tick (one leaves the open orders at
// once); a pass after the transport jobs would leave both open until tick 121.
// spec: SHIP-4.3 (T28), ECO-REQ-0.2, ECO-REQ-5.1
#[test]
fn ship_t28_the_pass_comes_before_the_transport_jobs() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    step_until(&mut w, 200, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    assert_eq!(w.tick(), 102);
    // Updates 102 .. 109 raise the counter to 100; 110 is the pass.
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .counter = 92;
    run(&mut w, 8);
    assert_eq!(gathered(&w), 0);
    w.step();
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().counter, 0, "the pass");
    assert_eq!(gathered(&w), 2);
    assert!(
        w.open_orders(WEST_HARBOUR, PLANK) < 2,
        "matched in the pass's tick"
    );
}

// SHIP T30 (SHIP-4.3 what is "already on the way"): H2 has asked H1 for 2
// planks; H1 holds none and has no open order. A plank on a storage trip to H1
// lies at the warehouse's flag when H1's pass comes: it does not count, so the
// pass files 2 orders (counting it would file 1). After the pass H1's planks
// gathered for orders (stock, ordered planks on their way, open orders) are 2
// whether or not the matching then gives the stored plank to one of them.
// spec: SHIP-4.3 (T30), SHIP-5.2, ECO-REQ-5.5
#[test]
fn ship_t30_a_storage_trip_is_not_on_the_way() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    step_until(&mut w, 200, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    assert_eq!(need(&w, PLANK), 2);
    assert_eq!(gathered(&w), 0);
    let storage = crate::requests::Target {
        at: WEST_HARBOUR,
        serial: w.building_at(WEST_HARBOUR).unwrap().serial,
        storage: true,
    };
    let to = w.flag_of(WEST_HARBOUR);
    let plank = w.new_ware_at(PLANK, w.flag_of((4, 10)), Some(to), Some(storage));
    assert_eq!(w.on_the_way(WEST_HARBOUR, PLANK), 0, "a storage trip");
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .counter = 100;
    w.step();
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().counter, 0, "the pass");
    assert!(w.wares[plank].is_some());
    assert_eq!(count(&w, WEST_HARBOUR, PLANK), 0);
    assert_eq!(gathered(&w), 2);
}

// SHIP T41 (SHIP-4.3 the ship's cargo, 4.4 after the loading) on a small map: H1
// loads the 2 planks H2 needs. The transfer order stays in H1's list and,
// the 2 being aboard, H1's passes order nothing. With a third requester at H2
// the next pass orders 1 plank. H2's need entry ends (its requesters taken
// off one by one): the transfer order goes, the plank's order stays.
// spec: SHIP-4.3, SHIP-4.4 (T41), ECO-REQ-5.3
#[test]
fn ship_t41_after_the_loading() {
    let mut w = t19_world();
    let s = ship(&mut w, P0, (20, 10));
    w.warehouses
        .get_mut(&WEST_HARBOUR)
        .expect("H1")
        .add(PLANK, 2);
    step_until(&mut w, 4000, |w| !w.ships()[s].vessel.cargo.is_empty());
    let h1 = |w: &World| {
        let transfers = &w.harbour_at(WEST_HARBOUR).unwrap().transfers;
        transfers.iter().filter(|t| t.good == PLANK).count()
    };
    assert_eq!(w.ships()[s].vessel.cargo[0].goods, [(PLANK, 2)]);
    assert_eq!((h1(&w), need(&w, PLANK)), (1, 2), "the order stays");
    // The ship holds still with its cargo; H1's next pass.
    let hold = |w: &mut World| {
        let h = w.harbours.iter_mut().find(|h| h.at == WEST_HARBOUR);
        h.expect("H1").counter = 100;
        w.step();
    };
    hold(&mut w);
    assert_eq!(gathered(&w), 0, "2 needed, 2 aboard");
    w.attach_need(EAST_HARBOUR, PLANK);
    hold(&mut w);
    assert_eq!(gathered(&w), 1, "3 needed, 2 aboard");
    for left in (0..3).rev() {
        assert_eq!(h1(&w), 1);
        w.detach_need(EAST_HARBOUR, PLANK);
        assert_eq!(need(&w, PLANK), left);
    }
    assert_eq!((h1(&w), gathered(&w)), (0, 1));
}

/// H1's open builder requests.
fn h1_builder_requests(w: &World) -> u32 {
    let target = w.target_of(WEST_HARBOUR).unwrap();
    w.open_requests_of(P0, Requester::Harbour(target), |p| p == BUILDER)
}

/// Builders walking to H1 (out of the warehouse as a builder, or home to it).
fn builders_to_h1(w: &World) -> usize {
    let target = w.target_of(WEST_HARBOUR).unwrap();
    w.settlers()
        .filter(|(_, s)| {
            s.profession == BUILDER
                && match &s.job {
                    crate::SettlerJob::Home { target: t } => *t == target,
                    crate::SettlerJob::ToSite { target: t, .. } => *t == target,
                    _ => false,
                }
        })
        .count()
}

/// Puts H1's pass in the next tick and runs it.
fn h1_pass(w: &mut World) {
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .counter = 100;
    w.step();
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().counter, 0, "H1's pass");
}

// SHIP T31 (SHIP-4.3 'already on the way', settlers): H2 has asked H1 for a
// builder; H1's pass files one request, served from the warehouse, and the
// builder walks to H1 (as a builder, then home to it). At the next pass H1
// wants 1, holds none, has no open request and one builder walking to it: it
// files nothing (counting only an open request would file a second). With H2's
// need raised to 2 the pass files one; raised to 4, with that one still open,
// it files two (one per missing settler).
// spec: SHIP-4.3 (SHIP T31)
#[test]
fn ship_t31_a_settler_on_his_way_counts() {
    let mut w = t19_world();
    stock(&mut w, (4, 10), BUILDER, 2);
    ship(&mut w, P0, (20, 10));
    step_until(&mut w, 200, |w| {
        w.harbour_at(WEST_HARBOUR)
            .unwrap()
            .transfers
            .iter()
            .any(|t| t.good == BUILDER)
    });
    assert_eq!(need(&w, BUILDER), 1);
    h1_pass(&mut w);
    assert_eq!(h1_builder_requests(&w) as usize + builders_to_h1(&w), 1);
    step_until(&mut w, 60, |w| h1_builder_requests(w) == 0);
    assert_eq!(builders_to_h1(&w), 1);
    assert_eq!(count(&w, WEST_HARBOUR, BUILDER), 0);
    h1_pass(&mut w);
    assert_eq!(builders_to_h1(&w), 1, "still walking");
    assert_eq!(h1_builder_requests(&w), 0, "the walking builder counts");
    w.attach_need(EAST_HARBOUR, BUILDER);
    assert_eq!(need(&w, BUILDER), 2);
    h1_pass(&mut w);
    assert_eq!(h1_builder_requests(&w), 1);
    w.attach_need(EAST_HARBOUR, BUILDER);
    w.attach_need(EAST_HARBOUR, BUILDER);
    assert_eq!(
        builders_to_h1(&w) as u32 + count(&w, WEST_HARBOUR, BUILDER),
        1
    );
    h1_pass(&mut w);
    assert_eq!(
        h1_builder_requests(&w),
        3,
        "4 wanted, 1 walking or in stock, 1 open: 2 more"
    );
}

// ECO-REQ T45 (ECO-REQ-5.3 a harbour as H): H1 holds a transfer order of planks
// for H2, whose plank need is 2. H1 can spare for other users only min(A,
// max(0, A + B - 2)): none of 2 planks in stock, one of 3. Owing all it holds,
// H1 is no H for an order at its own flag; the warehouse of island A is (it
// counts its stock as before).
// spec: ECO-REQ-5.3 (ECO-REQ T45), SHIP-4.3
#[test]
fn ship_t45_a_harbour_spares_what_it_does_not_owe() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    step_until(&mut w, 200, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    assert_eq!(need(&w, PLANK), 2);
    let store = (4, 10);
    let h_of = |w: &mut World| {
        let flag = w.flag_of(WEST_HARBOUR);
        let costs = w.route_costs_to(P0, flag, crate::transport::Search::Ware);
        w.stocked_warehouse(P0, vec![WEST_HARBOUR, store], PLANK, flag, &costs)
            .map(|(h, _)| h)
    };
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    assert_eq!(w.spare_for_others(WEST_HARBOUR, PLANK), 0);
    assert_eq!(w.spare_for_others(store, PLANK), count(&w, store, PLANK));
    assert_eq!(h_of(&mut w), Some(store));
    stock(&mut w, WEST_HARBOUR, PLANK, 1);
    assert_eq!(w.spare_for_others(WEST_HARBOUR, PLANK), 1);
    assert_eq!(
        h_of(&mut w),
        Some(WEST_HARBOUR),
        "the nearer, with one to spare"
    );
}

// SHIP T19 (SHIP-4.1, Q-063): each of the hut's plank orders finds no warehouse
// with planks over island B's roads and, at its turn in the ware order pass
// (every 11 ticks, one order chosen per pass), is attached to H2 (reachable
// from the site's flag, a ship on its sea): H2's plank need is 2. With no ship
// on the sea no order is attached and H2 has no plank need.
// spec: SHIP-4.1 (SHIP T19)
#[test]
fn ship_t19_orders_attach_to_the_harbour() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    assert_eq!(hut_orders(&w), [None, None]);
    run(&mut w, 23);
    assert_eq!(hut_orders(&w), [Some(EAST_HARBOUR), Some(EAST_HARBOUR)]);
    assert_eq!(need(&w, PLANK), 2);
    // A later pass attaches nothing again.
    run(&mut w, 22);
    assert_eq!(need(&w, PLANK), 2);
    // No ship: nothing is attached.
    let mut w = t19_world();
    run(&mut w, 45);
    assert_eq!(hut_orders(&w), [None, None]);
    assert_eq!(need(&w, PLANK), 0);
    assert!(w.harbour_at(EAST_HARBOUR).unwrap().needs.is_empty());
}

// SHIP T24 (SHIP-4.1): the harbour choice of a ware order asks the stored ware
// route cost from the representative order's flag (here the hut's, its
// network's only orders) to each eligible harbour's flag: after the orders
// attach to H2, the store holds that pair; nothing is stored for H1, which no
// road from the hut reaches.
// spec: SHIP-4.1 (SHIP T24)
#[test]
fn ship_t24_the_harbour_choice_asks_the_stored_cost() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    let (hut_flag, east, west) = (
        w.flag_of(HUT_AT),
        w.flag_of(EAST_HARBOUR),
        w.flag_of(WEST_HARBOUR),
    );
    assert_eq!(w.route_store.stored(P0, hut_flag, east), None);
    run(&mut w, 23);
    assert_eq!(hut_orders(&w), [Some(EAST_HARBOUR), Some(EAST_HARBOUR)]);
    let stored = w.route_store.stored(P0, hut_flag, east);
    assert!(matches!(stored, Some(Some(_))), "{stored:?}");
    assert_eq!(w.route_store.stored(P0, hut_flag, west), None);
}

// SHIP T19a (SHIP-4.1, Q-063 end): T19 after a ship has unloaded one plank into
// H2. At the next pass the first plank order is served from H2: it takes the
// plank and is detached in that step (2 -> 1, before the plank leaves H2). Then
// the site is torn down: the second order is cancelled and detached at once (1
// -> 0). With H2 torn down instead, both orders are detached at once.
// spec: SHIP-4.1 (SHIP T19a)
#[test]
fn ship_t19a_orders_leave_the_need() {
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    run(&mut w, 23);
    assert_eq!(need(&w, PLANK), 2);
    // The plank the ship unloaded.
    stock(&mut w, EAST_HARBOUR, PLANK, 1);
    let ticks = step_until(&mut w, 12, |w| need(w, PLANK) == 1);
    assert!(ticks <= 11);
    assert_eq!(hut_orders(&w), [Some(EAST_HARBOUR)]);
    // The plank is on its way out of H2 (its helper carries it).
    assert_eq!(count(&w, EAST_HARBOUR, PLANK), 0);
    assert_eq!(
        apply(
            &mut w,
            Command::RemoveBuilding {
                player: P0,
                at: HUT_AT
            }
        ),
        Ok(())
    );
    assert_eq!(need(&w, PLANK), 0);
    assert!(w
        .harbour_at(EAST_HARBOUR)
        .unwrap()
        .needs
        .iter()
        .all(|n| n.good != PLANK));
    // H2 torn down instead: both orders detached at once.
    let mut w = t19_world();
    ship(&mut w, P0, (20, 10));
    run(&mut w, 23);
    assert_eq!(hut_orders(&w), [Some(EAST_HARBOUR), Some(EAST_HARBOUR)]);
    assert_eq!(
        apply(
            &mut w,
            Command::RemoveBuilding {
                player: P0,
                at: EAST_HARBOUR
            }
        ),
        Ok(())
    );
    assert_eq!(hut_orders(&w), [None, None]);
    assert!(w.harbour_at(EAST_HARBOUR).is_none());
}

/// The road from the hut's flag to H2's flag has a carrier assigned.
fn hut_road_has_carrier(w: &World) -> bool {
    let (a, b) = (w.flag_of(HUT_AT), w.flag_of(EAST_HARBOUR));
    w.roads.iter().flatten().any(|r| {
        let ends = (r.path[0], *r.path.last().unwrap());
        (ends == (a, b) || ends == (b, a)) && (r.carrier.is_some() || r.donkey.is_some())
    })
}

// SHIP T27 (SHIP-4.1, the ware network for a settler request too): the hut
// site's builder request finds no warehouse with a builder; while its road to
// H2 has no carrier assigned (no helper on island B) the flags are in different
// ware networks and the request is not attached.
// Once a helper is in H2 and the road's carrier is sent out, the request is
// attached at its next turn.
// spec: SHIP-4.1 (SHIP T27)
#[test]
fn ship_t27_a_settler_request_over_the_ware_network() {
    let mut w = t19_world_with(0);
    ship(&mut w, P0, (20, 10));
    run(&mut w, 150);
    assert!(!hut_road_has_carrier(&w));
    assert_eq!(need(&w, BUILDER), 0);
    stock(&mut w, EAST_HARBOUR, HELPER, 1);
    let sent = step_until(&mut w, 200, |w| {
        hut_road_has_carrier(w) || need(w, BUILDER) > 0
    });
    assert!(
        hut_road_has_carrier(&w),
        "not attached before the carrier is sent"
    );
    let attached = step_until(&mut w, 200, |w| need(w, BUILDER) == 1);
    assert!(sent + attached <= 200);
}

// The run is deterministic.
// spec: none (determinism of ships: same commands, same world)
#[test]
fn ship_runs_are_deterministic() {
    let run_once = || {
        let mut w = sea_world();
        warehouse(&mut w, (4, 10));
        harbour(&mut w, P0, WEST_HARBOUR);
        harbour(&mut w, P0, EAST_HARBOUR);
        stock(&mut w, (4, 10), PLANK, 3);
        stock(&mut w, (4, 10), HELPER, 10);
        road_between(&mut w, (4, 10), WEST_HARBOUR);
        let _ = &mut w;
        let mut w = t19_world();
        ship(&mut w, P0, (20, 10));
        run(&mut w, 3000);
        w.state_hash()
    };
    assert_eq!(run_once(), run_once());
}

// UI-GAME-4.5 c: the default name's counter is the owner's count of
// earlier ships, back to 0 after 20; a player names only its own ship, and
// the name stays with the ship.
// spec: UI-GAME-4.5
#[test]
fn ship_names() {
    let mut w = sea_world();
    let ships: Vec<usize> = (0..23).map(|_| ship(&mut w, P0, (20, 10))).collect();
    let other = ship(&mut w, P1, (20, 12));
    let index = |w: &World, i: usize| w.ship_name_index(i).unwrap();
    assert_eq!(index(&w, ships[0]), 0);
    assert_eq!(index(&w, ships[20]), 20);
    assert_eq!(index(&w, ships[21]), 0);
    assert_eq!(index(&w, ships[22]), 1);
    assert_eq!(index(&w, other), 0);
    assert_eq!(w.ship_name_index(99), None);
    let name = |player, ship: usize, name: &str| Command::NameShip {
        player,
        ship: ship as u32,
        name: name.into(),
    };
    assert_eq!(apply(&mut w, name(P0, ships[1], "Aurora")), Ok(()));
    assert_eq!(w.ships()[ships[1]].name.as_deref(), Some("Aurora"));
    assert_eq!(
        apply(&mut w, name(P0, other, "Mine")),
        Err(Rejection::NoSuchShip)
    );
    assert_eq!(
        apply(&mut w, name(P0, 99, "None")),
        Err(Rejection::NoSuchShip)
    );
    assert_eq!(w.ships()[other].name, None);
}

// FMT-S2M-4.8, 4.9: a world made without a map file stands in for the
// stored continent layer with its computed regions (blocked water -1); a
// game's setup layer is used as loaded, and a layer of another size than
// the map is ignored.
// spec: FMT-S2M-4.8, FMT-S2M-4.9
#[test]
fn the_continent_layer_is_the_setups_as_loaded() {
    let mut w = sea_world();
    let (west, sea, east) = ((5, 5), (20, 5), (35, 5));
    assert_eq!(w.continent_of(west), Some(w.region_of(west) as i32));
    assert_eq!(w.continent_of(sea), Some(w.region_of(sea) as i32));
    assert_ne!(w.continent_of(west), w.continent_of(east));
    assert_eq!(w.continent_of((40, 0)), None);
    let mut layer = vec![3; 40 * 30];
    layer[5 * 40 + 5] = -1;
    layer[5 * 40 + 35] = 7;
    w.set_continents(layer);
    assert_eq!(w.continent_of(west), Some(-1));
    assert_eq!(w.continent_of(sea), Some(3));
    assert_eq!(w.continent_of(east), Some(7));
    w.set_continents(vec![1; 10]);
    assert_eq!(w.continent_of(sea), Some(3));
}

// SHIP T23 (SHIP-5.2, the requested builder's way): the expedition's builder
// leaves the serving warehouse as a builder going to his site, out of the door
// to its flag only. There, in his arrival tick A, he is sent home
// (TRN-FREE-6.4a), his home the harbour (TRN-FREE-6.4 step 1, not the warehouse
// he just left): he stands in A + 1 and A + 2 and starts his road walk at
// progress 0 in A + 3, and goes into the harbour, where he is set aside at once
// (Q-1077, reading (a)).
// MIL-SOL T21, T22 (MIL-SOL-4.7a): a settler a warehouse sends for a harbour's
// request leaves as a released one: out to the warehouse's own flag only, sent
// home on arriving there (A), his home the harbour; he stands in A, A + 1 and A
// + 2 and walks to the harbour from A + 3 (the Weak game's soldier 97690 on the
// castle's flag (140, 50) in 63 170, walking on at progress 0 in 63 173; the
// hunter 97739 likewise).
// A soldier stands in his creation tick first, a worker moves in it.
// spec: MIL-SOL-4.7a (MIL-SOL T21, MIL-SOL T22), TRN-FREE-6.4a
#[test]
fn mil_sol_t21_a_settler_for_a_harbour_stops_on_the_warehouses_flag() {
    use crate::requests::Request;
    const WORKER: u32 = 0x30;
    let (mut w, _) = gather_world();
    let store = (4, 10);
    warehouse(&mut w, store);
    road_between(&mut w, store, WEST_HARBOUR);
    stock(&mut w, store, WORKER, 1);
    let target = w.target_of(WEST_HARBOUR).unwrap();
    w.queue.push(Request {
        player: P0,
        requester: Requester::Harbour(target),
        profession: WORKER,
        harbour: None,
    });
    let sent = |w: &World| {
        w.settlers
            .iter()
            .flatten()
            .find(|s| s.profession == WORKER)
            .cloned()
    };
    step_until(&mut w, 400, |w| sent(w).is_some());
    let s = sent(&w).unwrap();
    assert_eq!(
        s.walker.destination(),
        w.flag_of(store),
        "out to its flag only"
    );
    let flag = w.flag_of(store);
    step_until(&mut w, 200, |w| {
        sent(w).is_some_and(|s| matches!(s.job, crate::SettlerJob::Leaving { .. }))
    });
    let s = sent(&w).unwrap();
    assert_eq!(s.walker.at, flag, "A: sent home on the warehouse's flag");
    for tick in ["A + 1", "A + 2"] {
        w.step();
        let s = sent(&w).unwrap();
        assert_eq!(s.walker.at, flag);
        assert!(!s.walker.has_walk(), "he stands in {tick}");
    }
    w.step();
    let s = sent(&w).unwrap();
    assert!(s.walker.has_walk(), "A + 3: the walk to the harbour");
    assert_eq!(s.walker.progress_bits, 0);
    assert!(
        matches!(s.job, crate::SettlerJob::Home { target } if target.at == WEST_HARBOUR),
        "home: the harbour, {:?}",
        s.job
    );
}

// spec: SHIP-5.2 (SHIP T23, Q-1077), TRN-FREE-6.4, TRN-FREE-6.4a
#[test]
fn ship_t23_the_expedition_builders_way() {
    let (mut w, _) = gather_world();
    let store = (4, 10);
    warehouse(&mut w, store);
    road_between(&mut w, store, WEST_HARBOUR);
    stock(&mut w, WEST_HARBOUR, PLANK, 4);
    stock(&mut w, WEST_HARBOUR, STONE, 6);
    stock(&mut w, store, BUILDER, 3);
    w.submit(Command::ExpeditionStart {
        player: P0,
        at: WEST_HARBOUR,
    });
    let builder = |w: &World| {
        w.settlers
            .iter()
            .flatten()
            .find(|s| s.profession == BUILDER)
            .cloned()
    };
    step_until(&mut w, 400, |w| builder(w).is_some());
    let b = builder(&w).unwrap();
    assert!(
        matches!(b.job, crate::SettlerJob::ToSite { target, builder: true } if target.at == WEST_HARBOUR),
        "{:?}",
        b.job
    );
    assert_eq!(
        b.walker.destination(),
        w.flag_of(store),
        "out to its flag only"
    );
    let flag = w.flag_of(store);
    step_until(&mut w, 200, |w| {
        builder(w).is_some_and(|b| matches!(b.job, crate::SettlerJob::Leaving { .. }))
    });
    let b = builder(&w).unwrap();
    assert_eq!(b.walker.at, flag, "A: sent home on the warehouse's flag");
    for tick in ["A + 1", "A + 2"] {
        w.step();
        let b = builder(&w).unwrap();
        assert_eq!(b.walker.at, flag);
        assert!(!b.walker.has_walk(), "he stands in {tick}");
    }
    w.step();
    let b = builder(&w).unwrap();
    assert!(b.walker.has_walk(), "A + 3: the walk home");
    assert_eq!(b.walker.progress_bits, 0);
    assert!(
        matches!(b.job, crate::SettlerJob::Home { target } if target.at == WEST_HARBOUR),
        "home: the harbour, {:?}",
        b.job
    );
    let number = b.number;
    step_until(&mut w, 400, |w| {
        w.settlers.iter().flatten().all(|s| s.number != number)
    });
    // Q-1077, reading (a): taken in by the harbour gathering without a
    // builder, he is set aside at once, never its stock (so no later pass
    // sends him out again for its own request).
    let h = w.harbour_at(WEST_HARBOUR).unwrap();
    assert!(h.builder_aside, "set aside as he is taken in");
    assert_eq!(count(&w, WEST_HARBOUR, BUILDER), 0);
}

// SHIP T29 (SHIP-4.8): ship S idle at H1 (docked earlier, its link to H1); H1
// is torn down in tick t: in t nothing else happens to S, from t + 1 it has no
// link and searches, keeping its counter, and finds H2 and sails there. With H2
// gone too it searches every 101 ticks for good, on the water, never removed.
// spec: SHIP-4.8 (SHIP T29), SHIP-2.3, SHIP-2.4
#[test]
fn ship_t29_a_torn_down_harbour_sends_its_ship_searching() {
    let mut w = sea_world();
    let h2 = (11, 20);
    harbour(&mut w, P0, WEST_HARBOUR);
    let s = ship(&mut w, P0, (16, 10));
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Docked);
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Idle);
    harbour(&mut w, P0, h2);
    run(&mut w, 37);
    let counter = w.ships()[s].vessel.counter;
    assert_eq!(w.ships()[s].vessel.harbour, Some(WEST_HARBOUR));
    assert_eq!(
        apply(
            &mut w,
            Command::TearDown {
                player: P0,
                at: WEST_HARBOUR
            }
        ),
        Ok(())
    );
    assert!(w.harbour_at(WEST_HARBOUR).is_none());
    let v = &w.ships()[s].vessel;
    assert_eq!(v.harbour, None, "the link reads gone");
    assert_eq!(v.counter, counter, "the removal visits no ship");
    w.step();
    assert_eq!(state_of(&w, s), ShipState::Search);
    assert_eq!(w.ships()[s].vessel.counter, counter + 1, "its counter kept");
    step_until(&mut w, 200, |w| state_of(w, s) == ShipState::ToHarbour);
    assert_eq!(w.ships()[s].vessel.harbour, Some(h2));
    step_until(&mut w, 2000, |w| state_of(w, s) == ShipState::Docked);
    // H2 goes too: no harbour left, a search every 101 ticks, for good.
    assert_eq!(
        apply(&mut w, Command::TearDown { player: P0, at: h2 }),
        Ok(())
    );
    let mut tries = 0;
    for _ in 0..1010 {
        w.step();
        assert_eq!(w.ships().len(), 1, "never removed");
        let v = &w.ships()[s].vessel;
        assert!(
            matches!(
                v.state,
                ShipState::Search | ShipState::Idle | ShipState::MakingRoom
            ),
            "{:?} at {}",
            v.state,
            w.tick()
        );
        tries += usize::from(v.state == ShipState::Search && v.counter == 0);
    }
    assert!((9..=11).contains(&tries), "{tries} searches in 1010 ticks");
}

/// SHIP T35's world: land everywhere but a channel of Water one field wide,
/// the row y = 10 from x = 14 to x = 25.
fn channel_world() -> World {
    let mut w = sea_world();
    for field in w.terrain.fields().collect::<Vec<_>>() {
        let (x, y) = field;
        if (14..=25).contains(&x) && y != 10 {
            set(&mut w.terrain, field, state::FOR_BUILDING);
        }
    }
    w
}

/// A launched expedition ship of player 0 at `from` sailing along the
/// channel to `to`.
fn sailing(w: &mut World, from: Point, to: Point) -> usize {
    let s = ship(w, P0, from);
    let v = &mut w.ships[s].vessel;
    v.launched = true;
    v.expedition = true;
    v.target = Some(crate::navy::Landing {
        spot: to,
        field: to,
    });
    v.state = ShipState::Sailing;
    let step: i32 = if to.0 > from.0 { 1 } else { -1 };
    let path: Vec<Point> = (1..=from.0.abs_diff(to.0) as i32)
        .map(|k| ((from.0 as i32 + step * k) as _, from.1))
        .collect();
    v.walker.walk(path);
    s
}

/// The ticks until each ship of `ships` stops, and whether two of them
/// were ever on one field or swapped fields in one update.
fn sail_out(w: &mut World, ships: &[usize]) -> (Vec<u32>, bool) {
    let mut done = vec![0; ships.len()];
    let mut met = false;
    let mut before: Vec<Point> = ships
        .iter()
        .map(|&s| w.ships()[s].vessel.walker.at)
        .collect();
    for t in 1..=2000 {
        w.step();
        let now: Vec<Point> = ships
            .iter()
            .map(|&s| w.ships()[s].vessel.walker.at)
            .collect();
        for i in 0..ships.len() {
            for j in i + 1..ships.len() {
                met |= now[i] == now[j] || (now[i] == before[j] && now[j] == before[i]);
            }
            if done[i] == 0 && !w.ships()[ships[i]].vessel.walker.is_walking() {
                done[i] = t;
            }
        }
        before = now;
        if done.iter().all(|&d| d > 0) {
            break;
        }
    }
    (done, met)
}

// SHIP T35 (SHIP-3.1 'other ships', Q-064): ships never block each other. In a
// channel one field wide, A and B sail from its two ends to the other end: they
// pass through each other with no wait, each arriving after as many ticks as
// alone; with B lying still in the channel, A sails through its field without
// stopping.
// spec: SHIP-3.1 (SHIP T35)
#[test]
fn ship_t35_ships_pass_through_each_other() {
    let (west, east) = ((14, 10), (25, 10));
    let mut w = channel_world();
    let a = sailing(&mut w, west, east);
    let (alone_a, _) = sail_out(&mut w, &[a]);
    let mut w = channel_world();
    let b = sailing(&mut w, east, west);
    let (alone_b, _) = sail_out(&mut w, &[b]);

    let mut w = channel_world();
    let a = sailing(&mut w, west, east);
    let b = sailing(&mut w, east, west);
    let (both, met) = sail_out(&mut w, &[a, b]);
    assert!(met, "they meet in the channel");
    assert_eq!(both, [alone_a[0], alone_b[0]], "no wait for the other");
    assert_eq!(w.ships()[a].vessel.walker.at, east);
    assert_eq!(w.ships()[b].vessel.walker.at, west);

    let mut w = channel_world();
    let a = sailing(&mut w, west, east);
    let still = ship(&mut w, P0, (20, 10));
    w.ships[still].vessel.launched = true;
    w.ships[still].vessel.state = ShipState::Waiting;
    w.ships[still].vessel.expedition = true;
    let (through, met) = sail_out(&mut w, &[a, still]);
    assert!(met, "A passes B's field");
    assert_eq!(through[0], alone_a[0], "A does not stop for B");
    assert_eq!(w.ships()[still].vessel.walker.at, (20, 10));
}

// SHIP T37 (SHIP-5.3 'the expedition call is a link of its own'): the
// expedition call and the transfer call are two links; neither call tests or
// clears the other's. (a) A ship S lying idle at H2 just called by H1's
// expedition is still a free candidate for H2's transfer call, and holding both
// it goes to H1 first; (c) a ship holding a transfer-call link is not taken by
// an expedition; 5.5's transfer clears only the expedition link, 4.5's release
// only the transfer link.
// spec: SHIP-5.3 (SHIP T37), SHIP-4.4, SHIP-2.3
#[test]
fn ship_t37_the_two_calls_two_links() {
    let index = |w: &World, at: Point| w.harbours.iter().position(|h| h.at == at).unwrap();
    // (a)
    let mut w = t19_world();
    let s = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| {
        state_of(w, s) == ShipState::Idle && w.ships()[s].vessel.harbour == Some(EAST_HARBOUR)
    });
    let (h1, h2) = (index(&w, WEST_HARBOUR), index(&w, EAST_HARBOUR));
    w.harbours[h1].expedition = ExpeditionState::GettingShip;
    w.get_ship(h1);
    assert_eq!(
        w.harbours[h1].expedition,
        ExpeditionState::WaitingForShip(s)
    );
    assert_eq!(w.ships()[s].vessel.expedition_call, Some(WEST_HARBOUR));
    assert_eq!(w.ships()[s].vessel.called, None, "not a transfer call");
    assert_eq!(
        w.transfer_ship(h2, P0, WEST_HARBOUR),
        Some(s),
        "free for any harbour's transfer call"
    );
    w.ships[s].vessel.called = Some(EAST_HARBOUR);
    w.harbours[h2].called = Some(s);
    w.step();
    assert_eq!(state_of(&w, s), ShipState::ToHarbour);
    assert_eq!(
        w.ships()[s].vessel.harbour,
        Some(WEST_HARBOUR),
        "the expedition call first"
    );
    // 5.5's transfer clears only the expedition link.
    w.transfer_to_ship(h1, s);
    let v = &w.ships()[s].vessel;
    assert_eq!(v.expedition_call, None);
    assert_eq!(v.called, Some(EAST_HARBOUR), "the transfer link kept");
    assert_eq!(w.harbours[h2].called, Some(s));

    // (c)
    let mut w = t19_world();
    let s = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| {
        state_of(w, s) == ShipState::Idle && w.ships()[s].vessel.harbour == Some(EAST_HARBOUR)
    });
    let h1 = index(&w, WEST_HARBOUR);
    w.ships[s].vessel.called = Some(WEST_HARBOUR);
    w.harbours[h1].expedition = ExpeditionState::GettingShip;
    w.get_ship(h1);
    assert_eq!(
        w.harbours[h1].expedition,
        ExpeditionState::GettingShip,
        "a ship with a transfer-call link is not taken"
    );
    assert_eq!(w.ships()[s].vessel.expedition_call, None);
}

// The ware ledger when a harbour goes (SHIP-4.8 2 and item 4's stand-in,
// Q-1089) and when a cargo entry's destination cannot be reached (SHIP-4.6,
// Q-066): the goods set aside and the cargo entries dropped are lost, and
// they leave the ledger as used up, so the soak's ware conservation holds.
// The 200 000-tick Storm Coast soak broke it at tick 180 743 (ship 0's two
// wares) before.
// spec: SHIP-4.8, SHIP-4.6
#[test]
fn wares_lost_with_a_harbour_or_an_unreachable_cargo_leave_the_ledger() {
    let mut w = sea_world();
    for g in [PLANK, STONE] {
        w.goods.insert(
            g,
            crate::GoodRules {
                kind: crate::GoodKind::Ware,
                ..crate::GoodRules::default()
            },
        );
    }
    let h2 = (11, 20);
    harbour(&mut w, P0, WEST_HARBOUR);
    harbour(&mut w, P0, h2);
    let s = ship(&mut w, P0, (16, 10));
    w.ships[s].vessel.cargo = vec![
        crate::navy::Cargo {
            destination: h2,
            goods: vec![(PLANK, 2)],
        },
        crate::navy::Cargo {
            destination: (4, 10),
            goods: vec![(STONE, 3)],
        },
    ];
    let i = w.harbours.iter().position(|h| h.at == h2).unwrap();
    w.harbours[i].aside = vec![(STONE, 1)];
    let used = |w: &World, g: u32| w.ledger().used.get(&g).copied().unwrap_or(0);
    let (planks, stones) = (used(&w, PLANK), used(&w, STONE));
    let mut checker = crate::invariants::Checker::new(&w);
    assert_eq!(
        apply(&mut w, Command::TearDown { player: P0, at: h2 }),
        Ok(())
    );
    assert_eq!(w.ships()[s].vessel.cargo.len(), 1, "h2's entry dropped");
    assert_eq!(used(&w, PLANK) - planks, 2, "the cargo for h2");
    assert_eq!(used(&w, STONE) - stones, 1, "the goods set aside in h2");
    for _ in 0..200 {
        w.step();
        let broken = checker.check(&w);
        assert!(broken.is_empty(), "tick {}: {broken:?}", w.tick());
        if w.ships()[s].vessel.cargo.is_empty() {
            break;
        }
    }
    assert!(
        w.ships()[s].vessel.cargo.is_empty(),
        "the unreachable entry lost"
    );
    assert_eq!(used(&w, STONE) - stones, 4, "and its stones used up");
}

const GUARD: u32 = 8;
const PRIVATE: u32 = 0x30;

// SHIP T36 (SHIP-4.1, a military building's soldier request): a guard building
// on island B, whose roads reach H2 and no warehouse with a soldier, files its
// soldier request. With no warehouse able to send one over land the request is
// attached to H2 as a need of the private's good; H2 asks H1, which gathers the
// private from the warehouse on island A (a request linked to H1), and the ship
// brings him over to the guard. Without the attachment H2 has no soldier need
// and the guard stays empty.
// spec: SHIP-4.1 (SHIP T36), SHIP-4.2, SHIP-4.3, MIL-SOL-4.7
#[test]
fn ship_t36_a_soldier_request_goes_to_a_harbour() {
    let mut w = sea_world();
    let mut guard = crate::BuildingType::new(GUARD, BuildingSize::Small);
    guard.soldier_limit = 1;
    guard.worker_limit = 0;
    guard.territory_range = 8;
    guard.explore_radius = 11;
    w.building_types.insert(GUARD, guard);
    w.military_rules.soldiers = [Some(PRIVATE), None, None, None, None];
    w.military_rules.max_health = [3; 5];
    w.goods.insert(
        PRIVATE,
        GoodRules {
            kind: GoodKind::Settler,
            ..GoodRules::default()
        },
    );
    warehouse(&mut w, (4, 10));
    harbour(&mut w, P0, WEST_HARBOUR);
    harbour(&mut w, P0, EAST_HARBOUR);
    stock(&mut w, (4, 10), PRIVATE, 2);
    stock(&mut w, (4, 10), HELPER, 10);
    stock(&mut w, EAST_HARBOUR, HELPER, 10);
    road_between(&mut w, (4, 10), WEST_HARBOUR);
    w.put_building(P0, GUARD, BuildingSize::Small, HUT_AT, false);
    w.complete(HUT_AT);
    road_between(&mut w, HUT_AT, EAST_HARBOUR);
    ship(&mut w, P0, (20, 10));
    let attached = step_until(&mut w, 400, |w| need(w, PRIVATE) == 1);
    assert!(attached < 400, "the soldier request is attached to H2");
    let soldiers = |w: &World| w.military[&HUT_AT].soldiers.len();
    step_until(&mut w, 6000, |w| soldiers(w) == 1);
    assert_eq!(soldiers(&w), 1, "a private brought over by ship");
    assert_eq!(count(&w, (4, 10), PRIVATE), 1);
}

// SHIP T42 (SHIP-4.4, the release at the end of the pass): a harbour's pass
// in which no order reaches its called ship releases the ship, whether it lies
// there or still sails there. Ship B, called by H1 from H2, sails to H1; at
// H1's next pass no plank is in stock, so B loses the call on both sides while
// sailing. It keeps its route, docks at H1 and lies idle there with no call.
// spec: SHIP-4.4 (SHIP T42)
#[test]
fn ship_t42_a_called_ship_still_sailing_is_released() {
    let mut w = t19_world();
    let b = ship(&mut w, P0, (24, 10));
    step_until(&mut w, 600, |w| {
        state_of(w, b) == ShipState::Idle && w.ships()[b].vessel.harbour == Some(EAST_HARBOUR)
    });
    step_until(&mut w, 400, |w| {
        !w.harbour_at(WEST_HARBOUR).unwrap().transfers.is_empty()
    });
    stock(&mut w, WEST_HARBOUR, PLANK, 2);
    step_until(&mut w, 300, |w| {
        w.harbour_at(WEST_HARBOUR).unwrap().called.is_some()
    });
    assert_eq!(w.harbour_at(WEST_HARBOUR).unwrap().called, Some(b));
    w.step();
    assert_eq!(state_of(&w, b), ShipState::ToHarbour, "sails to H1");
    let goal = w.ships()[b].vessel.walker.destination();
    // Nothing ready at the next pass.
    let planks = count(&w, WEST_HARBOUR, PLANK);
    let store = w.warehouses.get_mut(&WEST_HARBOUR).unwrap();
    for _ in 0..planks {
        store.take(PLANK);
    }
    w.harbours
        .iter_mut()
        .find(|h| h.at == WEST_HARBOUR)
        .unwrap()
        .counter = 100;
    w.step();
    assert!(w.ships()[b].vessel.walker.is_walking(), "still sailing");
    assert_eq!(
        w.harbour_at(WEST_HARBOUR).unwrap().called,
        None,
        "released while it sails"
    );
    assert_eq!(w.ships()[b].vessel.called, None);
    assert_eq!(state_of(&w, b), ShipState::ToHarbour);
    assert_eq!(w.ships()[b].vessel.walker.destination(), goal, "same route");
    step_until(&mut w, 600, |w| !w.ships()[b].vessel.walker.is_walking());
    w.step();
    w.step();
    assert_eq!(state_of(&w, b), ShipState::Idle, "lies idle at H1");
    assert_eq!(w.ships()[b].vessel.harbour, Some(WEST_HARBOUR));
    assert_eq!(w.ships()[b].vessel.called, None);
}
