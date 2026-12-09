//! What becomes of a carrier when its road is made, removed or split
//! (TRN-CARRY-1.4, 7.1, TRN-ROAD-4.2, 6.3).

use super::{idle_field, Carrier, CarrierTask, Entry};
use crate::grid::direction::BUILDING_DIRECTION;
use crate::grid::Point;
use crate::movement::Walker;
use crate::{PlayerId, Road, World};

impl World {
    /// A new carrier (or, with `donkey`, the road's donkey) standing on
    /// `at` with `task`, in the road's place for it.
    /// `number` is the settler's object number (SIM-START-4.2).
    pub(crate) fn place_carrier(
        &mut self,
        road: usize,
        donkey: bool,
        walker: Walker,
        task: CarrierTask,
        number: u32,
    ) -> usize {
        let index = self.carriers.len();
        self.carriers.push(Carrier {
            number,
            road,
            donkey,
            walker,
            ware: None,
            task,
            fresh: false,
            bound: None,
            kept_place: None,
            placeless: false,
            split_claim: None,
            anywhere: false,
        });
        let r = self.roads[road].as_mut().expect("live road");
        if donkey {
            r.donkey = Some(index);
        } else {
            r.carrier = Some(index);
        }
        index
    }

    /// Test worlds have no warehouse: a carrier on the road's idle field.
    #[cfg(test)]
    pub(crate) fn spawn_carrier(&mut self, road: usize) {
        let path = &self.roads[road].as_ref().expect("live road").path;
        let walker = Walker::new(idle_field(path));
        // Numbered by its place among the carriers, so tests can set the
        // phase of TRN-CARRY-2.1 directly.
        let number = self.carriers.len() as u32;
        self.place_carrier(road, false, walker, CarrierTask::Idle, number);
    }

