//! The buildings and sites of a save put back, with the workers and soldiers they
//! name (FMT-SAV-3.4a, 3.4b).

use std::collections::BTreeMap;

use super::settlers::{OnWay, SoldierOnWay};
use super::{is_player, Restore, RestoreReport, RestoredBuilding};
use crate::float::Bits;
use crate::grid::direction::FLAG_DIRECTION;
use crate::grid::Point;
use crate::{BuildingType, World};

/// What the buildings leave for the later steps.
#[derive(Default)]
pub(super) struct Buildings {
    /// The named workers on their way, who walk once the roads are restored.
    pub on_way: Vec<OnWay>,
    pub soldiers_on_way: Vec<SoldierOnWay>,
    /// Each site's decrements as the file has them, for a site whose builder
    /// goes on with his running unit (FMT-SAV-3.4b, 3.5a e).
    pub site_work: BTreeMap<Point, u32>,
}

impl World {
    /// The saved buildings that fit.
    pub(super) fn restore_buildings(
        &mut self,
        saved: &Restore,
        report: &mut RestoreReport,
    ) -> Buildings {
        let mut left = Buildings::default();
        for b in &saved.buildings {
            let Some(kind) = self.building_types.get(&b.building_type).cloned() else {
                report.buildings_skipped += 1;
                continue;
            };
            let flag = self.terrain.neighbour(b.at, FLAG_DIRECTION);
            if !self.building_fits(b, flag) {
                report.buildings_skipped += 1;
                continue;
            }
            let has_flag = flag.is_some_and(|f| self.flag_at(f).is_some());
            self.numbered(b.number.filter(|_| has_flag), |w| {
                w.put_building(b.player, kind.id, kind.size, b.at, true)
            });
            match b.remaining {
                None => {
                    self.restore_finished_building(saved, b, &kind, &mut left, report);
                }
                Some(remaining) => {
                    let work = self.restore_site(saved, b, remaining);
                    left.site_work.extend(work.map(|w| (b.at, w)));
                    report.sites += 1;
                }
            }
            self.restore_building_counts(b);
        }
        left
    }

    /// The building's field and its flag field are on the map and free of other
    /// buildings, roads and other players' flags.
    fn building_fits(&self, b: &RestoredBuilding, flag: Option<Point>) -> bool {
        let free = |f: Point| self.building_at(f).is_none() && self.road_at(f).is_none();
        is_player(b.player)
            && self.terrain.contains(b.at)
            && free(b.at)
            && self.flag_at(b.at).is_none()
            && flag
                .is_some_and(|f| free(f) && self.flag_at(f).is_none_or(|owner| owner == b.player))
    }

    fn restore_finished_building(
        &mut self,
        saved: &Restore,
        b: &RestoredBuilding,
        kind: &BuildingType,
        left: &mut Buildings,
        report: &mut RestoreReport,
    ) {
        if kind.warehouse {
            self.restore_warehouse(b);
            report.warehouses += 1;
        }
        self.complete(b.at);
        if Some(kind.id) == self.headquarters {
            // The headquarters' land is its own from the start (ECO-HQ-3); the
            // saved territory follows later.
            self.apply_territory(b.at);
        }
        // Its wares on hand and its switch come before the worker is seated,
        // whose input orders count them (FMT-SAV-6.5).
        if !kind.warehouse && !b.held.is_empty() {
            self.inputs.insert(b.at, b.held.clone());
        }
        if let Some(building) = self.buildings[self.terrain.index(b.at)].as_mut() {
            building.production.enabled = b.production_on;
        }
        self.restore_named_worker(saved, b, kind, &mut left.on_way, report);
        if kind.soldier_limit > 0 && !kind.warehouse {
            let limit = kind.soldier_limit as usize;
            self.restore_garrison(b, limit, &mut left.soldiers_on_way, report);
        }
        report.buildings += 1;
    }

    /// The warehouse's stock, and its flag records as saved (FMT-SAV-6.4).
    fn restore_warehouse(&mut self, b: &RestoredBuilding) {
        let flags = b
            .good_flags
            .iter()
            .map(|&(good, stop, out)| (good as i32, crate::GoodFlags { stop, out }))
            .collect();
        let warehouse = crate::Warehouse {
            stock: b.stock.clone(),
            cooldown: 0,
            flags,
        };
        self.warehouses.insert(b.at, warehouse);
    }

