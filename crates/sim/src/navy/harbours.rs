//! Harbours: their docks, what they need from overseas and what they load
//! (SHIP-1, 4).

use super::ships::DOCK_RING;
use super::{Cargo, Dock, ExpeditionState, Harbour, Need, ShipState, Transfer, PERIOD_LAST};
use crate::grid::{self, Point};
use crate::map::state;
use crate::{PlayerId, Requester, SettlerJob, World};

impl World {
    /// SHIP-4.1 (Q-063): a requester of `good` is attached to the harbour
    /// on `harbour`: one more in its need entry of the good (made on its
    /// first requester).
    pub(crate) fn attach_need(&mut self, harbour: Point, good: u32) {
        let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) else {
            return;
        };
        match h.needs.iter_mut().find(|n| n.good == good) {
            Some(n) => n.count += 1,
            None => h.needs.push(Need {
                good,
                count: 1,
                supplier: None,
                asked: Vec::new(),
            }),
        }
    }

    /// SHIP-4.1 (Q-063): a requester of `good` is detached from the harbour
    /// on `harbour`: one fewer at once; the entry goes with its last
    /// requester (the original also waits for the goods under way, its
    /// second count: medium; ours keeps no such count).
    pub(crate) fn detach_need(&mut self, harbour: Point, good: u32) {
        let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) else {
            return;
        };
        let Some(i) = h.needs.iter().position(|n| n.good == good) else {
            return;
        };
        h.needs[i].count = h.needs[i].count.saturating_sub(1);
        if h.needs[i].count > 0 {
            return;
        }
        // SHIP-4.4 "After the loading" (T41): the entry's end removes its
        // supplier's transfer order; what the supplier already ordered into
        // itself for it stays open.
        let ended = h.needs.remove(i);
        let supplier = ended.supplier;
        if let Some(s) = self.harbours.iter_mut().find(|s| Some(s.at) == supplier) {
            s.transfers
                .retain(|t| !(t.destination == harbour && t.good == good));
        }
    }

    /// SHIP-4.1 (Q-063): the harbour a request of `player` for `good` is
    /// attached to: among the player's finished harbours whose flag is
    /// reachable over the roads from the requester's flag (`costs`, the
    /// routes towards it), which accept the good (their stock settings) and
    /// have a docking place on a sea where the player has a finished ship,
    /// the one with the lowest route cost; on equal cost the first in the
    /// harbour list. None: the request stays unattached.
    pub(crate) fn harbour_for(
        &self,
        player: PlayerId,
        good: u32,
        costs: &crate::transport::CostsTo,
    ) -> Option<Point> {
        let seas: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.owner == player && s.finished())
            .map(|s| self.region_of(s.vessel.walker.at))
            .filter(|&sea| sea != 0)
            .collect();
        if seas.is_empty() {
            return None;
        }
        let mut best: Option<(Point, u32)> = None;
        for h in &self.harbours {
            if self.harbour_owner(h.at) != Some(player)
                || !self.warehouse_accepts(h.at, good)
                || !h
                    .docks
                    .iter()
                    .any(|d| seas.contains(&self.region_of(d.field)))
            {
                continue;
            }
            let Some(cost) = costs.from(self.flag_of(h.at)) else {
                continue;
            };
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((h.at, cost));
            }
        }
        best.map(|(at, _)| at)
    }

    /// SHIP-4.1: the harbour a ware order of `player` for `good` is attached
    /// to: the harbours passing the tests of [`World::harbour_for`]
    /// (reachability by `costs`, the routes towards the order's flag), each
    /// then asked, once and in the harbour list's order, the stored ware route
    /// cost (TRN-CARRY-5.3a) from the flag `from` of the matching's
    /// representative order (ECO-REQ-5.3d) to its flag; the lowest wins, on
    /// equal cost the first.
    pub(crate) fn harbour_for_stored(
        &mut self,
        player: PlayerId,
        good: u32,
        costs: &crate::transport::CostsTo,
        from: Point,
    ) -> Option<Point> {
        let seas: Vec<u32> = self
            .ships
            .iter()
            .filter(|s| s.owner == player && s.finished())
            .map(|s| self.region_of(s.vessel.walker.at))
            .filter(|&sea| sea != 0)
            .collect();
        if seas.is_empty() {
            return None;
        }
        let candidates: Vec<Point> = self
            .harbours
            .iter()
            .filter(|h| {
                self.harbour_owner(h.at) == Some(player)
                    && self.warehouse_accepts(h.at, good)
                    && h.docks
                        .iter()
                        .any(|d| seas.contains(&self.region_of(d.field)))
                    && costs.from(self.flag_of(h.at)).is_some()
            })
            .map(|h| h.at)
            .collect();
        let mut best: Option<(Point, u32)> = None;
        for at in candidates {
            let to = self.flag_of(at);
            let Some(cost) = self.stored_ware_cost(player, from, to) else {
                continue;
            };
            if best.is_none_or(|(_, c)| cost < c) {
                best = Some((at, cost));
            }
        }
        best.map(|(at, _)| at)
    }

    /// SHIP-4.1 (Q-063): whether the player has a harbour (only then can a
    /// request be attached).
    pub(crate) fn has_harbour(&self, player: PlayerId) -> bool {
        self.harbours
            .iter()
            .any(|h| self.harbour_owner(h.at) == Some(player))
    }

    /// A harbour is finished: it is a warehouse and makes its docking places
    /// once (SHIP-1.2, 1.4).
    pub(crate) fn make_harbour(&mut self, at: Point) {
        if self.harbours.iter().any(|h| h.at == at) {
            return;
        }
        self.warehouses.entry(at).or_default();
        let (width, height) = (self.terrain.width, self.terrain.height);
        let mut docks = Vec::new();
        // SHIP T43: this walk tests the ring's start field (the last of
        // MAP-GRID-3.2's order) first, and not again at the end.
        let mut ring = grid::ring_positions(at, DOCK_RING);
        ring.rotate_right(1);
        let ring = ring
            .into_iter()
            .filter_map(|p| grid::inside(p, width, height));
        for field in ring {
            let usable = self.terrain.has(field, state::WATER)
                && !self
                    .terrain
                    .has(field, state::DOODAD_BLOCKED | state::LANDING_POSITION)
                && !self
                    .terrain
                    .neighbours(field)
                    .into_iter()
                    .flatten()
                    .any(|n| self.terrain.has(n, state::LANDING_POSITION));
            if usable {
                self.set_bits(field, state::LANDING_POSITION, true);
                docks.push(Dock {
                    field,
                    reserved: None,
                    docked: None,
                });
            }
        }
        self.harbours.push(Harbour {
            at,
            docks,
            counter: 0,
            needs: Vec::new(),
            transfers: Vec::new(),
            called: None,
            expedition: ExpeditionState::Inactive,
            expedition_counter: 0,
            aside: Vec::new(),
            builder_aside: false,
            fresh: true,
        });
    }

    /// The building on `at` is gone (SHIP-4.8): its harbour record ends with
    /// its needs, transfers, docking places and expedition (the goods set aside
    /// are lost); ships linked to it read the link gone and search by their own
    /// rules (2.3 to 2.6), their counters kept. Its cargo entries aboard ships
    /// are dropped: a stand-in until Q-1089.
    pub(crate) fn harbour_removed(&mut self, at: Point) {
        let Some(index) = self.harbours.iter().position(|h| h.at == at) else {
            return;
        };
        // SHIP-4.1 (Q-063 end, 4): every ware order and settler request
        // attached to it is detached at once, and its need list goes with
        // it; they may attach elsewhere at their next turn.
        for o in self.orders.iter_mut().filter(|o| o.harbour == Some(at)) {
            o.harbour = None;
        }
        for r in self.queue.iter_mut().filter(|r| r.harbour == Some(at)) {
            r.harbour = None;
        }
        let gone = self.harbours.remove(index);
        // What is lost here leaves the ware ledger as used up (SHIP-4.8 2:
        // the goods set aside; the cargo entries dropped, the stand-in until
        // Q-1089), as the stock lost with the building does.
        let mut lost: Vec<(u32, u32)> = gone.aside.clone();
        for ship in &mut self.ships {
            let v = &mut ship.vessel;
            if v.harbour == Some(at) {
                v.harbour = None;
            }
            if v.called == Some(at) {
                v.called = None;
            }
            if v.expedition_call == Some(at) {
                v.expedition_call = None;
            }
            v.cargo.retain(|c| {
                let keep = c.destination != at;
                if !keep {
                    lost.extend_from_slice(&c.goods);
                }
                keep
            });
        }
        for (good, n) in lost {
            self.used(good, n);
        }
        for h in &mut self.harbours {
            h.transfers.retain(|t| t.destination != at);
            for need in &mut h.needs {
                if need.supplier == Some(at) {
                    need.supplier = None;
                }
            }
        }
    }

    /// The harbour has a docking place that is neither reserved nor occupied
    /// and lies on the same sea as `field` (SHIP-1.3).
    pub(super) fn reachable_by_sea(&self, harbour: Point, field: Point) -> bool {
        let sea = self.region_of(field);
        sea != 0
            && self.harbour_at(harbour).is_some_and(|h| {
                h.docks.iter().any(|d| {
                    d.reserved.is_none() && d.docked.is_none() && self.region_of(d.field) == sea
                })
            })
    }

    /// Reserve the first free docking place of `harbour` on the ship's
    /// sea (which of several is not traced, Q-154); its field.
    pub(super) fn reserve_dock(&mut self, harbour: Point, ship: usize) -> Option<Point> {
        let sea = self.region_of(self.ships[ship].vessel.walker.at);
        let regions = &self.regions;
        let terrain = &self.terrain;
        let h = self.harbours.iter_mut().find(|h| h.at == harbour)?;
        let dock = h.docks.iter_mut().find(|d| {
            d.reserved.is_none() && d.docked.is_none() && regions[terrain.index(d.field)] == sea
        })?;
        dock.reserved = Some(ship);
        Some(dock.field)
    }

    /// The harbour the ship is docked at.
    pub(super) fn docked_at(&self, ship: usize) -> Option<Point> {
        let at = self.ships[ship].vessel.harbour?;
        self.harbour_at(at)?
            .docks
            .iter()
            .any(|d| d.docked == Some(ship))
            .then_some(at)
    }

    /// SHIP-4.3 "when the pass runs within the tick": the harbour's update (its
    /// expedition step and the 101-tick pass) is its building's own update in
    /// the buildings' part of the tick, before the request queue and the
    /// transport jobs.
    pub(crate) fn update_harbour_at(&mut self, at: Point) {
        if let Some(h) = self.harbours.iter().position(|h| h.at == at) {
            self.update_harbour(h);
        }
    }

    pub(super) fn release_dock_reservation(&mut self, harbour: Point, ship: usize) {
        if let Some(h) = self.harbours.iter_mut().find(|h| h.at == harbour) {
            for d in &mut h.docks {
                if d.reserved == Some(ship) {
                    d.reserved = None;
                }
            }
        }
    }

    fn update_harbour(&mut self, h: usize) {
        // SHIP-4 the passes' ticks (T26): no update in the finishing tick.
        if self.harbours[h].fresh {
            return;
        }
        self.expedition_step(h);
        if self.harbours[h].counter < PERIOD_LAST {
            self.harbours[h].counter += 1;
            return;
        }
        self.harbours[h].counter = 0;
        self.harbour_pass(h);
    }

    pub(super) fn harbour_owner(&self, at: Point) -> Option<PlayerId> {
        self.building_at(at).map(|b| b.owner)
    }

    /// The harbour's served orders of `good` not yet delivered: the wares on
    /// their way to it for an order (not storage trips, which are no order of
    /// it), in a warehouse helper's hands too (SHIP-5.2).
    pub(crate) fn on_the_way(&self, at: Point, good: u32) -> u32 {
        let ordered = |t: &Option<crate::Target>| t.is_some_and(|t| t.at == at && !t.storage);
        let wares = self
            .wares()
            .filter(|(_, w)| w.good == good && ordered(&w.target))
            .count();
        let helpers = self
            .settlers()
            .filter(|(_, s)| {
                s.carrying == Some(good)
                    && matches!(&s.job, SettlerJob::CarryOut { target, .. } if ordered(target))
            })
            .count();
        (wares + helpers) as u32
    }

    /// Wares on their way to the building on `at`.
    fn wares_inbound(&self, at: Point, good: u32) -> u32 {
        self.wares()
            .filter(|(_, w)| w.good == good && w.target.is_some_and(|t| t.at == at))
            .count() as u32
    }

    /// The harbour can supply `good` (SHIP-4.2 c).
    fn can_supply(&self, supplier: Point, good: u32) -> bool {
        let Some(w) = self.warehouses.get(&supplier) else {
            return false;
        };
        if !w.accepts(good) {
            return false;
        }
        if w.count(good) > 0 {
            return true;
        }
        let Some(owner) = self.harbour_owner(supplier) else {
            return false;
        };
        let network = self.route_costs_from(owner, self.flag_of(supplier));
        self.warehouses_of(owner).into_iter().any(|at| {
            self.warehouses[&at].count(good) > 0
                && (at == supplier || network.contains_key(&self.flag_of(at)))
        })
    }

    /// One pass of a harbour, in the order 4.2, 4.3, 4.4 (SHIP-4).
    fn harbour_pass(&mut self, h: usize) {
        self.ask_for_needs(h);
        self.gather_transfers(h);
        self.load_ships(h);
    }

    /// SHIP-4.2
    fn ask_for_needs(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        // SHIP-4.2 a good the asking harbour holds (T26): the need is
        // skipped in the pass, neither checked nor asked.
        let held = |w: &World, good: u32| w.warehouses.get(&at).is_some_and(|s| s.count(good) > 0);
        // A need whose supplier can no longer supply it is cancelled.
        for n in 0..self.harbours[h].needs.len() {
            let need = self.harbours[h].needs[n].clone();
            if held(self, need.good) {
                continue;
            }
            if let Some(supplier) = need.supplier {
                // Goods the supplier has ordered into itself for the
                // transfer count as supply (Q-154).
                let gathering = self.open_orders(supplier, need.good)
                    + self.wares_inbound(supplier, need.good)
                    > 0;
                if !gathering && !self.can_supply(supplier, need.good) {
                    if let Some(s) = self.harbours.iter_mut().find(|x| x.at == supplier) {
                        s.transfers
                            .retain(|t| !(t.destination == at && t.good == need.good));
                    }
                    self.harbours[h].needs[n].supplier = None;
                }
            }
        }
        for n in 0..self.harbours[h].needs.len() {
            let need = self.harbours[h].needs[n].clone();
            if need.supplier.is_some() || held(self, need.good) {
                continue;
            }
            let chosen = (0..self.harbours.len()).find(|&o| {
                let other = &self.harbours[o];
                other.at != at
                    && self.harbour_owner(other.at) == Some(owner)
                    && !need.asked.contains(&other.at)
                    && !other.needs.iter().any(|x| x.good == need.good)
                    && self.can_supply(other.at, need.good)
            });
            if let Some(o) = chosen {
                let supplier = self.harbours[o].at;
                self.harbours[o].transfers.push(Transfer {
                    good: need.good,
                    count: need.count,
                    destination: at,
                });
                let entry = &mut self.harbours[h].needs[n];
                entry.asked.push(supplier);
                entry.supplier = Some(supplier);
            }
        }
    }

    /// Order the shortfall into the supplying harbour (SHIP-4.3).
    fn gather_transfers(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        // SHIP-4.3 "what an order wants": the destination's need for the good
        // as it counts at this pass, not the order's count.
        let mut wanted: Vec<(u32, u32)> = Vec::new();
        for t in &self.harbours[h].transfers {
            let count = self.transfer_wants(t);
            match wanted.iter_mut().find(|(g, _)| *g == t.good) {
                Some((_, n)) => *n += count,
                None => wanted.push((t.good, count)),
            }
        }
        for (good, count) in wanted {
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
            let target = self.target_of(at).expect("a harbour");
            let settler = self
                .goods
                .get(&good)
                .is_some_and(|g| g.kind == crate::GoodKind::Settler);
            // SHIP-4.3 'what is "already on the way"': the open orders and the
            // ordered wares on their way (in a helper's hands too), SHIP-5.2's
            // count; a ware on a storage trip here does not count. SHIP-4.3
            // 'already on the way', settlers (SHIP T31): the open requests of the
            // job plus the settlers of the job walking here; soldiers of the
            // five ranks summed. One request per missing one.
            let coming = if settler {
                self.settlers_coming(owner, target, good)
            } else {
                self.open_orders(at, good) + self.on_the_way(at, good)
            };
            let missing = count.saturating_sub(stock + coming);
            if settler {
                for _ in 0..missing {
                    self.file_request(owner, Requester::Harbour(target), good);
                }
            } else {
                for _ in 0..missing {
                    self.order(at, good);
                }
            }
        }
    }

    /// SHIP-4.3 'already on the way', settlers (T31): the harbour
    /// `target`'s open requests of the job `good` and the settlers of that job
    /// sent to it and walking there (a builder who left as a builder for it,
    /// SHIP-5.2a, or one turned home to it); a soldier rank counts every rank.
    fn settlers_coming(&self, owner: PlayerId, target: crate::Target, good: u32) -> u32 {
        let soldier = self.soldier_rank(good).is_some();
        let same_job = |p: u32| p == good || (soldier && self.soldier_rank(p).is_some());
        let requests = self.open_requests_of(owner, Requester::Harbour(target), same_job);
        let walking = self
            .settlers()
            .filter(|(_, s)| {
                s.player == owner
                    && same_job(s.profession)
                    && match &s.job {
                        SettlerJob::Home { target: t } => *t == target,
                        SettlerJob::ToSite { target: t, .. } => *t == target,
                        _ => false,
                    }
            })
            .count() as u32;
        requests + walking
    }

    /// SHIP-4.3, 4.4: the need of the harbour at `destination` for `good` as
    /// it counts now (0 without an entry).
    fn destination_need(&self, destination: Point, good: u32) -> u32 {
        self.harbours
            .iter()
            .find(|x| x.at == destination)
            .and_then(|x| x.needs.iter().find(|e| e.good == good))
            .map_or(0, |e| e.count)
    }

    /// SHIP-4.3 "what an order wants", "the ship's cargo counts against it"
    /// (SHIP T41): the destination's need now, less what ships carry of the good
    /// for it.
    fn transfer_wants(&self, t: &Transfer) -> u32 {
        let cargo = self.ships.iter().flat_map(|s| &s.vessel.cargo);
        let aboard: u32 = cargo
            .filter(|c| c.destination == t.destination)
            .flat_map(|c| &c.goods)
            .filter(|g| g.0 == t.good)
            .map(|g| g.1)
            .sum();
        self.destination_need(t.destination, t.good)
            .saturating_sub(aboard)
    }

    /// ECO-REQ-5.3 "a harbour as H": what the warehouse on `at` can spare of
    /// `good` for other users. A harbour: min(A, max(0, A + B - N)), A its
    /// stock, B the wares on their way to it, N the sum over its transfer
    /// orders for the good of what each wants now (SHIP-4.3). Any other
    /// warehouse: its stock.
    pub(crate) fn spare_for_others(&self, at: Point, good: u32) -> u32 {
        let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
        let Some(h) = self.harbours.iter().find(|h| h.at == at) else {
            return stock;
        };
        let owed: u32 = h
            .transfers
            .iter()
            .filter(|t| t.good == good)
            .map(|t| self.transfer_wants(t))
            .sum();
        // min(A, A + B - 0) is A and min(0, ...) is 0 whatever B is: the
        // search over every ware for B only when it can change the answer.
        if owed == 0 || stock == 0 {
            return stock;
        }
        let coming = self.wares_inbound(at, good);
        stock.min((stock + coming).saturating_sub(owed))
    }

    /// SHIP-4.4, 4.5
    fn load_ships(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        let limit = self.ship_rules.stock_limit as usize;
        let mut loaded = false;
        // Whether an order got past the ready test for the called ship.
        let mut reached = false;
        let seas: Vec<u32> = self.harbours[h]
            .docks
            .iter()
            .map(|d| self.region_of(d.field))
            .collect();
        for n in 0..self.harbours[h].transfers.len() {
            let Some(t) = self.harbours[h].transfers.get(n).cloned() else {
                break;
            };
            // SHIP-4.4 corrections (T26): only while the order is not yet
            // shipped (no ship carries its good for the destination).
            let shipped = self.ships.iter().any(|x| {
                x.vessel.cargo.iter().any(|c| {
                    c.destination == t.destination && c.goods.iter().any(|g| g.0 == t.good)
                })
            });
            if shipped {
                continue;
            }
            // A game saved by an older version may hold an order whose need
            // has ended.
            if self.destination_need(t.destination, t.good) == 0 {
                continue;
            }
            // SHIP-4.4 corrections (T26): "ready" is at least one in stock.
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(t.good));
            let ready = stock > 0;
            if self.harbours[h].called.is_none() && ready {
                if let Some(ship) = self.transfer_ship(h, owner, t.destination) {
                    if self.ships[ship].vessel.called == Some(at)
                        || self.docked_at(ship) == Some(at)
                    {
                        // SHIP-4.4 'which ship', 'which link' (T34): a ship
                        // already called here, or lying docked here, is only
                        // marked called; it keeps lying or sailing here.
                        self.ships[ship].vessel.called = Some(at);
                    } else {
                        // A free ship lying elsewhere (at another harbour
                        // too, SHIP T34) is sent off.
                        self.call_ship(ship, at);
                    }
                    self.harbours[h].called = Some(ship);
                    // SHIP-4.4 corrections (T26): a call ends the pass.
                    return;
                }
            }
            if let Some(ship) = self.harbours[h].called {
                // The order reaches the called ship when the ship is on one
                // of this harbour's seas, the good is ready and the ship has
                // room for another entry, wherever on that sea it is.
                let on_our_sea = seas.contains(&self.region_of(self.ships[ship].vessel.walker.at));
                let room = self.ships[ship].vessel.cargo.len() < limit;
                if on_our_sea && ready && room {
                    reached = true;
                }
                if self.docked_at(ship) == Some(at) && room && ready {
                    // SHIP-4.4 corrections (T26): as many as the
                    // destination's need counts now, at most the stock.
                    let need = self.destination_need(t.destination, t.good);
                    let count = need.min(stock);
                    if count > 0 {
                        let w = self.warehouses.get_mut(&at).expect("a warehouse");
                        for _ in 0..count {
                            w.take(t.good);
                        }
                        self.ships[ship].vessel.cargo.push(Cargo {
                            destination: t.destination,
                            goods: vec![(t.good, count)],
                        });
                        loaded = true;
                    }
                    // SHIP-4.4 "After the loading" (T41): the order stays; it
                    // goes with the destination's need entry.
                }
            }
        }
        // The pass releases its called ship when something was loaded or no
        // order reached it, docked here or still sailing here (SHIP-4.4 T42,
        // SHIP-4.5). A sailing ship keeps its route and docking place and
        // lies idle here without a call when it arrives.
        if let Some(ship) = self.harbours[h].called {
            if loaded || !reached {
                self.harbours[h].called = None;
                let docked = self.docked_at(ship) == Some(at);
                let v = &mut self.ships[ship].vessel;
                v.called = None;
                if docked {
                    v.state = ShipState::Idle;
                }
            }
        }
    }
}