    /// TRN-CARRY-7.1, 7.1a: the carrier (or donkey) of a removed road
    /// leaves its post: the same settler, with its number and the
    /// step it walks, goes on as a settler that notices the release in its
    /// own next update (`World::released_carrier`). Its ware and its claims
    /// stay until then (TRN-ROAD-6.3).
    pub(crate) fn retire_carrier(
        &mut self,
        carrier: usize,
        donkey: bool,
        player: PlayerId,
        road_path: &[Point],
    ) {
        // TRN-CARRY-4.4: unlinked from its road, the bars of both end flags are
        // reset.
        self.reset_end_bars(road_path);
        // TRN-CARRY-7.1a: still on its way to its road over other roads, its
        // walk ends on the next flag it reaches.
        let c = &self.carriers[carrier];
        let to_road = matches!(c.task, CarrierTask::Arrive { .. })
            && c.walker.next.is_some()
            && !road_path.contains(&c.walker.at);
        if to_road {
            let flags = &self.flags;
            let terrain = &self.terrain;
            let walker = &mut self.carriers[carrier].walker;
            walker.end_at_next(|f| flags[terrain.index(f)].is_some());
            walker.road_to = None;
        }
        let c = &mut self.carriers[carrier];
        // TRN-CARRY T74: one held on his road (no step under way) counts as
        // standing: he takes up nothing of his walk.
        if c.walker.held && c.walker.next.is_none() && !to_road {
            c.walker.path.clear();
            c.walker.held = false;
        }
        // TRN-ROAD-6.3: the exchange ware it was bound to stays bound over the
        // walk home.
        c.bound = match c.task {
            CarrierTask::Carry {
                entry: Entry::Exchange(other),
                ..
            } => Some(other),
            CarrierTask::Stop { exchange, .. } | CarrierTask::PutDown { exchange, .. } => exchange,
            _ => None,
        };
        c.task = CarrierTask::Retired;
        c.split_claim = None;
        let (number, walker) = (c.number, c.walker.clone());
        let profession = if donkey {
            self.roles.donkey
        } else {
            self.roles.helper
        };
        let Some(profession) = profession else {
            // No such profession in the rules: nobody goes home.
            self.let_go(carrier);
            self.release_claims_of(number);
            return;
        };
        let walking = walker.next.is_some();
        self.add_settler(crate::Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Carriers,
            walker,
            job: crate::SettlerJob::Released {
                carrier,
                step: crate::ReleasedStep::Unnoticed { walking, to_road },
            },
            timer: 0,
            carrying: None,
        });
    }

    /// TRN-ROAD-6.3: a released carrier lets go as its walk home starts:
    /// the ware in its hands is destroyed, a ware it had claimed at a flag to
    /// fetch is free again; the exchange ware it was bound to stays claimed by
    /// it while it walks home (TRN-ROAD T32), until it is taken in at a warehouse or
    /// dies ([`World::release_claims_of`]).
    pub(crate) fn let_go(&mut self, carrier: usize) {
        if let Some(ware) = self.carriers[carrier].ware {
            self.destroy_ware(ware);
        }
        self.carriers[carrier].ware = None;
        let bound = self.carriers[carrier].bound;
        for (i, w) in self.wares.iter_mut().enumerate() {
            if let Some(w) = w {
                if w.claimed_by == Some(carrier) && bound != Some(i) {
                    w.claimed_by = None;
                }
            }
        }
    }

    /// The bindings of the released carrier whose settler has the object number
    /// `number` end with it (taken in, dead, or no one to walk home): those
    /// wares are free (TRN-ROAD-6.3).
    pub(crate) fn release_claims_of(&mut self, number: u32) {
        let Some(carrier) = self
            .carriers
            .iter()
            .position(|c| c.number == number && c.task == CarrierTask::Retired)
        else {
            return;
        };
        for w in self.wares.iter_mut().flatten() {
            if w.claimed_by == Some(carrier) {
                w.claimed_by = None;
            }
        }
        self.road_lets_go(carrier);
    }

    /// TRN-FREE-6.3a (T76, T81): a road that kept the carrier who went home
    /// from it lets him go when his object goes. Left without a carrier and
    /// without a donkey, the ware networks of its two ends are renumbered,
    /// two numbers; its request for a new carrier comes after them, in its
    /// next pass (ECO-REQ-1.1).
    fn road_lets_go(&mut self, carrier: usize) {
        let road = self.carriers[carrier].road;
        let Some(r) = self.roads.get_mut(road).and_then(Option::as_mut) else {
            return;
        };
        if r.carrier != Some(carrier) {
            return;
        }
        r.carrier = None;
        if r.donkey.is_none() {
            let owner = r.owner;
            self.new_number();
            self.new_number();
            // TRN-CARRY-5.3a: the ware renumberings empty the store.
            self.route_store.empty_ware(owner);
        }
    }

    /// TRN-FREE-6.3 carrier (T56, T76): a carrier who cannot reach his road,
    /// with no ware claimed, goes home as a settler from where he stands. The
    /// road keeps him as its carrier (its end flags' bars too) until his
    /// object goes ([`World::release_claims_of`]). His failed road walk marks
    /// him: his next free walk crosses every field (TRN-FREE-2.8).
    pub(super) fn cut_off_carrier_goes_home(&mut self, carrier: usize) {
        let c = &mut self.carriers[carrier];
        c.bound = None;
        c.task = CarrierTask::Retired;
        c.anywhere = true;
        // What was left of his road walk goes with the idle step.
        c.walker.path.clear();
        c.walker.pauses.clear();
        c.walker.held = false;
        c.walker.road_to = None;
        c.walker.stop_at_flag = false;
        let (number, walker, road) = (c.number, c.walker.clone(), c.road);
        let player = self.roads[road].as_ref().expect("live road").owner;
        let Some(profession) = self.roles.helper else {
            self.let_go(carrier);
            self.release_claims_of(number);
            return;
        };
        self.add_settler(crate::Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Carriers,
            walker,
            // 6.4a with T = R, the tick he is sent: his first update as a
            // settler comes in R + 1, he stands in R .. R + 2.
            job: crate::SettlerJob::Released {
                carrier,
                step: crate::ReleasedStep::Standing,
            },
            timer: crate::settlers::RELEASED_STAND_TICKS + 1,
            carrying: None,
        });
    }

    /// The old road's carrier and donkey go to the half of the split road that
    /// holds the field each is attached by (TRN-ROAD-4.2).
    pub(crate) fn split_carriers(&mut self, old: usize, new: usize, split: Point, road: &Road) {
        // TRN-ROAD-4.2 for carriers: the old road's carrier (and donkey) is
        // attached by one field: the field it stands on, or the field its step
        // goes to. That field on the first half (the old road's first flag to
        // the split, the split included) or the field of the building at the
        // first flag: the first half; any other field, also off the old road
        // on its way to it: the second. A half left without a carrier requests
        // one (ECO-REQ-1.1). A carrier carrying a ware to an end of its half
        // goes on unchanged; any other walk or claim that no longer fits is cut
        // back to the new road; a carrier on its way to its road ends that walk
        // on the next flag it reaches (TRN-FREE-6.5 g).
        let old_path = &road.path;
        let places = [(road.carrier, false), (road.donkey, true)];
        let split_index = old_path
            .iter()
            .position(|&p| p == split)
            .expect("on the road");
        let first_half = &old_path[..=split_index];
        let first_building = self
            .terrain
            .neighbour(old_path[0], BUILDING_DIRECTION)
            .filter(|&b| self.building_at(b).is_some());
        for (place, donkey) in places {
            let Some(carrier) = place else { continue };
            if donkey {
                // TRN-ROAD-4.2: only the carrier goes to a half; the donkey is
                // released as on a removed road (TRN-ROAD-6.3) and walks home.
                self.retire_carrier(carrier, true, road.owner, old_path);
                continue;
            }
            // TRN-CARRY-4.4: a split unlinks the old road's carrier: the bars
            // of the old road's end flags are reset.
            self.reset_end_bars(old_path);
            let c = &self.carriers[carrier];
            // TRN-ROAD T37: a walk ordered earlier in this tick counts as a step
            // under way (the order starts its first step at progress 0):
            // attached by the field its first step goes to.
            let field = c
                .walker
                .next
                .or_else(|| c.walker.first_step().map(|(_, f)| f))
                .unwrap_or(c.walker.at);
            let mine = if first_half.contains(&field) || Some(field) == first_building {
                old
            } else {
                new
            };
            self.carriers[carrier].road = mine;
            // SIM-START-4.4 j: the carrier's half joins the donkey networks
            // of its two flags (4.3 b).
            if !donkey {
                self.renumber_carried(mine);
            }
            let r = self.roads[mine].as_mut().expect("live road");
            if donkey {
                r.donkey = Some(carrier);
            } else {
                r.carrier = Some(carrier);
            }
            self.fit_task_to_road(carrier, mine, split);
        }
    }

    /// TRN-ROAD-4.2: the new flag `split` lies ahead on the carrier's walk (his
    /// step goes to it, or it is still to be walked).
    fn split_ahead(&self, carrier: usize, split: Point) -> bool {
        let walker = &self.carriers[carrier].walker;
        walker.next == Some(split) || walker.path.contains(&split)
    }

    /// After a split: cut a carrier's walk or claim back to its road `road`.
    fn fit_task_to_road(&mut self, carrier: usize, road: usize, split: Point) {
        let path = self.roads[road].as_ref().expect("live road").path.clone();
        let ends = (path[0], *path.last().expect("road ends"));
        let is_end = |f: Point| f == ends.0 || f == ends.1;
        match self.carriers[carrier].task {
            // TRN-ROAD T33: on his way to the idle field with the new flag ahead, as
            // TRN-ROAD T31: his walk ends on the new flag, he stands there in the
            // arrival tick and walks to his half's idle field from the next.
            CarrierTask::Idle if self.split_ahead(carrier, split) => {
                self.carriers[carrier].walker.end_at_next(|f| f == split);
                self.carriers[carrier].task = CarrierTask::Arrive {
                    flag: idle_field(&path),
                    stand: true,
                };
            }
            CarrierTask::Idle => {
                let walker = &mut self.carriers[carrier].walker;
                let goal = walker.is_walking().then(|| walker.destination());
                if walker.next.is_some() && !path.contains(&walker.at) {
                    // Its step goes onto its half: it finishes that step.
                    walker.path.clear();
                    walker.pauses.clear();
                    walker.road_to = None;
                    walker.held = false;
                } else if let Some(goal) = goal.filter(|g| path.contains(g)) {
                    // TRN-ROAD T34: the new flag beyond the walk's goal: the walk is
                    // kept to the old idle field, where he stands in the
                    // arrival tick; his walk to the half's idle field is
                    // ordered in the next. Is that his half's idle field
                    // too, the walk just ends there.
                    if goal != idle_field(&path) {
                        self.carriers[carrier].task = CarrierTask::Arrive {
                            flag: goal,
                            stand: true,
                        };
                    }
                } else {
                    walker.walk([]);
                }
            }
            // TRN-FREE-6.5 g: on its way, the walk ends on the next flag it
            // reaches, without a new search there; it stands there in the
            // arrival tick and its walk on to the new road's idle field is
            // ordered in the next (as out of its warehouse, TRN-CARRY-1.4).
            CarrierTask::Arrive { stand, .. } => {
                let walking = self.carriers[carrier].walker.is_walking();
                if walking {
                    let flags = &self.flags;
                    let terrain = &self.terrain;
                    let walker = &mut self.carriers[carrier].walker;
                    walker.end_at_next(|f| flags[terrain.index(f)].is_some());
                    // TRN-FREE T62: tested again at every flag reached, also one
                    // set on the way after this cut.
                    walker.stop_at_flag = walker.is_walking();
                }
                self.carriers[carrier].task = CarrierTask::Arrive {
                    flag: idle_field(&path),
                    stand: stand || walking,
                };
            }
            CarrierTask::Fetch { flag, .. } if is_end(flag) => {
                // TRN-ROAD T27: with the new flag ahead on his walk, the walk ends
                // there (TRN-FREE-6.5 g); on from there in the Fetch step.
                // TRN-ROAD T30: with it behind, his walk to the ware is unchanged.
                if self.split_ahead(carrier, split) {
                    self.carriers[carrier].walker.end_at_next(|f| f == split);
                }
            }
            // TRN-ROAD T31: the ware on the other half and the new flag ahead: his
            // walk ends on the new flag and he keeps his claim until he
            // arrives; then he stands a tick and walks to his half's idle
            // field (the Arrive step releases the claim).
            CarrierTask::Fetch { .. } if self.split_ahead(carrier, split) => {
                self.carriers[carrier].walker.end_at_next(|f| f == split);
                self.carriers[carrier].task = CarrierTask::Arrive {
                    flag: idle_field(&path),
                    stand: true,
                };
            }
            CarrierTask::Fetch { ware, .. } => {
                // ECO-REQ-5.3e: its claim may be gone already.
                if let Some(w) = self.wares[ware].as_mut() {
                    if w.claimed_by == Some(carrier) {
                        w.claimed_by = None;
                    }
                }
                self.carriers[carrier].task = CarrierTask::Idle;
                self.carriers[carrier].walker.walk([]);
            }
            // TRN-ROAD-4.2: carrying to an end of its half with the new flag
            // behind, nothing changes: it finishes its step and walks on along
            // the same fields, its entry check going on where it was.
            CarrierTask::Carry { to, .. } if is_end(to) && !self.split_ahead(carrier, split) => {}
            CarrierTask::Carry { to, entry } => self.cut_carry_at_split(carrier, split, to, entry),
            CarrierTask::PickUp { .. }
            | CarrierTask::PutDown { .. }
            | CarrierTask::Deliver { .. }
            | CarrierTask::Inside { .. }
            | CarrierTask::Out { .. }
            | CarrierTask::Stop { .. }
            | CarrierTask::Retired => {}
        }
    }

    /// A carrier carrying when his road is split (TRN-ROAD T28, T29, T39): with the
    /// new flag ahead his walk is cut there; whether he must be cleared there
    /// anew depends on whether he was cleared at his old flag `to`.
    fn cut_carry_at_split(&mut self, carrier: usize, split: Point, to: Point, entry: Entry) {
        let ahead = self.split_ahead(carrier, split);
        if let Entry::Exchange(other) = entry {
            // TRN-ROAD T39b: with the new flag ahead the exchange ware stays
            // claimed until he arrives there.
            if ahead {
                self.carriers[carrier].split_claim = Some(other);
            } else if let Some(w) = self.wares[other].as_mut() {
                w.claimed_by = None;
            }
        }
        // TRN-ROAD T28, T29: with the new flag ahead, whichever half its flag
        // lies on, the walk is cut there, the step kept; he puts the
        // ware down there, its next flag unchanged. In his step onto
        // it he arrives with a place, without an entry check (TRN-ROAD T29).
        // TRN-ROAD T39: one already cleared at his old flag stays cleared
        // wherever the new flag lies ahead, his place counting at the
        // old flag until his put-down.
        let entry = if ahead && entry == Entry::Building {
            // TRN-ROAD T39a: one cleared into the building there stays cleared as
            // well; he had no place, and none counts for him until his
            // put-down.
            self.carriers[carrier].placeless = true;
            Entry::Reserved
        } else if ahead && entry == Entry::Reserved {
            self.carriers[carrier].kept_place = Some(to);
            let key = self.take_join();
            if let Some(ware) = self.carriers[carrier].ware {
                self.wares[ware].as_mut().expect("live ware").joined = key;
            }
            Entry::Reserved
        } else if self.carriers[carrier].walker.next == Some(split) {
            *self.flag_reserved.entry(split).or_default() += 1;
            let key = self.take_join();
            if let Some(ware) = self.carriers[carrier].ware {
                self.wares[ware].as_mut().expect("live ware").joined = key;
            }
            Entry::Reserved
        } else {
            Entry::Open { stop: false }
        };
        self.carriers[carrier].task = CarrierTask::Carry { to: split, entry };
        if ahead {
            self.carriers[carrier].walker.end_at_next(|f| f == split);
        } else {
            self.route_carrier(carrier, split);
        }
    }
}
