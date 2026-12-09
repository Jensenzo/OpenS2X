//! Ware orders, and where free wares go (ECO-REQ-4, 5).

use super::{Order, PLAYERS, SEND_COOLDOWN};
use crate::grid::{self, Point};
use crate::transport::{Search, WareLocation};
use crate::{PlayerId, Settler, SettlerJob, World};

/// Order matching and storage of unclaimed wares run when the tick number is a
/// multiple of these (ECO-REQ-5.1).
const MATCHING_PERIOD: u64 = 11;
const STORAGE_PERIOD: u64 = 5;
/// ECO-DIST-1.6, 1.7
const RECHECK_PERIOD: u64 = 3;
const TAKE_OUT_PERIOD: u64 = 7;

impl World {
    /// File one order of `good` for the building on `at`.
    pub(crate) fn order(&mut self, at: Point, good: u32) {
        let building = self.building_at(at).expect("a building");
        let player = building.owner;
        let target = self.target_of(at).expect("a building");
        // ECO-DIST-3.3b: a new order's stamp is 0, so it counts as having
        // waited longer than every order chosen before.
        let made = self.orders_made;
        self.orders_made += 1;
        // ECO-DIST-3.1a: the good's group gets its place in the player's order
        // list at its first order, and keeps it.
        let groups = self.order_groups.entry(player).or_default();
        if !groups.contains(&good) {
            groups.push(good);
        }
        self.orders.push(Order {
            player,
            good,
            target,
            stamp: 0,
            made,
            harbour: None,
        });
        // SIM-START-4.4 d: material files no request and takes no number;
        // its helper and ware do when it leaves the warehouse (f).
    }

    /// MIL-UPG-1.2: a released builder drops his link to the construction in
    /// the settlers' part of his release tick.
    /// MIL-PROM-3.2, MIL-UPG-2.4: his last step ends there with no work left,
    /// and an upgrading building's orders without a ware go with it, whatever
    /// their good, before this tick's matching (the type changes in the next
    /// tick, its next coin check orders for it).
    pub(crate) fn drop_builder_links(&mut self) {
        let now = self.tick;
        let done: Vec<Point> = self
            .builder_links
            .iter()
            .filter(|(_, &release)| release <= now)
            .map(|(&at, _)| at)
            .collect();
        for at in done {
            self.builder_links.remove(&at);
            if !self.upgrades.contains_key(&at) {
                continue;
            }
            let goods: std::collections::BTreeSet<u32> = self
                .orders
                .iter()
                .filter(|o| o.target.at == at)
                .map(|o| o.good)
                .collect();
            for good in goods {
                self.cancel_orders(at, good, u32::MAX);
            }
        }
    }

    /// Drop up to `count` open orders of `good` for the building on `at`.
    pub(crate) fn cancel_orders(&mut self, at: Point, good: u32, count: u32) {
        let mut left = count;
        let mut removed = Vec::new();
        self.orders.retain(|o| {
            if left > 0 && o.target.at == at && o.good == good {
                left -= 1;
                removed.push(*o);
                false
            } else {
                true
            }
        });
        self.detach_orders(&removed);
    }

    /// ECO-REQ-5.1
    pub(crate) fn transport_jobs(&mut self) {
        // ECO-REQ-5.5: first, in every tick, a ware whose building is gone is
        // free.
        self.free_wares_of_gone_buildings();
        // ECO-REQ-5.1: in this order when several are due.
        if self.tick.is_multiple_of(MATCHING_PERIOD) {
            self.drop_stranded_orders();
            self.match_orders();
        }
        if self.tick.is_multiple_of(RECHECK_PERIOD) {
            self.recheck_wares();
        }
        if self.tick.is_multiple_of(STORAGE_PERIOD) {
            self.store_wares();
        }
        if self.tick.is_multiple_of(TAKE_OUT_PERIOD) {
            self.take_out();
        }
    }

