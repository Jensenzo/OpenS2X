//! An attacker's own update: out of his building, to the target's door, waiting
//! on a field, taking the building and back home (MIL-ATK-4, 6.1).

use super::{AttackRecord, AttackStep, OffsetStep, Soldier};
use crate::float::Bits;
use crate::grid::{self, Point};
use crate::movement;
use crate::{Settler, SettlerJob, Target, World};

impl World {
    /// The attacker of `record` has made his step off the waiting field's point
    /// for his opponent and it has ended (MIL-ATK-6.1a).
    pub(super) fn offset_arrived(&self, record: &AttackRecord) -> bool {
        record
            .offset
            .is_some_and(|o| !o.back && o.walk.is_done(&self.terrain))
    }

    /// MIL-ATK-6.1a: a new step for the attacker of `record` on his waiting
    /// field `field`: one draw `d = draw mod 6`, one lattice step from the
    /// field's lattice point in lattice direction `d` (TRN-FREE-5.4's
    /// offset; off the map: no step). True when he has arrived at once.
    fn offset_start(&mut self, record: usize, field: Point) -> bool {
        let speed = self.settings.settler_speed;
        let sample = grid::field_sample(field);
        let d = (self.rng.draw() % 6) as usize;
        let (columns, rows) = self.terrain.sample_size();
        let to = grid::neighbour(sample, grid::Direction::ALL[d], columns, rows).unwrap_or(sample);
        let walk = movement::LatticeWalk::new(&self.terrain, speed, sample, to);
        let arrived = walk.is_done(&self.terrain);
        self.attackers[record].offset = Some(OffsetStep { walk, back: false });
        arrived
    }

    /// MIL-ATK-6.1a: the attacker of `record` leaves his offset point: the walk
    /// back to the field's point (12 ticks on level ground). False when he
    /// stands on the point (no walk).
    fn offset_back(&mut self, record: usize, field: Point) -> bool {
        let speed = self.settings.settler_speed;
        let sample = grid::field_sample(field);
        let Some(o) = self.attackers[record].offset else {
            return false;
        };
        let (at, ..) = o.walk.position(&self.terrain);
        if at == sample {
            self.attackers[record].offset = None;
            return false;
        }
        self.attackers[record].offset = Some(OffsetStep {
            walk: movement::LatticeWalk::new(&self.terrain, speed, at, sample),
            back: true,
        });
        true
    }

    /// MIL-ATK-6.1a: one tick of a walk on the offset lattice step; true in
    /// the tick it ends.
    fn offset_advance(&mut self, record: usize) -> bool {
        let speed = self.settings.settler_speed;
        let Some(mut o) = self.attackers[record].offset else {
            return false;
        };
        if o.walk.is_done(&self.terrain) {
            return false;
        }
        o.walk.advance(&self.terrain, speed);
        self.attackers[record].offset = Some(o);
        o.walk.is_done(&self.terrain)
    }

    /// MIL-ATK-2.3: a game saved before snapshot format 84 took an attacker off
    /// his home building's soldier list at the sending. Each attacker whose
    /// home still stands is put back at the end of its list, in settler order,
    /// so the home counts him again and he comes back to it
    /// (`docs/snapshot.md`).
    pub(crate) fn attackers_back_on_their_lists(&mut self) {
        for id in 0..self.settlers.len() {
            let Some(SettlerJob::Attack { home, .. }) = self.settlers[id].as_ref().map(|s| &s.job)
            else {
                continue;
            };
            let home = *home;
            if self.target_building(home).is_none() {
                continue;
            }
            if let Some(m) = self.military.get_mut(&home.at) {
                if !m.soldiers.contains(&id) {
                    m.soldiers.push(id);
                }
            }
        }
    }

    /// The attacker ends its errand and walks home (MIL-ATK-4.4).
    pub(crate) fn attacker_goes_home(
        &mut self,
        settler: &mut Settler,
        number: usize,
        home: Target,
        health: u32,
    ) {
        self.attackers.retain(|r| r.soldier != number);
        // With his errand over and no home link (released, or the building
        // gone) he has no link left and is sent home in this tick, by the
        // whole of going home: the steps before the home search, then every
        // try of the search (MIL-ATK-4.4 T55, MIL-SOL-4.4, TRN-FREE-6.4a).
        if !self.linked_to_home(home, number) {
            self.start_leaving(settler);
            return;
        }
        let at_door = settler.walker.at == home.at && !settler.walker.is_walking();
        if at_door {
            self.rejoin(settler, number, home, health);
            return;
        }
        // MIL-ATK T32, T52: wherever he starts, to his building's flag first.
        if self.walk_home_to_flag(settler, home) {
            settler.job = SettlerJob::Attack {
                home,
                health,
                step: AttackStep::Home,
            };
        } else {
            // No walk to his building's flag: sent home the same way (MIL-ATK T55).
            self.leave_home_list(home, number);
            self.start_leaving(settler);
        }
    }