    /// The worker the save names, in its building as one that has arrived
    /// (ECO-REQ-4.2). One on his way goes into `on_way` (FMT-SAV-3.4a, 3.5a b).
    fn restore_named_worker(
        &mut self,
        saved: &Restore,
        b: &RestoredBuilding,
        kind: &BuildingType,
        on_way: &mut Vec<OnWay>,
        report: &mut RestoreReport,
    ) {
        let works = kind.worker_limit > 0 && kind.soldier_limit == 0;
        let Some(profession) = kind.worker.filter(|_| b.worker && works) else {
            return;
        };
        match saved.workers_on_way.iter().find(|&&(at, ..)| at == b.at) {
            Some(&(_, field, next)) => on_way.push(OnWay {
                player: b.player,
                profession,
                building: b.at,
                number: b.worker_number,
                field,
                next,
            }),
            None => {
                self.numbered(b.worker_number, |w| {
                    w.seat_worker(b.player, profession, b.at)
                });
            }
        }
        report.workers += 1;
    }

    /// The soldiers the military building names, present with their rank and
    /// health. A building with one has claimed its land already: the saved
    /// territory holds it (FMT-SAV-3.4a, 3.5c, TER-2.1).
    fn restore_garrison(
        &mut self,
        b: &RestoredBuilding,
        limit: usize,
        on_way: &mut Vec<SoldierOnWay>,
        report: &mut RestoreReport,
    ) {
        for &soldier in b.soldiers.iter().take(limit) {
            // FMT-SAV-3.5a (b2): one saved on his way in is not inside.
            if let Some((field, next)) = soldier.on_way {
                let placed = self.numbered(soldier.number, |w| {
                    w.place_soldier_on_way(b.player, soldier, b.at, field)
                });
                if let Some(settler) = placed {
                    on_way.push(SoldierOnWay {
                        player: b.player,
                        building: b.at,
                        settler,
                        healing: soldier.healing,
                        field,
                        next,
                    });
                    continue;
                }
            }
            let seated = self.numbered(soldier.number, |w| w.seat_soldier(b.player, soldier, b.at));
            if seated {
                report.soldiers += 1;
            }
        }
        if self.present_soldiers(b.at) > 0 {
            if let Some(m) = self.military.get_mut(&b.at) {
                m.applied = true;
            }
        }
    }

    /// A site with the work left on its frame and main part; the decrements it
    /// has had.
    ///
    /// Those are the ones whose float counting leaves the remaining work the file
    /// holds (ECO-HQ-4.6). A site in mid-unit always has its builder in a running
    /// unit; without one no unit is under way and the work is the file's
    /// (FMT-SAV-3.5a e).
    fn restore_site(
        &mut self,
        saved: &Restore,
        b: &RestoredBuilding,
        [frame, main]: [f32; 2],
    ) -> Option<u32> {
        self.start_construction(b.at);
        let plank = self.plank;
        let site = self.sites.get_mut(&b.at)?;
        let exact = site.decrements_for(frame, main);
        if b.levelled >= 1.0 {
            site.levelling_bits = crate::construction::LEVELLING_DONE.bits();
        }
        let running = saved.builder_units.iter().any(|u| u.0 == b.at);
        if running {
            let done = |left: f32, total: u32| ((1.0 - left.clamp(0.0, 1.0)) * total as f32) as u32;
            let frame_done = done(frame, site.frame_end);
            let main_done = done(main, site.work_total - site.frame_end);
            site.restore_work(frame_done, main_done, &b.delivered, plank, true);
        } else {
            let frame_exact = exact.min(site.frame_end);
            site.restore_work(frame_exact, exact - frame_exact, &b.delivered, plank, false);
        }
        Some(exact)
    }

    /// The switch and the counts every building has, as saved.
    fn restore_building_counts(&mut self, b: &RestoredBuilding) {
        let finished = b.remaining.is_none();
        if let Some(building) = self.buildings[self.terrain.index(b.at)].as_mut() {
            building.production.enabled = b.production_on;
            // FMT-SAV-6.7
            if let Some(count) = b.timer.filter(|_| finished) {
                building.timer = count.min(crate::requests::TIMER_TOP);
            }
            // FMT-SAV-6.15
            if let Some(value) = b.productivity.filter(|v| v.is_finite()) {
                building.productivity_bits = value.bits();
                building.productivity = (value * 100.0).round() as i32;
            }
        }
        // FMT-SAV-6.16
        if let Some(count) = b.search.filter(|_| finished) {
            self.restore_search(b.at, count);
        }
        // FMT-SAV-6.10
        if let Some(m) = self.military.get_mut(&b.at) {
            if finished {
                m.applied |= b.territory_applied == Some(true);
            }
            if let Some((coins, move_out)) = b.military_switches {
                m.coin_switch = coins;
                m.move_out = move_out;
            }
        }
    }
}
