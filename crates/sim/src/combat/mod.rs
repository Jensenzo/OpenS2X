//! Attacks and combat (`specs/MIL-attack-combat.md`): the attack order and
//! the soldiers it sends, interceptors, defenders coming out of the target,
//! and the duel. What happens when the target falls is `conquest.rs`.
//!
//! The steps of an errand and the attacker records are here, with what attackers
//! and defenders share: leaving a building, walking and coming home.

mod attack;
mod defend;
mod duel;
mod interceptors;
mod orders;
mod restore;

use crate::grid::{self, Point};
use crate::military::RELEASE_COOLDOWN;
use crate::movement;
use crate::{Settler, SettlerJob, Target, World};

pub use duel::Duel;

#[cfg(test)]
pub(crate) use interceptors::interceptor_count;
#[cfg(test)]
pub(crate) use orders::{dialog_count, COUNT_FRACTIONS};

/// MIL-ATK-6.1, UI-GAME-11.1: the newest attack message is refreshed, not
/// repeated, while its timer still has at least 540 of its 600 units (at most
/// 60 units, 3600 ticks, old).
const MESSAGE_REFRESH_TIMER: u64 = 540;
/// MIL-ATK-4.1: a soldier switched to an errand in tick c leaves in tick
/// c + 1; its own timer runs down once in tick c already.
const LEAVE_DELAY: u32 = 2;

pub(crate) const UNDER_ATTACK: &str = "You are under attack!";

/// Where an attacker is in its errand.
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackStep {
    /// Still on its building's door field, waiting for the release
    /// cooldown (MIL-ATK-4.1).
    Leaving,
    /// Walking to the meeting field, or, without one, to the target's door
    /// (MIL-ATK-4.2).
    Walking,
    /// Standing on its field, checking each tick (MIL-ATK-4.4).
    Waiting,
    /// Walking back to the building it came from.
    Home,
    /// Walking to the meeting field an interception gave him (MIL-ATK-3.3,
    /// 4.2), not inside his wait job (MIL-ATK-6.1a).
    Meeting,
    /// MIL-ATK-6.1a: standing on that meeting field, a waiting attacker not yet
    /// in his wait job; his next update makes the checks of MIL-ATK-4.4.
    Arrived,
    /// MIL-ATK-4.4: his walk home's step into the building has ended; his
    /// return ends in his next update (at a castle: when his walk on to the
    /// door field ends).
    In,
    /// MIL-CON-1.2: on the target's door with the condition holding; he takes
    /// the building (or enters an own one) in his next update the condition
    /// holds.
    Capturing,
}

/// Where a soldier sent against an attacker is.
///
/// Internal state of the simulation: views read [`crate::view`] instead
/// (`docs/api.md`); this type may change in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefendStep {
    Leaving,
    /// Walking to the attacker's field.
    Out,
    /// Standing on it.
    Waiting,
    /// Walking back to its building: to its flag, then the step in
    /// (MIL-ATK-4.4).
    Back,
    /// MIL-ATK-6.6: his fight job saw the pair gone and ended; he acts (defense
    /// wait, or home) in his next update.
    Ended,
    /// MIL-ATK-5.3: the target's own soldier, paired, idle inside until his
    /// attacker stands on the target's flag field or has arrived; then
    /// wait-for-leave (`Leaving`).
    Held,
    /// MIL-ATK-4.4: as [`AttackStep::In`].
    In,
    /// MIL-ATK-5.3 an interceptor's first walk (T42): walking to his meeting
    /// field (MIL-ATK-3.3), not with his Defend job; in the update it ends he
    /// turns to defense wait and does nothing more.
    Meeting,
}

