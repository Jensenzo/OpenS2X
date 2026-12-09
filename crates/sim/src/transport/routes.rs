//! The route searches over the roads of a player: for wares (TRN-CARRY-5) and
//! for walks along the roads (TRN-FREE-6).

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::sync::{Arc, Mutex, PoisonError};

use super::{along, idle_field, Search, WareLocation};
use crate::grid::Point;
use crate::movement::slope_factor_percent;
use crate::{PlayerId, Road, World};

/// A player's flags with, for each road at them, the flag at its other end
/// and the road's id: the shape of the network the route searches walk
/// (TRN-CARRY-5.1, TRN-FREE-6.1). The cost of a road is read when a search
/// reaches it.
#[derive(Debug, Default, PartialEq, Eq)]
struct FlagRoads {
    /// The flags with a road, ascending: their indices order as their
    /// fields do.
    flags: Vec<Point>,
    /// For each flag of `flags`, its roads: the other end's index and the
    /// road's id.
    roads: Vec<Vec<(usize, usize)>>,
}

/// Each player's ware networks for [`World::next_still_valid_in`]: the
/// player's flag roads and, per flag, the first flag of its network. Made
/// when first asked.
#[derive(Default)]
pub(crate) struct WareReach(
    [Option<(Arc<FlagRoads>, Vec<u32>)>; crate::requests::PLAYERS as usize],
);

impl FlagRoads {
    pub(super) fn index(&self, flag: Point) -> Option<usize> {
        self.flags.binary_search(&flag).ok()
    }
}

/// Each player's [`FlagRoads`], made when a search first needs them and
/// dropped when a road is added, removed or split. Derived from the roads,
/// so no part of the game state: not in the state hash, written as nothing
/// in a snapshot, equal in every world, and a clone starts empty.
#[derive(Default)]
pub(crate) struct RouteTopology(Mutex<BTreeMap<PlayerId, Arc<FlagRoads>>>);

impl RouteTopology {
    /// The roads changed: every player's shape is made again when needed.
    pub(crate) fn clear(&mut self) {
        self.0
            .get_mut()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}

impl Clone for RouteTopology {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for RouteTopology {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for RouteTopology {}

/// How the cheapest route from the start reaches a flag: its cost (the
/// route itself is read out back from the end, TRN-CARRY-5.4).
#[derive(Debug, Clone, Copy)]
pub(super) struct RouteStep {
    pub(super) cost: u32,
}

/// [`World::route_costs_to`]: the cost from each flag to one flag.
pub(crate) struct CostsTo {
    to: Point,
    graph: Arc<FlagRoads>,
    /// By flag index of `graph`.
    cost: Vec<Option<u32>>,
}

impl CostsTo {
    /// The cost from the flag `from`; `None` when it is not connected.
    pub(crate) fn from(&self, from: Point) -> Option<u32> {
        if from == self.to {
            return Some(0);
        }
        self.cost.get(self.graph.index(from)?).copied().flatten()
    }
}

/// The flags a route search settled, with how it reached each.
pub(super) struct Routes {
    /// The start, when it has no road (then it is the only flag settled).
    alone: Option<(Point, RouteStep)>,
    graph: Arc<FlagRoads>,
    /// By flag index of `graph`.
    best: Vec<Option<RouteStep>>,
}

impl Routes {
    pub(super) fn get(&self, flag: Point) -> Option<RouteStep> {
        match self.alone {
            Some((at, step)) => (at == flag).then_some(step),
            None => self.best[self.graph.index(flag)?],
        }
    }

