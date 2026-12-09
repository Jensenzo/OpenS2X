//! Who asks for a settler and the queue that answers (ECO-REQ-1 to 3).

use super::{Request, Requester, Target, SEND_COOLDOWN};
use crate::grid::{self, Point};
use crate::transport::{CarrierTask, Search};
use crate::{PlayerId, Settler, SettlerJob, World};

/// Who a warehouse sends: the player, the warehouse and the new settler's
/// object number.
#[derive(Clone, Copy)]
struct Leaving {
    player: PlayerId,
    from: Point,
    number: u32,
}

/// Requests tried per tick over the one queue (ECO-REQ-2.2).
const REQUESTS_PER_TICK: usize = 4;

/// A spawning warehouse's stock of helpers is kept at this (ECO-PROF-3.2).
const HELPER_TARGET: u32 = 100;

impl World {
    /// The 101-tick check of a spawning warehouse (the headquarters, a depot, a
    /// harbour): below 100 helpers in its stock one is added, above 100 the
    /// stock is cut to 100 (ECO-PROF-3.1, 3.2).
    pub(super) fn spawn_helper(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let spawns = self.building_types[&building.building_type].spawn;
        let Some(helper) = self.roles.helper.filter(|_| spawns) else {
            return;
        };
        let Some(warehouse) = self.warehouses.get_mut(&at) else {
            return;
        };
        let have = warehouse.count(helper);
        if have != HELPER_TARGET {
            warehouse.set(
                helper,
                if have < HELPER_TARGET {
                    have + 1
                } else {
                    HELPER_TARGET
                },
            );
        }
    }

    /// ECO-REQ-1.4
    pub(super) fn request_worker(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        let Some(worker) = kind.worker else { return };
        if building.workers == kind.worker_limit {
            return;
        }
        let requester = Requester::Building(self.target_of(at).expect("a building"));
        self.request(building.owner, requester, worker);
    }

    /// File a request unless the requester has one open for `profession`.
    pub(crate) fn request(&mut self, player: PlayerId, requester: Requester, profession: u32) {
        let open = self
            .queue
            .iter()
            .any(|r| r.player == player && r.requester == requester && r.profession == profession);
        if !open {
            self.queue.push(Request {
                player,
                requester,
                profession,
                harbour: None,
            });
            // SIM-START-4.2: a request filed takes a number.
            self.new_number();
        }
    }

    /// SHIP-4.3: file a request even when the requester has one open for
    /// `profession` (one per missing settler).
    pub(crate) fn file_request(&mut self, player: PlayerId, requester: Requester, profession: u32) {
        self.queue.push(Request {
            player,
            requester,
            profession,
            harbour: None,
        });
        // SIM-START-4.2: a request filed takes a number.
        self.new_number();
    }

    /// The open requests of `requester` whose profession `job` accepts
    /// (SHIP-4.3).
    pub(crate) fn open_requests_of(
        &self,
        player: PlayerId,
        requester: Requester,
        job: impl Fn(u32) -> bool,
    ) -> u32 {
        self.queue
            .iter()
            .filter(|r| r.player == player && r.requester == requester && job(r.profession))
            .count() as u32
    }

    /// The first open request of `requester` for `profession` (in the order
    /// filed) is cancelled: it leaves the queue (and its harbour's need), the
    /// queue's turn staying on the request it was on (SHIP-5.2a).
    pub(crate) fn cancel_first_request(
        &mut self,
        player: PlayerId,
        requester: Requester,
        profession: u32,
    ) {
        let Some(index) = self.queue.iter().position(|r| {
            r.player == player && r.requester == requester && r.profession == profession
        }) else {
            return;
        };
        let request = self.queue.remove(index);
        if index < self.queue_cursor {
            self.queue_cursor -= 1;
        }
        self.detach_request(&request);
    }

    /// The open requests of a requester that is gone lose their link where they
    /// stand in the queue, which deletes them unserved on their turn
    /// (ECO-REQ-2.3a).
    pub(crate) fn unlink_requests(&mut self, player: PlayerId, requester: Requester) {
        let mut detached = Vec::new();
        for request in self
            .queue
            .iter_mut()
            .filter(|r| r.player == player && r.requester == requester)
        {
            request.requester = Requester::Unlinked;
            // SHIP-4.1: a request whose requester is gone leaves its
            // harbour's need at once.
            if let Some(h) = request.harbour.take() {
                detached.push((h, request.profession));
            }
        }
        for (h, profession) in detached {
            self.detach_need(h, profession);
        }
    }

