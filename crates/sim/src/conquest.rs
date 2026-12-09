//! Conquest and the catapult (`specs/MIL-conquest.md`).

use crate::grid::{self, Point};
use crate::map::state;
use crate::movement;
use crate::{
    construction, BuildingSize, GoodKind, PlayerId, Settler, SettlerJob, Target, Tick, World,
};
use std::collections::BTreeMap;

/// ECO-time-units: `rm_setBurningTime`, ticks a ruin burns.
const BURNING_TICKS: u64 = 333;
/// The timer of a settler on a door field whose way out is ordered in his
/// first update (a stock's donkey, MIL-CON-4.3; a settler taken out,
/// ECO-DIST-1.7a): 1 left in that update.
pub(crate) const STOCK_DONKEY: u32 = 2;
/// The catapult faces direction 1 at rest (MIL-CON-5.4).
const REST_FACING: u8 = 1;
/// The search step fires on the update where its counter exceeds this
/// (MIL-CON-5.2).
const SEARCH_AFTER: u32 = 300;

/// A ruin left by a destroyed building (MIL-CON-4.1). What it holds is Q-062.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ruin {
    pub at: Point,
    pub owner: PlayerId,
    /// The tick it has burnt out.
    pub burns_until: Tick,
    /// The size of the building it was, whose field and footprint it marks
    /// while it burns (MIL-CON-4.1a).
    pub size: BuildingSize,
    /// GFX-OBJ-8.7 (5): the type of the building it was, whose remains
    /// (`bp_setRemains`) name its model and whose ground decal it lies on.
    /// `None` for a ruin of a game saved before format 72.
    pub building_type: Option<u32>,
}

/// Where a catapult's operator is in its cycle (MIL-CON-5.2, 5.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatapultPhase {
    /// Waiting for a stone.
    Idle,
    /// The search step: `counter` updates so far.
    Searching { counter: u32 },
    /// Turning towards the landing field; `left` updates to go.
    Turning {
        aim: Point,
        landing: Point,
        left: u32,
    },
    /// The stone flies.
    Flying {
        aim: Point,
        landing: Point,
        left: u32,
    },
    /// Turning back to the rest direction.
    TurningBack { left: u32 },
}

/// The state of one catapult.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Catapult {
    /// Tells it from a later building on the same field.
    pub serial: u32,
    pub facing: u8,
    pub phase: CatapultPhase,
}

/// The number of turn steps from `current` to `n`, "as the original computes
/// it" (MIL-CON-5.4 2).
pub fn turn_steps(current: u8, n: u8) -> u32 {
    if n > 3 {
        u32::from(6 - n)
    } else {
        (i32::from(n) - i32::from(current)).rem_euclid(6) as u32
    }
}

/// MIL-CON-5.4 (1), 5.6: whether a draw (below `radius / 2 + 1 + radius`)
/// makes a shot at distance `d` miss: it is below `radius / 2 + d`. So
/// `13 - d` of 19 draws hit with radius 12.
pub fn catapult_misses(radius: u32, d: u32, draw: u32) -> bool {
    draw < radius / 2 + d
}

impl World {
    /// The catapult state of the building on `at`.
    pub fn catapult_at(&self, at: Point) -> Option<&Catapult> {
        self.catapults.get(&at)
    }

    /// The ruins that burn.
    pub fn ruins(&self) -> &[Ruin] {
        &self.ruins
    }

    /// Soldiers `player` has killed with catapults (MIL-CON-5.5).
    pub fn catapult_kills(&self, player: PlayerId) -> u32 {
        self.kills.get(&player).copied().unwrap_or(0)
    }

    // ---- Taking a building ----

