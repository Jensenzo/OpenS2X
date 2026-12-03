//! Ships, harbours and expeditions (`specs/SHIP-ships-expeditions.md`).
//!
//! A finished ship is a [`Vessel`] with a state machine (SHIP-2); a finished
//! harbour is a [`Harbour`] with docking places (SHIP-1), transfer orders
//! (SHIP-4) and an expedition (SHIP-5). Both are updated in
//! `World::update_navy`, ships first, then harbours (the order between the
//! two is not traced, Q-154).

mod expeditions;
mod harbours;
mod ships;

use std::collections::VecDeque;

use crate::grid::Point;
use crate::map::{state, Terrain};
use crate::movement::Walker;
use crate::{PlayerId, World};

/// Counters run 0 to 100, one event every 101 updates (SHIP-2.4, SHIP-4,
/// SHIP-5.2).
const PERIOD_LAST: u32 = 100;

/// SHIP-2.2: what a ship is doing (the binary's names in quotes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShipState {
    Idle,
    /// "search"
    Search,
    /// "to harbour"
    ToHarbour,
    /// "docked"
    Docked,
    /// "waiting" for an expedition decision
    Waiting,
    /// "sailing" to an expedition position
    Sailing,
    /// "unloading" (transfer of goods)
    Unloading,
    /// "making room" (move to a free position)
    MakingRoom,
    /// "returning" after a cancelled expedition
    Returning,
}

/// Goods aboard for a destination harbour (SHIP-4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cargo {
    pub destination: Point,
    /// (good, count); soldiers and other settlers are goods of their
    /// profession.
    pub goods: Vec<(u32, u32)>,
}

/// A landing option: the harbour spot and the field of the ship's sea the ship
/// sails to (SHIP-6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    pub spot: Point,
    pub field: Point,
}

/// The state of a finished ship.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vessel {
    /// The state machine has started on a water field (SHIP-2.1).
    pub launched: bool,
    pub state: ShipState,
    /// The search counter, 0 to 100 (SHIP-2.4).
    pub counter: u32,
    pub walker: Walker,
    /// The harbour it is linked to (reserved or docked there), by field.
    pub harbour: Option<Point>,
    /// The transfer-call link, the harbour that has called it to load
    /// (SHIP-4.4).
    pub called: Option<Point>,
    /// The expedition-call link, a link of its own: no transfer call tests or
    /// clears it (SHIP-5.3).
    pub expedition_call: Option<Point>,
    /// The last port position (SHIP-2.5, 6.4).
    pub port: Option<Point>,
    pub cargo: Vec<Cargo>,
    /// SHIP-6: expedition mode, and what is aboard for it (the harbour's
    /// materials and the builder).
    pub expedition: bool,
    pub aboard: Vec<(u32, u32)>,
    pub target: Option<Landing>,
    /// One option per compass direction (SHIP-6.1).
    pub options: [Option<Landing>; 6],
}

impl Vessel {
    pub fn new(at: Point) -> Self {
        Self {
            launched: false,
            state: ShipState::Idle,
            counter: 0,
            walker: Walker::new(at),
            harbour: None,
            called: None,
            expedition_call: None,
            port: None,
            cargo: Vec::new(),
            expedition: false,
            aboard: Vec::new(),
            target: None,
            options: [None; 6],
        }
    }
}

/// A docking place and the ships (by index) that have it reserved or are docked
/// at it (SHIP-1.2, 1.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dock {
    pub field: Point,
    pub reserved: Option<usize>,
    pub docked: Option<usize>,
}

/// A good the harbour's island needs from overseas (SHIP-4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Need {
    pub good: u32,
    pub count: u32,
    /// The harbour that has been given the transfer order.
    pub supplier: Option<Point>,
    /// The harbours already asked (SHIP-4.2 a).
    pub asked: Vec<Point>,
}

/// A transfer order: `count` of `good` for the harbour at `destination`
/// (SHIP-4.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub good: u32,
    pub count: u32,
    pub destination: Point,
}

/// The harbour side of an expedition (SHIP-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpeditionState {
    Inactive,
    /// SHIP-5.2
    Gathering,
    /// SHIP-5.3
    GettingShip,
    /// The called ship, by index (SHIP-5.4).
    WaitingForShip(usize),
}

/// A finished harbour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harbour {
    pub at: Point,
    pub docks: Vec<Dock>,
    /// The pass counter, 0 to 100 (SHIP-4).
    pub counter: u32,
    pub needs: Vec<Need>,
    pub transfers: Vec<Transfer>,
    /// The ship called to load, by index (SHIP-4.4).
    pub called: Option<usize>,
    pub expedition: ExpeditionState,
    pub expedition_counter: u32,
    /// Materials set aside, and whether the builder is (SHIP-5.2).
    pub aside: Vec<(u32, u32)>,
    pub builder_aside: bool,
    /// SHIP-4: finished in this tick; its first update is in the next, so its
    /// passes fall 101, 202, ... ticks after its finishing.
    pub fresh: bool,
}