    pub(crate) fn has_open_request(&self, player: PlayerId, requester: Requester) -> bool {
        self.queue
            .iter()
            .any(|r| r.player == player && r.requester == requester)
    }

    /// ECO-REQ-1.1: every road without a carrier, or busy without a donkey,
    /// files a request; and the road's traffic clock (TRN-CARRY-6).
    pub(crate) fn update_roads(&mut self) {
        self.remove_lost_flags();
        self.update_traffic();
        // ECO-REQ-1.1 "the roads' order": player by player, each player's
        // roads in the order they were made, by their object numbers (ECO-REQ T50: a
        // road in a place an older road left is not asked earlier).
        let mut order: Vec<(PlayerId, u32, usize)> = (0..self.roads.len())
            .filter_map(|id| {
                let road = self.roads[id].as_ref()?;
                Some((road.owner, road.number, id))
            })
            .collect();
        order.sort_by_key(|&(player, number, _)| (player, number));
        for (player, _, id) in order {
            let Some(road) = self.roads[id].as_ref() else {
                continue;
            };
            let requester = Requester::Road(id);
            if self.has_open_request(player, requester) {
                continue;
            }
            // ECO-REQ-1.1: a waterway asks for a boat carrier and never for a
            // donkey (TRN-CARRY-6.2).
            let profession = if road.water {
                road.carrier
                    .is_none()
                    .then_some(self.roles.boat_carrier)
                    .flatten()
            } else if road.carrier.is_none() {
                self.roles.helper
            } else if road.traffic.donkey_requested && road.donkey.is_none() {
                self.roles.donkey
            } else {
                None
            };
            if let Some(profession) = profession {
                self.request(player, requester, profession);
            }
        }
    }

    /// The one queue of all players (ECO-REQ T39), 4 tries a tick whatever players the
    /// requests belong to (ECO-REQ-2.2 to 2.5).
    pub(super) fn process_requests(&mut self) {
        let tries = self.queue.len().min(REQUESTS_PER_TICK);
        let mut last_failed: Option<Request> = None;
        for _ in 0..tries {
            if self.queue.is_empty() {
                break;
            }
            if self.queue_cursor >= self.queue.len() {
                self.queue_cursor = 0;
            }
            let index = self.queue_cursor;
            let request = self.queue[index];
            // 2.3
            if !self.request_wanted(&request) {
                self.queue.remove(index);
                self.detach_request(&request);
                continue;
            }
            // 2.5: the try before it, of any player.
            if last_failed.is_some_and(|failed| self.same_request_key(&failed, &request)) {
                self.queue_cursor += 1;
                continue;
            }
            // 2.4
            if self.serve(request.player, request, index) {
                let served = self.queue.remove(index);
                self.detach_request(&served);
                // ECO-REQ T36: a success does not clear the failed key.
                continue;
            }
            last_failed = Some(request);
            self.queue_cursor += 1;
            // 3.8
            if let Requester::Building(target) = request.requester {
                self.message(request.player, target.at, "Building without worker.");
            }
        }
    }

    /// ECO-REQ-2.5: whether `request` has the key of the request that failed
    /// before it in the tick: the same profession and its requester's flag in
    /// the same network, the land road network (the boat network for a boat
    /// carrier). ECO-REQ T47: a military building's soldier request too, by its
    /// building's flag; only a geologist's or scout's order is keyed by its own
    /// flag's network.
    pub(super) fn same_request_key(&self, failed: &Request, request: &Request) -> bool {
        if failed.profession != request.profession {
            return false;
        }
        match (failed.requester, request.requester) {
            (Requester::Unlinked, _) | (_, Requester::Unlinked) => false,
            (a, b) => {
                let kind = if Some(request.profession) == self.roles.boat_carrier {
                    crate::roads::Network::Boat
                } else {
                    crate::roads::Network::Carrier
                };
                self.same_network(
                    self.request_destination(a),
                    self.request_destination(b),
                    kind,
                )
            }
        }
    }

