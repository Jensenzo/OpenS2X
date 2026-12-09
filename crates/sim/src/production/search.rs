//! The searches of a building: the target of its worker's next trip and the spot
//! a forester or farmer plants on (ECO-OUT-2, 4.2 to 4.5, ECO-FOOD-3, 5).

use std::collections::VecDeque;

use super::deposits::NOT_FOR_TREES;
use super::work::PRODUCTIVITY_LOW;
use super::{Deposit, DepositState, WorkCycle};
use crate::grid::Point;
use crate::map::state;
use crate::movement::NOT_WALKABLE;
use crate::{grid, World};

/// A flood stops at a field farther than radius + 4 (ECO-OUT-2.5, 4.4).
const SEARCH_MARGIN: u32 = 4;

/// The forester collects this many candidates (ECO-OUT-4.4).
pub(super) const FORESTER_CANDIDATES: usize = 11;

/// The building's search counter reaches this and is set back to 0
/// (ECO-FOOD-5.1, ECO-OUT-2.1).
const SEARCH_TOP: u32 = 100;

/// ECO-OUT-2.3: flood neighbour order (MAP-GRID-3.2 ring order).
pub(super) const FLOOD_ORDER: [u8; 6] = [5, 0, 1, 2, 3, 4];

/// What a spot search came to (ECO-OUT-4.2 to 4.4).
pub(super) enum PlantSpot {
    Found(Point),
    /// The queue ran empty first: the search did not finish.
    Unfinished,
    /// It finished without a candidate.
    None,
}

impl World {
    /// The 101-tick timer of a finished building fired: a mine's ore search
    /// (ECO-FOOD-2.2).
    pub(crate) fn timer_fired(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        if self.building_types[&building.building_type].cycle == WorkCycle::Mine {
            self.mine_search(at);
        }
    }

    /// The target search of a gatherer or a farm, when its search counter fires
    /// (ECO-OUT-2.2, ECO-OUT-2.1).
    fn target_search(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        // ECO-OUT-2.6: a building with a reservation does not search, the new
        // deposit of a planting under way included (ECO-FOOD-3.3).
        let planting = |d: &Deposit| d.reserved_by.is_some_and(|t| t.at == at);
        if self.targets.contains_key(&at) || self.deposits.values().any(planting) {
            return;
        }
        let Some(product) = kind.product else { return };
        if !self.goods.get(&product).is_some_and(|g| g.gathered) {
            return;
        }
        let radius = kind.working_radius;
        if let Some(found) = self.search_target(at, product, radius) {
            let target = self.target_of(at).expect("a building");
            self.deposits
                .get_mut(&found)
                .expect("a deposit")
                .reserved_by = Some(target);
            self.targets.insert(at, found);
        }
    }

    /// The mine's search for an ore field, every 101 ticks while its worker is
    /// there and it has no current field (ECO-FOOD-2.2 to 2.6).
    fn mine_search(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        let (Some(product), radius) = (kind.product, kind.working_radius) else {
            return;
        };
        // ECO-FOOD-2.3 a field emptied by another mine (T64): read at the
        // try, a current field no longer holding the good counts as none.
        if building.active {
            if let Some(field) = self.ore_fields.get(&at).copied() {
                let holds = self
                    .resource_at(field)
                    .is_some_and(|r| r.good == product && r.amount > 0);
                if !holds {
                    self.ore_fields.remove(&at);
                }
            }
        }
        if !building.active
            || self.ore_fields.contains_key(&at)
            || !self.goods.get(&product).is_some_and(|g| g.resource)
        {
            return;
        }
        match self.find_ore_field(at, product, radius) {
            Some(field) => {
                self.ore_fields.insert(at, field);
            }
            None => {
                // ECO-FOOD-2.6
                if building.production.enabled
                    && f32::from_bits(building.productivity_bits) < PRODUCTIVITY_LOW
                {
                    self.message(building.owner, at, "No resources found.");
                }
            }
        }
    }