    /// The settled flags in field order.
    pub(super) fn iter(&self) -> impl Iterator<Item = (Point, RouteStep)> + '_ {
        let settled = self
            .graph
            .flags
            .iter()
            .zip(&self.best)
            .filter_map(|(&flag, step)| step.map(|step| (flag, step)));
        self.alone.into_iter().chain(settled)
    }
}

impl World {
    /// Road length, the sum over its steps of `1/f(B->A) + 1/f(A->B)` cut to a
    /// whole number (TRN-CARRY-5.2). The sum is kept in float32, step by step
    /// in the road's order, with f the float32 of 0.8, 0.6 and 0.4, so 1/0.6
    /// is not 5/3: three steps of height class 2 come to 7.9999995, cut to 7.
    pub fn road_length(&self, path: &[Point]) -> u32 {
        let factor = |percent: u32| percent as f32 / 100.0;
        let sum = path.windows(2).fold(0.0f32, |sum, pair| {
            let forth = factor(slope_factor_percent(&self.terrain, pair[0], pair[1]));
            let back = factor(slope_factor_percent(&self.terrain, pair[1], pair[0]));
            (1.0 / back + 1.0 / forth) + sum
        });
        sum as u32
    }

    /// TRN-CARRY-5.3: cost of using `road` towards its end `toward`. A place
    /// is free when it is assigned and its settler carries nothing, also
    /// while it is still on its way to the road.
    fn road_cost(&self, road: usize, toward: Point) -> u32 {
        self.road_cost_with(road, toward, true)
    }

    /// TRN-CARRY-5.3 (ECO-REQ T18): what road `road` costs a search of the
    /// kind `search` towards its flag `toward`: in the ware network 4L and
    /// 3L as 5.3 says (a list of route flags without the 3L), elsewhere its
    /// length L.
    fn search_cost(&self, search: Search, road: usize, toward: Point) -> u32 {
        match search {
            Search::OwnWalk(own) | Search::BoatWalk(own) if own == road => 1,
            Search::Walk | Search::OwnWalk(_) | Search::BoatWalk(_) | Search::Settler => {
                self.roads[road].as_ref().expect("live road").length
            }
            Search::WareList => self.road_cost_with(road, toward, false),
            Search::Ware => self.road_cost(road, toward),
        }
    }

    /// TRN-CARRY-5.3, with or without the 3L of a road whose places are not
    /// free (`busy`).
    fn road_cost_with(&self, road: usize, toward: Point, busy: bool) -> u32 {
        let r = self.roads[road].as_ref().expect("live road");
        if self.flag_load(toward) as u32 >= self.settings.flag_package_limit {
            return 4 * r.length;
        }
        let free = |place: Option<usize>| place.is_some_and(|c| self.carriers[c].ware.is_none());
        if !busy || free(r.carrier) || free(r.donkey) {
            r.length
        } else {
            3 * r.length
        }
    }

    /// The player's flags with the roads at them (all of the player's
    /// roads, waterways included), as kept in the route topology.
    fn flag_roads(&self, player: PlayerId) -> Arc<FlagRoads> {
        let mut cache = self
            .route_topology
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(roads) = cache.get(&player) {
            debug_assert!(
                **roads == self.make_flag_roads(player),
                "the route topology missed a change of the roads"
            );
            return Arc::clone(roads);
        }
        let roads = Arc::new(self.make_flag_roads(player));
        cache.insert(player, Arc::clone(&roads));
        roads
    }

    fn make_flag_roads(&self, player: PlayerId) -> FlagRoads {
        let mut edges: BTreeMap<Point, Vec<(Point, usize)>> = BTreeMap::new();
        for (id, road) in self.roads.iter().enumerate() {
            let Some(road) = road.as_ref().filter(|r| r.owner == player) else {
                continue;
            };
            let (a, b) = (road.path[0], *road.path.last().expect("road ends"));
            edges.entry(a).or_default().push((b, id));
            edges.entry(b).or_default().push((a, id));
        }
        let flags: Vec<Point> = edges.keys().copied().collect();
        let index = |flag: Point| flags.binary_search(&flag).expect("a flag with a road");
        let roads = edges
            .values()
            .map(|at| at.iter().map(|&(other, id)| (index(other), id)).collect())
            .collect();
        FlagRoads { flags, roads }
    }