    /// ECO-REQ-2.3: whether the requester still exists and still needs the
    /// settler. A request whose need was met otherwise (a debug supply) is
    /// dropped as well.
    fn request_wanted(&self, request: &Request) -> bool {
        match request.requester {
            Requester::Road(id) => self
                .roads
                .get(id)
                .and_then(Option::as_ref)
                .is_some_and(|r| {
                    if Some(request.profession) == self.roles.helper {
                        r.carrier.is_none()
                    } else {
                        r.donkey.is_none()
                    }
                }),
            Requester::Site(target) => {
                self.target_building(target).is_some()
                    && self.sites.get(&target.at).is_some_and(|site| {
                        if Some(request.profession) == self.roles.leveller {
                            !site.levelled() && site.leveller.is_none() && !site.leveller_on_way
                        } else {
                            site.builder.is_none() && !site.builder_on_way
                        }
                    })
            }
            Requester::Building(target) => self.target_building(target).is_some_and(|b| {
                let limit = self.building_types[&b.building_type].worker_limit;
                !b.under_construction && b.workers < limit
            }),
            Requester::Military(_) => self.soldier_request_wanted(request),
            Requester::Harbour(target) => self.target_building(target).is_some(),
            // ECO-SPC-1.1: while the flag stands.
            Requester::Specialist { flag, .. } => self.flag_at(flag).is_some(),
            // 2.3a
            Requester::Unlinked => false,
        }
    }

    /// ECO-REQ-3.1: where the settler goes. For a road, its first flag.
    fn request_destination(&self, requester: Requester) -> Point {
        match requester {
            Requester::Road(id) => self.roads[id].as_ref().expect("live road").path[0],
            Requester::Site(target)
            | Requester::Building(target)
            | Requester::Military(target)
            | Requester::Harbour(target) => self.flag_of(target.at),
            Requester::Specialist { flag, .. } => flag,
            Requester::Unlinked => unreachable!("deleted on its turn (ECO-REQ-2.3a)"),
        }
    }

    /// SHIP-4.1 (Q-063): a settler request leaving the queue, or served
    /// over land, leaves its harbour's need.
    fn detach_request(&mut self, request: &Request) {
        if let Some(h) = request.harbour {
            self.detach_need(h, request.profession);
        }
    }

    /// SHIP-4.1 (Q-063): the settler request at `index` of the queue found
    /// no warehouse able to send the settler: it is attached as a ware
    /// order is ([`World::harbour_for`] from the requester's flag), if it is
    /// not attached yet. SHIP-4.1: "reachable over the roads" is the ware
    /// network (the roads with a carrier or donkey assigned) and its cost, for
    /// a settler request too.
    pub(crate) fn settler_harbour_step(&mut self, index: usize) {
        let request = self.queue[index];
        if request.harbour.is_some() || !self.has_harbour(request.player) {
            return;
        }
        let flag = self.request_destination(request.requester);
        let costs = self.route_costs_to(request.player, flag, Search::Ware);
        if let Some(h) = self.harbour_for(request.player, request.profession, &costs) {
            self.queue[index].harbour = Some(h);
            self.attach_need(h, request.profession);
        }
    }

    /// ECO-REQ-3: serve a request if a warehouse can; true if served. The
    /// request is the queue's entry `index`.
    pub(super) fn serve(&mut self, player: PlayerId, request: Request, index: usize) -> bool {
        // MIL-SOL-4.7: a warehouse never makes a soldier for a request.
        if let Requester::Military(target) = request.requester {
            return self.serve_soldier(player, target, Some(index));
        }
        let profession = request.profession;
        let destination = self.request_destination(request.requester);
        let warehouses = self.warehouses_of(player);
        let costs = self
            .goods
            .get(&profession)
            .map(|g| g.costs.clone())
            .unwrap_or_default();
        // TRN-CARRY-5.1: a boat carrier over every road and waterway.
        let boat = Some(profession) == self.roles.boat_carrier;
        // 3.2: A has one in stock.
        let stocked = warehouses
            .iter()
            .copied()
            .filter(|at| self.warehouses[at].count(profession) > 0)
            .collect();
        let a = self.nearest_warehouse(player, stocked, destination, boat);
        // 3.3: B can make one.
        let can_make = |world: &World, at: &Point| {
            !costs.is_empty()
                && costs
                    .iter()
                    .all(|&(good, n)| world.warehouses[at].count(good) >= n)
        };
        let makers = warehouses
            .into_iter()
            .filter(|at| can_make(self, at))
            .collect();
        let b = self.nearest_warehouse(player, makers, destination, boat);
        // 3.4: B only if strictly nearer by field distance, from the
        // warehouses' own fields (not their flags) to the destination.
        let chosen = match (a, b) {
            (Some((a, _)), Some((b, _))) if a != b => {
                let distance = |at: Point| grid::distance(at, destination);
                if distance(b) < distance(a) {
                    b
                } else {
                    a
                }
            }
            (Some((a, _)), _) => a,
            (None, Some((b, _))) => b,
            (None, None) => {
                self.settler_harbour_step(index);
                return false;
            }
        };
        // 3.5
        let warehouse = &self.warehouses[&chosen];
        let in_stock = warehouse.count(profession) > 0;
        let sendable = warehouse.cooldown == 0 && (in_stock || can_make(self, &chosen));
        // SHIP-4.1 (Q-063): a request that finds a warehouse over land is
        // detached before it is served.
        if let Some(h) = self.queue[index].harbour.take() {
            self.detach_need(h, profession);
        }
        if !sendable {
            return false;
        }
        // 3.6
        let warehouse = self.warehouses.get_mut(&chosen).expect("a warehouse");
        let mut taken = Vec::new();
        if !in_stock {
            for &(good, n) in &costs {
                for _ in 0..n {
                    if warehouse.take(good) {
                        taken.push(good);
                    }
                }
            }
            warehouse.add(profession, 1);
        }
        warehouse.take(profession);
        warehouse.cooldown = SEND_COOLDOWN;
        // ECO-REQ-3.3: the tool is used up in the new profession.
        for good in taken {
            self.used(good, 1);
        }
        self.send_settler(player, chosen, request, destination);
        true
    }

