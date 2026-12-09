//! The duel: its rounds, its blows and the dead (MIL-ATK-6).

use super::{AttackRecord, AttackStep, DefendStep};
use crate::grid::Point;
use crate::trace::Action;
use crate::{Settler, SettlerJob, World};

pub(super) fn health_of(settler: &Settler) -> Option<u32> {
    match settler.job {
        SettlerJob::Attack { health, .. }
        | SettlerJob::Defend { health, .. }
        | SettlerJob::Garrison { health, .. }
        | SettlerJob::ToMilitary { health, .. } => Some(health),
        SettlerJob::Placed { health, .. } => health,
        _ => None,
    }
}

fn health_mut(settler: &mut Settler) -> Option<&mut u32> {
    match &mut settler.job {
        SettlerJob::Attack { health, .. } | SettlerJob::Defend { health, .. } => Some(health),
        _ => None,
    }
}

/// A duel in progress: its field and the rank and health of both soldiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duel {
    pub field: Point,
    pub attacker: (usize, u32),
    pub defender: (usize, u32),
}

impl World {
    /// The duels in progress: pairs standing on their field (MIL-ATK-6.1).
    pub fn duels(&self) -> Vec<Duel> {
        let fighter = |id: usize| {
            let s = self.settlers.get(id)?.as_ref()?;
            let health = health_of(s)?;
            Some((self.soldier_rank(s.profession)?, health, s.walker.at))
        };
        self.attackers
            .iter()
            .filter_map(|r| {
                let (a, d) = (fighter(r.soldier)?, fighter(r.opponent?)?);
                (r.field == Some(a.2)
                    && a.2 == d.2
                    && self.offset_arrived(r)
                    && !self.settlers_walking(r.soldier, r.opponent?))
                .then_some(Duel {
                    field: a.2,
                    attacker: (a.0, a.1),
                    defender: (d.0, d.1),
                })
            })
            .collect()
    }

    fn settlers_walking(&self, a: usize, b: usize) -> bool {
        [a, b].iter().any(|&id| {
            self.settlers
                .get(id)
                .and_then(|s| s.as_ref())
                .is_none_or(|s| s.walker.is_walking())
        })
    }

    /// A soldier killed in a duel dies as every settler (TRN-CARRY-7.1):
    /// standing where he is (on `stand`, a sample off his field's point, or on
    /// the point), in no pair, the dying's 28 ticks and one more update
    /// (MIL-ATK-6.6).
    pub(super) fn dies_in_duel(&mut self, settler: &mut Settler, stand: Option<Point>) {
        settler.walker.walk([]);
        settler.job = SettlerJob::Dying { stand };
        settler.timer = crate::settlers::DYING_UPDATES;
    }

    /// Both soldiers of the pair stand on its field `field`, arrived, the
    /// attacker's step off its point made (MIL-ATK-6.1a), and no animation
    /// runs.
    pub(super) fn fighting(
        &self,
        record: &AttackRecord,
        field: Point,
        a: &Settler,
        d: &Settler,
    ) -> bool {
        let ready = |s: &Settler| !s.walker.is_walking() && s.walker.at == field && s.timer == 0;
        let waiting = matches!(
            a.job,
            SettlerJob::Attack {
                step: AttackStep::Waiting,
                ..
            }
        ) && matches!(
            d.job,
            SettlerJob::Defend {
                step: DefendStep::Waiting,
                ..
            }
        );
        waiting && self.offset_arrived(record) && ready(a) && ready(d)
    }

    /// The soldier `id` has been updated: if his pair has become complete with
    /// it, it goes to the end of the list of duels (MIL-ATK-6.3b).
    pub(crate) fn note_complete_pair(&mut self, id: usize) {
        let Some(i) = self
            .attackers
            .iter()
            .position(|r| r.paired == 0 && (r.soldier == id || r.opponent == Some(id)))
        else {
            return;
        };
        let record = &self.attackers[i];
        let soldier = |id: usize| self.settlers.get(id).and_then(|s| s.as_ref());
        let complete = match (record.opponent, record.field) {
            (Some(d), Some(field)) => soldier(record.soldier)
                .zip(soldier(d))
                .is_some_and(|(a, d)| self.fighting(record, field, a, d)),
            _ => false,
        };
        if complete {
            self.attackers[i].paired = self.next_pairing();
        }
    }