    /// Dijkstra over the player's flag network from `from`, stopping once
    /// `to` is settled; a road costs the ware cost of TRN-CARRY-5.3 towards
    /// the end it leads to, or for a walk its length, and a walk leaves
    /// waterways out (TRN-FREE-6.1: settlers walk land roads only; wares go
    /// over both). A ware's search uses only the roads with a carrier or donkey
    /// assigned (TRN-CARRY-5.1a). Equal costs are decided by field order, then
    /// by the first flag. The costs are read from the world as it is during the
    /// search, which changes nothing.
    pub(super) fn cheapest(
        &self,
        player: PlayerId,
        search: Search,
        from: Point,
        to: Option<Point>,
    ) -> Routes {
        let graph = self.flag_roads(player);
        let start = RouteStep { cost: 0 };
        let Some(origin) = graph.index(from) else {
            return Routes {
                alone: Some((from, start)),
                graph,
                best: Vec::new(),
            };
        };
        let target = to.and_then(|to| graph.index(to));
        let mut best: Vec<Option<RouteStep>> = vec![None; graph.flags.len()];
        // Flag indices order as their fields, so the queue's ties fall as
        // they would on the fields.
        // The entries in u32 (indices and road ids fit, the start's road
        // u32::MAX as usize::MAX was: above every id), half the bytes the
        // heap moves; the order is the same.
        let mut queue = BinaryHeap::new();
        queue.push(Reverse((0u32, origin as u32, origin as u32, u32::MAX)));
        // The first flag after the start and the road's id last: ties as
        // before.
        while let Some(Reverse((cost, at, first, _road))) = queue.pop() {
            let (at, first) = (at as usize, first as usize);
            if best[at].is_some() {
                continue;
            }
            best[at] = Some(RouteStep { cost });
            if Some(at) == target {
                break;
            }
            for &(next, id) in &graph.roads[at] {
                if best[next].is_some() {
                    continue;
                }
                let r = self.roads[id].as_ref().expect("live road");
                if !search.uses(r) {
                    continue;
                }
                let step = self.search_cost(search, id, graph.flags[next]);
                let first = if at == origin { next } else { first };
                queue.push(Reverse((cost + step, next as u32, first as u32, id as u32)));
            }
        }
        Routes {
            alone: None,
            graph,
            best,
        }
    }

    /// TRN-CARRY-5.1, 5.4: the first flag after `from` on the cheapest route
    /// through the player's road network to `destination`. `None` at the
    /// destination or when there is no route (TRN-CARRY-5.5). Equal costs are
    /// decided by field order.
    pub fn next_flag(&self, player: PlayerId, from: Point, destination: Point) -> Option<Point> {
        if from == destination {
            return None;
        }
        // TRN-CARRY T30: the route read out back from the destination; the next flag
        // is the last one reached before the ware's own.
        let steps = self.cheapest(player, Search::Ware, from, Some(destination));
        let legs = self.route_read_out(&steps, Search::Ware, from, destination)?;
        legs.first().map(|&(_, next, _)| next)
    }

    /// TRN-FREE-6.1, TRN-CARRY-5.4: the route from `from` to `to` of the search
    /// `steps` (of the kind `search`; only its costs count), read out back from
    /// `to`: at each flag the first of its roads in the order they were
    /// attached to it whose other flag lies on a cheapest route (its cost plus
    /// the road's cost towards this flag is this flag's). A new road is
    /// appended to its flags' lists, a split road's halves too: the roads'
    /// creation order, their numbers. The legs (flag, next flag, road) from
    /// `from` on; `None` without a route.
    fn route_read_out(
        &self,
        steps: &Routes,
        search: Search,
        from: Point,
        to: Point,
    ) -> Option<Vec<(Point, Point, usize)>> {
        let cost = |at: Point| steps.get(at).map(|s| s.cost);
        cost(to)?;
        let graph = &steps.graph;
        let mut legs = Vec::new();
        let mut at = to;
        while at != from {
            let here = cost(at)?;
            let mut roads = graph.roads[graph.index(at)?].clone();
            roads.sort_by_key(|&(_, id)| self.roads[id].as_ref().expect("live road").number);
            let (previous, id) = roads
                .into_iter()
                .map(|(other, id)| (graph.flags[other], id))
                .find(|&(other, id)| {
                    let r = self.roads[id].as_ref().expect("live road");
                    search.uses(r)
                        && cost(other).is_some_and(|c| c + self.search_cost(search, id, at) == here)
                })?;
            legs.push((previous, at, id));
            at = previous;
        }
        legs.reverse();
        Some(legs)
    }

