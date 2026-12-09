//! The fisherman's spot and his catch (ECO-FOOD-4).

use super::Work;
use crate::grid::Point;
use crate::World;

impl World {
    /// ECO-FOOD-4.1 to 4.3: the fisherman's trip starts if the hut is on
    /// and the spot search finds a candidate; the spot is chosen at random
    /// and the hut's fish field set. Otherwise the message and no trip.
    pub(super) fn start_fishing(&mut self, at: Point, flag: Point) -> Option<Work> {
        let building = *self.building_at(at).expect("a building");
        if !building.production.enabled {
            return None;
        }
        let kind = &self.building_types[&building.building_type];
        let (fish, radius) = (kind.product?, kind.working_radius);
        let spots = self.fishing_spots(flag, fish, radius);
        if spots.is_empty() {
            self.message(building.owner, at, "No resources found.");
            return None;
        }
        // ECO-OUT-4.9: one draw, `x mod n`.
        let pick = (u64::from(self.rng.draw()) % spots.len() as u64) as usize;
        let spot = spots[pick];
        match self.first_fish_around(spot, fish) {
            Some(field) => {
                self.fish_fields.insert(at, field);
            }
            None => {
                self.fish_fields.remove(&at);
            }
        }
        // ECO-FOOD-4.1a: the walk out comes in the next tick.
        Some(Work::OutNext { spot })
    }

    /// ECO-FOOD-4.5: the catch. The hut's fish field gives one unit while
    /// it holds fish; a remembered field emptied meanwhile gives nothing and
    /// is forgotten (ECO-FOOD T63). Only a hut remembering no field takes from the
    /// first field holding fish within the fishing distance of `stand`, if
    /// any.
    pub(super) fn catch_fish(&mut self, at: Point, stand: Point) {
        let Some(fish) = self
            .building_at(at)
            .and_then(|b| self.building_types[&b.building_type].product)
        else {
            return;
        };
        match self.fish_fields.remove(&at) {
            Some(field) => {
                let holds = self
                    .resource_at(field)
                    .is_some_and(|r| r.good == fish && r.amount > 0);
                if holds {
                    self.take_unit(field);
                    if self.resource_at(field).is_some() {
                        self.fish_fields.insert(at, field);
                    }
                }
            }
            None => {
                if let Some(field) = self.first_fish_around(stand, fish) {
                    self.take_unit(field);
                }
            }
        }
    }
}
