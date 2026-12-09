//! Soldiers and military buildings (`specs/MIL-soldiers.md`,
//! `specs/MIL-coins-promotion.md`). Fights are in `combat`.

use crate::float::Bits;
use crate::grid::{self, Point};
use crate::movement::Walker;
use crate::{
    Building, PlayerId, Rejection, Request, Requester, Settler, SettlerJob, Target, World,
};

/// Soldier ranks 0 to 4 (MIL-SOL-1.1).
pub const SOLDIER_RANKS: usize = 5;
/// The enemy distance when there is no enemy building (MIL-SOL-3.1).
const NO_ENEMY: i32 = 1000;
/// Distances above / from which the far and medium factors apply (MIL-SOL-3.2).
const FAR_ABOVE: i32 = 24;
const MEDIUM_FROM: i32 = 19;
/// Ticks a building waits between two releases (MIL-SOL-4.4).
pub(crate) const RELEASE_COOLDOWN: u32 = 40;
/// The ticks a soldier sent for a request stands before its walk starts (its
/// creation tick), kept in its action timer (MIL-SOL-4.7a).
pub(crate) const SOLDIER_FIRST_STAND: u32 = 1;
/// The heal counter passes this, then health rises (MIL-SOL-1.2).
const HEAL_PASSES: u32 = 600;
/// Radius a walking soldier explores (MIL-SOL-1.4).
const SOLDIER_EXPLORE: u32 = 2;
/// Coin check period (MIL-PROM-3.1).
const COIN_PERIOD: u32 = 33;
/// Counters of the global military update (MIL-SOL-3.1, 4.1, 5.1,
/// MIL-PROM-4.1): they count from these values down to 0, then run.
const DISTANCE_TOP: u32 = 10;
const ALLOCATION_TOP: u32 = 20;
const RECRUIT_TOP: u32 = 100;
const PROMOTION_TOP: u32 = 300;
/// The counter after a run (MIL-PROM-4.1).
const PROMOTION_PERIOD_TOP: u32 = 300;
/// MIL-SOL-7.1: the highest slider position the commands accept (Q-060).
const MAX_FACTOR: u32 = 1000;

/// MIL-SOL-1.1: the soldier goods by rank and their health, from the
/// scripts (`mi_setSoldier`, `mi_setSoldierMaxHealth`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MilitaryRules {
    pub soldiers: [Option<u32>; SOLDIER_RANKS],
    pub max_health: [u32; SOLDIER_RANKS],
    /// `mi_setFightingTime` rounded up: ticks of one duel round.
    pub fighting_ticks: u32,
}

/// MIL-SOL-7.1: one player's military settings. Factors are 32-bit floats
/// kept as bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MilitarySettings {
    allocation: [u32; 3],
    attack: u32,
    defenders: u32,
    /// Defense type 1, "prefer strong soldiers".
    pub prefer_strong: bool,
    /// Privates one warehouse makes per run (MIL-SOL-5.1).
    pub recruit_count: u32,
}

impl Default for MilitarySettings {
    fn default() -> Self {
        Self {
            allocation: [1.0f32.bits(), 0.3f32.bits(), 0.1f32.bits()],
            attack: 1.0f32.bits(),
            defenders: 1.0f32.bits(),
            prefer_strong: true,
            recruit_count: 10,
        }
    }
}

impl MilitarySettings {
    /// FMT-SAV-6.11
    pub(crate) fn restored(m: &crate::RestoredMilitarySettings) -> Self {
        Self {
            allocation: m.allocation.map(|f| f.bits()),
            attack: m.attack.bits(),
            defenders: m.defenders.bits(),
            prefer_strong: m.prefer_strong,
            recruit_count: m.recruit_count,
        }
    }

    /// The allocation factor of class 0 (near), 1 (medium) or 2 (far).
    pub fn allocation(&self, class: usize) -> f32 {
        f32::from_bits(self.allocation[class])
    }

    pub fn attack_strength(&self) -> f32 {
        f32::from_bits(self.attack)
    }

    pub fn defenders(&self) -> f32 {
        f32::from_bits(self.defenders)
    }
}

/// The global counters of the military update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Timers {
    distance: u32,
    allocation: u32,
    recruit: u32,
    promotion: u32,
}

impl Timers {
    /// The saved counters, in the save's order (FMT-SAV-6.9).
    pub(crate) fn restored([recruit, distance, allocation, promotion]: [u32; 4]) -> Self {
        Self {
            distance: distance.min(DISTANCE_TOP),
            allocation: allocation.min(ALLOCATION_TOP),
            recruit: recruit.min(RECRUIT_TOP),
            promotion: promotion.min(PROMOTION_PERIOD_TOP),
        }
    }
}

impl Default for Timers {
    fn default() -> Self {
        Self {
            distance: DISTANCE_TOP,
            allocation: ALLOCATION_TOP,
            recruit: RECRUIT_TOP,
            promotion: PROMOTION_TOP,
        }
    }
}

/// A counter that is lowered while above 0 and runs when it is 0.
fn due(counter: &mut u32, top: u32) -> bool {
    if *counter > 0 {
        *counter -= 1;
        false
    } else {
        *counter = top;
        true
    }
}

/// MIL-SOL-4.4 step 2: how a soldier on a building's list is away from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Away {
    /// Walking to it (MIL-SOL-4.7).
    Coming,
    /// Going home after a short walk, still linked (TRN-FREE-6.3a).
    GoingHome,
    /// Out on an attack or in a fight (MIL-ATK-2.3, MIL-ATK-3, 5).
    Errand,
}

