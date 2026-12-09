//! Expeditions: gathering the goods, the voyage and founding a harbour
//! (SHIP-5 to 7).

use super::{ExpeditionGood, ExpeditionState, ShipState, PERIOD_LAST};
use crate::float::Bits;
use crate::grid::{self, Point};
use crate::map::state;
use crate::{PlayerId, Rejection, Requester, World};

/// The ship must be closer than this to the harbour spot (SHIP-7.1).
const BUILD_DISTANCE: u32 = 5;

impl World {
    /// The harbour on `at` starts preparing an expedition (SHIP-5.1).
    pub(crate) fn expedition_start(
        &mut self,
        player: PlayerId,
        at: Point,
    ) -> Result<(), Rejection> {
        if !self.terrain.contains(at) {
            return Err(Rejection::OutsideMap);
        }
        if self.harbour_owner(at) != Some(player) {
            return Err(Rejection::NotAHarbour);
        }
        let h = self
            .harbours
            .iter_mut()
            .find(|h| h.at == at)
            .ok_or(Rejection::NotAHarbour)?;
        if h.expedition == ExpeditionState::Inactive {
            h.expedition = ExpeditionState::Gathering;
            h.expedition_counter = 0;
        }
        Ok(())
    }

    pub(super) fn expedition_step(&mut self, h: usize) {
        match self.harbours[h].expedition {
            ExpeditionState::Inactive => {}
            ExpeditionState::Gathering | ExpeditionState::GettingShip => {
                if self.harbours[h].expedition_counter < PERIOD_LAST {
                    self.harbours[h].expedition_counter += 1;
                    return;
                }
                self.harbours[h].expedition_counter = 0;
                if self.harbours[h].expedition == ExpeditionState::Gathering {
                    self.gather_expedition(h);
                } else {
                    self.get_ship(h);
                }
            }
            ExpeditionState::WaitingForShip(ship) => {
                // SHIP-5.4
                if self.docked_at(ship) == Some(self.harbours[h].at) {
                    self.transfer_to_ship(h, ship);
                }
            }
        }
    }

    /// SHIP-5.2
    /// SHIP-5.2: the materials an expedition at the harbour on `at` takes: its
    /// own building cost, frame list then main list.
    fn expedition_materials(&self, at: Point) -> Vec<(u32, u32)> {
        let mut required: Vec<(u32, u32)> = Vec::new();
        let Some(building) = self.building_at(at) else {
            return required;
        };
        let kind = &self.building_types[&building.building_type];
        for &(good, count) in kind.frame_costs.iter().chain(&kind.costs) {
            match required.iter_mut().find(|(g, _)| *g == good) {
                Some((_, n)) => *n += count,
                None => required.push((good, count)),
            }
        }
        required
    }

    /// UI-GAME-8.1, SHIP-5.2: what the harbour's expedition page lists: the
    /// materials and the builder an expedition takes, with what is set aside so
    /// far. Empty where no harbour is.
    pub fn expedition_goods(&self, at: Point) -> Vec<ExpeditionGood> {
        let Some(harbour) = self.harbour_at(at) else {
            return Vec::new();
        };
        let mut goods: Vec<ExpeditionGood> = self
            .expedition_materials(at)
            .into_iter()
            .map(|(good, required)| ExpeditionGood {
                good,
                required,
                aside: harbour
                    .aside
                    .iter()
                    .find(|(g, _)| *g == good)
                    .map_or(0, |&(_, n)| n),
            })
            .collect();
        if let Some(builder) = self.roles.builder {
            goods.push(ExpeditionGood {
                good: builder,
                required: 1,
                aside: u32::from(harbour.builder_aside),
            });
        }
        goods
    }