/// The attacker record (MIL-ATK-2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttackRecord {
    /// The attacking soldier (settler id).
    pub soldier: usize,
    pub target: Target,
    /// MIL-ATK-6.2: the round counter; even, the attacker strikes.
    pub counter: u32,
    /// The meeting field (MIL-ATK-3.3) or waiting field (MIL-ATK-4.3).
    pub field: Option<Point>,
    /// The defender or interceptor it is paired with (settler id).
    pub opponent: Option<usize>,
    /// The last round scored a hit (MIL-ATK-6.3).
    pub hit: bool,
    /// His step off the waiting field's lattice point (MIL-ATK-6.1a).
    pub offset: Option<OffsetStep>,
    /// MIL-ATK-6.3b: when the pair became complete (both soldiers arrived), in
    /// the order pairs do (larger is newer; 0 until then): the order of the
    /// pairs' rounds.
    pub paired: u64,
}

/// MIL-ATK-6.1a: an attacker's step from his waiting field's lattice point
/// one lattice step in a drawn direction, or back to the point before a new
/// one.
///
/// Internal state of the simulation (`docs/api.md`); this type may change
/// in any release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffsetStep {
    /// The lattice walk, samples `from` to `to`.
    pub walk: movement::LatticeWalk,
    /// Walking back to the field's point (his opponent gone).
    pub back: bool,
}

/// A soldier in his own update.
#[derive(Clone, Copy)]
struct Soldier {
    /// His settler id.
    number: usize,
    /// The building he belongs to.
    home: Target,
    health: u32,
}

impl Soldier {
    /// The job of an attacker at `step` of his errand.
    fn attacks(self, step: AttackStep) -> SettlerJob {
        SettlerJob::Attack {
            home: self.home,
            health: self.health,
            step,
        }
    }
}

impl World {
    /// The attacker records, in sending order.
    pub fn attack_records(&self) -> &[AttackRecord] {
        &self.attackers
    }

    /// The walk out of a soldier on his building's field: one step to its own
    /// flag, as any settler leaving the building makes it (MIL-ATK-4.1a).
    fn own_flag_step(&self, settler: &Settler, home: Target) -> Option<Point> {
        // It starts at progress 0 in the tick he leaves and ends on the flag's
        // point, the excess dropped; his next walk is planned from the flag. A
        // castle's soldier stands on its door field (MIL-SOL-6.5): his first step
        // goes to the castle's field, and the one to the flag follows there as a
        // walk of its own (`World::on_to_own_flag`). `None` when he stands
        // elsewhere or the building is gone.
        self.target_building(home)?;
        if settler.walker.at != home.at {
            return (self.warehouses.contains_key(&home.at)
                && settler.walker.at == self.door_field(home.at))
            .then_some(home.at);
        }
        let flag = self.flag_of(home.at);
        (grid::distance(home.at, flag) == 1).then_some(flag)
    }

    /// The soldier's step from his castle's door field onto the castle's field
    /// ended in this update: on to its flag (MIL-ATK-4.1a).
    fn on_to_own_flag(&self, settler: &mut Settler, home: Target) -> bool {
        if settler.walker.at != home.at || !self.warehouses.contains_key(&home.at) {
            return false;
        }
        let step = self.own_flag_step(settler, home);
        settler.walker.walk(step);
        step.is_some()
    }

    /// MIL-ATK-4.1: the home building lets one soldier out per 40 ticks.
    /// MIL-SOL-4.4: a soldier with no home link (released, or the building
    /// gone) skips the cooldown and sets none.
    fn leave_building(&mut self, home: Target, number: usize) -> bool {
        if !self.linked_to_home(home, number) {
            return true;
        }
        match self.military.get_mut(&home.at) {
            Some(m) if m.cooldown > 0 => false,
            Some(m) => {
                m.cooldown = RELEASE_COOLDOWN;
                true
            }
            None => true,
        }
    }