    /// MIL-ATK-6.3: one round for every pair that stands on its field and is
    /// not in a fight animation; 6.3b: in the order the pairs became complete
    /// (records of equal mark in record order).
    pub(crate) fn fight_rounds(&mut self) {
        let mut order: Vec<usize> = (0..self.attackers.len()).collect();
        order.sort_by_key(|&i| self.attackers[i].paired);
        for i in order {
            let record = self.attackers[i].clone();
            let (Some(defender), Some(field)) = (record.opponent, record.field) else {
                continue;
            };
            let attacker = record.soldier;
            let Some(mut a) = self.settlers[attacker].take() else {
                continue;
            };
            let Some(mut d) = self.settlers[defender].take() else {
                self.settlers[attacker] = Some(a);
                continue;
            };
            if self.fighting(&record, field, &a, &d)
                && health_of(&a).is_some_and(|h| h > 0)
                && health_of(&d).is_some_and(|h| h > 0)
            {
                self.round(i, &mut a, &mut d);
            }
            self.settlers[attacker] = Some(a);
            self.settlers[defender] = Some(d);
        }
    }

    pub(super) fn round(&mut self, i: usize, attacker: &mut Settler, defender: &mut Settler) {
        let striker_attacks = self.attackers[i].counter.is_multiple_of(2);
        let (striker, other) = if striker_attacks {
            (attacker, defender)
        } else {
            (defender, attacker)
        };
        // 1: the previous round's hit lands on the soldier who strikes now.
        if self.attackers[i].hit {
            self.attackers[i].hit = false;
            let health = health_mut(striker).expect("a fighting soldier");
            *health -= 1;
            if *health == 0 {
                // UI-GAME-8.5a: a frag for the player whose blow it was.
                self.count_frag(other.player);
                return;
            }
        }
        // 2
        let ticks = self.military_rules.fighting_ticks;
        striker.timer = ticks;
        other.timer = ticks;
        // 3, 4
        let r1 = self.rng.draw() % 7;
        let r2 = self.rng.draw() % 7;
        let rank_s = self.soldier_rank(striker.profession).unwrap_or(0);
        let rank_o = self.soldier_rank(other.profession).unwrap_or(0);
        self.attackers[i].hit = crate::military::duel_hit(rank_s, rank_o, r1, r2);
        // 5
        self.attackers[i].counter += 1;
    }

    /// GFX-ANIM-3.4, 3.8 (Q-087), MIL-ATK-6.3: the clip request of soldier `n`
    /// while a duel round's fight animation runs (its timer, on its pair's
    /// field, both waiting): the one who struck this round WorkLoop0 (with the
    /// lookup good Sword, the attack); the other Hit when the round's hit test
    /// scored, else WorkLoop1; both for the fighting time.
    pub(crate) fn fight_request(&self, n: usize, settler: &Settler) -> Option<Action> {
        if settler.timer == 0 || settler.walker.is_walking() {
            return None;
        }
        let waiting = matches!(
            settler.job,
            SettlerJob::Attack {
                step: AttackStep::Waiting,
                ..
            } | SettlerJob::Defend {
                step: DefendStep::Waiting,
                ..
            }
        );
        if !waiting {
            return None;
        }
        let record = self
            .attackers
            .iter()
            .find(|r| r.soldier == n || r.opponent == Some(n))?;
        record.opponent?;
        if record.field? != settler.walker.at {
            return None;
        }
        // MIL-ATK-6.2, 6.3 step 5: the counter rose after the round, so an
        // odd counter means the attacker struck in it.
        let attacker_struck = record.counter % 2 == 1;
        Some(if (n == record.soldier) == attacker_struck {
            Action::WorkLoop(0)
        } else if record.hit {
            Action::Hit
        } else {
            Action::WorkLoop(1)
        })
    }
}