    /// The flags of `player` in one ware network with the flag `flag` (over the
    /// roads with a carrier or donkey assigned), `flag` included
    /// (TRN-CARRY-5.1a).
    pub fn ware_network_of(&self, player: PlayerId, flag: Point) -> BTreeSet<Point> {
        let mut seen = BTreeSet::from([flag]);
        let mut open = vec![flag];
        let ware_roads: Vec<&Road> = self
            .roads
            .iter()
            .flatten()
            .filter(|r| r.owner == player && Search::Ware.uses(r))
            .collect();
        while let Some(at) = open.pop() {
            for r in &ware_roads {
                let (a, b) = (r.path[0], *r.path.last().expect("road ends"));
                let other = if a == at {
                    b
                } else if b == at {
                    a
                } else {
                    continue;
                };
                if seen.insert(other) {
                    open.push(other);
                }
            }
        }
        seen
    }

    /// ECO-REQ-3.2: the cost of the cheapest route from the flag `from` to
    /// the flag `to` as ware routing counts it; `None` if they are not
    /// connected.
    pub fn route_cost(&self, player: PlayerId, from: Point, to: Point) -> Option<u32> {
        if from == to {
            return Some(0);
        }
        self.cheapest(player, Search::Ware, from, Some(to))
            .get(to)
            .map(|step| step.cost)
    }

    /// ECO-REQ-3.2: the costs of the cheapest routes as ware routing counts
    /// them from every flag connected to the flag `to`, found by one search
    /// back from `to`, a road costing what it costs on the way forward
    /// (towards its end nearer `to`). The cheapest cost does not depend on
    /// which of the cheapest routes has it, so each equals
    /// [`World::route_cost`] from that flag.
    pub(crate) fn route_costs_to(&self, player: PlayerId, to: Point, search: Search) -> CostsTo {
        let graph = self.flag_roads(player);
        let Some(target) = graph.index(to) else {
            return CostsTo {
                to,
                graph,
                cost: Vec::new(),
            };
        };
        let mut cost: Vec<Option<u32>> = vec![None; graph.flags.len()];
        let mut queue = BinaryHeap::new();
        queue.push(Reverse((0u32, target)));
        while let Some(Reverse((c, at))) = queue.pop() {
            if cost[at].is_some() {
                continue;
            }
            cost[at] = Some(c);
            for &(previous, id) in &graph.roads[at] {
                let r = self.roads[id].as_ref().expect("live road");
                if cost[previous].is_none() && search.uses(r) {
                    let step = self.search_cost(search, id, graph.flags[at]);
                    queue.push(Reverse((c + step, previous)));
                }
            }
        }
        CostsTo { to, graph, cost }
    }

    /// AI-CON-8.3 c: the flags of the cheapest route from the flag `from`
    /// to the flag `to` over the ware networks (TRN-CARRY-5.1a), both
    /// included, a road costing 4L towards a full flag and L otherwise (the
    /// 3L of a busy road is not counted, TRN-CARRY-5.3); `None` if they are
    /// not in one ware network. Of equally cheap routes the one read out
    /// back from `to` by each flag's road order, as a ware's next flag
    /// (AI-CON-8.3 c, TRN-CARRY-5.4), made afresh at every call.
    pub fn ware_route_flags(&self, player: PlayerId, from: Point, to: Point) -> Option<Vec<Point>> {
        let routes = self.cheapest(player, Search::WareList, from, Some(to));
        let legs = self.route_read_out(&routes, Search::WareList, from, to)?;
        let mut flags = vec![from];
        flags.extend(legs.iter().map(|&(_, at, _)| at));
        Some(flags)
    }

