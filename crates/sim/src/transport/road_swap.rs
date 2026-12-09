//! Two carriers that block each other at a full flag swap their roads
//! (TRN-CARRY-3.6).

use super::{along, idle_field, CarrierTask, Entry};
use crate::grid::Point;
use crate::{PlayerId, Road, World};

impl World {
    /// TRN-CARRY-3.6: a carrier waiting before the full flag `full` swaps
    /// roads with the carrier of the road its ware takes next, if that one
    /// is (a) idle on its idle field or (b) waiting at `full` with a ware whose
    /// next flag after `full` is the far end of this carrier's road: the other
    /// carries towards `full` and each needs the other's road out of it. Wares
    /// are not exchanged; each goes on over its new road past the full flag.
    pub(super) fn road_swap(&mut self, carrier: usize, full: Point) {
        let c = &self.carriers[carrier];
        let (r1, donkey) = (c.road, c.donkey);
        let ware = c.ware.expect("a carried ware");
        let road = self.roads[r1].as_ref().expect("live road");
        let player = road.owner;
        let r1_path = road.path.clone();
        let water = road.water;
        let back_end = if r1_path[0] == full {
            *r1_path.last().expect("road ends")
        } else {
            r1_path[0]
        };
        // TRN-CARRY-5.4: the flag after `full`, from the ware's memory (none
        // without a destination).
        let Some(onward) = self.next_flag_after(ware, full) else {
            return;
        };
        // R2, the road its ware takes next.
        let Some(r2) = self.road_between(full, onward, water, r1) else {
            return;
        };
        let r2_road = self.roads[r2].as_ref().expect("live road");
        let r2_path = r2_road.path.clone();
        let place = if donkey {
            r2_road.donkey
        } else {
            r2_road.carrier
        };
        let Some(other) = place else { return };
        let idle = self.stands_idle(other, &r2_path);
        let r1_ends = (r1_path[0], *r1_path.last().expect("road ends"));
        // G, the flag the other waits at, and NF, its ware's next flag after it.
        let blocked_leg = self.blocked_leg(other, player, r1_ends);
        if !idle && blocked_leg.is_none() {
            return;
        }
        // TRN-CARRY-3.6a: nothing above asks whether `full` is on this carrier's
        // own road. A carrier carrying along a neighbouring road (3.5a) swaps at
        // a flag off it too; see the walks below.
        let on_own_road = r1_path.contains(&full);
        self.exchange_roads(player, donkey, (r1, carrier), (r2, other));
        // This one goes on with its ware past `full` along R2.
        // TRN-CARRY-3.6a: off its old road it starts its carry walk again from
        // where it stands, R2 now its own road (3.5a).
        let mut walk = vec![full];
        walk.extend(along(&r2_path, full, onward));
        if !on_own_road {
            walk = self
                .carry_walk_again(carrier, player, onward)
                .unwrap_or(walk);
        }
        self.carriers[carrier].walker.walk(walk);
        self.carriers[carrier].task = CarrierTask::Carry {
            to: onward,
            entry: Entry::Open { stop: false },
        };
        // TRN-CARRY-4.4: both carriers leave their roads: the bars of the end
        // flags of both roads are reset (`full` among them).
        self.reset_end_bars(&r1_path);
        self.reset_end_bars(&r2_path);
        let from = self.carriers[other].walker.at;
        if !on_own_road {
            // TRN-CARRY-3.6a: the other only has its road changed. (a) In its own
            // next update (timing as in 3.6) it finds itself off its new road and
            // starts the road walk to its idle field (TRN-FREE-6.1, the Idle step
            // of `update_carrier`). (b) It starts its carry walk again too, to its
            // ware's next flag after `full`.
            // Off this carrier's road, G is R2's far end and R1 begins
            // there: it carries on from G along R1 to NF.
            if let Some((_, nf)) = blocked_leg {
                let walk = self.carry_walk_again(other, player, nf);
                self.carriers[other].walker.walk(walk.unwrap_or_default());
                self.carriers[other].task = CarrierTask::Carry {
                    to: nf,
                    entry: Entry::Open { stop: false },
                };
            }
        } else if idle {
            // (a) to its new road's idle field, by way of `full`: one walk,
            // the step's excess carried over `full` (TRN-CARRY T44). Ordered now at
            // progress 0, it takes it up in its own next update (TRN-CARRY T54): this
            // tick's when it comes after this carrier in the list, else the
            // next tick's, so it advances a tick later.
            let idle1 = idle_field(&r1_path);
            let mut walk = along(&r2_path, from, full);
            walk.extend(along(&r1_path, full, idle1));
            let o = &mut self.carriers[other];
            o.walker.walk(walk);
            o.walker.road_to = Some(idle1);
            o.task = CarrierTask::Arrive {
                flag: idle1,
                stand: false,
            };
            o.fresh = true;
        } else if let Some((goal, nf)) = blocked_leg {
            // (b) on with its own ware from G along R1 to NF: past `full`
            // in the normal case (G = `full`, NF the far end).
            let walk = if goal == full {
                let mut walk = vec![full];
                walk.extend(along(&r1_path, full, back_end));
                Some(walk)
            } else {
                self.carry_walk_again(other, player, nf)
            };
            self.carriers[other].walker.walk(walk.unwrap_or_default());
            self.carriers[other].task = CarrierTask::Carry {
                to: nf,
                entry: Entry::Open { stop: false },
            };
        }
    }