/// What a building with a territory range or explore radius keeps
/// (TER-2.1, MIL-SOL-2, MIL-PROM-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilitaryBuilding {
    /// The one-time territory flag (TER-2.1).
    pub applied: bool,
    /// Settler ids of its soldiers, in the order they were linked
    /// (MIL-SOL-2.2).
    pub soldiers: Vec<usize>,
    /// Ticks until the next soldier may leave (MIL-SOL-4.4).
    pub cooldown: u32,
    /// MIL-SOL-3.1: the enemy distance; -1 before the first update.
    pub enemy_distance: i32,
    /// The coin accumulator, a 32-bit float as bits (MIL-PROM-3.3).
    pub(crate) accumulator: u32,
    /// Coin supply switch, on at creation (MIL-PROM-3.2).
    pub coin_switch: bool,
    /// "move soldiers out" (MIL-SOL-4.6).
    pub move_out: bool,
    /// Soldiers of each rank the headquarters keeps outside its stock
    /// (MIL-SOL-6.1).
    pub castle: [u32; SOLDIER_RANKS],
}

impl MilitaryBuilding {
    fn new(headquarters: bool) -> Self {
        Self {
            applied: false,
            soldiers: Vec::new(),
            cooldown: 0,
            enemy_distance: -1,
            accumulator: (-1.0f32).bits(),
            coin_switch: true,
            move_out: false,
            castle: [u32::from(headquarters); SOLDIER_RANKS],
        }
    }

    pub fn accumulator(&self) -> f32 {
        f32::from_bits(self.accumulator)
    }
}

/// One soldier of a building, for the views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoldierView {
    pub id: usize,
    pub rank: usize,
    pub health: u32,
    pub present: bool,
}

/// MIL-SOL-1.3, MIL-ATK-6.3 step 4: the hit test of a duel round. The
/// soldier of rank `striker` hits the one of rank `other` when the round's
/// two numbers (each `draw mod 7`) give `r1 <= a` and `r2 > b`, with
/// `a = max(2, striker + 1)`, `h = a / 2` and `b = max(2, other + 1 - h)`
/// (private against private: 12 of the 49 pairs, MIL-ATK-6.5).
pub(crate) fn duel_hit(striker: usize, other: usize, r1: u32, r2: u32) -> bool {
    let a = (striker as i32 + 1).max(2);
    let h = a / 2;
    let b = (other as i32 + 1 - h).max(2);
    r1 as i32 <= a && r2 as i32 > b
}

impl World {
    pub(crate) fn military_settings_mut(&mut self, player: PlayerId) -> &mut MilitarySettings {
        self.military_settings.entry(player).or_default()
    }

    /// The settings of `player` (MIL-SOL-7.1).
    pub fn military_settings(&self, player: PlayerId) -> MilitarySettings {
        self.military_settings
            .get(&player)
            .copied()
            .unwrap_or_default()
    }

    /// The good coins are (`coin`), for the views.
    pub fn coin_good(&self) -> Option<u32> {
        self.roles.coin
    }

    /// The military state of the building on `at`.
    pub fn military_at(&self, at: Point) -> Option<&MilitaryBuilding> {
        self.military.get(&at)
    }

    /// All military buildings by field.
    pub fn military_buildings(&self) -> impl Iterator<Item = (Point, &MilitaryBuilding)> {
        self.military.iter().map(|(&at, m)| (at, m))
    }

    /// Whether the land of the two players has touched (TER-5.4).
    pub fn have_met(&self, a: PlayerId, b: PlayerId) -> bool {
        self.contacts.contains(&(a.0.min(b.0), a.0.max(b.0)))
    }

    /// The rank of a soldier profession (MIL-SOL-1.1).
    pub fn soldier_rank(&self, profession: u32) -> Option<usize> {
        self.military_rules
            .soldiers
            .iter()
            .position(|&g| g == Some(profession))
    }

    /// The maximum health of a rank (MIL-SOL-1.1).
    pub fn soldier_max_health(&self, rank: usize) -> u32 {
        self.military_rules
            .max_health
            .get(rank)
            .copied()
            .unwrap_or(0)
    }

    /// The soldiers of the building on `at` with their health.
    pub fn garrison(&self, at: Point) -> Vec<SoldierView> {
        let Some(m) = self.military.get(&at) else {
            return Vec::new();
        };
        m.soldiers
            .iter()
            .filter_map(|&id| {
                let s = self.settlers.get(id)?.as_ref()?;
                let rank = self.soldier_rank(s.profession)?;
                let (health, present) = match s.job {
                    SettlerJob::Garrison { health, .. } => (health, true),
                    // MIL-ATK-2.3: an attacker out stays listed, not present.
                    SettlerJob::ToMilitary { health, .. }
                    | SettlerJob::Defend { health, .. }
                    | SettlerJob::Attack { health, .. }
                    | SettlerJob::Placed {
                        health: Some(health),
                        ..
                    } => (health, false),
                    _ => return None,
                };
                Some(SoldierView {
                    id,
                    rank,
                    health,
                    present,
                })
            })
            .collect()
    }

    /// The soldiers of each rank in the warehouse stock of `at`.
    pub fn stock_soldiers(&self, at: Point) -> [u32; SOLDIER_RANKS] {
        let mut counts = [0; SOLDIER_RANKS];
        if let Some(w) = self.warehouses.get(&at) {
            for (rank, good) in self.military_rules.soldiers.iter().enumerate() {
                counts[rank] = good.map_or(0, |g| w.count(g));
            }
        }
        counts
    }

    /// Number of soldiers present in the building on `at` (MIL-SOL-2.4).
    pub fn present_soldiers(&self, at: Point) -> usize {
        self.present_ranks(at).len()
    }

    /// AI-MIL-5.4 "def as built, restated": the building's whole soldier list,
    /// wherever they are: inside, out attacking or defending, and those still
    /// walking to it from a warehouse (listed from the moment they are sent).
    /// The computer player's def.
    pub fn listed_soldiers(&self, at: Point) -> usize {
        self.military.get(&at).map_or(0, |m| m.soldiers.len())
    }

    /// (settler id, rank) of the present soldiers of `at`, in list order.
    pub(crate) fn present_ranks(&self, at: Point) -> Vec<(usize, usize)> {
        let Some(m) = self.military.get(&at) else {
            return Vec::new();
        };
        m.soldiers
            .iter()
            .filter_map(|&id| {
                let s = self.settlers.get(id)?.as_ref()?;
                matches!(s.job, SettlerJob::Garrison { .. })
                    .then(|| self.soldier_rank(s.profession).map(|r| (id, r)))
                    .flatten()
            })
            .collect()
    }