    /// ECO-REQ-5.5: at the start of every tick's transport step, before the
    /// matching and any storage run, a ware lying at a flag for a building (not
    /// a storage trip) whose flag is gone loses its destination: free, on the
    /// free-ware list (5.4a), so the next matching can give it to another
    /// order; a carrier's claim on it stays.
    fn free_wares_of_gone_buildings(&mut self) {
        let ids: Vec<usize> = self
            .wares()
            .filter(|(_, w)| {
                matches!(w.location, WareLocation::Flag(_))
                    && w.target
                        .is_some_and(|t| !t.storage && self.target_flag(t).is_none())
            })
            .map(|(id, _)| id)
            .collect();
        for id in ids {
            self.join_free_list(id);
            let w = self.wares[id].as_mut().expect("live ware");
            w.destination = None;
            w.target = None;
            w.order = None;
            w.stranded = false;
            w.next = None;
            w.recheck = 0;
        }
    }

    /// ECO-REQ-5.7 (a): before the matching, a ware lying at a flag for an
    /// order that found no next flag loses the order: it lies there free,
    /// without destination, and the order is open again as it was (ECO-REQ T46). (b) has no
    /// case here: a ware reaching its building's flag is handed in by its
    /// carrier, and a free ware at that flag is never chosen (5.3 a).
    pub(crate) fn drop_stranded_orders(&mut self) {
        let ids: Vec<usize> = self
            .wares()
            .filter(|(_, w)| {
                matches!(w.location, WareLocation::Flag(_))
                    && w.stranded
                    && w.target.is_some_and(|t| !t.storage)
            })
            .map(|(id, _)| id)
            .collect();
        // ECO-REQ-5.4a: the lost wares are collected in the order of their
        // orders and dropped last collected first: they join the free-ware
        // lists in that order (player by player, the last made order's ware
        // first). Each one's order is filed open again in the same step, so
        // the orders too join their good's open orders last made first
        // (ECO-REQ-5.7 a, T52): that picks the representative order.
        let mut joining: Vec<(PlayerId, u64, usize)> = ids
            .iter()
            .map(|&id| {
                let w = self.wares[id].as_ref().expect("live ware");
                let (player, made) = w.order.map_or((PlayerId(0), 0), |o| (o.player, o.made));
                (player, made, id)
            })
            .collect();
        joining.sort_by_key(|&(player, made, id)| (player, std::cmp::Reverse((made, id))));
        for &(_, _, id) in &joining {
            self.join_free_list(id);
            let w = self.wares[id].as_mut().expect("live ware");
            let target = w.target.take().expect("an order's ware");
            let order = w.order.take();
            w.destination = None;
            w.stranded = false;
            w.next = None;
            w.recheck = 0;
            let good = w.good;
            // ECO-REQ-5.7 (a) (ECO-REQ T46): the same order open again as it
            // was, its stamp and its place kept, as 5.3h's destroyed ware.
            self.reopen_order(order, Some(target), good);
        }
    }