    /// The lowest-numbered road between two flags other than `except`, of the same
    /// kind (land or waterway).
    fn road_between(&self, a: Point, b: Point, water: bool, except: usize) -> Option<usize> {
        (0..self.roads.len()).find(|&id| {
            id != except
                && self.roads[id].as_ref().is_some_and(|r| {
                    let ends = (r.path[0], *r.path.last().expect("road ends"));
                    r.water == water && (ends == (a, b) || ends == (b, a))
                })
        })
    }

    /// Whether the carrier stands without work on the idle field of its road
    /// `path` (TRN-CARRY-3.6 a).
    fn stands_idle(&self, carrier: usize, path: &[Point]) -> bool {
        let c = &self.carriers[carrier];
        c.ware.is_none()
            && c.task == CarrierTask::Idle
            && c.walker.next.is_none()
            && !c.walker.is_walking()
            && c.walker.at == idle_field(path)
            && self.flag_at(c.walker.at).is_none()
    }

    /// The flag a blocked carrier waits at and the next flag of its ware after it,
    /// if these two are the `ends` of a road (TRN-CARRY-3.6 b, 3.6a).
    ///
    /// It holds a ware with a destination and waits for room: its own entry check
    /// said no, and one whose entry is settled only stands between two steps. The
    /// next flag is searched now. Nothing else is compared.
    fn blocked_leg(
        &self,
        carrier: usize,
        player: PlayerId,
        ends: (Point, Point),
    ) -> Option<(Point, Point)> {
        let c = &self.carriers[carrier];
        let CarrierTask::Carry {
            to: goal,
            entry: Entry::Open { stop: true },
        } = c.task
        else {
            return None;
        };
        if c.walker.next.is_some() || !c.walker.is_walking() {
            return None;
        }
        let destination = self.wares[c.ware?].as_ref()?.destination?;
        let next = self.next_flag(player, goal, destination)?;
        ((goal, next) == ends || (next, goal) == ends).then_some((goal, next))
    }

    /// Two roads exchange their carriers (or donkeys): each pair is a road and who
    /// works on it until now.
    fn exchange_roads(
        &mut self,
        player: PlayerId,
        donkey: bool,
        (r1, carrier): (usize, usize),
        (r2, other): (usize, usize),
    ) {
        let set = |road: &mut Road, who: usize| {
            if donkey {
                road.donkey = Some(who);
            } else {
                road.carrier = Some(who);
            }
        };
        if donkey {
            set(self.roads[r1].as_mut().expect("live road"), other);
            set(self.roads[r2].as_mut().expect("live road"), carrier);
        } else {
            // SIM-START-4.3 (d) (SIM-START T15): R1, then R2 lose their
            // carriers (a road without a donkey has the ware network of both
            // ends renumbered, two numbers); then R2 gets the waiting carrier
            // and R1 the other, each with a number when its ends' ware ids
            // differ then (4.3 b).
            for r in [r1, r2] {
                let road = self.roads[r].as_mut().expect("live road");
                road.carrier = None;
                if road.donkey.is_none() {
                    self.new_number();
                    self.new_number();
                    // TRN-CARRY-5.3a: the ware renumberings empty the store.
                    self.route_store.empty_ware(player);
                }
            }
            self.renumber_carried(r2);
            set(self.roads[r2].as_mut().expect("live road"), carrier);
            self.renumber_carried(r1);
            set(self.roads[r1].as_mut().expect("live road"), other);
        }
        self.carriers[carrier].road = r2;
        self.carriers[other].road = r1;
    }
}