    /// The settler appears at the warehouse's door (its door field,
    /// ECO-WORK-3.8a), walks out to its flag and over the roads to its
    /// requester (TRN-CARRY-1.4), a road walk to the requester's flag
    /// (ECO-REQ-3.6, TRN-FREE-6.5).
    fn send_settler(&mut self, player: PlayerId, from: Point, request: Request, flag: Point) {
        // SIM-START-4.2: the settler sent is made now and takes its number.
        let number = self.new_number();
        let out = self.flag_of(from);
        let mut walk = vec![out];
        // TRN-CARRY-5.1: a boat carrier walks in the all-roads network (road
        // lengths over every road and waterway).
        let way = if Some(request.profession) == self.roles.boat_carrier {
            self.road_walk_all(player, out, flag)
        } else {
            self.road_walk(player, out, flag)
        };
        walk.extend(way.expect("a warehouse of the destination's network"));
        let leaving = Leaving {
            player,
            from,
            number,
        };
        match request.requester {
            Requester::Road(id) => self.send_carrier(id, leaving, out, walk, request),
            Requester::Site(target) => self.send_to_site(target, leaving, walk, flag, request),
            Requester::Military(_) => unreachable!("served by serve_soldier"),
            Requester::Unlinked => unreachable!("deleted on its turn (ECO-REQ-2.3a)"),
            Requester::Harbour(target) if Some(request.profession) == self.roles.builder => {
                // SHIP-5.2: the expedition's builder leaves as a builder going
                // to his site, out of the door to the serving warehouse's flag
                // only; there his walk to the harbour (no site) is refused and
                // he goes home, his home the harbour.
                let walker = self.walker_leaving(from, vec![out]);
                self.add_settler(Settler {
                    number,
                    player,
                    profession: request.profession,
                    list: crate::SettlerList::Constructors,
                    walker,
                    job: SettlerJob::ToSite {
                        target,
                        builder: true,
                    },
                    timer: 0,
                    carrying: None,
                });
            }
            Requester::Harbour(target) => self.send_to_harbour(target, leaving, out, request),
            Requester::Specialist { flag, .. } => {
                // ECO-SPC-2.1: over the roads to the flag.
                let mut walker = self.walker_leaving(from, walk);
                walker.road_to = Some(flag);
                self.add_settler(Settler {
                    number,
                    player,
                    profession: request.profession,
                    list: crate::SettlerList::Specialists,
                    walker,
                    job: SettlerJob::Specialist {
                        flag,
                        spots_left: crate::specialists::SPOTS_PER_ORDER,
                        step: crate::SpecialistStep::ToFlag,
                    },
                    timer: 0,
                    carrying: None,
                });
            }
            Requester::Building(target) => self.send_worker(target, leaving, walk, flag, request),
        }
    }