    /// Route costs from the flag `from` to every flag it is connected to.
    pub(crate) fn route_costs_from(&self, player: PlayerId, from: Point) -> BTreeMap<Point, u32> {
        self.cheapest(player, Search::Ware, from, None)
            .iter()
            .map(|(flag, step)| (flag, step.cost))
            .collect()
    }

    /// The fields a settler walks over the roads from the flag `from` to the
    /// flag `to`, `to` included and `from` not. TRN-FREE-6.1: the cheapest
    /// route over the flag network without the penalties for full flags and
    /// busy roads, so by road length (TRN-CARRY-5.2).
    pub(crate) fn road_walk(&self, player: PlayerId, from: Point, to: Point) -> Option<Vec<Point>> {
        self.road_walk_by(player, Search::Walk, from, to)
    }

    /// A boat carrier's walk, in the all-roads network: road lengths over every
    /// road and waterway (TRN-CARRY-5.1).
    pub(crate) fn road_walk_all(
        &self,
        player: PlayerId,
        from: Point,
        to: Point,
    ) -> Option<Vec<Point>> {
        self.road_walk_by(player, Search::Settler, from, to)
    }

    /// [`World::road_walk`] by the search `search` (a walk's: `Walk`, or
    /// `OwnWalk` with the walker's road at 1).
    pub(super) fn road_walk_by(
        &self,
        player: PlayerId,
        search: Search,
        from: Point,
        to: Point,
    ) -> Option<Vec<Point>> {
        if from == to {
            return Some(Vec::new());
        }
        let steps = self.cheapest(player, search, from, Some(to));
        // TRN-FREE T31: only the costs count; the route is read out back from `to`.
        let legs = self.route_read_out(&steps, search, from, to)?;
        Some(self.leg_fields(&legs))
    }

    /// TRN-FREE-6.1: a road walk from `field`, an inner field of the road
    /// `path`, to the flag `to`. The search starts at the road's first flag A:
    /// if the route's next flag is the road's other flag B, he walks there
    /// along the road directly, else along the road to A and on from there.
    /// Which end is nearer does not count.
    pub(crate) fn road_walk_from_road_field(
        &self,
        player: PlayerId,
        field: Point,
        path: &[Point],
        to: Point,
    ) -> Option<Vec<Point>> {
        self.road_walk_from_road_field_by(player, Search::Walk, field, path, to)
    }

    /// [`World::road_walk_from_road_field`] by the search `search`.
    pub(super) fn road_walk_from_road_field_by(
        &self,
        player: PlayerId,
        search: Search,
        field: Point,
        path: &[Point],
        to: Point,
    ) -> Option<Vec<Point>> {
        let (first, other) = (path[0], *path.last()?);
        let legs = if first == to {
            Vec::new()
        } else {
            let steps = self.cheapest(player, search, first, Some(to));
            self.route_read_out(&steps, search, first, to)?
        };
        let mut walk;
        if legs.first().is_some_and(|&(_, next, _)| next == other) {
            walk = along(path, field, other);
            walk.extend(self.leg_fields(&legs[1..]));
        } else {
            walk = along(path, field, first);
            walk.extend(self.leg_fields(&legs));
        }
        Some(walk)
    }

    /// The fields of the legs (flag, next flag, road) of a route, each next
    /// flag included and the first flag not.
    fn leg_fields(&self, legs: &[(Point, Point, usize)]) -> Vec<Point> {
        let mut fields = Vec::new();
        for &(a, b, id) in legs {
            let path = &self.roads[id].as_ref().expect("live road").path;
            fields.extend(along(path, a, b));
        }
        fields
    }