/// One row of a harbour's expedition page (UI-GAME-8.1, SHIP-5.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpeditionGood {
    pub good: u32,
    pub required: u32,
    pub aside: u32,
}

/// Labels the connected regions of the map: water fields that are not
/// DoodadBlocked (the seas, SHIP-3.1) and, apart, the other fields (land
/// continents). Label 0 is blocked water. The landmass tests that the specs
/// tie to the map's stored continents read [`World::continent_of`] instead
/// (FMT-S2M-4.9).
pub(crate) fn compute_regions(terrain: &Terrain) -> Vec<u32> {
    let mut label = vec![0u32; terrain.len()];
    let kind = |f: Point| -> Option<bool> {
        let water = terrain.has(f, state::WATER);
        if water && terrain.has(f, state::DOODAD_BLOCKED) {
            None
        } else {
            Some(water)
        }
    };
    let mut next = 0;
    for start in terrain.fields() {
        if label[terrain.index(start)] != 0 {
            continue;
        }
        let Some(water) = kind(start) else { continue };
        next += 1;
        label[terrain.index(start)] = next;
        let mut queue = VecDeque::from([start]);
        while let Some(f) = queue.pop_front() {
            for n in terrain.neighbours(f).into_iter().flatten() {
                let i = terrain.index(n);
                if label[i] == 0 && kind(n) == Some(water) {
                    label[i] = next;
                    queue.push_back(n);
                }
            }
        }
    }
    label
}

/// The stand-in continent layer of a world made without a map file (tests,
/// fixtures): each region of [`compute_regions`] as its own index, blocked
/// water -1. A game from a map loads the file's layer (FMT-S2M-4.9).
pub(crate) fn continents_from_regions(regions: &[u32]) -> Vec<i32> {
    regions
        .iter()
        .map(|&r| if r == 0 { -1 } else { r as i32 })
        .collect()
}

impl World {
    /// FMT-S2M-4.8, 4.9: the map's continent layer, used as loaded; a layer
    /// of another size than the map is ignored.
    pub fn set_continents(&mut self, continents: Vec<i32>) {
        if continents.len() == self.terrain.len() {
            self.continents = continents;
        }
    }

    /// FMT-S2M-4.8, 4.9: the map's stored continent index of `field`, -1
    /// for none (mountains and other blocked ground, doodad-blocked water);
    /// `None` outside the map. Landmass tests compare indices for equality,
    /// so two -1 fields are on the same landmass.
    pub fn continent_of(&self, field: Point) -> Option<i32> {
        self.terrain
            .contains(field)
            .then(|| self.continents[self.terrain.index(field)])
    }

    /// FMT-S2M-4.9: the positions of the land continent object of `index`
    /// (its field cursors, the harbour spots); none for a water continent
    /// or an index without an object.
    pub fn land_spots(&self, index: i32) -> &[Point] {
        self.land_spots.get(&index).map_or(&[], Vec::as_slice)
    }

    /// SHIP-1.1, 6.1: the harbour spots the map marks on its land
    /// continents, in map order (row by row).
    pub fn set_harbour_spots(&mut self, mut spots: Vec<Point>) {
        spots.retain(|&s| self.terrain.contains(s));
        spots.sort_by_key(|&s| self.terrain.index(s));
        spots.dedup();
        self.harbour_spots = spots;
    }

    pub fn harbour_spots(&self) -> &[Point] {
        &self.harbour_spots
    }

    pub fn harbours(&self) -> &[Harbour] {
        &self.harbours
    }

    /// DEBUG ONLY, not a game rule: a finished ship of `owner` on the water
    /// field `at`, for scenarios and tests of other crates. Its index in
    /// [`World::ships`].
    pub fn debug_add_ship(&mut self, owner: PlayerId, at: Point) -> usize {
        self.ships.push(crate::Ship {
            owner,
            at,
            water: None,
            frame_work: 0,
            main_work: 0,
            step_amount: None,
            name: None,
            vessel: Vessel::new(at),
        });
        self.ships.len() - 1
    }

    /// DEBUG ONLY, not a game rule: ship `index` is launched where it
    /// stands (SHIP-2.1), for tests of other crates.
    pub fn debug_launch_ship(&mut self, index: usize) {
        if let Some(s) = self.ships.get_mut(index) {
            s.vessel.launched = true;
        }
    }

    pub fn harbour_at(&self, at: Point) -> Option<&Harbour> {
        self.harbours.iter().find(|h| h.at == at)
    }

    /// The region (sea or continent) a field is in; 0 for blocked water.
    pub fn region_of(&self, field: Point) -> u32 {
        self.regions[self.terrain.index(field)]
    }

    pub(crate) fn update_navy(&mut self) {
        for i in 0..self.ships.len() {
            if self.ships[i].finished() {
                self.update_ship(i);
            }
        }
        // SHIP-4 the passes' ticks (T26): a harbour finished in this tick
        // has its first update in the next one. Its update itself is part of
        // its building's (SHIP-4.3, [`Self::update_harbour_at`]).
        for h in &mut self.harbours {
            h.fresh = false;
        }
    }
}