    pub(crate) fn gather_expedition(&mut self, h: usize) {
        let at = self.harbours[h].at;
        if self.building_at(at).is_none() {
            return;
        }
        let required = self.expedition_materials(at);
        let mut nothing_missing = true;
        for (good, count) in required {
            let have = self.harbours[h]
                .aside
                .iter()
                .find(|(g, _)| *g == good)
                .map_or(0, |&(_, n)| n);
            let mut missing = count.saturating_sub(have);
            if missing == 0 {
                continue;
            }
            // SHIP-5.2a 'no material was missing in this pass': fewer set aside
            // than needed at the step's start is missing, even when this pass
            // sets the rest aside from the stock.
            nothing_missing = false;
            let stock = self.warehouses.get(&at).map_or(0, |w| w.count(good));
            let take = missing.min(stock);
            if take > 0 {
                let w = self.warehouses.get_mut(&at).expect("a warehouse");
                for _ in 0..take {
                    w.take(good);
                }
                let aside = &mut self.harbours[h].aside;
                match aside.iter_mut().find(|(g, _)| *g == good) {
                    Some((_, n)) => *n += take,
                    None => aside.push((good, take)),
                }
                missing -= take;
            }
            // The orders of the good are made to equal what is still
            // missing. SHIP T14: all its orders count, the served ones not yet
            // delivered too (a helper's ware included); only open ones are
            // cancelled.
            let open = self.open_orders(at, good);
            let orders = open + self.on_the_way(at, good);
            if orders < missing {
                for _ in orders..missing {
                    self.order(at, good);
                }
            } else if orders > missing {
                self.cancel_orders(at, good, (orders - missing).min(open));
            }
        }
        // SHIP-5.2a: the builder step, in order.
        // 1. A builder set aside in an earlier pass: with nothing missing in
        //    this pass, Getting ship.
        if self.harbours[h].builder_aside {
            if nothing_missing {
                self.harbours[h].expedition = ExpeditionState::GettingShip;
                self.harbours[h].expedition_counter = 0;
            }
            return;
        }
        let (Some(builder), Some(owner)) = (self.roles.builder, self.harbour_owner(at)) else {
            return;
        };
        let target = self.target_of(at).expect("a harbour");
        let in_stock = self
            .warehouses
            .get(&at)
            .is_some_and(|w| w.count(builder) > 0);
        if in_stock {
            // 2. One from the stock is set aside and the harbour's first open
            //    builder request is cancelled; Getting ship waits for the
            //    next pass.
            self.warehouses
                .get_mut(&at)
                .expect("a warehouse")
                .take(builder);
            self.harbours[h].builder_aside = true;
            self.cancel_first_request(owner, Requester::Harbour(target), builder);
        } else {
            // 3. A request only with none open (`request` files none then).
            self.request(owner, Requester::Harbour(target), builder);
        }
    }

    /// SHIP-5.3
    pub(crate) fn get_ship(&mut self, h: usize) {
        let at = self.harbours[h].at;
        let Some(owner) = self.harbour_owner(at) else {
            return;
        };
        let docks: Vec<Point> = self.harbours[h].docks.iter().map(|d| d.field).collect();
        for dock in docks {
            let sea = self.region_of(dock);
            let ship = self.nearest_free_ship(owner, at, |w, i| {
                w.region_of(w.ships[i].vessel.walker.at) == sea
            });
            if let Some(ship) = ship {
                self.call_ship_for_expedition(ship, at);
                self.harbours[h].expedition = ExpeditionState::WaitingForShip(ship);
                return;
            }
        }
    }

    /// SHIP-5.5
    pub(crate) fn transfer_to_ship(&mut self, h: usize, ship: usize) {
        let mut goods = std::mem::take(&mut self.harbours[h].aside);
        if self.harbours[h].builder_aside {
            if let Some(builder) = self.roles.builder {
                goods.push((builder, 1));
            }
        }
        self.harbours[h].builder_aside = false;
        self.harbours[h].expedition = ExpeditionState::Inactive;
        self.harbours[h].expedition_counter = 0;
        self.release_links(ship);
        let v = &mut self.ships[ship].vessel;
        v.aboard = goods;
        v.expedition = true;
        // SHIP-5.3: only the expedition link; a transfer call stays.
        v.expedition_call = None;
        v.target = None;
        v.state = ShipState::Idle;
    }

    fn expedition_ship(&self, player: PlayerId, ship: u32) -> Result<usize, Rejection> {
        let i = ship as usize;
        let s = self.ships.get(i).ok_or(Rejection::NoSuchShip)?;
        if s.owner != player || !s.finished() {
            return Err(Rejection::NoSuchShip);
        }
        Ok(i)
    }