    /// ECO-OUT-2.1, ECO-FOOD-5.1: the building's search counter (1 per
    /// tick and 1 more in every tick it is not 0): when it has reached 100
    /// a hunter's hut searches for an animal and a gatherer or a farm for a
    /// target (ECO-OUT-2.2), once every 51 ticks (ECO-OUT T22; it was the
    /// 101-tick timer for the gatherers and farms).
    pub(crate) fn update_search(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        if !matches!(
            kind.cycle,
            WorkCycle::Hunter | WorkCycle::Gatherer | WorkCycle::Farm
        ) {
            return;
        }
        let counter = self.search_timers.get(&at).copied().unwrap_or(0);
        let value = counter + 1 + u32::from(counter != 0);
        if value < SEARCH_TOP {
            self.search_timers.insert(at, value);
            return;
        }
        self.search_timers.insert(at, 0);
        if kind.cycle == WorkCycle::Hunter {
            self.hunter_search(at);
        } else {
            self.target_search(at);
        }
    }

    /// The search counter of the building on `at` goes on from `count`, for a
    /// building that searches (FMT-SAV-6.16).
    pub(crate) fn restore_search(&mut self, at: Point, count: u32) {
        let kind = self
            .building_at(at)
            .and_then(|b| self.building_types.get(&b.building_type));
        let searches = kind.is_some_and(|k| {
            matches!(
                k.cycle,
                WorkCycle::Hunter | WorkCycle::Gatherer | WorkCycle::Farm
            )
        });
        if searches {
            self.search_timers.insert(at, count.min(SEARCH_TOP));
        }
    }

    /// The hunter's hut's search for an animal (ECO-FOOD-5.1).
    fn hunter_search(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let radius = self.building_types[&building.building_type].working_radius;
        if self.hunted.contains_key(&at) {
            return;
        }
        if let Some(id) = self.find_animal(at, building.owner, radius) {
            let target = self.target_of(at).expect("a building");
            if let Some(Some(animal)) = self.animals.get_mut(id) {
                animal.hunted_by = Some(target);
            }
            self.hunted.insert(at, id);
        }
    }

    /// The first ripe, unreserved deposit of `product` within `radius` in flood
    /// order (ECO-OUT-2.3 to 2.5).
    pub(crate) fn search_target(&self, at: Point, product: u32, radius: u32) -> Option<Point> {
        let walkable = |f: Point| !self.terrain.has(f, NOT_WALKABLE);
        let goal = |f: Point| {
            grid::distance(at, f) <= radius
                && self.deposits.get(&f).is_some_and(|d| {
                    d.reserved_by.is_none()
                        && d.ripe(self.tick)
                        && self.deposit_kinds.get(&d.kind).and_then(|k| k.good) == Some(product)
                })
        };
        let mut entered = vec![false; self.terrain.len()];
        let mut queue = VecDeque::from([at]);
        entered[self.terrain.index(at)] = true;
        if goal(at) {
            return Some(at);
        }
        while let Some(a) = queue.pop_front() {
            for direction in FLOOD_ORDER {
                let Some(b) = self.terrain.neighbour(a, direction) else {
                    continue;
                };
                let index = self.terrain.index(b);
                if entered[index] {
                    continue;
                }
                let by_deposit = self.deposits.contains_key(&b)
                    && !self.terrain.has(b, state::ELEVATION_BLOCKED)
                    && (walkable(a) || a == at);
                if !(walkable(b) || by_deposit) {
                    continue;
                }
                entered[index] = true;
                if grid::distance(at, b) > radius + SEARCH_MARGIN {
                    return None;
                }
                if goal(b) {
                    return Some(b);
                }
                queue.push_back(b);
            }
        }
        None
    }

    /// ECO-OUT-4.3, 4.4: the forester's candidates, in flood order; `None`
    /// if the search did not finish (the queue ran empty first).
    pub(crate) fn forester_candidates(
        &self,
        at: Point,
        radius: u32,
        needs_planting: bool,
    ) -> Option<Vec<Point>> {
        let terrain = &self.terrain;
        let candidate = |f: Point| {
            grid::distance(at, f) <= radius
                && self.flag_at(f).is_none()
                && !terrain.has(f, NOT_FOR_TREES)
                && self.ground_at(f).plantable
                && (!needs_planting || self.ground_at(f).for_planting)
                && terrain
                    .neighbours(f)
                    .into_iter()
                    .flatten()
                    .all(|n| !terrain.has(n, state::BLOCKED))
        };
        let mut found = Vec::new();
        let mut entered = vec![false; terrain.len()];
        let mut queue = VecDeque::from([at]);
        entered[terrain.index(at)] = true;
        if candidate(at) {
            found.push(at);
        }
        while let Some(a) = queue.pop_front() {
            for direction in FLOOD_ORDER {
                let Some(b) = terrain.neighbour(a, direction) else {
                    continue;
                };
                let index = terrain.index(b);
                if entered[index] || terrain.has(b, NOT_WALKABLE) {
                    continue;
                }
                entered[index] = true;
                if grid::distance(at, b) > radius + SEARCH_MARGIN {
                    return Some(found);
                }
                if candidate(b) {
                    found.push(b);
                    if found.len() == FORESTER_CANDIDATES {
                        return Some(found);
                    }
                }
                queue.push_back(b);
            }
        }
        None
    }

