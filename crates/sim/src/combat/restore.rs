//! The fights of a save of the original go on (FMT-SAV-3.7a).

use super::{AttackRecord, AttackStep, DefendStep, OffsetStep, Soldier};
use crate::grid::{self, Point};
use crate::movement::{LatticeWalk, Walker};
use crate::{RestoreReport, RestoredFight, SettlerJob, World};

impl World {
    /// The fights of a save go on where they stood, in the next military update
    /// (FMT-SAV-3.7a).
    pub(crate) fn restore_fights(&mut self, fights: &[RestoredFight], report: &mut RestoreReport) {
        // The restore has seated each attacker among his home's soldiers, where
        // the save lists him (3.4a). He stays on that list (MIL-ATK-2.3) and is
        // out on his errand again with his record: target, saved round counter,
        // waiting field and pending hit.
        //
        // A fighting pair stands on the record's field, the defender on its point
        // and the attacker on his saved sample, one lattice step off it
        // (MIL-ATK-6.1a). The opponent is out of his own building as a defender,
        // still among its soldiers. An attacker who waits (state 20) stands at his
        // field; one walking on to a new waiting field (state 18 without an
        // opponent) walks there from his field. The records keep the save's order,
        // duels first.
        for fight in fights {
            if self.restore_fight(fight) {
                report.fights += 1;
            } else {
                report.fights_skipped += 1;
            }
        }
    }

    /// The garrison soldier with saved number `number` of the building on
    /// `home`, and his health.
    fn seated(&self, number: u32, home: Point) -> Option<(usize, u32)> {
        self.military.get(&home)?.soldiers.iter().find_map(|&id| {
            let s = self.settlers.get(id)?.as_ref()?;
            match s.job {
                SettlerJob::Garrison { health, .. } if s.number == number => Some((id, health)),
                _ => None,
            }
        })
    }

    /// Whether the fight goes on.
    fn restore_fight(&mut self, fight: &RestoredFight) -> bool {
        // Every field of the record on the map (a damaged save).
        let on_map = [
            Some(fight.attacker_at),
            fight.field,
            fight.opponent.map(|o| o.at),
        ]
        .into_iter()
        .flatten()
        .all(|f| self.terrain.contains(f));
        if !on_map {
            return false;
        }
        self.restore_checked_fight(fight).is_some()
    }

    /// The record and its two soldiers; none when one of them, his building or the
    /// target is not there.
    fn restore_checked_fight(&mut self, fight: &RestoredFight) -> Option<()> {
        let target = self.target_of(fight.target)?;
        let home = self.target_of(fight.attacker_home)?;
        self.target_building(target)?;
        let (attacker, health) = self.seated(fight.attacker, fight.attacker_home)?;
        let opponent = match &fight.opponent {
            Some(o) => {
                let (number, health) = self.seated(o.number, o.home)?;
                let home = self.target_of(o.home)?;
                let them = Soldier {
                    number,
                    home,
                    health,
                };
                Some((them, o))
            }
            None => None,
        };
        let me = Soldier {
            number: attacker,
            home,
            health,
        };
        let duel_field = fight.field.filter(|_| fight.fighting && opponent.is_some());
        let stands = duel_field
            .or(fight.field.filter(|_| fight.attacker_state == 20))
            .unwrap_or(fight.attacker_at);
        self.restore_attacker(me, stands, fight.field);
        if let Some((them, o)) = opponent {
            let job = |step| SettlerJob::Defend {
                home: them.home,
                health: them.health,
                step,
                opponent: Some(attacker),
                intercept: o.intercept,
                defends: o.intercept.then_some(target),
                // FMT-SAV-3.7a: the original's save gives no meeting field
                // here (as an older game of ours), nor the send order.
                meeting: None,
                sent: 0,
            };
            self.restore_opponent(them.number, job, duel_field, (o.at, fight.field));
        }
        let paired = opponent.is_some();
        let offset = self.restored_offset(fight, stands, paired);
        // A loaded pair keeps the save's order (MIL-ATK-6.3b).
        let pairing = if paired { self.next_pairing() } else { 0 };
        self.attackers.push(AttackRecord {
            soldier: attacker,
            target,
            counter: fight.counter,
            field: fight.field,
            opponent: opponent.map(|(them, _)| them.number),
            hit: fight.hit,
            offset,
            paired: pairing,
        });
        Some(())
    }

    /// The attacker on `stands`, at his field or on his way to it. He stays on his
    /// home's list (MIL-ATK-2.3), where the save lists him (FMT-SAV-3.4a).
    fn restore_attacker(&mut self, me: Soldier, stands: Point, field: Option<Point>) {
        let mut settler = self.settlers[me.number].take().expect("seated");
        settler.walker = Walker::new(stands);
        settler.timer = 0;
        let step = match field {
            Some(f) if f == stands => AttackStep::Waiting,
            Some(f) => {
                self.walk_to(&mut settler, f);
                AttackStep::Walking
            }
            None => AttackStep::Walking,
        };
        settler.job = me.attacks(step);
        self.settlers[me.number] = Some(settler);
    }

    /// The attacker's opponent with the `job` made for his step. In a duel he stands
    /// on its field; paired but not fighting yet he walks from his own field `at`
    /// to the attacker's, `field`.
    fn restore_opponent(
        &mut self,
        id: usize,
        job: impl FnOnce(DefendStep) -> SettlerJob,
        duel_field: Option<Point>,
        (at, field): (Point, Option<Point>),
    ) {
        let mut settler = self.settlers[id].take().expect("seated");
        settler.walker = Walker::new(duel_field.unwrap_or(at));
        settler.timer = 0;
        let step = if duel_field.is_some() || field == Some(at) {
            DefendStep::Waiting
        } else {
            if let Some(f) = field {
                self.walk_to(&mut settler, f);
            }
            DefendStep::Out
        };
        settler.job = job(step);
        self.settlers[id] = Some(settler);
    }

    /// An attacker on his field but off its lattice point stands on his saved
    /// sample: paired, his step made; without an opponent, he walks back to the
    /// point (FMT-SAV-3.7a, MIL-ATK-6.1a).
    fn restored_offset(
        &self,
        fight: &RestoredFight,
        stands: Point,
        paired: bool,
    ) -> Option<OffsetStep> {
        let field = fight.field.filter(|&f| f == stands)?;
        let point = grid::field_sample(field);
        let at = fight.attacker_sample.filter(|&at| at != point)?;
        let speed = self.settings.settler_speed;
        if !paired {
            let walk = LatticeWalk::new(&self.terrain, speed, at, point);
            return Some(OffsetStep { walk, back: true });
        }
        let mut walk = LatticeWalk::new(&self.terrain, speed, point, at);
        walk.done = walk.steps(&self.terrain).len() as u32;
        walk.progress_bits = 0;
        Some(OffsetStep { walk, back: false })
    }
}