    /// The attacker's own update.
    pub(crate) fn attack_job(
        &mut self,
        settler: &mut Settler,
        number: usize,
        home: Target,
        health: u32,
        step: AttackStep,
    ) {
        let me = Soldier {
            number,
            home,
            health,
        };
        if health == 0 {
            self.attacker_dies(settler, me);
            return;
        }
        let Some(record) = self.attackers.iter().position(|r| r.soldier == number) else {
            self.attacker_without_record(settler, me, step);
            return;
        };
        let record = self.drop_lost_opponent(record);
        match step {
            AttackStep::Leaving => self.attacker_leaves(settler, me, record),
            AttackStep::Walking => self.attacker_walks(settler, me, record),
            AttackStep::Meeting => self.attacker_walks_to_meeting(settler, me, record),
            AttackStep::Arrived => self.attacker_arrived(settler, me, record),
            AttackStep::Waiting => self.attacker_waits(settler, me, record),
            AttackStep::Capturing => self.attacker_captures(settler, me, record),
            AttackStep::Home | AttackStep::In => {
                if !settler.walker.is_walking() {
                    self.attackers.retain(|r| r.soldier != number);
                    self.rejoin(settler, number, home, health);
                }
            }
        }
    }

    /// A soldier at 0 dies in his own update and leaves his home's list
    /// (MIL-ATK-2.3, 6.6). He dies where he stands, on his offset step's sample
    /// if he has made one (MIL-ATK-6.1a).
    fn attacker_dies(&mut self, settler: &mut Settler, me: Soldier) {
        let stand = self
            .attackers
            .iter()
            .find(|r| r.soldier == me.number)
            .and_then(|r| r.offset)
            .map(|o| o.walk.position(&self.terrain).0)
            .filter(|&at| at != grid::field_sample(settler.walker.at));
        self.attackers.retain(|r| r.soldier != me.number);
        self.leave_home_list(me.home, me.number);
        self.dies_in_duel(settler, stand);
    }

    /// An attacker whose errand is over, his record gone: he is on his way home,
    /// or starts it now (MIL-ATK-4.4).
    fn attacker_without_record(&mut self, settler: &mut Settler, me: Soldier, step: AttackStep) {
        let Soldier {
            number,
            home,
            health,
        } = me;
        let walking = settler.walker.is_walking();
        // In the building his return ends in this update, at a castle when his
        // walk to the door field has ended.
        if step == AttackStep::In {
            if !walking {
                self.rejoin(settler, number, home, health);
            }
            return;
        }
        // The walk home's step into the building ended in this update: he is
        // still returning.
        if step == AttackStep::Home
            && !walking
            && settler.walker.at == home.at
            && self.linked_to_home(home, number)
        {
            self.stepped_in_home(settler, home);
            settler.job = me.attacks(AttackStep::In);
            return;
        }
        // With no home link left on the way (released, or the building gone) he
        // goes to a warehouse in this tick.
        let walking_home = step == AttackStep::Home && walking;
        if !walking_home || !self.linked_to_home(home, number) {
            self.attacker_goes_home(settler, number, home, health);
        }
    }

    /// A defender that fell or left the pair is no longer the attacker's
    /// opponent. A survivor's record goes back to the end of the attackers' list
    /// (MIL-ATK-6.3b). Where the record is now.
    fn drop_lost_opponent(&mut self, record: usize) -> usize {
        let r = &self.attackers[record];
        let pair_holds = r
            .opponent
            .is_none_or(|o| self.defender_pairs_with(o, r.soldier));
        if pair_holds {
            return record;
        }
        let mut r = self.attackers.remove(record);
        let back = if r.paired > 0 {
            self.attackers.len()
        } else {
            record
        };
        r.opponent = None;
        r.paired = 0;
        self.attackers.insert(back, r);
        back
    }

    /// Whether the attacker's target is gone; if so he turns home (MIL-ATK-4.4).
    fn target_lost(&mut self, settler: &mut Settler, me: Soldier, target: Target) -> bool {
        let lost = self.target_building(target).is_none();
        if lost {
            self.attacker_goes_home(settler, me.number, me.home, me.health);
        }
        lost
    }

    /// On his building's field or a castle's door field, until the building lets
    /// him out; then through his own flag first (MIL-ATK-4.1a). To a meeting
    /// field an interception gave him he walks outside his wait job, else to the
    /// target's door, its flag (MIL-ATK-4.2).
    fn attacker_leaves(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        if settler.timer > 0 || !self.leave_building(me.home, me.number) {
            return;
        }
        let AttackRecord { target, field, .. } = self.attackers[record];
        if self.target_lost(settler, me, target) {
            return;
        }
        let walking = if field.is_some() {
            AttackStep::Meeting
        } else {
            AttackStep::Walking
        };
        if let Some(flag) = self.own_flag_step(settler, me.home) {
            settler.walker.walk([flag]);
            settler.job = me.attacks(walking);
            return;
        }
        let to = field.unwrap_or_else(|| self.attack_door(target));
        if self.walk_to(settler, to) {
            settler.job = me.attacks(walking);
        }
    }