    /// Walk a carrier along its road to `to` from the field it last reached;
    /// a step in progress is dropped (TRN-CARRY-2.2, TRN-FREE-4.3).
    /// TRN-CARRY-1.4, ECO-WORK-3.8d: the fields from `at` over the player's
    /// roads to the carrier's road, through the end with the shorter walk, and
    /// along its road to its idle field (TRN-CARRY-1.3).
    pub(super) fn walk_to_idle_field(&self, carrier: usize, at: Point) -> Option<Vec<Point>> {
        let own = self.carriers[carrier].road;
        let road = self.roads[own].as_ref()?;
        let idle = idle_field(&road.path);
        if self.flag_at(at).is_some() {
            return self.road_walk_onto(road.owner, own, at, &road.path, idle);
        }
        // TRN-FREE-6.1: on a field of his own road he walks along it to the
        // idle field directly, without the search and without a flag.
        if road.path.contains(&at) {
            return Some(along(&road.path, at, idle));
        }
        // TRN-FREE-6.1, TRN-CARRY-3.6a: from a field of another road (a swap
        // has just given him this road): the search starts at that road's first
        // flag; if its next flag is the road's other flag he goes there along
        // the road directly, else to the first flag and on.
        if let Some(on) = self.road_at(at) {
            let (first, other) = (on.path[0], *on.path.last()?);
            let goal = road.path[0];
            let search = self.own_walk(own);
            let next = (first != goal)
                .then(|| {
                    let steps = self.cheapest(road.owner, search, first, Some(goal));
                    self.route_read_out(&steps, search, first, goal)
                })
                .flatten()
                .and_then(|legs| legs.first().map(|&(_, next, _)| next));
            let by = if next == Some(other) { other } else { first };
            let mut walk = along(&on.path, at, by);
            walk.extend(self.road_walk_onto(road.owner, own, by, &road.path, idle)?);
            return Some(walk);
        }
        // Off the flags (a building's field): the end with the shorter walk
        // (not measured).
        let ends = [road.path[0], *road.path.last()?];
        ends.into_iter()
            .filter_map(|end| {
                let mut walk = self.road_walk_from(road.owner, at, end)?;
                walk.extend(along(&road.path, end, idle));
                Some(walk)
            })
            .min_by_key(Vec::len)
    }

    /// TRN-FREE-6.5 a, b, g: a road walk from the flag `at` to the field
    /// `to`, fixed when the walk was ordered: a flag, or a field of a road,
    /// reached over one of that road's ends. `own`: the road the walker is
    /// assigned to.
    pub(super) fn road_walk_to_field(
        &self,
        player: PlayerId,
        own: usize,
        at: Point,
        to: Point,
    ) -> Option<Vec<Point>> {
        if self.flag_at(to).is_some() {
            if matches!(self.own_walk(own), Search::BoatWalk(_)) {
                return self.road_walk_all(player, at, to);
            }
            return self.road_walk(player, at, to);
        }
        let path = &self.road_at(to)?.path;
        self.road_walk_onto(player, own, at, path, to)
    }

    /// The walk search of the carrier of road `own`: `OwnWalk`, or for a
    /// waterway's boat carrier `BoatWalk` (TRN-CARRY-5.1).
    pub(super) fn own_walk(&self, own: usize) -> Search {
        if self
            .roads
            .get(own)
            .and_then(Option::as_ref)
            .is_some_and(|r| r.water)
        {
            Search::BoatWalk(own)
        } else {
            Search::OwnWalk(own)
        }
    }

    /// TRN-FREE-6.1: a road walk from the flag `at` to the field `to` of the
    /// road `path`. Its goal is the road's first flag A, by the walk search
    /// with the walker's road `own` at cost 1; if that route comes into A from
    /// the road's other flag B, the walk ends at B. From there it walks along
    /// the road to `to`.
    fn road_walk_onto(
        &self,
        player: PlayerId,
        own: usize,
        at: Point,
        path: &[Point],
        to: Point,
    ) -> Option<Vec<Point>> {
        let (first, other) = (path[0], *path.last()?);
        let search = self.own_walk(own);
        let mut legs = if at == first {
            Vec::new()
        } else {
            let steps = self.cheapest(player, search, at, Some(first));
            // TRN-FREE T41: on equal costs the road into A attached there first.
            self.route_read_out(&steps, search, at, first)?
        };
        // TRN-FREE T42: into A from B, the walk ends at B.
        if legs
            .last()
            .is_some_and(|&(previous, _, _)| previous == other)
        {
            legs.pop();
        }
        let end = legs.last().map_or(at, |&(_, next, _)| next);
        let mut walk = self.leg_fields(&legs);
        walk.extend(along(path, end, to));
        Some(walk)
    }

