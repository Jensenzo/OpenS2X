//! The shipwright's ship: its site, and the work steps on it (ECO-FOOD-7).

use super::search::FLOOD_ORDER;
use crate::float::Bits;
use crate::grid::Point;
use crate::map::state;
use crate::movement::NOT_WALKABLE;
use crate::{grid, World};

impl World {
    /// ECO-FOOD-7.3: the player's ship under construction within `radius`
    /// of the shipyard, or a new one on a site; its field.
    pub(super) fn ship_for(
        &mut self,
        at: Point,
        owner: crate::PlayerId,
        radius: u32,
    ) -> Option<Point> {
        if let Some(ship) = self
            .ships
            .iter()
            .find(|s| s.owner == owner && !s.finished() && grid::distance(at, s.at) <= radius)
        {
            return Some(ship.at);
        }
        let (site, water) = self.ship_site(at, radius)?;
        // SIM-START-4.2: a ship takes a number when it is made.
        self.new_number();
        // SHIP-2.7: a ship the shipyard builds starts with the coast field
        // the shipwright works from as its last port position.
        let mut vessel = crate::navy::Vessel::new(site);
        vessel.port = Some(site);
        self.ships.push(crate::Ship {
            owner,
            at: site,
            water: Some(water),
            frame_work: 1.0f32.bits(),
            main_work: 1.0f32.bits(),
            step_amount: None,
            name: None,
            vessel,
        });
        Some(site)
    }

    /// ECO-FOOD-7.3b: where a new ship is started: a flood from the shipyard's field
    /// (always entered) over walkable fields within the radius, neighbours in the
    /// ring order of MAP-GRID-3.2; the first entered field that is a Coast field on
    /// the shipyard's continent with a neighbour in the map that is Water, not
    /// DoodadBlocked and no ship lies on (ECO-FOOD T61, T70); those tested in MAP-GRID
    /// directions 3, 4, 5, 0, 1, 2 (the original's 4, 5, 0, 1, 2, 3), the last that
    /// passes the water field. (The building field, the water field.)
    pub(crate) fn ship_site(&self, at: Point, radius: u32) -> Option<(Point, Point)> {
        let continent = self.continent_of(at);
        let water_of = |f: Point| {
            [3, 4, 5, 0, 1, 2]
                .into_iter()
                .filter_map(|d| self.terrain.neighbour(f, d))
                .filter(|&n| {
                    // ECO-FOOD T61, T70: a ship of any player holds the field it lies
                    // on: under construction its water field, launched the one
                    // it is on now.
                    self.terrain.has(n, state::WATER)
                        && !self.terrain.has(n, state::DOODAD_BLOCKED)
                        && !self.ships.iter().any(|s| {
                            if s.vessel.launched {
                                s.vessel.walker.at == n
                            } else {
                                s.water == Some(n)
                            }
                        })
                })
                .last()
        };
        let site = |f: Point| {
            (self.terrain.has(f, state::COAST) && self.continent_of(f) == continent)
                .then(|| water_of(f))
                .flatten()
        };
        let mut entered = vec![false; self.terrain.len()];
        let mut queue = std::collections::VecDeque::from([at]);
        entered[self.terrain.index(at)] = true;
        while let Some(a) = queue.pop_front() {
            if let Some(water) = site(a) {
                return Some((a, water));
            }
            for direction in FLOOD_ORDER {
                let Some(b) = self.terrain.neighbour(a, direction) else {
                    continue;
                };
                let index = self.terrain.index(b);
                if entered[index]
                    || grid::distance(at, b) > radius
                    || self.terrain.has(b, NOT_WALKABLE)
                {
                    continue;
                }
                entered[index] = true;
                queue.push_back(b);
            }
        }
        None
    }

    /// The ship at `spot` whose work step is under way (ECO-FOOD-7.4a).
    fn worked_ship(&mut self, owner: crate::PlayerId, spot: Point) -> Option<&mut crate::Ship> {
        self.ships
            .iter_mut()
            .find(|s| s.at == spot && s.owner == owner && s.step_amount.is_some())
    }

    /// A work step starts on the ship at `spot`: the amount of each decrement
    /// is fixed, `1 / (construct time x frame planks)` while the frame has work
    /// left, else `1 / (construct time x main planks)`, and the first decrement
    /// is made (ECO-FOOD-7.4a).
    pub(super) fn ship_step_start(&mut self, owner: crate::PlayerId, spot: Point) {
        let rules = self.ship_rules;
        let Some(ship) = self
            .ships
            .iter_mut()
            .find(|s| s.at == spot && s.owner == owner && !s.finished())
        else {
            return;
        };
        let planks = if ship.frame_work != 0 {
            rules.frame_planks
        } else {
            rules.main_planks
        };
        let amount = 1.0f32 / (rules.construct_ticks * planks) as f32;
        ship.step_amount = Some(amount.bits());
        ship.decrement(amount);
    }

    /// ECO-FOOD-7.4a: one decrement of the step under way on the ship at
    /// `spot`. 7.4b: the decrement that empties the main part finishes the ship
    /// in that tick (the navy starts it, SHIP-2.1).
    pub(super) fn ship_decrement(&mut self, owner: crate::PlayerId, spot: Point) {
        if let Some(ship) = self.worked_ship(owner, spot) {
            let amount = f32::from_bits(ship.step_amount.expect("a step"));
            ship.decrement(amount);
        }
    }

    /// ECO-FOOD-7.4a, 7.4b: the step's end, after its 56th decrement; with
    /// both parts 0 the "Ship constructed" message.
    pub(super) fn ship_step_end(&mut self, owner: crate::PlayerId, spot: Point) {
        let Some(ship) = self.worked_ship(owner, spot) else {
            return;
        };
        ship.step_amount = None;
        if ship.finished() {
            // ECO-FOOD-7.4b: "Ship constructed", message type 4, at the ship's
            // water field.
            let at = ship.water.unwrap_or(spot);
            self.message(owner, at, "Ship constructed");
        }
    }
}