    /// On his way to the target's door, or to the waiting field he was given
    /// there.
    fn attacker_walks(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let AttackRecord { target, field, .. } = self.attackers[record];
        if settler.walker.is_walking()
            || self.target_lost(settler, me, target)
            || self.on_to_own_flag(settler, me.home)
        {
            return;
        }
        match field {
            Some(f) if settler.walker.at == f => {
                // Paired, he begins his wait with his offset step and arrives
                // (6.1) when it ends; unpaired he stands on the point
                // (MIL-ATK-6.1a).
                settler.job = me.attacks(AttackStep::Waiting);
                if self.attackers[record].opponent.is_some() && self.offset_start(record, f) {
                    self.under_attack(target);
                }
            }
            Some(f) => {
                self.walk_to(settler, f);
            }
            None => {
                let door = self.attack_door(target);
                let at = settler.walker.at;
                if at == self.flag_of(me.home.at) && at != door {
                    // On his own flag, towards the target from there, in this
                    // tick (MIL-ATK-4.1a).
                    self.walk_to(settler, door);
                } else {
                    self.attacker_at_door(settler, me, record);
                }
            }
        }
    }

    /// On his way to the meeting field an interception gave him. In the update he
    /// arrives he only becomes waiting: no check, no draw, no step (MIL-ATK-6.1a).
    fn attacker_walks_to_meeting(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let AttackRecord { target, field, .. } = self.attackers[record];
        if settler.walker.is_walking()
            || self.target_lost(settler, me, target)
            || self.on_to_own_flag(settler, me.home)
        {
            return;
        }
        match field {
            Some(f) if settler.walker.at == f => settler.job = me.attacks(AttackStep::Arrived),
            // From his own flag on to the field (MIL-ATK-4.1a).
            Some(f) => {
                self.walk_to(settler, f);
            }
            // The meeting field gone: towards the target's door.
            None => self.walk_to_door(settler, me, target),
        }
    }

    /// The attacker sets out for the target's door.
    fn walk_to_door(&mut self, settler: &mut Settler, me: Soldier, target: Target) {
        let door = self.attack_door(target);
        if self.walk_to(settler, door) {
            settler.job = me.attacks(AttackStep::Walking);
        }
    }

    /// The update after his arrival on a meeting field: the checks of
    /// MIL-ATK-4.4. Paired, his wait job starts (its walk over at once) and its
    /// next update makes the draw and the step (MIL-ATK-6.1a).
    fn attacker_arrived(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let target = self.attackers[record].target;
        if self.target_building(target).is_none() {
            self.attackers[record].offset = None;
            self.attacker_goes_home(settler, me.number, me.home, me.health);
            return;
        }
        // The pairing gives no hold (MIL-ATK-3.2): his check looks for his
        // opponent by 5.1 in the interceptors' send order. Another than his
        // partner unlinks the partner, whose meeting field then counts as taken
        // (4.3).
        let partner = self.attackers[record].opponent;
        if let Some(id) = self.arrival_interceptor(target, me.number) {
            if Some(id) != partner {
                if let Some(p) = partner {
                    self.unlink_interceptor(p, me.number);
                }
                self.pair_waiting_interceptor(record, id);
            }
        }
        if self.attackers[record].opponent.is_none() {
            if self.can_take(target, settler.player) {
                self.leave_field_for_door(settler, me, record);
                return;
            }
            self.find_opponent(record, settler.player);
        }
        settler.job = me.attacks(AttackStep::Waiting);
        if self.attackers[record].opponent.is_some() {
            self.wait_start_search(settler, record);
        }
    }

    /// The target can be taken: the attacker gives up his field and walks to its
    /// door.
    fn leave_field_for_door(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let r = &mut self.attackers[record];
        r.field = None;
        r.offset = None;
        let target = r.target;
        self.walk_to_door(settler, me, target);
    }