    /// A road's carrier or donkey, out to the warehouse's flag and on to the
    /// first of its road's flags it reaches (TRN-CARRY-1.3, 1.4).
    fn send_carrier(
        &mut self,
        id: usize,
        leaving: Leaving,
        out: Point,
        walk: Vec<Point>,
        request: Request,
    ) {
        let Leaving { from, number, .. } = leaving;
        // TRN-CARRY-1.3, 1.4: the first of its road's flags it
        // reaches, the road's last flag too.
        let path = &self.roads[id].as_ref().expect("live road").path;
        let ends = [path[0], path[path.len() - 1]];
        let arrival = walk
            .iter()
            .position(|f| ends.contains(f))
            .expect("the way ends at the road's first flag");
        let flag = walk[arrival];
        // ECO-WORK-3.8d, TRN-CARRY-1.4: out to the warehouse's flag,
        // where it stands one tick whether or not that flag is on its
        // road; its walk on is ordered there (`CarrierTask::Arrive`).
        let walker = self.walker_leaving(from, vec![out]);
        // A waterway's boat carrier takes the carrier's place.
        let donkey = Some(request.profession) != self.roles.helper
            && Some(request.profession) != self.roles.boat_carrier;
        // SIM-START-4.3 b: a road getting its carrier joins the
        // donkey networks of its two ends.
        if !donkey {
            self.renumber_carried(id);
        }
        let carrier = self.place_carrier(
            id,
            donkey,
            walker,
            CarrierTask::Arrive { flag, stand: true },
            number,
        );
        self.carriers[carrier].fresh = true;
    }

    /// A builder or leveller, over the roads to its site's flag.
    fn send_to_site(
        &mut self,
        target: Target,
        leaving: Leaving,
        walk: Vec<Point>,
        flag: Point,
        request: Request,
    ) {
        let Leaving {
            player,
            from,
            number,
        } = leaving;
        let builder = Some(request.profession) != self.roles.leveller;
        // The walk ends on the site's flag (ECO-WORK-3.8c; the
        // leveller's ECO-HQ-4.3a): the builder's approach starts
        // there after a standing tick.
        let mut walker = self.walker_leaving(from, walk);
        walker.road_to = Some(flag);
        let site = self.sites.get_mut(&target.at).expect("a site");
        if builder {
            site.builder_on_way = true;
        } else {
            site.leveller_on_way = true;
        }
        self.add_settler(Settler {
            number,
            player,
            profession: request.profession,
            list: if builder {
                crate::SettlerList::Constructors
            } else {
                crate::SettlerList::Levellers
            },
            walker,
            job: SettlerJob::ToSite { target, builder },
            timer: 0,
            carrying: None,
        });
    }

    /// A settler for a harbour's expedition other than its builder, sent
    /// home to the harbour from the warehouse's flag (MIL-SOL-4.7a).
    fn send_to_harbour(&mut self, target: Target, leaving: Leaving, out: Point, request: Request) {
        let Leaving {
            player,
            from,
            number,
        } = leaving;
        // MIL-SOL-4.7a: it leaves as a released settler (MIL-SOL-4.5):
        // out of the door to the warehouse's own flag only, where it is
        // sent home on arriving (T), its home the harbour
        // (`World::settler_job`, as SHIP-5.2's builder); it stands in T
        // .. T + 2 and walks to the harbour from T + 3. A soldier
        // stands in its creation tick first; a worker moves in it.
        let walker = self.walker_leaving(from, vec![out]);
        let soldier = self.soldier_rank(request.profession).is_some();
        self.add_settler(Settler {
            number,
            player,
            profession: request.profession,
            list: self.list_of(request.profession),
            walker,
            job: SettlerJob::ToSite {
                target,
                builder: false,
            },
            timer: if soldier {
                crate::military::SOLDIER_FIRST_STAND
            } else {
                0
            },
            carrying: None,
        });
    }

    /// A building's worker, over the roads to its flag and in at its door.
    fn send_worker(
        &mut self,
        target: Target,
        leaving: Leaving,
        mut walk: Vec<Point>,
        flag: Point,
        request: Request,
    ) {
        let Leaving {
            player,
            from,
            number,
        } = leaving;
        walk.push(target.at);
        // ECO-WORK-3.8 (T-door-4): a door field other than the
        // building's own is reached by a step of its own from the
        // building's field, from progress 0.
        let door = self.door_field(target.at);
        if door != target.at {
            walk.push(door);
        }
        let mut walker = self.walker_leaving(from, walk);
        walker.road_to = Some(flag);
        // ECO-WORK-3.8c (T-door-3): the road walk ends exactly on
        // the building's flag and the walk to its field starts there
        // at progress 0 in the arrival tick.
        walker.pauses.push(flag);
        if door != target.at {
            walker.pauses.push(target.at);
        }
        let index = self.terrain.index(target.at);
        self.buildings[index].as_mut().expect("a building").workers += 1;
        self.add_settler(Settler {
            number,
            player,
            profession: request.profession,
            list: crate::SettlerList::Workers,
            walker,
            job: SettlerJob::ToBuilding { target },
            timer: 0,
            carrying: None,
        });
    }
}
