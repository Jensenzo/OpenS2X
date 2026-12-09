//! The own update of a soldier sent against an attacker (MIL-ATK-3.4, 5.3).

use super::{DefendStep, Soldier};
use crate::grid::Point;
use crate::{Settler, SettlerJob, Target, World};

/// What a defender's job holds besides his step.
#[derive(Clone, Copy)]
struct Defender {
    me: Soldier,
    /// The attacker he was paired with, by his settler id.
    opponent: Option<usize>,
    /// Sent by another building of the owner, not by the target itself.
    intercept: bool,
    /// The building an interceptor went out to defend.
    defends: Option<Target>,
    /// An interceptor's meeting field.
    meeting: Option<Point>,
    sent: u64,
}

impl Defender {
    /// His job at `step`, his opponent kept.
    fn at(self, step: DefendStep) -> SettlerJob {
        SettlerJob::Defend {
            home: self.me.home,
            health: self.me.health,
            step,
            opponent: self.opponent,
            intercept: self.intercept,
            defends: self.defends,
            meeting: self.meeting,
            sent: self.sent,
        }
    }

    /// His job at `step`, without an opponent.
    fn alone_at(self, step: DefendStep) -> SettlerJob {
        Defender {
            opponent: None,
            ..self
        }
        .at(step)
    }
}

impl World {
    /// The own update of a soldier sent against an attacker (MIL-ATK-6.6, 3.4);
    /// nothing for a settler of another job.
    ///
    /// With his home gone he has lost only that link: in a fight he fights on, and
    /// an interceptor waits on for the building he defends. With no link left he
    /// goes to a warehouse (MIL-SOL-4.4, MIL-ATK-4.4).
    pub(crate) fn defend_job(&mut self, settler: &mut Settler, number: usize) {
        let SettlerJob::Defend {
            home,
            health,
            step,
            opponent,
            intercept,
            defends,
            meeting,
            sent,
        } = settler.job
        else {
            return;
        };
        if health == 0 {
            self.leave_home_list(home, number);
            self.dies_in_duel(settler, None);
            return;
        }
        let d = Defender {
            me: Soldier {
                number,
                home,
                health,
            },
            opponent,
            intercept,
            defends,
            meeting,
            sent,
        };
        // The pair holds while the attacker's record points back.
        let record = opponent.and_then(|a| {
            self.attackers
                .iter()
                .position(|r| r.soldier == a && r.opponent == Some(number) && r.field.is_some())
        });
        match (step, record) {
            (DefendStep::Back, _) => self.defender_walks_home(settler, d),
            // His return ends in this update (MIL-ATK-4.4).
            (DefendStep::In, _) => {
                if !settler.walker.is_walking() {
                    self.rejoin(settler, number, home, health);
                }
            }
            (_, None) => self.defender_without_pair(settler, d, step),
            (DefendStep::Held, Some(record)) => self.defender_held(settler, d, record),
            (DefendStep::Leaving, Some(record)) => self.defender_leaves(settler, d, record),
            (DefendStep::Meeting, Some(record)) => {
                self.defender_walks_to_meeting(settler, d, record);
            }
            (DefendStep::Out, Some(record)) => self.defender_walks_to_field(settler, d, record),
            (DefendStep::Waiting | DefendStep::Ended, Some(_)) => {}
        }
    }

    /// A defender out, or held inside, whose opponent is gone.
    ///
    /// In his fight he notices it in this update: his fight job ends, and he acts
    /// in his next update. So he acts two updates after the dead one's when
    /// updated before him in the tick, one when after (MIL-ATK-6.6). An
    /// interceptor turns to defense wait in that one, where he only stands, and
    /// makes the checks from the update after it (MIL-ATK-3.4).
    fn defender_without_pair(&mut self, settler: &mut Settler, d: Defender, step: DefendStep) {
        let Soldier {
            number,
            home,
            health,
        } = d.me;
        if step == DefendStep::Waiting && d.opponent.is_some() {
            settler.job = d.alone_at(DefendStep::Ended);
            return;
        }
        if d.intercept && step == DefendStep::Ended {
            settler.job = d.alone_at(DefendStep::Waiting);
            return;
        }
        // An interceptor out without an opponent waits where he stands while the
        // building he defends has attackers, after his duel too (MIL-ATK-3.4,
        // 6.1a, 6.6).
        let wait = d.intercept
            && step != DefendStep::Leaving
            && d.defends
                .is_some_and(|t| self.target_building(t).is_some() && self.has_attackers(t.at));
        if wait {
            if step != DefendStep::Waiting || d.opponent.is_some() {
                settler.job = d.alone_at(DefendStep::Waiting);
            }
            return;
        }
        // Released while out, his fight over, he has no link left and goes to a
        // warehouse (MIL-SOL-4.4). An interceptor goes by the whole of going
        // home: the steps before the search, then the search (MIL-ATK-4.4 T56,
        // TRN-FREE-6.4a).
        if !self.linked_to_home(home, number) {
            if d.intercept && step == DefendStep::Waiting {
                // MIL-ATK T57: the end of his defense wait takes the return to
                // his building for one update, which does nothing without a
                // home; the next update finds him without a link.
                settler.job = d.alone_at(DefendStep::Back);
            } else if d.intercept {
                self.start_leaving(settler);
            } else {
                self.plan_home_excluding(settler, None);
            }
            return;
        }
        // Held inside, the pair broken, he simply stays idle. Outside he goes back
        // to his building by the walk home of MIL-ATK-4.4, a free walk to its flag
        // first (MIL-ATK-3.4).
        if matches!(step, DefendStep::Leaving | DefendStep::Held) {
            self.rejoin(settler, number, home, health);
        } else if self.walk_home_to_flag(settler, home) {
            settler.job = d.alone_at(DefendStep::Back);
        } else {
            self.plan_home_excluding(settler, None);
        }
    }

