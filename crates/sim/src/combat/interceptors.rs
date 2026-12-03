//! Who comes out against an attacker: interceptors, the target's own defenders,
//! and the pairs they make (MIL-ATK-3, 5).

use std::collections::VecDeque;

use super::duel::health_of;
use super::orders::REACH;
use super::{AttackRecord, AttackStep, DefendStep, LEAVE_DELAY};
use crate::grid::{self, Point};
use crate::movement::{self, NOT_WALKABLE};
use crate::{PlayerId, SettlerJob, Target, World};

/// The meeting search stays closer than this to the building (MIL-ATK-3.3).
const MEETING_REACH: u32 = 20;

/// The interceptors a building with `present` soldiers at home provides at the
/// distance `e` from the target, under the owner's "Intercepting Defenders"
/// setting `outside` (MIL-ATK-3.1).
///
/// None unless (present - 1) x outside > 0. Else min(36 - e, 24) times the
/// float32 1/24 (the attack count's distance factor, MIL-ATK-1.1 item 7), times
/// that product, truncated, in float32 and in the spec's order. Up to 12 fields
/// the factor is exactly 1.
pub(crate) fn interceptor_count(present: usize, outside: f32, e: u32) -> usize {
    let wanted = (present as f32 - 1.0) * outside;
    if wanted <= 0.0 {
        return 0;
    }
    let factor = (36u32.saturating_sub(e)).min(24) as f32 * (1.0f32 / 24.0);
    (factor * wanted) as usize
}

impl World {
    /// Soldiers of the building on `at` out as interceptors (MIL-ATK-3).
    pub(crate) fn interceptors_out(&self, at: Point) -> usize {
        self.settlers()
            .filter(|(_, s)| {
                matches!(s.job, SettlerJob::Defend { home, intercept: true, .. } if home.at == at)
            })
            .count()
    }

    /// MIL-ATK-3.1 "already out": interceptors out defending the building on
    /// `at`, from whichever building they came.
    pub(crate) fn interceptors_defending(&self, at: Point) -> usize {
        self.settlers()
            .filter(|(_, s)| {
                matches!(s.job, SettlerJob::Defend { intercept: true, defends: Some(d), .. } if d.at == at)
            })
            .count()
    }