    /// ECO-DIST-1.6: whether the next flag a ware lying at a flag keeps is
    /// still valid: it exists, is in the ware network of the destination's flag
    /// (TRN-CARRY-5.1a; not of the ware's own flag), a road joins the ware's
    /// flag and the next flag, and the destination still accepts the good
    /// (ECO-DIST-1.2).
    #[cfg(test)]
    pub(crate) fn next_still_valid(&self, ware: usize) -> bool {
        self.next_still_valid_in(ware, &mut WareReach::default())
    }

    /// [`World::next_still_valid`] with the ware networks of `reach`, which
    /// stay right while no road and no road's carrier or donkey changes
    /// (ECO-DIST-1.6's pass changes only its wares' routes).
    pub(crate) fn next_still_valid_in(&self, ware: usize, reach: &mut WareReach) -> bool {
        let Some(w) = self.wares[ware].as_ref() else {
            return false;
        };
        let (WareLocation::Flag(at), Some(next)) = (w.location, w.next) else {
            return false;
        };
        let Some(player) = self.flag_at(at) else {
            return false;
        };
        let joined = self.roads.iter().flatten().any(|r| {
            let ends = (r.path[0], r.path[r.path.len() - 1]);
            ends == (at, next) || ends == (next, at)
        });
        let destination = w.destination.unwrap_or(next);
        self.flag_at(next).is_some()
            && joined
            && self.ware_reachable(player, next, destination, reach)
            && self.ware_accepted(w)
    }

    /// Whether [`World::route_cost`] from `from` to `to` is some: the two
    /// flags in one ware network (TRN-CARRY-5.1a), whatever the costs are.
    pub(crate) fn ware_reachable(
        &self,
        player: PlayerId,
        from: Point,
        to: Point,
        reach: &mut WareReach,
    ) -> bool {
        if from == to {
            return true;
        }
        let (graph, part) = reach.0[player.0 as usize].get_or_insert_with(|| {
            let graph = self.flag_roads(player);
            let mut part = vec![u32::MAX; graph.flags.len()];
            let mut open = Vec::new();
            for start in 0..graph.flags.len() {
                if part[start] != u32::MAX {
                    continue;
                }
                part[start] = start as u32;
                open.push(start);
                while let Some(at) = open.pop() {
                    for &(next, id) in &graph.roads[at] {
                        let r = self.roads[id].as_ref().expect("live road");
                        if part[next] == u32::MAX && Search::Ware.uses(r) {
                            part[next] = start as u32;
                            open.push(next);
                        }
                    }
                }
            }
            (graph, part)
        });
        match (graph.index(from), graph.index(to)) {
            (Some(a), Some(b)) => part[a] == part[b],
            _ => false,
        }
    }

    /// SIM-START-4.3 b, c: each player's ware renumberings so far.
    pub fn ware_renumberings(&self) -> BTreeMap<PlayerId, u32> {
        self.route_store.renumberings.clone()
    }

    /// [`RouteStore::ware_cost`] on the world's own store (TRN-CARRY-5.3a).
    pub(crate) fn stored_ware_cost(
        &mut self,
        player: PlayerId,
        from: Point,
        to: Point,
    ) -> Option<u32> {
        let mut store = std::mem::take(&mut self.route_store);
        let cost = store.ware_cost(self, player, from, to);
        self.route_store = store;
        cost
    }

    /// [`RouteStore::walk_cost`] on the world's own store (TRN-CARRY-5.3a).
    pub(crate) fn stored_walk_cost(
        &mut self,
        player: PlayerId,
        boat: bool,
        from: Point,
        to: Point,
    ) -> Option<u32> {
        let mut store = std::mem::take(&mut self.route_store);
        let cost = store.walk_cost(self, player, boat, from, to);
        self.route_store = store;
        cost
    }
}
