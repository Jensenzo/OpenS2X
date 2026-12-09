//! The roads of a save put back, with their carriers and donkeys (FMT-SAV-3.9).

use std::collections::BTreeMap;

use super::{is_player, Restore, RestoreReport, RestoredRoad};
use crate::grid::Point;
use crate::movement::Walker;
use crate::transport::{idle_field, CarrierTask};
use crate::World;

/// What was made of the saved roads, by their places in the save's list.
pub(super) struct Roads {
    /// Our number of each road, none for one left out.
    pub numbers: Vec<Option<usize>>,
    /// The carrier and the donkey made for each.
    pub carriers: Vec<[Option<usize>; 2]>,
    /// The field of its road each carrier was saved on.
    pub standing: BTreeMap<usize, Point>,
    /// The ticks left of the put-down of each carrier saved putting his ware
    /// down on the flag he stands on (FMT-SAV-6.17a a).
    pub putting: BTreeMap<usize, u32>,
}

impl World {
    /// The saved roads that fit.
    pub(super) fn restore_roads(&mut self, saved: &Restore, report: &mut RestoreReport) -> Roads {
        let mut made = Roads {
            numbers: vec![None; saved.roads.len()],
            carriers: vec![[None; 2]; saved.roads.len()],
            standing: BTreeMap::new(),
            putting: BTreeMap::new(),
        };
        for (r, road) in saved.roads.iter().enumerate() {
            if !self.road_fits(road) {
                report.roads_skipped += 1;
                continue;
            }
            self.add_road(road.player, road.path.clone(), false);
            report.roads += 1;
            let id = self.roads.len() - 1;
            made.numbers[r] = Some(id);
            self.restore_carriers(road, id, r, &mut made, report);
        }
        made
    }

    /// The road is a walk of neighbours that crosses itself nowhere, from a flag
    /// of its player to another, over free fields.
    fn road_fits(&self, road: &RestoredRoad) -> bool {
        let (player, path) = (road.player, &road.path);
        let walk = is_player(player)
            && path.len() >= 2
            && path.iter().all(|&f| self.terrain.contains(f))
            && path
                .windows(2)
                .all(|w| self.terrain.neighbours(w[0]).contains(&Some(w[1])))
            && (1..path.len()).all(|i| !path[..i].contains(&path[i]));
        walk && self.flag_at(path[0]) == Some(player)
            && self.flag_at(path[path.len() - 1]) == Some(player)
            && path[1..path.len() - 1].iter().all(|&f| {
                self.road_at(f).is_none()
                    && self.flag_at(f).is_none()
                    && self.building_at(f).is_none()
            })
    }

    /// The carrier and the donkey the street names, idle on the road's idle field,
    /// so that the road asks for none (TRN-CARRY-1.2, 1.3). The road has number
    /// `id` with us and is the save's `r`-th.
    fn restore_carriers(
        &mut self,
        road: &RestoredRoad,
        id: usize,
        r: usize,
        made: &mut Roads,
        report: &mut RestoreReport,
    ) {
        for (donkey, named) in [(false, road.carrier), (true, road.donkey)] {
            if !named {
                continue;
            }
            let which = usize::from(donkey);
            let walker = Walker::new(idle_field(&road.path));
            // Its saved number, else a new one (SIM-START-4.1, 4.2).
            let number = match road.numbers[which] {
                Some(n) => n,
                None => self.new_number(),
            };
            let c = self.place_carrier(id, donkey, walker, CarrierTask::Idle, number);
            made.carriers[r][which] = Some(c);
            if let Some(at) = road.standing[which].filter(|f| road.path.contains(f)) {
                made.standing.insert(c, at);
            }
            if let Some(left) = road.putting_down[which] {
                made.putting.insert(c, left);
            }
            if donkey {
                report.donkeys += 1;
            } else {
                report.carriers += 1;
            }
        }
    }
}