    /// The building types that count as military (MIL-SOL-2.1).
    fn is_headquarters_type(&self, building: &Building) -> bool {
        self.building_types[&building.building_type].warehouse
    }

    /// Creation of the military state of a finished building: called by
    /// `complete`.
    pub(crate) fn register_military(&mut self, at: Point) {
        let building = *self.building_at(at).expect("a building");
        let kind = &self.building_types[&building.building_type];
        if kind.territory_range == 0 && kind.explore_radius == 0 {
            return;
        }
        let headquarters = kind.warehouse;
        self.military
            .entry(at)
            .or_insert_with(|| MilitaryBuilding::new(headquarters));
    }

    /// Military buildings in the world's list order (creation order).
    pub(crate) fn military_order(&self) -> Vec<Point> {
        let mut found: Vec<(u32, Point)> = self
            .military
            .keys()
            .filter_map(|&at| Some((self.building_at(at)?.serial, at)))
            .collect();
        found.sort_unstable();
        found.into_iter().map(|(_, at)| at).collect()
    }

    /// Whether the building can use coins (MIL-PROM-2.1).
    fn can_use_coins(&self, at: Point) -> bool {
        let Some(building) = self.building_at(at) else {
            return false;
        };
        let kind = &self.building_types[&building.building_type];
        kind.territory_range > 0
            && !kind.warehouse
            && self
                .present_ranks(at)
                .iter()
                .any(|&(_, rank)| rank < SOLDIER_RANKS - 1)
    }

    fn coins_in_store(&self, at: Point) -> u32 {
        let Some(coin) = self.roles.coin else {
            return 0;
        };
        self.inputs.get(&at).map_or(0, |l| {
            l.iter().filter(|&&(g, _)| g == coin).map(|&(_, n)| n).sum()
        })
    }

    // ---- The per-building part (ECO-REQ-0.2) ----

    /// The military part of one building update of a finished building:
    /// release cooldown, headquarters soldiers or coin check, and the
    /// territory check (TER-2.1).
    pub(crate) fn update_military_building(&mut self, at: Point) {
        let Some(m) = self.military.get_mut(&at) else {
            return;
        };
        m.cooldown = m.cooldown.saturating_sub(1);
        let building = *self.building_at(at).expect("a building");
        let headquarters = self.is_headquarters_type(&building);
        if headquarters {
            self.update_headquarters_soldiers(at);
        } else {
            self.coin_check(at, building.serial);
        }
        self.check_occupation(at);
    }

    /// MIL-PROM-3.2, ECO-REQ-5.3f: the orders on the list of the building on
    /// `at`, whatever their good: those open, and those served whose ware is on
    /// its way (filed with the ware on a flag or with a carrier, or with the
    /// warehouse helper carrying it out).
    #[cfg(test)]
    pub(crate) fn orders_filed_for(&self, at: Point) -> usize {
        let open = self.orders.iter().filter(|o| o.target.at == at).count();
        let on_roads = self
            .wares
            .iter()
            .flatten()
            .filter(|w| w.order.is_some_and(|o| o.target.at == at))
            .count();
        let carried_out = self
            .settlers
            .iter()
            .flatten()
            .filter(|s| {
                matches!(s.job, SettlerJob::CarryOut { order: Some(o), .. } if o.target.at == at)
            })
            .count();
        open + on_roads + carried_out
    }

    /// Whether [`World::orders_filed_for`] is above 0, stopping at the first
    /// order found (the wares before the settlers, the shorter list).
    pub(crate) fn any_order_filed_for(&self, at: Point) -> bool {
        self.orders.iter().any(|o| o.target.at == at)
            || self
                .wares
                .iter()
                .flatten()
                .any(|w| w.order.is_some_and(|o| o.target.at == at))
            || self.settlers.iter().flatten().any(|s| {
                matches!(s.job, SettlerJob::CarryOut { order: Some(o), .. } if o.target.at == at)
            })
    }

    /// MIL-PROM-3.1, 3.2
    fn coin_check(&mut self, at: Point, serial: u32) {
        let Some(coin) = self.roles.coin else { return };
        let period_phase = (self.tick as u32).wrapping_add(serial) % COIN_PERIOD;
        if period_phase != 0 {
            return;
        }
        let m = &self.military[&at];
        let present = !self.present_ranks(at).is_empty();
        let usable = present && m.coin_switch && self.can_use_coins(at);
        if !usable {
            let open = self
                .orders
                .iter()
                .filter(|o| o.target.at == at && o.good == coin);
            let open = open.count() as u32;
            if open > 0 {
                self.cancel_orders(at, coin, open);
            }
            return;
        }
        // MIL-PROM T13: "no open order" is the building's own order list empty, whatever
        // the good; a served order stays on it until its ware is delivered
        // (ECO-REQ-5.3f), so no coin is ordered while one is on its way.
        if self.any_order_filed_for(at) {
            return;
        }
        let building = self.building_at(at).expect("a building");
        let Some(limit) = self.building_types[&building.building_type].stock_limit else {
            return;
        };
        let want = limit.saturating_sub(self.coins_in_store(at));
        for _ in 0..want {
            self.order(at, coin);
        }
    }

