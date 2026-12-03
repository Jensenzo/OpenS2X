//! The ships of a save put back (FMT-SAV-3.8).

use super::{is_player, Restore, RestoreReport};
use crate::float::Bits;
use crate::navy::{ShipState, Vessel};
use crate::{Ship, World};

impl World {
    /// A finished ship is launched on its water field with its state, counter,
    /// expedition goods and flag, last port and harbour links. Its number is its
    /// place in the list (the save's order).
    pub(super) fn restore_finished_ships(&mut self, saved: &Restore, report: &mut RestoreReport) {
        for ship in &saved.finished_ships {
            let state = match ship.state {
                0 => ShipState::Idle,
                1 => ShipState::Search,
                2 => ShipState::ToHarbour,
                3 => ShipState::Docked,
                4 => ShipState::Waiting,
                5 => ShipState::Sailing,
                6 => ShipState::Unloading,
                7 => ShipState::MakingRoom,
                8 => ShipState::Returning,
                _ => continue,
            };
            let on_map = self.terrain.contains(ship.water) && self.terrain.contains(ship.coast);
            if !(self.players.contains(&ship.player) && on_map) {
                continue;
            }
            let mut vessel = Vessel::new(ship.water);
            vessel.launched = true;
            vessel.state = state;
            vessel.counter = ship.counter;
            vessel.port = ship.port;
            vessel.harbour = ship.harbour;
            vessel.called = ship.called;
            vessel.expedition = ship.expedition;
            vessel.aboard = ship.store.clone();
            self.ships.push(Ship {
                owner: ship.player,
                at: ship.coast,
                water: Some(ship.water),
                frame_work: 0,
                main_work: 0,
                step_amount: None,
                name: None,
                vessel,
            });
            report.finished_ships += 1;
        }
    }

    /// A ship being built stands on its coast field over its water field with the
    /// work left; its shipwright finds it (FMT-SAV-3.8, ECO-FOOD-7.3, 7.4a).
    pub(super) fn restore_ships_being_built(
        &mut self,
        saved: &Restore,
        report: &mut RestoreReport,
    ) {
        for ship in &saved.ships {
            let on_map = self.terrain.contains(ship.coast) && self.terrain.contains(ship.water);
            if is_player(ship.player) && on_map {
                // No route has started yet, so its last port position is the
                // coast field (SHIP-2.7).
                let mut vessel = Vessel::new(ship.coast);
                vessel.port = Some(ship.coast);
                self.ships.push(Ship {
                    owner: ship.player,
                    at: ship.coast,
                    water: Some(ship.water),
                    frame_work: ship.frame_left.clamp(0.0, 1.0).bits(),
                    main_work: ship.main_left.clamp(0.0, 1.0).bits(),
                    step_amount: None,
                    name: None,
                    vessel,
                });
                report.ships += 1;
            }
        }
    }
}