    /// The idle soldier of the building on `at` that comes out: with `strong`
    /// the highest rank, else the lowest, on equal rank the higher health, then
    /// the first in the list (MIL-ATK-5.2).
    pub(crate) fn pick_defender(&self, at: Point, strong: bool) -> Option<usize> {
        let mut best: Option<(usize, usize, u32)> = None;
        // MIL-ATK-5.1: a reinforcement is a candidate from his update after his
        // step in (his timer run down).
        let walked_in = |id: usize| {
            self.settlers
                .get(id)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| s.timer > 0)
        };
        for c in self
            .idle_soldiers(at)
            .into_iter()
            .filter(|c| !walked_in(c.0))
        {
            let better = match best {
                None => true,
                Some(b) if strong => (c.1, c.2) > (b.1, b.2),
                Some(b) => c.1 < b.1 || (c.1 == b.1 && c.2 > b.2),
            };
            if better {
                best = Some(c);
            }
        }
        best.map(|(id, ..)| id)
    }

    /// MIL-ATK-3.1, 3.2
    pub(super) fn intercept(&mut self, target: Target) {
        let Some(owner) = self.target_building(target).map(|b| b.owner) else {
            return;
        };
        let outside = self.military_settings(owner).defenders();
        let strong = self.military_settings(owner).prefer_strong;
        for at in self.military_order() {
            let Some(b) = self.building_at(at) else {
                continue;
            };
            let kind = &self.building_types[&b.building_type];
            if b.owner != owner
                || b.under_construction
                || kind.warehouse
                || kind.territory_range == 0
            {
                continue;
            }
            let e = grid::distance(at, target.at);
            if e >= REACH {
                continue;
            }
            if at != target.at {
                match movement::free_walk_steps(&self.terrain, target.at, at) {
                    Some(steps) if (steps as u32) < 2 * e => {}
                    _ => continue,
                }
            }
            let present = self.idle_soldiers(at).len();
            let j = interceptor_count(present, outside, e);
            // "Already out" (T44): those out defending D, not those sent
            // from D.
            let out = self.interceptors_defending(at);
            for _ in out..j {
                // 3.2: the first attacker still at home without a field.
                let Some(record) = self.attackers.iter().position(|r| {
                    r.target == target
                        && r.field.is_none()
                        && self.settlers[r.soldier].as_ref().is_some_and(|s| {
                            matches!(
                                s.job,
                                SettlerJob::Attack {
                                    step: AttackStep::Leaving,
                                    ..
                                }
                            )
                        })
                }) else {
                    return;
                };
                let Some(id) = self.pick_defender(at, strong) else {
                    break;
                };
                let Some(field) = self.meeting_field(at, target.at) else {
                    break;
                };
                let home = self.target_of(at).expect("a building");
                self.pair(record, id, home, true, Some(field));
            }
        }
    }

    /// The meeting field for an interceptor of the building on `from` and the
    /// target on `target` (MIL-ATK-3.3).
    pub(crate) fn meeting_field(&self, from: Point, target: Point) -> Option<Point> {
        let mut seen = vec![false; self.terrain.len()];
        seen[self.terrain.index(from)] = true;
        let mut queue = VecDeque::from([from]);
        let mut best: Option<(u32, Point)> = None;
        // "Where the first search stops" (T46): a field is judged when the
        // search reaches it, the start field first.
        let mut judge = |f: Point| {
            let d = grid::distance(f, target);
            if d > 0 && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, f));
            }
        };
        judge(from);
        'search: while let Some(f) = queue.pop_front() {
            // T25: first in, first out, each field's neighbours in the ring
            // order of MAP-GRID-3.2 (directions 5, 0, 1, 2, 3, 4).
            for q in grid::ring(f, 1, self.terrain.width, self.terrain.height) {
                let index = self.terrain.index(q);
                if seen[index] || self.terrain.has(q, NOT_WALKABLE) {
                    continue;
                }
                seen[index] = true;
                judge(q);
                // T46: the first field reached 20 or more from D, judged,
                // ends the whole search.
                if grid::distance(from, q) >= MEETING_REACH {
                    break 'search;
                }
                queue.push_back(q);
            }
        }
        self.free_field(best?.1, None)
    }

    /// MIL-ATK-4.3: the first free field of a breadth-first search from `start`
    /// over walkable fields, the start itself first. `own` is the soldier
    /// looking.
    /// MIL-ATK-4.3 whose fields (T41): the test leaves out every record whose
    /// soldier or opponent is he or the soldier he is paired with; every other
    /// attacker's waiting field and every interceptor's meeting field counts.
    pub(crate) fn free_field(&self, start: Point, own: Option<usize>) -> Option<Point> {
        let partner = own.and_then(|o| {
            self.attackers
                .iter()
                .find(|r| r.soldier == o)
                .and_then(|r| r.opponent)
        });
        let pair = |id: usize| Some(id) == own || Some(id) == partner;
        // T54: an interception names no opponent: the record of an attacker
        // still walking to his meeting field is no part of the pair of another
        // who took his interceptor, nor is an interceptor sent for this one and
        // not paired with him.
        let named = |r: &AttackRecord| {
            let meeting = self
                .settlers
                .get(r.soldier)
                .and_then(|s| s.as_ref())
                .is_some_and(|s| {
                    matches!(
                        s.job,
                        SettlerJob::Attack {
                            step: AttackStep::Meeting,
                            ..
                        }
                    )
                });
            r.opponent.filter(|_| !meeting)
        };
        let mut taken_fields: Vec<Point> = self
            .attackers
            .iter()
            .filter(|r| !pair(r.soldier) && !named(r).is_some_and(pair))
            .filter_map(|r| r.field)
            .collect();
        for (id, s) in self.settlers() {
            if let SettlerJob::Defend {
                intercept: true,
                meeting: Some(m),
                ..
            } = s.job
            {
                if !pair(id) {
                    taken_fields.push(m);
                }
            }
        }
        let mut seen = vec![false; self.terrain.len()];
        seen[self.terrain.index(start)] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(f) = queue.pop_front() {
            let index = self.terrain.index(f);
            let taken = taken_fields.contains(&f);
            if !taken && self.streets[index].is_none() && self.flags[index].is_none() {
                return Some(f);
            }
            // T25: the neighbours in the ring order 5, 0, 1, 2, 3, 4 (3.3).
            for q in grid::ring(f, 1, self.terrain.width, self.terrain.height) {
                let i = self.terrain.index(q);
                if !seen[i] && !self.terrain.has(q, NOT_WALKABLE) {
                    seen[i] = true;
                    queue.push_back(q);
                }
            }
        }
        None
    }

    /// The mark of a pair complete now, newer than every pair there is
    /// (MIL-ATK-6.3b).
    pub(super) fn next_pairing(&self) -> u64 {
        self.attackers.iter().map(|r| r.paired).max().unwrap_or(0) + 1
    }

    /// Pair the attacker `record` with the soldier `defender`, who leaves
    /// the building `home` to meet it on `field` (or on the attacker's field
    /// when none is given).
    pub(crate) fn pair(
        &mut self,
        record: usize,
        defender: usize,
        home: Target,
        intercept: bool,
        field: Option<Point>,
    ) {
        let attacker = self.attackers[record].soldier;
        let defends = intercept.then_some(self.attackers[record].target);
        // T47: the send order of the interceptors.
        let sent = if intercept {
            self.settlers()
                .filter_map(|(_, s)| match s.job {
                    SettlerJob::Defend { sent, .. } => Some(sent),
                    _ => None,
                })
                .max()
                .unwrap_or(0)
                + 1
        } else {
            0
        };
        if field.is_some() {
            self.attackers[record].field = field;
        }
        self.attackers[record].opponent = Some(defender);
        self.attackers[record].paired = 0;
        let settler = self.settlers[defender].as_mut().expect("a defender");
        let health = health_of(settler).expect("a soldier");
        // MIL-ATK-5.3: the target's own soldier has his opponent from now on
        // but stays idle inside until his attacker is there; an interceptor
        // turns to wait-for-leave at once.
        let step = if intercept {
            DefendStep::Leaving
        } else {
            DefendStep::Held
        };
        settler.job = SettlerJob::Defend {
            home,
            health,
            step,
            opponent: Some(attacker),
            intercept,
            defends,
            meeting: if intercept { field } else { None },
            sent,
        };
        settler.timer = if intercept { LEAVE_DELAY } else { 0 };
    }

    /// MIL-ATK-5.1, 3.4 ("one search everywhere"): the opponent the waiting
    /// check, the pairing after it and the take-over test (MIL-CON-1.1
    /// condition 2) find for the building `target`: the same search as at the
    /// arrival ([`World::arrival_interceptor`]), the interceptors in the order
    /// they were sent, one still walking out counting as long as no attacker
    /// holds him.
    pub(crate) fn waiting_interceptor(&self, target: Target) -> Option<usize> {
        self.opponent_search(target, None)
    }

    /// MIL-ATK-3.2 "the pairing gives no hold", 5.1: the opponent of the
    /// attacker `attacker` arriving on his meeting field: the first interceptor
    /// in the order they were sent that defends `target` and that no attacker
    /// holds, whatever he is doing (one still walking out counts). His own
    /// partner, and a partner whose attacker is still walking to the meeting
    /// field, do not hold him.
    pub(super) fn arrival_interceptor(&self, target: Target, attacker: usize) -> Option<usize> {
        self.opponent_search(target, Some(attacker))
    }

    /// MIL-ATK-5.1: the records only, never what he does: one whose duel has
    /// just ended is unpaired in that very update; an attacker still walking to
    /// the meeting field does not hold his partner, nor does `attacker` (the
    /// one searching) hold his own. MIL-ATK-5.1: the record read is the
    /// attacker's; it goes in his dying update, so a dying opponent does not
    /// hold him.
    fn opponent_search(&self, target: Target, attacker: Option<usize>) -> Option<usize> {
        let holds = |o: usize| {
            Some(o) != attacker
                && self.attackers.iter().any(|r| r.soldier == o)
                && self
                    .settlers
                    .get(o)
                    .and_then(|s| s.as_ref())
                    .is_some_and(|s| {
                        !matches!(
                            s.job,
                            SettlerJob::Attack {
                                step: AttackStep::Meeting,
                                ..
                            }
                        )
                    })
        };
        self.settlers()
            .filter_map(|(id, s)| match s.job {
                SettlerJob::Defend {
                    home,
                    intercept: true,
                    opponent,
                    defends,
                    step,
                    sent,
                    ..
                } if (home == target || defends == Some(target))
                    && !matches!(step, DefendStep::Back | DefendStep::In)
                    && !opponent.is_some_and(holds) =>
                {
                    Some((sent, id))
                }
                _ => None,
            })
            .min()
            .map(|(_, id)| id)
    }

    /// T47: the interceptor `id` is no longer linked to `attacker`, who took
    /// another; his record keeps his meeting field.
    pub(super) fn unlink_interceptor(&mut self, id: usize, attacker: usize) {
        if let Some(SettlerJob::Defend { opponent, .. }) =
            self.settlers[id].as_mut().map(|s| &mut s.job)
        {
            if *opponent == Some(attacker) {
                *opponent = None;
            }
        }
    }

    /// MIL-ATK-3.4, 5.1, 6.1a: the waiting interceptor `id` is paired with the
    /// attacker of `record`: he walks from where he stands to that attacker's
    /// waiting field and fights there.
    /// MIL-ATK-3.4: the pairing only links the two; the interceptor's walk
    /// starts in his own update (`DefendStep::Out`), never inside the
    /// attacker's.
    pub(super) fn pair_waiting_interceptor(&mut self, record: usize, id: usize) {
        let attacker = self.attackers[record].soldier;
        self.attackers[record].opponent = Some(id);
        self.attackers[record].paired = 0;
        if self.attackers[record].field.is_none() {
            return;
        }
        let settler = self.settlers[id].as_mut().expect("an interceptor");
        // MIL-ATK-3.4 "the arrival update": one still walking to his own
        // meeting field (rule 48: walking ones are taken too) goes on there;
        // the update his walk ends he only stands, and walks to the attacker in
        // his next (as after his first walk, T42).
        let to_meeting = settler.walker.is_walking()
            && matches!(settler.job, SettlerJob::Defend { meeting: Some(m), .. } if settler.walker.destination() == m);
        let attackers = &self.attackers;
        if let SettlerJob::Defend { step, opponent, .. } = &mut settler.job {
            // MIL-ATK-6.6: paired in the update his fight job ends, he still
            // turns to defense wait in his next update and walks (at progress
            // 0) in the one after (the timer: 3, read as 2, then 1).
            if *step == DefendStep::Ended {
                settler.timer = 3;
            }
            // MIL-ATK-5.1: taken while his fight job still holds an opponent
            // whose record is gone (he died in this tick, after this
            // interceptor's update), the chain is one update longer: the fight
            // job's end, defense wait, then the walk (4, read as 3, 2, 1).
            if *step == DefendStep::Waiting
                && opponent
                    .is_some_and(|o| o != attacker && !attackers.iter().any(|r| r.soldier == o))
            {
                settler.timer = 4;
            }
            // T47: one still inside leaves as before, to his meeting field
            // first.
            if to_meeting {
                *step = DefendStep::Meeting;
            } else if *step != DefendStep::Leaving {
                *step = DefendStep::Out;
            }
            *opponent = Some(attacker);
        }
    }

    /// Whether the soldier `defender` is paired with the attacker `attacker`.
    pub(super) fn defender_pairs_with(&self, defender: usize, attacker: usize) -> bool {
        self.settlers.get(defender).and_then(|s| s.as_ref()).is_some_and(|s| {
            matches!(s.job, SettlerJob::Defend { opponent, .. } if opponent == Some(attacker))
        })
    }

    /// MIL-ATK-5.1: pair the attacker (a soldier of `attacking`) with the
    /// first unpaired interceptor defending the target, waiting outside
    /// (MIL-ATK-3.4); otherwise, if the target's owner is an enemy, with one
    /// of the target's idle soldiers.
    pub(super) fn find_opponent(&mut self, record: usize, attacking: PlayerId) {
        let target = self.attackers[record].target;
        let Some(owner) = self.target_building(target).map(|b| b.owner) else {
            return;
        };
        if let Some(id) = self.waiting_interceptor(target) {
            self.pair_waiting_interceptor(record, id);
            return;
        }
        if !self.are_enemies(owner, attacking) {
            return;
        }
        let strong = self.military_settings(owner).prefer_strong;
        if let Some(defender) = self.pick_defender(target.at, strong) {
            self.pair(record, defender, target, false, None);
        }
    }
}