    /// Every tick the headquarters brings its soldiers to the wanted number per
    /// rank (MIL-SOL-6.2).
    fn update_headquarters_soldiers(&mut self, at: Point) {
        if self.has_attackers(at) {
            // MIL-SOL-6.3: while attackers are reported and no soldier is
            // present, one of each rank in stock comes out, general first.
            if self.present_soldiers(at) == 0 {
                for rank in (0..SOLDIER_RANKS).rev() {
                    self.bring_out_soldier(at, rank);
                }
            }
            return;
        }
        for rank in 0..SOLDIER_RANKS {
            if self.military_rules.soldiers[rank].is_none() {
                continue;
            }
            let wanted = self.military[&at].castle[rank] as usize;
            let present: Vec<usize> = self
                .present_ranks(at)
                .into_iter()
                .filter(|&(_, r)| r == rank)
                .map(|(id, _)| id)
                .collect();
            if present.len() > wanted {
                // One goes back into the stock.
                let id = present[0];
                self.military
                    .get_mut(&at)
                    .expect("military")
                    .soldiers
                    .retain(|&s| s != id);
                // MIL-SOL-6.6: he counts in the stock after this tick's
                // settlers' part, not for a request whose turn comes in it: his
                // own update in it takes him in (a walk home that has ended,
                // its last tick left).
                let target = self.target_of(at).expect("a building");
                if let Some(s) = self.settlers[id].as_mut() {
                    s.job = SettlerJob::Home { target };
                    s.timer = 2;
                }
            } else if present.len() < wanted {
                self.bring_out_soldier(at, rank);
            }
        }
    }

    /// MIL-SOL-6.2: one soldier of `rank` leaves the stock at the door and
    /// is linked to the headquarters, only while the warehouse's door is
    /// free (its send cooldown, ECO-REQ-3.7, at 0); coming out starts the
    /// 30-tick cooldown (MIL-SOL T20).
    fn bring_out_soldier(&mut self, at: Point, rank: usize) {
        let Some(good) = self.military_rules.soldiers[rank] else {
            return;
        };
        let owner = self.building_at(at).expect("a building").owner;
        let took = self
            .warehouses
            .get_mut(&at)
            .is_some_and(|w| w.cooldown == 0 && w.take(good));
        if !took {
            return;
        }
        if let Some(w) = self.warehouses.get_mut(&at) {
            w.cooldown = crate::requests::SEND_COOLDOWN;
        }
        let target = self.target_of(at).expect("a building");
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        let id = self.add_settler(Settler {
            number,
            player: owner,
            profession: good,
            list: crate::SettlerList::Soldiers,
            // MIL-SOL-6.5: it stands on the door field.
            walker: Walker::new(self.door_field(at)),
            job: SettlerJob::Garrison {
                target,
                health: self.military_rules.max_health[rank],
                heal: 0,
            },
            timer: 0,
            carrying: None,
        });
        self.military
            .get_mut(&at)
            .expect("military")
            .soldiers
            .push(id);
    }

    // ---- The soldier's own update (settlers) ----

    /// FMT-SAV-3.4a, 3.5c: a soldier a save names, present in the military
    /// building on `at` with its rank, health (kept within the rank's scale,
    /// 1 to its maximum) and healing counter; false when the profession is no
    /// soldier rank or the building no military one.
    pub(crate) fn seat_soldier(
        &mut self,
        player: PlayerId,
        soldier: crate::restore::RestoredSoldier,
        at: Point,
    ) -> bool {
        let profession = soldier.profession;
        let (Some(rank), Some(target)) = (self.soldier_rank(profession), self.target_of(at)) else {
            return false;
        };
        if !self.military.contains_key(&at) {
            return false;
        }
        let health = soldier
            .health
            .clamp(1, self.soldier_max_health(rank).max(1));
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        let id = self.add_settler(Settler {
            number,
            player,
            profession,
            list: crate::SettlerList::Soldiers,
            walker: crate::movement::Walker::new(at),
            job: SettlerJob::Garrison {
                target,
                health,
                heal: soldier.healing,
            },
            timer: 0,
            carrying: None,
        });
        if let Some(m) = self.military.get_mut(&at) {
            m.soldiers.push(id);
        }
        true
    }

    /// A soldier walking to its building arrives (MIL-SOL-2.4); false if
    /// the building no longer wants it and it goes home instead.
    pub(crate) fn soldier_arrived(
        &mut self,
        settler: &mut Settler,
        id: usize,
        target: Target,
        health: u32,
    ) {
        let linked = self.target_building(target).is_some()
            && self
                .military
                .get(&target.at)
                .is_some_and(|m| m.soldiers.contains(&id));
        // TRN-FREE-6.3: he enters only standing on the building's field (a
        // road walk that ended short counts as done where he stands); else
        // he goes home. 6.3a: still the building's soldier (counted as
        // coming) until his object goes.
        if linked && settler.walker.at != target.at {
            self.linked_home.insert(settler.number, target);
            // TRN-FREE-6.5 (h), T75: home by the steps of 6.4a from the tick
            // his walk ended.
            self.start_leaving(settler);
            return;
        }
        if linked {
            settler.job = SettlerJob::Garrison {
                target,
                health,
                heal: 0,
            };
            // MIL-ATK-5.1: his walk job ends one update after the step onto the
            // field: no candidate of 5.1 until his next update (the timer,
            // counted down there).
            settler.timer = 1;
        } else {
            self.plan_home_excluding(settler, None);
        }
    }

    /// One tick of a present soldier (MIL-SOL-1.2).
    pub(crate) fn heal_soldier(&self, settler: &mut Settler) {
        let Some(rank) = self.soldier_rank(settler.profession) else {
            return;
        };
        let max = self.military_rules.max_health[rank];
        if let SettlerJob::Garrison { health, heal, .. } = &mut settler.job {
            if *heal > HEAL_PASSES {
                *health = (*health + 1).min(max);
                *heal = 0;
            } else {
                *heal += 1;
            }
        }
    }

    /// A walking soldier uncovers the fields around it (MIL-SOL-1.4).
    pub(crate) fn soldier_explores(&mut self, player: PlayerId, at: Point) {
        if !self.explored(player, at) {
            self.explore(player, at, SOLDIER_EXPLORE);
        }
    }