    /// Standing on his field: the checks of MIL-ATK-4.4 in their order, and,
    /// paired, his step off the field's point or the walk of it (MIL-ATK-6.1a).
    fn attacker_waits(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        if self.attacker_steps_back(record) {
            return;
        }
        let target = self.attackers[record].target;
        if self.target_building(target).is_none() {
            self.attackers[record].offset = None;
            self.attacker_goes_home(settler, me.number, me.home, me.health);
            return;
        }
        if self.attackers[record].opponent.is_none() {
            if self.can_take(target, settler.player) {
                self.leave_field_for_door(settler, me, record);
                return;
            }
            // Paired here, his wait job starts: the draw and the step in its next
            // update.
            self.find_opponent(record, settler.player);
            if self.attackers[record].opponent.is_some() {
                self.wait_start_search(settler, record);
            }
            return;
        }
        if let Some(f) = self.attackers[record].field {
            let arrived = match self.attackers[record].offset {
                None => self.offset_start(record, f),
                Some(_) => self.offset_advance(record),
            };
            if arrived {
                self.under_attack(target);
            }
        }
    }

    /// Off his field's point without an opponent, or with his target gone, the
    /// attacker walks back to it first and chooses nothing until that step has
    /// ended (MIL-ATK-6.1a). The update the step back ends only makes him a
    /// waiting attacker on the point; he chooses in his next update. Whether this
    /// update was that walk's.
    fn attacker_steps_back(&mut self, record: usize) -> bool {
        let r = &self.attackers[record];
        let (Some(field), Some(offset)) = (r.field, r.offset) else {
            return false;
        };
        if offset.back {
            if self.offset_advance(record) {
                self.attackers[record].offset = None;
            }
            return true;
        }
        let leaving = r.opponent.is_none() || self.target_building(r.target).is_none();
        leaving && self.offset_back(record, field)
    }

    /// On the target's door he tests the condition again. Holding, he takes the
    /// building or enters an own one, else he stays and tests in his next update
    /// (MIL-CON-1.2, 2, 3.1).
    fn attacker_captures(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let target = self.attackers[record].target;
        if !self.target_lost(settler, me, target) && self.can_take(target, settler.player) {
            self.take_building(settler, me.number, record, me.home, me.health);
        }
    }

    /// MIL-ATK-4.2: the door an attacker walks to: the field of the target's
    /// flag (its building's field when it has none).
    pub(super) fn attack_door(&self, target: Target) -> Point {
        self.target_flag(target).unwrap_or(target.at)
    }

    /// Starts the wait job of an attacker standing on a field who has just been
    /// paired by the checks of MIL-ATK-4.4 (MIL-ATK-4.3).
    fn wait_start_search(&mut self, settler: &mut Settler, record: usize) {
        // The field may be a meeting field or a waiting field where he stood
        // unpaired. The job clears his field and searches again from where he
        // stands, leaving out his new opponent's records. If it finds the field he
        // stands on, nothing changes; if it finds another, he walks there and
        // makes his offset step on arriving (6.1a), as an attacker paired at the
        // door does.
        let at = settler.walker.at;
        let kept = self.attackers[record].field;
        self.attackers[record].field = None;
        let number = self.attackers[record].soldier;
        let Some(field) = self.free_field(at, Some(number)) else {
            self.attackers[record].field = kept;
            return;
        };
        self.attackers[record].field = Some(field);
        if field == at {
            return;
        }
        self.attackers[record].offset = None;
        if self.walk_to(settler, field) {
            if let SettlerJob::Attack { home, health, .. } = settler.job {
                settler.job = SettlerJob::Attack {
                    home,
                    health,
                    step: AttackStep::Walking,
                };
            }
        }
    }

    /// The attacker has reached the target's door (MIL-ATK-4.2).
    fn attacker_at_door(&mut self, settler: &mut Settler, me: Soldier, record: usize) {
        let target = self.attackers[record].target;
        // MIL-CON-1.2: arriving with the condition holding he only turns to
        // capturing; the take-over in his next update.
        if self.can_take(target, settler.player) {
            settler.job = me.attacks(AttackStep::Capturing);
            return;
        }
        let Some(field) = self.free_field(settler.walker.at, Some(me.number)) else {
            return;
        };
        self.attackers[record].field = Some(field);
        self.attackers[record].offset = None;
        self.find_opponent(record, settler.player);
        self.walk_to(settler, field);
        settler.job = me.attacks(AttackStep::Walking);
    }

    /// Where an attacker stands on the height lattice while he makes or has
    /// made his step off his waiting field's point (MIL-ATK-6.1a).
    pub(crate) fn attacker_fine_position(&self, settler: &Settler) -> Option<crate::FinePosition> {
        if !matches!(
            settler.job,
            SettlerJob::Attack {
                step: AttackStep::Waiting,
                ..
            }
        ) {
            return None;
        }
        let record = self.attackers.iter().find(|r| {
            self.settlers
                .get(r.soldier)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| s.number == settler.number)
        })?;
        let offset = record.offset?;
        let (at, next, progress) = offset.walk.position(&self.terrain);
        Some(crate::FinePosition {
            at,
            next,
            progress_bits: progress.bits(),
            facing: next.map(|n| movement::direction_toward(at, n)),
        })
    }
}