    /// The target's own soldier waits inside until his attacker stands on the
    /// target's flag field (paired at the door, 4.2) or has arrived (his offset
    /// step ended, 6.1a). He leaves in his next update (MIL-ATK-5.3).
    fn defender_held(&mut self, settler: &mut Settler, d: Defender, record: usize) {
        let r = &self.attackers[record];
        let door = self.attack_door(r.target);
        let on_flag = self
            .settlers
            .get(r.soldier)
            .and_then(|s| s.as_ref())
            .is_some_and(|s| s.walker.at == door);
        if on_flag || self.offset_arrived(r) {
            settler.job = d.at(DefendStep::Leaving);
            settler.timer = 1;
        }
    }

    /// Out through his own flag first, an interceptor and the target's own
    /// defender alike (MIL-ATK-4.1a, 5.3). An interceptor's first walk goes to his
    /// meeting field, any other to the attacker's field.
    fn defender_leaves(&mut self, settler: &mut Settler, d: Defender, record: usize) {
        if settler.timer > 0 || !self.leave_building(d.me.home, d.me.number) {
            return;
        }
        let meeting = d.meeting.filter(|_| d.intercept);
        let out = if meeting.is_some() {
            DefendStep::Meeting
        } else {
            DefendStep::Out
        };
        if let Some(flag) = self.own_flag_step(settler, d.me.home) {
            settler.walker.walk([flag]);
            settler.job = d.at(out);
            return;
        }
        let field = meeting.unwrap_or_else(|| self.paired_field(record));
        if self.walk_to(settler, field) {
            settler.job = d.at(out);
        }
    }

    /// The field of a paired attacker.
    fn paired_field(&self, record: usize) -> Point {
        self.attackers[record].field.expect("a field")
    }

    /// An interceptor's first walk, to his meeting field. The update it ends in
    /// gives the defence wait and nothing more. Paired, his Defend job starts in
    /// his next update (MIL-ATK-5.3).
    ///
    /// If he is on his attacker's waiting field already, that is a walk of no
    /// length: its end is seen the update after and his arrival counts in the one
    /// after that, so the timer is 4, read as 3, 2, 1. Otherwise he walks on from
    /// here in his next update, and the timer is 2, read as 1.
    fn defender_walks_to_meeting(&mut self, settler: &mut Settler, d: Defender, record: usize) {
        if settler.walker.is_walking() || self.on_to_own_flag(settler, d.me.home) {
            return;
        }
        let meeting = d.meeting.expect("a meeting field");
        if settler.walker.at != meeting {
            self.walk_to(settler, meeting);
            return;
        }
        settler.timer = if self.paired_field(record) == meeting {
            4
        } else {
            2
        };
        settler.job = d.at(DefendStep::Out);
    }

    /// On his way to the attacker's field; he stands in defence wait while the
    /// timer reads more than 1.
    ///
    /// His arrival (the message, the pair fighting) counts in his next update,
    /// when his job sees the movement stopped: the timer holds that one update (2,
    /// read as 1 after the next tick's countdown). An interceptor whose first walk
    /// ended on the field has two updates more, his timer 4 (MIL-ATK-5.3).
    fn defender_walks_to_field(&mut self, settler: &mut Settler, d: Defender, record: usize) {
        if settler.walker.is_walking()
            || settler.timer > 1
            || self.on_to_own_flag(settler, d.me.home)
        {
            return;
        }
        let field = self.paired_field(record);
        if settler.walker.at != field {
            self.walk_to(settler, field);
            return;
        }
        if settler.timer == 0 {
            settler.timer = 2;
            return;
        }
        settler.timer = 0;
        settler.job = d.at(DefendStep::Waiting);
        self.under_attack(self.attackers[record].target);
    }

    /// On his walk home: to his building's flag, then the step in, after which he
    /// is still returning (MIL-ATK-4.4). Released on the way he goes to a
    /// warehouse (MIL-SOL-4.4).
    fn defender_walks_home(&mut self, settler: &mut Settler, d: Defender) {
        let home = d.me.home;
        if !self.linked_to_home(home, d.me.number) {
            // MIL-ATK T57: an interceptor standing in his return with no home
            // goes by the whole of going home, as one whose home went while
            // he fought (MIL-ATK T56).
            if d.intercept && !settler.walker.is_walking() {
                self.start_leaving(settler);
            } else {
                self.plan_home_excluding(settler, None);
            }
            return;
        }
        if settler.walker.is_walking() {
            return;
        }
        if settler.walker.at == home.at {
            self.stepped_in_home(settler, home);
            settler.job = d.alone_at(DefendStep::In);
        } else if !self.walk_home_to_flag(settler, home) {
            self.plan_home_excluding(settler, None);
        }
    }
}