    /// Release a soldier from its building (MIL-SOL-4.5): it is unlinked
    /// and goes home; a headquarters' soldier goes back into the stock.
    /// TRN-FREE-6.3a: the settler `id`, going home after a short walk, is
    /// let go by the military building or site still holding him: it
    /// counts him no more (a site asks for another in its next update).
    pub(crate) fn unlink_home(&mut self, id: usize) {
        let Some(settler) = self.settlers[id].as_ref() else {
            return;
        };
        let leveller = Some(settler.profession) == self.roles.leveller;
        let Some(target) = self.linked_home.remove(&settler.number) else {
            return;
        };
        self.unlink_target(target, id, leveller);
    }

    /// What [`World::unlink_home`] does to the building or site, for a settler
    /// whose object is already taken out (TRN-FREE-6.3a).
    pub(crate) fn unlink_target(&mut self, target: crate::Target, id: usize, leveller: bool) {
        if self.target_building(target).is_none() {
            return;
        }
        if let Some(m) = self.military.get_mut(&target.at) {
            m.soldiers.retain(|&s| s != id);
        } else if let Some(site) = self.sites.get_mut(&target.at) {
            if leveller {
                site.leveller_on_way = false;
            } else {
                site.builder_on_way = false;
            }
        } else {
            // 6.3a Worker: the production building counts him no more; its
            // timer's next firing asks for a worker (ECO-REQ-1.4).
            let index = self.terrain.index(target.at);
            if let Some(b) = self.buildings[index].as_mut() {
                b.workers = b.workers.saturating_sub(1);
            }
        }
    }

    fn release_soldier(&mut self, at: Point, id: usize) {
        if let Some(m) = self.military.get_mut(&at) {
            m.soldiers.retain(|&s| s != id);
        }
        let Some(mut settler) = self.settlers[id].take() else {
            return;
        };
        // MIL-SOL-4.5: it first takes the one step from the building's field to
        // its flag and is sent home on arriving there (TRN-FREE-6.4a from that
        // tick, the walk home searched from the flag).
        let flag = self.flag_of(at);
        let inside = matches!(settler.job, SettlerJob::Garrison { .. }) && settler.walker.at == at;
        if inside && grid::distance(at, flag) == 1 {
            settler.walker.walk([flag]);
            settler.job = SettlerJob::Leaving {
                step: crate::LeavingStep::StepOut,
                at: self.tick,
                stand: None,
                health: crate::settlers::carried_health(&settler.job),
            };
        } else if matches!(settler.job, SettlerJob::ToMilitary { .. })
            && settler.walker.is_walking()
        {
            // TRN-FREE-6.4b: released on his road walk to the building, he goes
            // home as a worker walking to his removed building does: going home
            // from the release, his walk ends on the next flag he reaches (A),
            // then the steps of 6.4a (standing A, A + 1, home in A
            // + 2); no search from where he is.
            let mut walk = settler.walker.clone();
            walk.end_at_next(|f| self.flag_at(f).is_some());
            self.start_leaving(&mut settler);
            settler.walker.path = walk.path;
        } else {
            self.plan_home_excluding(&mut settler, None);
        }
        self.settlers[id] = Some(settler);
    }

    // ---- Serving a soldier request (MIL-SOL-4.7) ----

    /// Serve the soldier request of the building `target` (the queue's
    /// entry `index`, if it is one); true if a soldier was sent.
    pub(crate) fn serve_soldier(
        &mut self,
        player: PlayerId,
        target: Target,
        index: Option<usize>,
    ) -> bool {
        let destination = self.flag_of(target.at);
        let ranks = self.military_rules.soldiers;
        let has_any = |world: &World, at: &Point| {
            ranks
                .iter()
                .flatten()
                .any(|&g| world.warehouses[at].count(g) > 0)
        };
        let candidates: Vec<Point> = self
            .warehouses_of(player)
            .into_iter()
            .filter(|at| has_any(self, at))
            .collect();
        let Some((from, _)) = self.nearest_warehouse(player, candidates, destination, false) else {
            // SHIP-4.1: with no warehouse over land holding a soldier of any
            // rank, the request is attached to a harbour as a settler request
            // is, its need the request's good (the private's).
            if let Some(index) = index {
                self.settler_harbour_step(index);
            }
            return false;
        };
        // SHIP-4.1: a request that finds a warehouse over land is detached
        // before it is served.
        if let Some(index) = index {
            if let Some(h) = self.queue[index].harbour.take() {
                self.detach_need(h, self.queue[index].profession);
            }
        }
        if self.warehouses[&from].cooldown > 0 {
            return false;
        }
        let strong = self.military_settings(player).prefer_strong;
        let in_stock = |rank: usize| ranks[rank].filter(|&g| self.warehouses[&from].count(g) > 0);
        let rank = if strong {
            (0..SOLDIER_RANKS).rev().find(|&r| in_stock(r).is_some())
        } else {
            (0..SOLDIER_RANKS).find(|&r| in_stock(r).is_some())
        };
        let Some(rank) = rank else { return false };
        let good = ranks[rank].expect("a soldier good");
        let warehouse = self.warehouses.get_mut(&from).expect("a warehouse");
        warehouse.take(good);
        warehouse.cooldown = crate::requests::SEND_COOLDOWN;
        let out = self.flag_of(from);
        let mut walk = vec![out];
        walk.extend(
            self.road_walk(player, out, destination)
                .expect("a warehouse of the destination's network"),
        );
        walk.push(target.at);
        // ECO-WORK-3.8a: out of the warehouse's door field.
        let mut walker = self.walker_leaving(from, walk);
        // TRN-FREE-6.5: a road walk to the building's flag.
        walker.road_to = Some(destination);
        // MIL-SOL-4.7a, ECO-WORK-3.8c: the road walk ends exactly on the
        // building's flag and the step inside starts there at progress 0.
        walker.pauses.push(destination);
        // SIM-START-4.2: a settler made.
        let number = self.new_number();
        let id = self.add_settler(Settler {
            number,
            player,
            profession: good,
            list: crate::SettlerList::Soldiers,
            walker,
            job: SettlerJob::ToMilitary {
                target,
                health: self.military_rules.max_health[rank],
                returning: false,
            },
            // MIL-SOL-4.7a: it stands in its creation tick.
            timer: SOLDIER_FIRST_STAND,
            carrying: None,
        });
        self.military
            .get_mut(&target.at)
            .expect("a military building")
            .soldiers
            .push(id);
        true
    }