    /// Whether an attacker of `player` can take the building `target` now
    /// (MIL-CON-1.1).
    pub(crate) fn can_take(&self, target: Target, player: PlayerId) -> bool {
        let Some(building) = self.target_building(target) else {
            return false;
        };
        if !self.are_enemies(building.owner, player) {
            return true;
        }
        let Some(m) = self.military.get(&target.at) else {
            return false;
        };
        // Only soldiers still on their way in do not count; a present one
        // is an opponent (MIL-ATK-5.1) as well, and so is a taker walking in.
        let only_coming = m.soldiers.iter().all(|&id| {
            self.settlers
                .get(id)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| {
                    matches!(
                        s.job,
                        SettlerJob::ToMilitary {
                            returning: false,
                            ..
                        }
                    )
                })
        });
        // Condition 2 (MIL-CON T20): no opponent available, so no interceptor waiting
        // outside for the target (MIL-ATK-5.1).
        only_coming && self.waiting_interceptor(target).is_none()
    }

    /// The attacker (settler `number`, record `record`) stands at the door of a
    /// building it can take (MIL-CON-2).
    pub(crate) fn take_building(
        &mut self,
        settler: &mut Settler,
        number: usize,
        record: usize,
        home: Target,
        health: u32,
    ) {
        let target = self.attackers[record].target;
        let Some(old) = self.target_building(target).copied() else {
            self.attacker_goes_home(settler, number, home, health);
            return;
        };
        let at = target.at;
        if !self.are_enemies(old.owner, settler.player) {
            // Already taken: it just enters (MIL-CON-1.1, 3.1).
            self.join_taken(settler, number, record, home, health);
            return;
        }
        // 2.1: a headquarters is destroyed, nothing is taken over.
        if self.building_types[&old.building_type].warehouse {
            self.remove_captured(at);
            self.message(settler.player, at, "Attacked Castle destroyed.");
            self.attacker_goes_home(settler, number, home, health);
            return;
        }
        // 2.2 step 1: nothing is done to the target's interceptors at the
        // take-over. A pair holds (the duel, or the walk to it, goes on); an
        // interceptor finds the building he defends gone in defense wait and
        // walks home (MIL-ATK-3.4). 2
        self.message(old.owner, at, "Lost Military Building to enemy.");
        // 3: removed without remains, together with its flag, which stays
        // the old owner's otherwise.
        let flag = self.target_flag(target);
        self.delete_building(at);
        if let Some(flag) = flag {
            if self.flag_at(flag).is_some() {
                self.remove_flag(flag);
            }
        }
        // 4: a finished building of the same type for the attacker, which
        // claims at once (TER-2.2). An upgrade under way is forgotten: the
        // type's own size, not the larger one the upgrade blocked (MIL-CON T31).
        let size = self.building_types[&old.building_type].size;
        let mut touched = self.put_building(settler.player, old.building_type, size, at, false);
        self.complete(at);
        // 4 (MIL-CON T23): created finished, a building of a levelled size levels its
        // six neighbours to its own field's height at once, each spread as a
        // levelling step (ECO-HQ-1.2, 4.8), as the headquarters at the start;
        // its own field keeps its height (no mean first).
        if self.needs_levelling(at, size) {
            let height = self.terrain.height_at(at);
            for neighbour in self.terrain.neighbours(at).into_iter().flatten() {
                touched.extend(self.set_field_height(neighbour, height));
            }
        }
        self.claim_now(at);
        self.changed(&touched);
        // 5
        self.message(settler.player, at, "Military Building conquered.");
        // 6: the other attackers have the new building as their target. The
        // re-link is a new attack: one of another player than the new owner
        // gets a new fight record, whose round counter is drawn (MIL-CON T36).
        let new = self.target_of(at).expect("the new building");
        for i in 0..self.attackers.len() {
            if self.attackers[i].target != target {
                continue;
            }
            self.attackers[i].target = new;
            let other_player = self.settlers[self.attackers[i].soldier]
                .as_ref()
                .is_some_and(|s| s.player != settler.player);
            if other_player {
                self.attackers[i].counter = (u64::from(self.rng.draw()) % 2) as u32;
            }
        }
        // 2.3
        self.join_taken(settler, number, record, home, health);
    }

    /// An attacker reaches a building of its own player (MIL-CON-3.1).
    fn join_taken(
        &mut self,
        settler: &mut Settler,
        number: usize,
        record: usize,
        home: Target,
        health: u32,
    ) {
        let target = self.attackers[record].target;
        let player = settler.player;
        let own = self
            .target_building(target)
            .is_some_and(|b| b.owner == player && !b.under_construction)
            && self.military.contains_key(&target.at)
            && !self.building_types[&self
                .building_at(target.at)
                .expect("a building")
                .building_type]
                .warehouse;
        if !own {
            self.attacker_goes_home(settler, number, home, health);
            return;
        }
        let wanted = i64::from(self.wanted_soldiers(target.at));
        let soldiers = self.military[&target.at].soldiers.len() as i64;
        // MIL-SOL-4.2's R and 4.4's cancelling (ECO-REQ-2.3a).
        let mut open = self.linked_requests(player, target) as i64;
        let mut room = wanted - soldiers - open - 1;
        while room < 0 && open > 0 {
            self.cancel_linked_request(player, target);
            open -= 1;
            room += 1;
        }
        if room < 0 {
            // MIL-CON-3.1a: refused, his errand ends here. Without a home
            // building nothing else happens in this update; with no link left
            // he is sent home in his next one (MIL-CON T37).
            if self.linked_to_home(home, number) {
                self.attacker_goes_home(settler, number, home, health);
            } else {
                self.attackers.retain(|r| r.soldier != number);
            }
            return;
        }
        self.attackers.retain(|r| r.soldier != number);
        // MIL-CON-2.3: he stands on the flag, the door (MIL-ATK-4.2), and walks
        // in as every settler enters a building: the walk to the flag is over
        // at once (so no opponent can be paired with him before it ends), then
        // the walk onto the building's field at the usual walking time; he is
        // inside when it ends (`soldier_arrived`). Ours ends the walk on the
        // building's field (no separate door step: TRN-FREE-6.3, he enters
        // standing there).
        // He walks in as a soldier returning to his building, who counts
        // (MIL-CON-1.1, T35).
        settler.job = SettlerJob::ToMilitary {
            target,
            health,
            returning: true,
        };
        settler.timer = 0;
        if settler.walker.at != target.at {
            settler.walker.walk([target.at]);
            // MIL-CON-2.3: the walk to the flag takes this update (he stands on
            // it); the step in starts at progress 0 in his next update and
            // moves from the one after (he stands while the timer runs,
            // MIL-SOL-4.7a's hold).
            settler.timer = 1;
        }
        // MIL-ATK-2.3: he leaves the list of the building that sent him for
        // this one's.
        self.leave_home_list(home, number);
        self.military
            .get_mut(&target.at)
            .expect("military")
            .soldiers
            .push(number);
    }

    // ---- Removal (MIL-CON-4) ----

    /// MIL-CON-4.1, 4.3: the building on `at` is destroyed and leaves a
    /// ruin (a headquarters only when it is captured,
    /// [`World::remove_captured`]); a finished warehouse sends the settlers
    /// in its stock out.
    pub(crate) fn remove_with_remains(&mut self, at: Point) {
        self.remove_with_remains_as(at, false);
    }

    /// MIL-CON-2.1, 4.1: a captured headquarters falls, in the soldiers' part
    /// of the tick, and leaves burning remains too. Its specialists, whose part
    /// comes after (ECO-REQ-0.2), advance on their way out in this tick (4.3).
    fn remove_captured(&mut self, at: Point) {
        for id in self.remove_building_out(at, false, true) {
            if self.settlers[id]
                .as_ref()
                .is_some_and(|s| s.list == crate::SettlerList::Specialists)
            {
                self.update_settler(id);
            }
        }
    }

    /// [`World::remove_with_remains`]; `lost`: for land lost (TER-6.2, 6.3),
    /// before the settlers' part of the tick (TRN-FREE-6.4a).
    pub(crate) fn remove_with_remains_as(&mut self, at: Point, lost: bool) {
        self.remove_building_out(at, lost, false);
    }

    /// [`World::remove_with_remains_as`]; `captured`: a captured
    /// headquarters. The settlers sent out of its stock.
    fn remove_building_out(&mut self, at: Point, lost: bool, captured: bool) -> Vec<usize> {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        let headquarters = self.headquarters == Some(building.building_type);
        let mut evacuees: Vec<u32> = if kind.warehouse && !building.under_construction {
            self.warehouses.get(&at).map_or(Vec::new(), |w| {
                w.stock
                    .iter()
                    .filter(|&&(good, _)| {
                        self.roles.helper != Some(good)
                            && self
                                .goods
                                .get(&good)
                                .is_some_and(|g| g.kind == GoodKind::Settler)
                    })
                    .flat_map(|&(good, n)| std::iter::repeat_n(good, n as usize))
                    .collect()
            })
        } else {
            Vec::new()
        };
        // MIL-CON-4.3: by the profession id as a signed 32-bit number.
        evacuees.sort_by_key(|&profession| profession as i32);
        let under_construction = building.under_construction;
        // MIL-CON-4.3: each walks out as a settler taken out of a warehouse
        // (ECO-DIST-1.7a): the door step, then the step to the building's flag,
        // ordered now (the building still stands for its door field).
        let walker =
            (!evacuees.is_empty()).then(|| self.walker_leaving(at, vec![self.flag_of(at)]));
        if !headquarters {
            self.put_remains(at);
        }
        // SIM-START-4.2, MIL-CON-4.3: the stock's settlers take their numbers
        // before the roads that go with the land are renumbered.
        let numbered: Vec<(u32, u32)> = evacuees
            .into_iter()
            .map(|profession| (profession, self.new_number()))
            .collect();
        self.delete_building_as(at, lost);
        let mut out = Vec::new();
        for (profession, number) in numbered {
            // MIL-CON-4.3: each comes out of the stock as a settler made, sent
            // home on arriving on the flag (TRN-FREE-6.4a, T = A, as the donkey
            // of TRN-FREE T40). A donkey (MIL-CON T25, T26) stands on the door field; his own
            // next update starts his way out ([`World::stock_donkey_out`]).
            let donkey = Some(profession) == self.roles.donkey;
            let walker = walker.clone().expect("a walk out");
            let settler = Settler {
                number,
                player: building.owner,
                profession,
                // ECO-REQ-0.2a (2): by the profession.
                list: self.door_list_of(profession),
                walker: if donkey {
                    movement::Walker::new(walker.at)
                } else {
                    walker
                },
                job: SettlerJob::Leaving {
                    step: crate::LeavingStep::StepOut,
                    at: self.tick,
                    stand: None,
                    health: None,
                },
                timer: if donkey { STOCK_DONKEY } else { 0 },
                carrying: None,
            };
            out.push(self.add_settler(settler));
        }
        if (!headquarters || captured) && !under_construction {
            // SIM-START-4.2, MIL-CON-4.3: the building's remains take a number,
            // after the stock's settlers.
            self.new_number();
            self.ruins.push(Ruin {
                at,
                owner: building.owner,
                burns_until: self.tick + BURNING_TICKS,
                size: building.size,
                building_type: Some(building.building_type),
            });
            // MIL-CON-4.1a: while it burns its field is marked like a
            // building's (ECO-PLACE-5.1).
            self.mark_ruin(at, building.size, true);
        }
        out
    }

    /// MIL-CON-4.3: a donkey of a fallen warehouse's stock, in his first update
    /// after it fell: the door step back to the building's field `at` and, when
    /// its flag still stands, the step to the flag, at progress 0; he is sent
    /// home where that walk ends. Without a door his first step is the one to
    /// the flag's field, whether or not the flag still stands (MIL-CON T30). A settler
    /// taken out of a warehouse that stands (ECO-DIST-1.7a) walks out of its
    /// door the same way.
    pub(crate) fn stock_donkey_out(&self, settler: &mut Settler) {
        let door = settler.walker.at;
        // ECO-DIST-1.7a: out of a warehouse that still stands, the walk out of
        // its door to its flag.
        let standing = self.warehouses.keys().copied().find(|&w| {
            self.building_at(w)
                .is_some_and(|b| b.owner == settler.player)
                && self.door_field(w) == door
        });
        if let Some(at) = standing {
            settler.walker = self.walker_leaving(at, vec![self.flag_of(at)]);
            return;
        }
        // The building is gone: its field is the one whose door offset
        // leads here, the ruin's.
        let field = self
            .ruins
            .iter()
            .rev()
            .find(|r| r.owner == settler.player && self.ruin_door(r) == Some(door))
            .map(|r| r.at);
        let Some(at) = field else {
            return;
        };
        let flag = self.flag_of(at);
        let step = (door != at).then_some(at);
        let stands = self.flag_at(flag) == Some(settler.player);
        let flag = (stands || step.is_none()).then_some(flag);
        settler.walker.walk(step.into_iter().chain(flag));
        settler.walker.pauses = step.filter(|_| flag.is_some()).into_iter().collect();
    }

    /// The door field the ruin's building had (ECO-WORK-3.8a).
    fn ruin_door(&self, ruin: &Ruin) -> Option<Point> {
        let tribe = self.tribe(ruin.owner);
        let direction = self
            .building_types
            .get(&ruin.building_type?)?
            .doors
            .get(usize::from(tribe))
            .copied()
            .flatten();
        match direction {
            Some(d) => self.terrain.neighbour(ruin.at, d),
            None => Some(ruin.at),
        }
    }

    /// MIL-CON-4.4: part of the material of the building on `at` goes on its
    /// flag as wares, each taking its number (SIM-START-4.2) before the
    /// building leaves the lists: of the frame material round(f x F) of the
    /// first good, of the main material M = round(m x T) handed out over the
    /// list in order, each good's sum halved rounded up, a site's unused
    /// material in full; one ware of each good in ascending good order per
    /// round while the flag holds fewer than its limit, the others lost.
    fn put_remains(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        let site = self.sites.get(&at).filter(|_| building.under_construction);
        let (frame_costs, costs) = match site {
            Some(s) => (&s.frame_costs, &s.costs),
            None => (&kind.frame_costs, &kind.costs),
        };
        let (frame_total, main_total) =
            (construction::total(frame_costs), construction::total(costs));
        // f and m: the shares of frame and main work done (ECO-HQ-4.7).
        let (f, m) = match site {
            Some(s) => {
                let (frame_left, main_left) = construction::remaining_work(
                    frame_total,
                    main_total,
                    s.unit_ticks,
                    s.unit_ticks - 1,
                    s.work_done,
                );
                (1.0 - frame_left, 1.0 - main_left)
            }
            None => (1.0f32, 1.0f32),
        };
        // round(x) = trunc(x + 0.5).
        let round = |share: f32, n: u32| (share * n as f32 + 0.5) as u32;
        let mut amounts: BTreeMap<u32, u32> = BTreeMap::new();
        if let Some(&(good, count)) = frame_costs.first() {
            *amounts.entry(good).or_default() += round(f, count);
        }
        let mut main = round(m, main_total);
        for &(good, count) in costs {
            let n = main.min(count);
            *amounts.entry(good).or_default() += n;
            main -= n;
        }
        for n in amounts.values_mut() {
            *n = n.div_ceil(2);
        }
        if let Some(s) = site {
            for &(good, n) in &s.on_site {
                *amounts.entry(good).or_default() += n;
            }
        }
        let flag = self.flag_of(at);
        let limit = self.settings.flag_package_limit as usize;
        while amounts.values().any(|&n| n > 0) {
            for (&good, n) in amounts.iter_mut().filter(|(_, n)| **n > 0) {
                *n -= 1;
                // Step 5: the flag's count of TRN-CARRY-4.1, the places
                // kept for wares on their way included.
                if self.flag_load(flag) < limit {
                    self.new_number();
                    self.made(Some(good), 1);
                    self.new_ware_at(good, flag, None, None);
                }
            }
        }
    }

    /// The ruins that have burnt out disappear, and the marks of their
    /// fields are cleared (MIL-CON-4.1a). Those from `fresh` on were made in
    /// this tick before its buildings' part (MIL-CON T34: land lost there, or a
    /// player's command): this tick counts for them, so they burn one tick
    /// less than one made later in a tick.
    pub(crate) fn burn_ruins(&mut self, fresh: usize) {
        let now = self.tick;
        for ruin in self.ruins.iter_mut().skip(fresh) {
            ruin.burns_until -= 1;
        }
        let out: Vec<(Point, BuildingSize)> = self
            .ruins
            .iter()
            .filter(|r| r.burns_until <= now)
            .map(|r| (r.at, r.size))
            .collect();
        self.ruins.retain(|r| r.burns_until > now);
        for (at, size) in out {
            self.mark_ruin(at, size, false);
        }
    }

    /// MIL-CON-4.1a, ECO-PLACE-5.1: a burning ruin's field is Blocked and
    /// its footprint MovementBlocked, as a building's; burnt out, cleared.
    fn mark_ruin(&mut self, at: Point, size: BuildingSize, on: bool) {
        let footprint = self.footprint_of(at, size);
        self.set_bits(at, state::BLOCKED, on);
        for &field in &footprint {
            self.set_bits(field, state::MOVEMENT_BLOCKED, on);
        }
        self.changed(&footprint);
    }

    // ---- The catapult (MIL-CON-5) ----

    /// The nearest occupied enemy military building within the catapult's
    /// radius that is no headquarters and not spared (MIL-CON-5.3).
    pub(crate) fn catapult_target(&self, at: Point, owner: PlayerId, radius: u32) -> Option<Point> {
        let mut best: Option<(u32, Point)> = None;
        for candidate in self.military_order() {
            let Some(b) = self.building_at(candidate) else {
                continue;
            };
            let kind = &self.building_types[&b.building_type];
            if !self.are_enemies(owner, b.owner)
                || kind.warehouse
                || kind.territory_range == 0
                || !self.military[&candidate].applied
            {
                continue;
            }
            // Under attack (some soldier, whoever's, has it as his target)
            // and fewer than 2 at home: spared (MIL-CON T32).
            if self.is_attack_target(candidate) && self.present_soldiers(candidate) < 2 {
                continue;
            }
            let d = grid::distance(at, candidate);
            if d <= radius && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, candidate));
            }
        }
        best.map(|(_, field)| field)
    }

    pub(crate) fn catapult_stones(&self, at: Point) -> u32 {
        let Some(stone) = self.stone else { return 0 };
        self.inputs(at)
            .iter()
            .filter(|&&(g, _)| g == stone)
            .map(|&(_, n)| n)
            .sum()
    }

    /// One update of a finished catapult's operator (MIL-CON-5.2).
    pub(crate) fn update_catapult(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        if !kind.catapult || building.under_construction || !building.active {
            return;
        }
        let radius = kind.working_radius;
        let state = self.catapults.entry(at).or_insert(Catapult {
            serial: building.serial,
            facing: REST_FACING,
            phase: CatapultPhase::Idle,
        });
        if state.serial != building.serial {
            *state = Catapult {
                serial: building.serial,
                facing: REST_FACING,
                phase: CatapultPhase::Idle,
            };
        }
        let state = *state;
        let ready = building.workers >= 1 && building.production.enabled;
        let next = match state.phase {
            CatapultPhase::Idle => {
                if ready && self.catapult_stones(at) >= 1 {
                    CatapultPhase::Searching { counter: 0 }
                } else {
                    CatapultPhase::Idle
                }
            }
            CatapultPhase::Searching { counter } => {
                if counter + 1 > SEARCH_AFTER {
                    self.catapult_search(at, building.owner, radius, state.facing)
                } else {
                    CatapultPhase::Searching {
                        counter: counter + 1,
                    }
                }
            }
            CatapultPhase::Turning { aim, landing, left } => {
                if left > 1 {
                    CatapultPhase::Turning {
                        aim,
                        landing,
                        left: left - 1,
                    }
                } else {
                    // 5.4 (3): the stone is taken and flies.
                    self.catapult_facing(at, movement::direction_toward(at, landing));
                    self.take_stone(at);
                    let left = grid::distance(at, landing) * self.settings.catapult_flight_ticks;
                    CatapultPhase::Flying { aim, landing, left }
                }
            }
            CatapultPhase::Flying { aim, landing, left } => {
                if left > 1 {
                    CatapultPhase::Flying {
                        aim,
                        landing,
                        left: left - 1,
                    }
                } else {
                    // 5.4 (4): impact, then turning back (5).
                    if landing == aim && self.building_at(landing).is_some() {
                        self.catapult_hit(at, landing);
                    }
                    let steps = turn_steps(self.catapults[&at].facing, REST_FACING);
                    CatapultPhase::TurningBack {
                        left: (steps + 1) * self.settings.catapult_turn_ticks,
                    }
                }
            }
            CatapultPhase::TurningBack { left } => {
                if left > 1 {
                    CatapultPhase::TurningBack { left: left - 1 }
                } else {
                    self.catapult_facing(at, REST_FACING);
                    CatapultPhase::Idle
                }
            }
        };
        self.catapults.get_mut(&at).expect("a catapult").phase = next;
    }

    fn catapult_facing(&mut self, at: Point, facing: u8) {
        self.catapults.get_mut(&at).expect("a catapult").facing = facing;
    }

    fn take_stone(&mut self, at: Point) {
        let Some(stone) = self.stone else { return };
        if let Some(list) = self.inputs.get_mut(&at) {
            if let Some(entry) = list.iter_mut().find(|(g, n)| *g == stone && *n > 0) {
                entry.1 -= 1;
                self.used(stone, 1);
            }
        }
        // MIL-CON T27: exactly one new one is ordered, whatever the production switch
        // and the stock limit say.
        self.order(at, stone);
    }

    /// The search step has run its 301 updates: look for a target and
    /// start the shot (MIL-CON-5.3, 5.4).
    fn catapult_search(
        &mut self,
        at: Point,
        owner: PlayerId,
        radius: u32,
        facing: u8,
    ) -> CatapultPhase {
        if self.catapult_stones(at) == 0 {
            return CatapultPhase::Idle;
        }
        let Some(aim) = self.catapult_target(at, owner, radius) else {
            return CatapultPhase::Searching { counter: 0 };
        };
        // 1: aim. 19 is radius / 2 + 1 + radius.
        let d = grid::distance(at, aim);
        let draw = (u64::from(self.rng.draw()) % u64::from(radius / 2 + 1 + radius)) as u32;
        let mut landing = aim;
        if catapult_misses(radius, d, draw) {
            let direction = (u64::from(self.rng.draw()) % 6) as usize;
            landing = self.terrain.neighbours(aim)[direction].unwrap_or(aim);
        }
        // 2: turn.
        let n = movement::direction_toward(at, landing);
        let steps = turn_steps(facing, n);
        CatapultPhase::Turning {
            aim,
            landing,
            left: (steps + 1) * self.settings.catapult_turn_ticks,
        }
    }

    /// A stone hits the building on `target` (MIL-CON-5.5).
    pub(crate) fn catapult_hit(&mut self, catapult: Point, target: Point) {
        let owner = self.building_at(catapult).expect("the catapult").owner;
        let victim = self.building_at(target).expect("a building").owner;
        let present = self.present_ranks(target);
        // The lowest rank, the first in the list on equal rank.
        if let Some(&(id, _)) = present.iter().min_by_key(|&&(_, r)| r) {
            // MIL-CON T28: he dies on the step to the flag, at progress 0 now; his own
            // update in this tick moves him.
            let flag = self.flag_of(target);
            if let Some(s) = self.settlers[id].as_mut() {
                s.walker = movement::Walker::new(target);
                s.walker.walk([flag]);
                s.job = SettlerJob::Dying { stand: None };
                s.timer = crate::settlers::DYING_UPDATES;
            }
            self.military
                .get_mut(&target)
                .expect("military")
                .soldiers
                .retain(|&s| s != id);
            self.message(victim, catapult, "Soldier killed by Catapult");
            *self.kills.entry(owner).or_insert(0) += 1;
            // UI-GAME-8.5a: the player's catapult shot killing a soldier.
            self.count_frag(owner);
        }
        if self.present_ranks(target).is_empty() {
            self.remove_with_remains(target);
        }
    }
}