    /// ECO-REQ-5.2, ECO-DIST-3: player by player; within a player by good
    /// in transport rank order, equal ranks in the order of their groups'
    /// places (ECO-DIST-3.1a); each good once per road network, serving one
    /// order.
    fn match_orders(&mut self) {
        let mut served = vec![false; self.orders.len()];
        for p in 0..PLAYERS {
            let player = PlayerId(p);
            let mut open_goods: Vec<u32> = self
                .orders
                .iter()
                .filter(|o| o.player == player)
                .map(|o| o.good)
                .collect();
            open_goods.sort_unstable();
            open_goods.dedup();
            // ECO-DIST-3.1a: the goods in their groups' places (a good without
            // one, from an older snapshot, gets one now, by id), then a stable
            // sort by rank.
            let groups = self.order_groups.entry(player).or_default();
            for &g in &open_goods {
                if !groups.contains(&g) {
                    groups.push(g);
                }
            }
            let mut goods: Vec<u32> = groups
                .iter()
                .copied()
                .filter(|g| open_goods.binary_search(g).is_ok())
                .collect();
            goods.sort_by_key(|&g| self.rank(player, g));
            // ECO-DIST-3.1, 3.3a: list 0, the orders of finished warehouse-type
            // buildings, before list 1, all others; each good by good (all
            // goods' list 0 first, as measured).
            let lists = [true, false]
                .into_iter()
                .flat_map(|zero| goods.iter().map(move |&g| (zero, g)));
            for (zero, good) in lists.collect::<Vec<_>>() {
                let mut open: Vec<usize> = Vec::new();
                for (i, o) in self.orders.iter().enumerate() {
                    if o.player == player
                        && o.good == good
                        && !served[i]
                        && self.in_list_zero(o.target.at) == zero
                    {
                        open.push(i);
                    }
                }
                // An order whose building is gone is dropped.
                open.retain(|&i| {
                    let gone = self.target_flag(self.orders[i].target).is_none();
                    served[i] = gone;
                    !gone
                });
                while let Some(&first) = open.first() {
                    let flag = self.target_flag(self.orders[first].target).expect("a flag");
                    let network = self.route_costs_from(player, flag);
                    let (group, rest): (Vec<usize>, Vec<usize>) = open.iter().partition(|&&i| {
                        let f = self.target_flag(self.orders[i].target).expect("a flag");
                        f == flag || network.contains_key(&f)
                    });
                    open = rest;
                    if let Some(i) = self.match_in_network(player, good, &group, flag, &network) {
                        served[i] = true;
                    }
                }
            }
        }
        // SHIP-4.1 (Q-063 end (1), (2)): an order that took its ware, or
        // whose building is gone, leaves its harbour's need at once.
        for i in (0..self.orders.len()).filter(|&i| served[i]) {
            if let Some(h) = self.orders[i].harbour.take() {
                self.detach_need(h, self.orders[i].good);
            }
        }
        let mut i = 0;
        self.orders.retain(|_| {
            i += 1;
            !served[i - 1]
        });
    }

    /// SHIP-4.1 (Q-063): the harbour step of the order `i` the pass chose
    /// with no warehouse over land to serve it. Unattached: it is attached
    /// to the harbour [`World::harbour_for`] gives, if any, adding one to
    /// that harbour's need of the good. Attached: it stays while its
    /// harbour still accepts the good and is reachable over the roads from
    /// the order's flag, else it is detached (and may attach again at a later
    /// pass). SHIP-4.1: the choice asks the stored costs from `representative`,
    /// the flag of the matching's representative order.
    fn harbour_step(&mut self, i: usize, representative: Point) {
        let order = self.orders[i];
        if order.harbour.is_none() && !self.has_harbour(order.player) {
            return;
        }
        let Some(flag) = self.target_flag(order.target) else {
            return;
        };
        let costs = self.route_costs_to(order.player, flag, Search::Ware);
        match order.harbour {
            Some(h) => {
                let keeps = self.harbour_at(h).is_some()
                    && self.warehouse_accepts(h, order.good)
                    && costs.from(self.flag_of(h)).is_some();
                if !keeps {
                    self.orders[i].harbour = None;
                    self.detach_need(h, order.good);
                }
            }
            None => {
                if let Some(h) =
                    self.harbour_for_stored(order.player, order.good, &costs, representative)
                {
                    self.orders[i].harbour = Some(h);
                    self.attach_need(h, order.good);
                }
            }
        }
    }

    /// SHIP-4.1 (Q-063 end (2)): orders leaving the open orders without a
    /// ware leave their harbours' needs.
    pub(crate) fn detach_orders(&mut self, removed: &[Order]) {
        for o in removed {
            if let Some(h) = o.harbour {
                self.detach_need(h, o.good);
            }
        }
    }

    /// ECO-DIST-3.3a: an order of the building on `at` is in list 0: a
    /// finished warehouse-type building (headquarters, warehouse, harbour).
    fn in_list_zero(&self, at: Point) -> bool {
        self.warehouses.contains_key(&at)
            && self.building_at(at).is_some_and(|b| !b.under_construction)
    }