    /// MIL-SOL-4.2: whether a request is linked to the building `target`:
    /// its soldier requests and, while it is upgraded, the upgrade's leveller
    /// and builder requests (any settler request filed for it).
    fn linked_to(request: &Request, target: Target) -> bool {
        match request.requester {
            Requester::Military(t) | Requester::Site(t) | Requester::Building(t) => t == target,
            _ => false,
        }
    }

    /// R, the open requests of the building, whatever their profession
    /// (MIL-SOL-4.2).
    pub(crate) fn linked_requests(&self, player: PlayerId, target: Target) -> usize {
        self.queue
            .iter()
            .filter(|r| r.player == player && Self::linked_to(r, target))
            .count()
    }

    /// MIL-SOL-4.4 step 1: the building's oldest open request (the queue
    /// keeps filing order) loses its link at once; the queue deletes it on
    /// its turn (ECO-REQ-2.3a), so the cursor stays.
    pub(crate) fn cancel_linked_request(&mut self, player: PlayerId, target: Target) {
        if let Some(request) = self
            .queue
            .iter_mut()
            .find(|r| r.player == player && Self::linked_to(r, target))
        {
            request.requester = Requester::Unlinked;
            // SHIP-4.1 (Q-063 end): a cancelled request leaves its harbour's
            // need at once.
            if let Some(h) = request.harbour.take() {
                let good = request.profession;
                self.detach_need(h, good);
            }
        }
    }

    // ---- The global military update (ECO-REQ-0.2) ----

    /// Recruiting, enemy distances, allocation and promotion, each on its own
    /// counter (MIL-SOL-3 to 5, MIL-PROM-4).
    pub(crate) fn update_military(&mut self) {
        let mut timers = self.military_timers;
        if due(&mut timers.recruit, RECRUIT_TOP) {
            self.recruit();
        }
        if due(&mut timers.distance, DISTANCE_TOP) {
            self.update_enemy_distances();
        }
        if due(&mut timers.allocation, ALLOCATION_TOP) {
            self.allocate_soldiers();
        }
        if due(&mut timers.promotion, PROMOTION_PERIOD_TOP) {
            self.promote();
        }
        self.military_timers = timers;
        // MIL-ATK-6.3: the duels, after the settlers' updates.
        self.fight_rounds();
    }

    /// Every warehouse makes privates from helper, sword, shield and beer
    /// (MIL-SOL-5.1).
    fn recruit(&mut self) {
        let Some(private) = self.military_rules.soldiers[0] else {
            return;
        };
        let costs = self
            .goods
            .get(&private)
            .map(|g| g.costs.clone())
            .unwrap_or_default();
        if costs.is_empty() {
            return;
        }
        let mut warehouses: Vec<(u32, Point)> = self
            .warehouses
            .keys()
            .filter_map(|&at| Some((self.building_at(at)?.serial, at)))
            .collect();
        warehouses.sort_unstable();
        for (_, at) in warehouses {
            let owner = self.building_at(at).expect("a building").owner;
            let count = self.military_settings(owner).recruit_count;
            let warehouse = self.warehouses.get_mut(&at).expect("a warehouse");
            let mut taken = Vec::new();
            for _ in 0..count {
                if !costs.iter().all(|&(g, n)| warehouse.count(g) >= n) {
                    break;
                }
                for &(g, n) in &costs {
                    for _ in 0..n {
                        if warehouse.take(g) {
                            taken.push(g);
                        }
                    }
                }
                warehouse.add(private, 1);
            }
            // The weapons are used up in the new soldiers.
            for g in taken {
                self.used(g, 1);
            }
        }
    }

    /// UI-SETUP: whether two players are enemies (MIL-SOL-3.1).
    pub fn are_enemies(&self, a: PlayerId, b: PlayerId) -> bool {
        if a == b {
            return false;
        }
        let team = |p: PlayerId| self.teams.get(&p).copied().unwrap_or(-1);
        !(team(a) != -1 && team(a) == team(b))
    }

    /// MIL-SOL-3.1: every military building's enemy distance, in the 11-tick
    /// pass, the only place that sets it. The player's list holds a military
    /// building from its placement as a site (MIL-SOL T24b), so the pass
    /// covers the sites too; a building finished between two passes takes its
    /// site's value ([`World::take_site_distance`]).
    fn update_enemy_distances(&mut self) {
        let occupied = self.occupied_military();
        for at in self.military_order() {
            self.set_enemy_distance(at, &occupied);
        }
        let sites: Vec<Point> = self
            .sites
            .keys()
            .copied()
            .filter(|&at| self.is_military_site(at))
            .collect();
        for at in sites {
            let owner = self.building_at(at).expect("a site's building").owner;
            let distance = self.distance_to_enemy(owner, at, &occupied);
            self.sites.get_mut(&at).expect("a site").enemy_distance = distance;
        }
    }

    /// A site of a military type that is not an upgrade (an upgraded
    /// building keeps its own record).
    fn is_military_site(&self, at: Point) -> bool {
        let Some(building) = self.building_at(at) else {
            return false;
        };
        let kind = &self.building_types[&building.building_type];
        (kind.territory_range > 0 || kind.explore_radius > 0)
            && !kind.warehouse
            && !self.military.contains_key(&at)
    }

    /// MIL-SOL-3.1 (T24a, T24b): a building finished between two passes keeps
    /// the value of the last pass over its site, and with it the started
    /// accumulator (MIL-PROM-3.3), until the next pass.
    pub(crate) fn take_site_distance(&mut self, at: Point, distance: i32) {
        if distance < 0 {
            return;
        }
        if let Some(m) = self.military.get_mut(&at) {
            if m.enemy_distance < 0 {
                m.accumulator = 0.0f32.bits();
                m.enemy_distance = distance;
            }
        }
    }