    /// A spot from a finished search, with its sapling or new grain field
    /// created and reserved (ECO-OUT-4.2 to 4.5, ECO-FOOD-3.3).
    pub(super) fn plant_spot(&mut self, at: Point, kind: &crate::BuildingType) -> PlantSpot {
        let grain = if kind.cycle == WorkCycle::Farm {
            // ECO-FOOD-3.3: the planting good's deposit.
            let planting = kind.planting_good;
            match self
                .deposit_kinds
                .values()
                .find(|k| planting.is_some() && k.good == planting)
            {
                Some(k) => Some(k.clone()),
                None => return PlantSpot::None,
            }
        } else {
            None
        };
        let needs_planting = grain.as_ref().is_some_and(|k| k.needs_plantable);
        let Some(candidates) = self.forester_candidates(at, kind.working_radius, needs_planting)
        else {
            return PlantSpot::Unfinished;
        };
        if candidates.is_empty() {
            return PlantSpot::None;
        }
        let pick = (u64::from(self.rng.draw()) % candidates.len() as u64) as usize;
        let spot = candidates[pick];
        let (deposit_kind, life_left) = match &grain {
            Some(k) => (k.id, k.life_time),
            None => match self.sapling_kind(spot) {
                Some(k) => (k, None),
                None => return PlantSpot::None,
            },
        };
        let reserved_by = self.target_of(at);
        // ECO-OUT-2.6, ECO-FOOD-3.3: a building holds one reservation; the
        // new deposit takes the place of the one it had, which is free again
        // (its lifetime runs on) and is searched for anew after the planting.
        if let Some(old) = self.targets.remove(&at) {
            if let Some(deposit) = self.deposits.get_mut(&old) {
                deposit.reserved_by = None;
            }
        }
        // TRN-FREE-5.4, ECO-OUT-4.5a: every deposit made in a game draws its
        // lattice direction `draw mod 6`, after the spot and kind draws; a
        // kind with the random offset stands one lattice step that way.
        let d = (self.rng.draw() % 6) as u8;
        let sample = grid::field_sample(spot);
        let (columns, rows) = self.terrain.sample_size();
        let offset = self
            .deposit_kinds
            .get(&deposit_kind)
            .is_some_and(|k| k.random_offset);
        let position = offset
            .then(|| grid::neighbour(sample, grid::Direction::ALL[usize::from(d)], columns, rows))
            .flatten()
            .unwrap_or(sample);
        // SIM-START-4.2: a deposit made takes a number.
        self.new_number();
        self.add_deposit(
            spot,
            Deposit {
                kind: deposit_kind,
                position,
                state: DepositState::Sapling,
                reserved_by,
                life_left,
            },
        );
        self.changed(&[spot]);
        PlantSpot::Found(spot)
    }

    /// ECO-OUT-2.6: a removed building's reservation ends. T30: every deposit
    /// reserved for it, the new deposit of a planting spot included (a sapling
    /// or field whose planting never began).
    pub(crate) fn release_target(&mut self, building: Point) {
        if let Some(found) = self.targets.remove(&building) {
            if let Some(deposit) = self.deposits.get_mut(&found) {
                deposit.reserved_by = None;
            }
        }
        for deposit in self.deposits.values_mut() {
            if deposit.reserved_by.is_some_and(|t| t.at == building) {
                deposit.reserved_by = None;
            }
        }
        if let Some(id) = self.hunted.remove(&building) {
            if let Some(Some(animal)) = self.animals.get_mut(id) {
                animal.hunted_by = None;
                // ECO-FOOD-5.7: released while hunted, it is waiting again in
                // the removal's tick with its one counter (the ticket it was
                // choosing with, or its walk's); it spends no update hunted.
                if let crate::AnimalState::Hunted { counter } = animal.state {
                    animal.state = crate::AnimalState::Waiting { left: counter };
                }
            }
        }
        self.search_timers.remove(&building);
        self.fish_fields.remove(&building);
        self.inputs.remove(&building);
        self.ore_fields.remove(&building);
    }
}