    /// "You are under attack!" at the target, unless the newest one within one
    /// field still has a timer of at least 540 units: that one is reset to 600
    /// instead (MIL-ATK-6.1, UI-GAME-11.1).
    pub(crate) fn under_attack(&mut self, target: Target) {
        use crate::requests::{MESSAGE_TICKS, TICKS_PER_TIMER_UNIT};
        let Some(owner) = self.target_building(target).map(|b| b.owner) else {
            return;
        };
        let now = self.tick;
        let newest = self.messages.iter_mut().rev().find(|m| {
            m.player == owner
                && m.text == UNDER_ATTACK
                && crate::grid::distance(m.at, target.at) <= 1
        });
        let young = newest.filter(|m| {
            m.until.saturating_sub(now) >= MESSAGE_REFRESH_TIMER * TICKS_PER_TIMER_UNIT
        });
        match young {
            Some(message) => message.until = now + MESSAGE_TICKS,
            None => self.messages.push(crate::Message {
                tick: now,
                player: owner,
                at: target.at,
                text: UNDER_ATTACK,
                until: now + MESSAGE_TICKS,
                building: self.building_at(target.at).map(|b| b.building_type),
                ship: None,
            }),
        }
    }

    /// MIL-ATK-4.4: the walk home of a soldier: a free walk to his building's
    /// flag; on its point, in the update he reaches it, the step into the
    /// building (at progress 0). False if no walk starts.
    fn walk_home_to_flag(&mut self, settler: &mut Settler, home: Target) -> bool {
        let flag = self.flag_of(home.at);
        if settler.walker.at == flag {
            settler.walker.walk([home.at]);
            return true;
        }
        self.walk_to(settler, flag)
    }

    /// MIL-ATK-4.4: the walk home's step into the building on `home` ended in
    /// this update. At a building that is no warehouse his return ends in his
    /// next update; at a castle (a warehouse, its soldiers on its door field,
    /// MIL-SOL-6.5) the walk on to the door field starts now at progress 0, and
    /// his return ends in the update it ends.
    fn stepped_in_home(&self, settler: &mut Settler, home: Target) {
        if self.warehouses.contains_key(&home.at) {
            let door = self.door_field(home.at);
            if door != home.at {
                settler.walker.walk([door]);
            }
        }
    }

    /// The soldier `settler` walks to `to`; false if no walk starts.
    fn walk_to(&mut self, settler: &mut Settler, to: Point) -> bool {
        match self.free_walk(settler.walker.at, to, 0) {
            Some(walk) => {
                settler.walker.walk(walk);
                true
            }
            None => false,
        }
    }

    /// MIL-ATK-2.3, MIL-SOL-4.4: whether the soldier `number` is still on the
    /// soldier list of his home building, the building standing (not released
    /// by it).
    pub(crate) fn linked_to_home(&self, home: Target, number: usize) -> bool {
        self.target_building(home).is_some()
            && self
                .military
                .get(&home.at)
                .is_some_and(|m| m.soldiers.contains(&number))
    }

    /// MIL-ATK-2.3: the soldier `number` leaves the list of the building
    /// `home` (he fell, or entered another building).
    pub(crate) fn leave_home_list(&mut self, home: Target, number: usize) {
        if self.target_building(home).is_none() {
            return;
        }
        if let Some(m) = self.military.get_mut(&home.at) {
            m.soldiers.retain(|&s| s != number);
        }
    }

    /// A soldier is back at the door of the building it came from: still
    /// on its list, he is present again at once, with no test of the wanted
    /// number (MIL-SOL-4.4); released by it, or with the building gone, he goes
    /// home to a warehouse.
    fn rejoin(&mut self, settler: &mut Settler, number: usize, home: Target, health: u32) {
        let own = self
            .target_building(home)
            .is_some_and(|b| b.owner == settler.player && !b.under_construction)
            && self.linked_to_home(home, number);
        if own {
            settler.job = SettlerJob::Garrison {
                target: home,
                health,
                heal: 0,
            };
        } else {
            self.leave_home_list(home, number);
            self.plan_home_excluding(settler, None);
        }
    }

    /// Attackers are reported at the building on `at` (MIL-SOL-6.2).
    pub(crate) fn has_attackers(&self, at: Point) -> bool {
        self.attackers.iter().any(|r| r.target.at == at)
    }
}