    /// The occupied military buildings that claim land, with their owners: the
    /// buildings an enemy distance is measured to (MIL-SOL-3.1).
    fn occupied_military(&self) -> Vec<(Point, PlayerId)> {
        self.military_order()
            .into_iter()
            .filter(|at| self.military[at].applied)
            .filter(|&at| {
                let b = self.building_at(at).expect("a building");
                self.building_types[&b.building_type].territory_range > 0
            })
            .map(|at| (at, self.building_at(at).expect("a building").owner))
            .collect()
    }

    /// MIL-SOL-3.1: the building's distance to the nearest enemy building of
    /// `occupied`; the headquarters keeps none.
    fn set_enemy_distance(&mut self, at: Point, occupied: &[(Point, PlayerId)]) {
        let building = *self.building_at(at).expect("a building");
        if self.is_headquarters_type(&building) {
            return;
        }
        let distance = self.distance_to_enemy(building.owner, at, occupied);
        let m = self.military.get_mut(&at).expect("military");
        if m.enemy_distance < 0 {
            // MIL-PROM-3.3: the first update starts the accumulator.
            m.accumulator = 0.0f32.bits();
        }
        m.enemy_distance = distance;
    }

    /// MIL-SOL-3.1: the distance from `at` to the nearest building of
    /// `occupied` whose owner is an enemy of `player`; 1000 if there is none.
    fn distance_to_enemy(
        &self,
        player: PlayerId,
        at: Point,
        occupied: &[(Point, PlayerId)],
    ) -> i32 {
        occupied
            .iter()
            .filter(|&&(_, owner)| self.are_enemies(player, owner))
            .map(|&(field, _)| grid::distance(at, field) as i32)
            .min()
            .unwrap_or(NO_ENEMY)
    }

    /// Soldiers a building wants (MIL-SOL-3.2).
    pub fn wanted_soldiers(&self, at: Point) -> u32 {
        let (Some(building), Some(m)) = (self.building_at(at), self.military.get(&at)) else {
            return 0;
        };
        let kind = &self.building_types[&building.building_type];
        if m.move_out {
            return u32::from(!m.applied);
        }
        let settings = self.military_settings(building.owner);
        let n = m.enemy_distance;
        let class = if n > FAR_ABOVE {
            2
        } else if n >= MEDIUM_FROM {
            1
        } else {
            0
        };
        let f = settings.allocation(class);
        let wanted = (f * kind.soldier_limit as f32 + 0.5).trunc() as i64;
        wanted.max(1) as u32
    }

    /// Every building asks for one more soldier or lets one go (MIL-SOL-4).
    fn allocate_soldiers(&mut self) {
        let Some(placeholder) = self.military_rules.soldiers[0] else {
            return;
        };
        for at in self.military_order() {
            let building = *self.building_at(at).expect("a building");
            if building.under_construction || self.is_headquarters_type(&building) {
                continue;
            }
            let kind = &self.building_types[&building.building_type];
            if kind.soldier_limit == 0 {
                continue;
            }
            let target = self.target_of(at).expect("a building");
            let player = building.owner;
            let wanted = i64::from(self.wanted_soldiers(at));
            let soldiers = self.military[&at].soldiers.len() as i64;
            let mut open = self.linked_requests(player, target) as i64;
            let mut d = wanted - soldiers - open;
            if d >= 1 {
                // 4.3: one request, whatever d is. A building can have several
                // open at once (R of 4.2), so the one-per-requester rule of
                // `request` does not apply.
                self.queue.push(Request {
                    player,
                    requester: Requester::Military(target),
                    profession: placeholder,
                    harbour: None,
                });
                // SIM-START-4.2: a request filed takes a number.
                self.new_number();
                continue;
            }
            // 4.4
            while d < 0 && open > 0 {
                self.cancel_linked_request(player, target);
                open -= 1;
                d += 1;
            }
            if d < 0 {
                // Step 2: the soldiers not present (MIL-SOL-2.4), in list
                // order: walking to it, going home after a short walk still
                // linked (TRN-FREE-6.3a), and those out on an attack or in a
                // fight.
                let away: Vec<(usize, Away)> = {
                    let m = &self.military[&at];
                    m.soldiers
                        .iter()
                        .copied()
                        .filter_map(|id| {
                            let s = self.settlers[id].as_ref()?;
                            if self.linked_home.get(&s.number) == Some(&target) {
                                return Some((id, Away::GoingHome));
                            }
                            match s.job {
                                // CAM-1.3: a script's soldier on his walk out
                                // and back is neither let go nor replaced.
                                SettlerJob::Garrison { .. } | SettlerJob::Placed { .. } => None,
                                SettlerJob::ToMilitary { .. } => Some((id, Away::Coming)),
                                _ => Some((id, Away::Errand)),
                            }
                        })
                        .collect()
                };
                for (id, away) in away {
                    if d >= 0 {
                        break;
                    }
                    match away {
                        // 6.3a: unlinked; he walks on home.
                        Away::GoingHome => self.unlink_home(id),
                        Away::Coming => self.release_soldier(at, id),
                        // He keeps his attack or fight and, with no link
                        // left when it ends, goes to a warehouse
                        // (MIL-ATK-4.4).
                        Away::Errand => {
                            if let Some(m) = self.military.get_mut(&at) {
                                m.soldiers.retain(|&s| s != id);
                            }
                        }
                    }
                    d += 1;
                }
            }
            if d < 0 && self.military[&at].cooldown == 0 {
                let present = self.present_ranks(at);
                let strong = self.military_settings(player).prefer_strong;
                // 4.5: with "prefer strong" the lowest rank leaves, first in
                // list order on equal rank; else the highest.
                let pick = if strong {
                    present.iter().min_by_key(|&&(_, r)| r)
                } else {
                    let best = present.iter().map(|&(_, r)| r).max();
                    present.iter().find(|&&(_, r)| Some(r) == best)
                };
                if let Some(&(id, _)) = pick {
                    self.release_soldier(at, id);
                    self.military.get_mut(&at).expect("military").cooldown = RELEASE_COOLDOWN;
                }
            }
        }
    }