    /// ECO-REQ-5.3d: the turn of `good` in the network of the flag `flag`
    /// of its representative order (`network`, the costs from it), the
    /// open orders there being `group`. An order is chosen only at the
    /// points of 5.3d, and each choice marks it whether or not it is then
    /// served. Returns the order served.
    fn match_in_network(
        &mut self,
        player: PlayerId,
        good: u32,
        group: &[usize],
        flag: Point,
        network: &std::collections::BTreeMap<Point, u32>,
    ) -> Option<usize> {
        // 1. A free ware of the good lies at a flag of the network (the
        // representative's own included): choose D1.
        let in_network = |at: Point| at == flag || network.contains_key(&at);
        if Some(good) != self.roles.coin
            && self.free_wares(player, good).any(|(_, at)| in_network(at))
        {
            let d1 = self.choose_order(player, good, group)?;
            // SHIP-4.1: a served order leaves its harbour (match_orders);
            // the copy filed with its ware is attached to none.
            let order = Order {
                harbour: None,
                ..self.orders[d1]
            };
            let d1_flag = self.target_flag(order.target).expect("a flag");
            // (a) when a free ware for D1 lies off its flag; either way the
            // good is done in this network.
            if let Some(served) = self.match_free_ware(order, d1_flag) {
                return served.then_some(d1);
            }
            // None for D1: on with 2, D1 staying marked.
        }
        // 2. H for the representative's flag.
        let costs = self.route_costs_to(player, flag, Search::Ware);
        let warehouses = self.warehouses_of(player);
        match self.stocked_warehouse(player, warehouses.clone(), good, flag, &costs) {
            None => {
                // No H: an order is chosen (and marked); nothing is sent.
                // SHIP-4.1 (Q-063): then its harbour step.
                if let Some(i) = self.choose_order(player, good, group) {
                    self.harbour_step(i, flag);
                }
                None
            }
            Some((h, _)) if self.can_send(h) => {
                let d2 = self.choose_order(player, good, group)?;
                let order = Order {
                    harbour: None,
                    ..self.orders[d2]
                };
                let d2_flag = self.target_flag(order.target).expect("a flag");
                // ECO-REQ T34: the warehouse nearest to D2's flag, other than D2's
                // own building, only has to pass the three tests; H sends.
                let costs = self.route_costs_to(player, d2_flag, Search::Ware);
                let others: Vec<Point> = warehouses
                    .into_iter()
                    .filter(|&w| w != order.target.at)
                    .collect();
                let (h2, _) = self.stocked_warehouse(player, others, good, d2_flag, &costs)?;
                self.can_send(h2)
                    .then(|| self.send_from(h, order, d2_flag))?;
                Some(d2)
            }
            // Cooldown running, no helper or the flag full: no choice.
            Some(_) => None,
        }
    }