    /// Command "go" in direction `direction` (SHIP-6.2).
    pub(crate) fn expedition_go(
        &mut self,
        player: PlayerId,
        ship: u32,
        direction: u8,
    ) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &mut self.ships[i].vessel;
        if !v.expedition || v.target.is_some() {
            return Err(Rejection::NotOnExpedition);
        }
        let option = v
            .options
            .get(usize::from(direction))
            .ok_or(Rejection::NoSuchDirection)?;
        v.target = *option;
        Ok(())
    }

    /// Cancel the expedition (SHIP-6.5).
    pub(crate) fn expedition_stop(&mut self, player: PlayerId, ship: u32) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &mut self.ships[i].vessel;
        if !v.expedition {
            return Err(Rejection::NotOnExpedition);
        }
        v.expedition = false;
        v.target = None;
        v.options = [None; 6];
        if matches!(v.state, ShipState::Waiting | ShipState::Sailing) {
            v.state = ShipState::Returning;
        }
        Ok(())
    }

    /// Among the harbour spots of the land continent of the ship's last port
    /// position (SHIP-2.7), the one nearest to the ship's own field (a strictly
    /// smaller distance wins, so the first in the continent's list on equal
    /// distance), if a harbour can be built there for the player (SHIP-7.1).
    fn founding_spot(&self, i: usize) -> Option<Point> {
        let v = &self.ships[i].vessel;
        let port = v.port?;
        let ship_at = v.walker.at;
        let spot = self
            .continent_spots(port)
            .into_iter()
            .min_by_key(|&s| grid::distance(ship_at, s))?;
        self.harbour_site_for(self.ships[i].owner, spot)
            .then_some(spot)
    }

    /// SHIP-7.1: the harbour spots of the land continent `field` is on, in
    /// the continent's own order (FMT-S2M-4.9: its object's positions, by
    /// the stored continent index). A world made without a map file has no
    /// continent objects: there the spots of `field`'s computed region
    /// stand in, in map order.
    pub(super) fn continent_spots(&self, field: Point) -> Vec<Point> {
        if self.land_spots.is_empty() {
            let region = self.region_of(field);
            return self
                .harbour_spots
                .iter()
                .copied()
                .filter(|&s| self.region_of(s) == region)
                .collect();
        }
        self.continent_of(field)
            .map(|c| self.land_spots(c).to_vec())
            .unwrap_or_default()
    }

    /// SHIP-2.7: whether `field` belongs to a land continent: its stored
    /// continent index has a land continent object (FMT-S2M-4.9). In a
    /// world made without a map file, its computed region is land.
    pub(crate) fn on_land_continent(&self, field: Point) -> bool {
        if self.land_spots.is_empty() {
            return self.region_of(field) != 0 && !self.terrain.has(field, state::WATER);
        }
        self.continent_of(field)
            .is_some_and(|c| self.land_spots.contains_key(&c))
    }

    /// SHIP-2.7: the first land neighbour of `field`: its six neighbours
    /// in the order of directions 4, 5, 0, 1, 2, 3 (ring 1 from its start
    /// field), the first inside the map that is not Water and lies on a
    /// land continent; none when none of the six does.
    pub(crate) fn first_land_neighbour(&self, field: Point) -> Option<Point> {
        [4u8, 5, 0, 1, 2, 3]
            .into_iter()
            .filter_map(|d| self.terrain.neighbour(field, d))
            .find(|&n| !self.terrain.has(n, state::WATER) && self.on_land_continent(n))
    }

    /// SHIP-7.1: the spot a founding by the player's ship `ship` would take
    /// now (whether it is near enough or not).
    pub fn founding_spot_of(&self, ship: usize) -> Option<Point> {
        (ship < self.ships.len())
            .then(|| self.founding_spot(ship))
            .flatten()
    }

    /// SHIP-7, UI-GAME-4.5 (f): whether `Command::ExpeditionBuildHarbor`
    /// would be accepted for the player's ship `ship` now (its window then
    /// shows the button).
    pub fn can_found_harbour(&self, player: PlayerId, ship: usize) -> bool {
        let Ok(i) = self.expedition_ship(player, ship as u32) else {
            return false;
        };
        let v = &self.ships[i].vessel;
        if !v.expedition || v.walker.is_walking() {
            return false;
        }
        self.founding_spot(i)
            .is_some_and(|spot| grid::distance(v.walker.at, spot) < BUILD_DISTANCE)
    }

    /// SHIP-7: found a harbour; `records` numbers right after the site's own
    /// (SIM-START-4.4 b, a computer player's records of it).
    pub(crate) fn expedition_build_harbour(
        &mut self,
        player: PlayerId,
        ship: u32,
        records: u32,
    ) -> Result<(), Rejection> {
        let i = self.expedition_ship(player, ship)?;
        let v = &self.ships[i].vessel;
        if !v.expedition || v.walker.is_walking() {
            return Err(Rejection::NotOnExpedition);
        }
        let ship_at = v.walker.at;
        let spot = self.founding_spot(i).ok_or(Rejection::NoHarbourSpot)?;
        if grid::distance(ship_at, spot) >= BUILD_DISTANCE {
            return Err(Rejection::NoHarbourSpot);
        }
        let kind = self
            .building_types
            .values()
            .find(|t| t.size == crate::BuildingSize::Harbor)
            .map(|t| (t.id, t.size))
            .ok_or(Rejection::UnknownBuildingType)?;
        let aboard = std::mem::take(&mut self.ships[i].vessel.aboard);
        // The site first, then its claim (TER-2.4).
        let new_flag = self.new_flag_of(spot);
        let (mut touched, halves) =
            self.put_building_halves(player, kind.0, kind.1, spot, true, records);
        // ECO-HQ-4.8a: the site's field takes the mean height around it;
        // 4.8b: then the halves of a road its flag split, then a new flag's
        // height ring.
        touched.extend(self.level_site_height(spot));
        self.even_halves(&halves);
        if let Some(flag) = new_flag {
            touched.extend(self.flag_height_ring(flag));
        }
        self.start_construction(spot);
        // SHIP-7.2: the founded site is levelled from its creation, whatever
        // the ground: no leveller.
        if let Some(site) = self.sites.get_mut(&spot) {
            let needed = site.levelling_needed;
            site.levelling_needed = false;
            site.levelling_bits = crate::construction::LEVELLING_DONE.bits();
            if needed {
                self.clear_decorations(spot);
            }
        }
        // SHIP-7.2: its ground is levelled with it, after the flag's ring: each
        // of the six neighbours takes the site's height as one levelling step
        // (ECO-HQ-4.8), in the levelling order of ECO-HQ-4.3. (The site's need
        // of levelling, for SHIP T22's decorations, is read on the ground before.)
        let height = self.terrain.height_at(spot);
        for direction in [2, 3, 4, 5, 0, 1] {
            if let Some(neighbour) = self.terrain.neighbour(spot, direction) {
                touched.extend(self.set_field_height(neighbour, height));
            }
        }
        self.claim_landing(spot);
        // SHIP-7.2: the materials aboard become the site's delivered
        // material, so its orders are cancelled; the builder is on the site.
        let builder = self.roles.builder;
        // SIM-START-4.2, 4.4 (f'): settlers travel as counts of the ship's
        // store; the builder aboard is made at the founding, after the
        // harbour site's own numbers, and takes one settler number.
        let number = aboard
            .iter()
            .any(|&(good, _)| Some(good) == builder)
            .then(|| self.new_number());
        let mut delivered: Vec<(u32, u32)> = Vec::new();
        let mut walks_out = None;
        if let Some(site) = self.sites.get_mut(&spot) {
            for &(good, count) in &aboard {
                if Some(good) == builder {
                    // SHIP-7.2: made on the site's field, he walks to its flag
                    // as a builder coming to his site.
                    if site.builder.is_none() && !site.builder_on_way {
                        site.builder_on_way = true;
                        walks_out = number;
                    }
                    continue;
                }
                let n = count.min(site.still_needed(good));
                if n > 0 {
                    crate::construction::add(&mut site.delivered, good, n);
                    crate::construction::add(&mut site.on_site, good, n);
                    delivered.push((good, n));
                }
            }
        }
        for (good, n) in delivered {
            self.cancel_orders(spot, good, n);
        }
        if let (Some(number), Some(profession), Some(target)) =
            (walks_out, builder, self.target_of(spot))
        {
            // SHIP-7.2: a plain one-field walk to the flag at progress 0 now: a
            // road walk ordered off the roads, so he stands one tick on the
            // flag before his walk ends there.
            let flag = self.flag_of(spot);
            let mut walker = crate::movement::Walker::new(spot);
            walker.walk([flag]);
            walker.road_to = Some(flag);
            self.add_settler(crate::Settler {
                number,
                player,
                profession,
                list: crate::SettlerList::Constructors,
                walker,
                job: crate::SettlerJob::ToSite {
                    target,
                    builder: true,
                },
                timer: crate::settlers::OFF_ROADS,
                carrying: None,
            });
        }
        self.changed(&touched);
        // SHIP T20: only the expedition changes; the ship keeps its state (waiting)
        // and turns to returning in its next update.
        let v = &mut self.ships[i].vessel;
        v.expedition = false;
        v.target = None;
        v.options = [None; 6];
        Ok(())
    }
}