    /// MIL-PROM-3.3: which coin order of `group` (order indices of one
    /// network, in list order) is served. MIL-PROM T14: every order whose building
    /// can use coins raises that building's accumulator, so a building with
    /// k open orders rises k times; an order is the best so far when its
    /// building's value after its raise is strictly higher than the best
    /// order's building's as it stands then.
    pub(crate) fn pick_coin_order(&mut self, group: &[usize]) -> Option<usize> {
        let mut best: Option<(Point, usize)> = None;
        for &i in group {
            let at = self.orders[i].target.at;
            if !self.can_use_coins(at) {
                continue;
            }
            let Some(m) = self.military.get_mut(&at) else {
                continue;
            };
            let mut value = m.accumulator();
            if m.enemy_distance > 0 {
                // ECO-TIME-5.1: every step is rounded to float32, the
                // reciprocal first and then the sum (3 x 1/30 > 1/10).
                let share = 1.0f32 / m.enemy_distance as f32;
                value += share;
            }
            m.accumulator = value.bits();
            let higher = match best {
                None => true,
                Some((b, _)) => value > self.military[&b].accumulator(),
            };
            if higher {
                best = Some((at, i));
            }
        }
        let (at, index) = best?;
        self.military.get_mut(&at).expect("military").accumulator = 0.0f32.bits();
        Some(index)
    }

    /// The promotion run (MIL-PROM-4.2).
    fn promote(&mut self) {
        let Some(coin) = self.roles.coin else { return };
        for at in self.military_order() {
            if !self.can_use_coins(at) || self.coins_in_store(at) == 0 {
                continue;
            }
            let mut promoted = [false; SOLDIER_RANKS];
            for (id, rank) in self.present_ranks(at) {
                if rank + 1 >= SOLDIER_RANKS || promoted[rank] {
                    continue;
                }
                let Some(next) = self.military_rules.soldiers[rank + 1] else {
                    continue;
                };
                promoted[rank] = true;
                // MIL-PROM-4.3. Health is kept (Q-060).
                self.settlers[id].as_mut().expect("a soldier").profession = next;
            }
            if let Some(list) = self.inputs.get_mut(&at) {
                if let Some(entry) = list.iter_mut().find(|(g, n)| *g == coin && *n > 0) {
                    entry.1 -= 1;
                    self.used(coin, 1);
                }
            }
        }
    }

    // ---- Commands (MIL-SOL-7) ----

    pub(crate) fn set_allocation(
        &mut self,
        player: PlayerId,
        class: u8,
        thousandths: u32,
    ) -> Result<(), Rejection> {
        if class > 2 || thousandths > MAX_FACTOR {
            return Err(Rejection::NoSuchSetting);
        }
        self.military_settings_mut(player).allocation[usize::from(class)] =
            (thousandths as f32 / 1000.0).bits();
        Ok(())
    }

    pub(crate) fn set_attack_strength(
        &mut self,
        player: PlayerId,
        thousandths: u32,
    ) -> Result<(), Rejection> {
        if thousandths > MAX_FACTOR {
            return Err(Rejection::NoSuchSetting);
        }
        self.military_settings_mut(player).attack = (thousandths as f32 / 1000.0).bits();
        Ok(())
    }

    pub(crate) fn set_defenders(
        &mut self,
        player: PlayerId,
        thousandths: u32,
    ) -> Result<(), Rejection> {
        if thousandths > MAX_FACTOR {
            return Err(Rejection::NoSuchSetting);
        }
        self.military_settings_mut(player).defenders = (thousandths as f32 / 1000.0).bits();
        Ok(())
    }

    fn own_military(
        &mut self,
        player: PlayerId,
        at: Point,
    ) -> Result<&mut MilitaryBuilding, Rejection> {
        let owned = self.building_at(at).is_some_and(|b| b.owner == player);
        if !owned {
            return Err(Rejection::NoBuilding);
        }
        self.military.get_mut(&at).ok_or(Rejection::NotMilitary)
    }

    pub(crate) fn toggle_coin_supply(
        &mut self,
        player: PlayerId,
        at: Point,
    ) -> Result<(), Rejection> {
        let m = self.own_military(player, at)?;
        m.coin_switch = !m.coin_switch;
        Ok(())
    }

    pub(crate) fn toggle_move_out(&mut self, player: PlayerId, at: Point) -> Result<(), Rejection> {
        let m = self.own_military(player, at)?;
        m.move_out = !m.move_out;
        Ok(())
    }

    pub(crate) fn set_castle_soldiers(
        &mut self,
        player: PlayerId,
        at: Point,
        rank: u8,
        amount: u32,
    ) -> Result<(), Rejection> {
        if usize::from(rank) >= SOLDIER_RANKS {
            return Err(Rejection::NoSuchSetting);
        }
        let headquarters = self
            .building_at(at)
            .is_some_and(|b| self.is_headquarters_type(b));
        let m = self.own_military(player, at)?;
        if !headquarters {
            return Err(Rejection::NotMilitary);
        }
        m.castle[usize::from(rank)] = amount;
        Ok(())
    }

    /// A soldier request names a building: wanted while it stands
    /// (ECO-REQ-2.3).
    pub(crate) fn soldier_request_wanted(&self, request: &Request) -> bool {
        match request.requester {
            Requester::Military(target) => self
                .target_building(target)
                .is_some_and(|b| !b.under_construction && self.military.contains_key(&target.at)),
            _ => false,
        }
    }
}
// The snapshot (docs/snapshot.md) of the types whose fields are private
// to this module.
crate::snap_struct!(Timers {
    distance,
    allocation,
    recruit,
    promotion
});

crate::snap_struct!(MilitarySettings {
    allocation,
    attack,
    defenders,
    prefer_strong,
    recruit_count
});