    /// ECO-REQ-5.3 (a), 5.4, 5.4a: the free wares of `good` (on the
    /// player's free-ware list of the good, lying at one of the player's
    /// flags, without an order) and their flags, in the list's order.
    pub(super) fn free_wares(
        &self,
        player: PlayerId,
        good: u32,
    ) -> impl Iterator<Item = (usize, Point)> + '_ {
        let mut free: Vec<(u64, usize, Point)> = self
            .wares()
            .filter_map(move |(id, w)| {
                let WareLocation::Flag(at) = w.location else {
                    return None;
                };
                let free = w.target.is_none_or(|t| t.storage);
                let listed = (w.good == good && free && self.flag_at(at) == Some(player))
                    .then_some(w.free_place)??;
                Some((listed, id, at))
            })
            .collect();
        free.sort_unstable();
        free.into_iter().map(|(_, id, at)| (id, at))
    }

    /// ECO-REQ-5.3 (b): whether the warehouse on `h` can send a ware now:
    /// its cooldown is over, it has a helper and fewer than the flag limit
    /// of wares are counted at its flag (TRN-CARRY-4.3, no direction test,
    /// 4.2a).
    fn can_send(&self, h: Point) -> bool {
        let warehouse = &self.warehouses[&h];
        let helper = self.roles.helper.is_some_and(|g| warehouse.count(g) > 0);
        warehouse.cooldown == 0
            && helper
            && self.flag_load(self.flag_of(h)) < self.settings.flag_package_limit as usize
    }

    /// ECO-DIST-3.3: which of the open orders `group` of `good` in one
    /// network is served; ECO-REQ-5.3d, ECO-DIST-3.3b: the chosen order is
    /// marked with the current tick.
    fn choose_order(&mut self, player: PlayerId, good: u32, group: &[usize]) -> Option<usize> {
        let chosen = self.pick_order(player, good, group)?;
        self.orders[chosen].stamp = self.tick;
        Some(chosen)
    }

    /// The pick itself (ECO-DIST-3.3).
    pub(crate) fn pick_order(
        &mut self,
        player: PlayerId,
        good: u32,
        group: &[usize],
    ) -> Option<usize> {
        // ECO-DIST-1.8: a warehouse's own order only while it accepts.
        let group: Vec<usize> = group
            .iter()
            .copied()
            .filter(|&i| self.warehouse_accepts(self.orders[i].target.at, good))
            .collect();
        if group.is_empty() {
            return None;
        }
        let plain = |w: &Self| {
            group
                .iter()
                .copied()
                .min_by_key(|&i| (w.orders[i].stamp, i))
        };
        // ECO-DIST-3.3a: list 0 (the groups are of one list) by the plain rule,
        // also for a good with a table and for coins.
        if self.in_list_zero(self.orders[group[0]].target.at) {
            return plain(self);
        }
        // MIL-PROM-3.3: coins go by the enemy-distance accumulators.
        if Some(good) == self.roles.coin {
            return self.pick_coin_order(&group);
        }
        match self.table_of(good) {
            Some(table) => self.pick_by_table(player, table, &group),
            None => plain(self),
        }
    }

    /// ECO-REQ-5.3 (a) for the order whose building's flag is `flag`: `None`
    /// when no free ware for it lies off that flag in its network; else
    /// whether it was served, by that ware or, when H's stored cost is
    /// lower, by H as in (b).
    fn match_free_ware(&mut self, order: Order, flag: Point) -> Option<bool> {
        let player = order.player;
        let good = order.good;
        // The flags in D's ware network (a search that stores nothing).
        let network = self.route_costs_to(player, flag, Search::Ware);
        // ECO-REQ T28: the nearest free ware by field distance from the building's
        // field (not its flag), not at the building's own flag; the first
        // in the list wins a tie.
        let (ware, at) = self
            .free_wares(player, good)
            .filter(|&(_, at)| at != flag && network.from(at).is_some())
            .min_by_key(|&(_, at)| grid::distance(order.target.at, at))?;
        let warehouses = self.warehouses_of(player);
        let h = self.stocked_warehouse(player, warehouses, good, flag, &network);
        // TRN-CARRY-5.3a: the stored cost from D's flag to Wf's flag against
        // H's stored cost. ECO-REQ-5.3 (a) (ECO-REQ T44): without an H neither
        // cost is asked, so nothing is stored for the pair then.
        let from_h = h.and_then(|(h, hc)| {
            let cost = self.stored_ware_cost(player, flag, at).unwrap_or(u32::MAX);
            (cost > hc).then_some(h)
        });
        match from_h {
            Some(h) => {
                let sent = self.can_send(h);
                if sent {
                    self.send_from(h, order, flag);
                }
                Some(sent)
            }
            _ => {
                let w = self.wares[ware].as_mut().expect("live ware");
                // ECO-REQ-5.4a: given an order, it leaves the free-ware list.
                w.free_place = None;
                w.destination = Some(flag);
                w.target = Some(order.target);
                // ECO-REQ-5.3f: the served order is filed with its ware.
                w.order = Some(order);
                // ECO-REQ-5.3e: its next flag is cleared, not computed, and a
                // carrier's claim on it is released at once: the next re-check
                // (ECO-DIST-1.6) computes the next flag, and any carrier may
                // claim it then.
                w.next = None;
                w.claimed_by = None;
                w.stranded = false;
                Some(true)
            }
        }
    }

    /// The warehouse on `h`, able to send (`can_send`), sends one of the
    /// order's good to its building, whose flag is `flag` (ECO-REQ-5.3 b).
    fn send_from(&mut self, h: Point, order: Order, flag: Point) {
        let good = order.good;
        let helper = self.roles.helper.expect("checked by can_send");
        let warehouse = self.warehouses.get_mut(&h).expect("a warehouse");
        warehouse.take(good);
        warehouse.take(helper);
        warehouse.cooldown = SEND_COOLDOWN;
        // ECO-REQ-5.3 (b), 5.3c: a helper appears at H's door with the ware
        // and carries it out to H's flag.
        let door = self.door_field(h);
        let warehouse = self.target_of(h).expect("a warehouse");
        // SIM-START-4.4 f: the helper is made at the door, then the ware.
        let number = self.new_number();
        self.new_number();
        self.add_settler(Settler {
            number,
            player: order.player,
            profession: helper,
            list: crate::SettlerList::Carriers,
            walker: crate::movement::Walker::new(door),
            job: SettlerJob::CarryOut {
                warehouse,
                destination: Some(flag),
                target: Some(order.target),
                order: Some(order),
                step: crate::settlers::CarryOutStep::Door { score: 0 },
            },
            timer: crate::settlers::HELPER_DOOR_TICKS,
            carrying: Some(good),
        });
    }

    /// ECO-REQ-5.5: every ware lying at a flag without a destination goes to
    /// the warehouse of its network with the lowest route cost; straight in
    /// if it lies at that warehouse's flag, also when a carrier has claimed
    /// it (ECO-REQ T27). A ware whose building is gone loses its destination first.
    fn store_wares(&mut self) {
        let ids: Vec<usize> = self.wares().map(|(id, _)| id).collect();
        for id in ids {
            let w = self.wares[id].as_ref().expect("live ware");
            let WareLocation::Flag(at) = w.location else {
                continue;
            };
            if let Some(target) = w.target {
                // ECO-REQ-5.7 (c): a storage trip without a next flag is
                // chosen again, in the next run (ECO-REQ T41).
                let lost = target.storage && w.stranded;
                let gone = self.target_flag(target).is_none();
                if !lost && !gone {
                    continue;
                }
                // ECO-REQ-5.4a: an order dropped while its ware lies at a
                // flag puts the ware on the free-ware list (a lost storage
                // trip keeps its place).
                if gone && !target.storage {
                    self.join_free_list(id);
                }
                let w = self.wares[id].as_mut().expect("live ware");
                w.destination = None;
                w.target = None;
                w.order = None;
                w.stranded = false;
                w.next = None;
                w.recheck = 0;
                // ECO-REQ T41: the lost trip is passed over in this run; a ware whose
                // building is gone is placed again at once (as before; the
                // run's pass-over is measured for a lost trip only).
                if lost {
                    continue;
                }
            }
            if self.wares[id]
                .as_ref()
                .expect("live ware")
                .destination
                .is_some()
            {
                continue;
            }
            let Some(player) = self.flag_at(at) else {
                continue;
            };
            // The flags in the ware's network (a search that stores nothing).
            let network = self.route_costs_from(player, at);
            let mut best: Option<(Point, u32)> = None;
            for warehouse in self.warehouses_of(player) {
                // ECO-DIST-1.5: only warehouses that accept the good.
                let good = self.wares[id].as_ref().expect("live ware").good;
                let warehouse_flag = self.flag_of(warehouse);
                if !self.warehouse_accepts(warehouse, good)
                    || !network.contains_key(&warehouse_flag)
                {
                    continue;
                }
                // TRN-CARRY-5.3a: the stored cost from the ware's flag to the
                // warehouse's.
                let Some(cost) = self.stored_ware_cost(player, at, warehouse_flag) else {
                    continue;
                };
                if best.is_none_or(|(_, c)| cost < c) {
                    best = Some((warehouse, cost));
                }
            }
            let Some((warehouse, _)) = best else { continue };
            let flag = self.flag_of(warehouse);
            if flag == at {
                // ECO-REQ T27: claimed or not; a carrier on his way to fetch it
                // finds no ware at the flag (ECO-REQ-5.3e).
                let good = self.wares[id].as_ref().expect("live ware").good;
                self.remove_ware(id);
                self.warehouses
                    .get_mut(&warehouse)
                    .expect("a warehouse")
                    .add(good, 1);
                continue;
            }
            let mut target = self.target_of(warehouse).expect("a warehouse");
            target.storage = true;
            let w = self.wares[id].as_mut().expect("live ware");
            w.destination = Some(flag);
            w.target = Some(target);
            self.route_ware(id);
        }
    }
}
