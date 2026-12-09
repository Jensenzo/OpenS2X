//! The attack order: how many soldiers can be sent, and sending them
//! (MIL-ATK-1, 2).

use super::duel::health_of;
use super::{AttackRecord, AttackStep, LEAVE_DELAY};
use crate::grid::{self, Point};
use crate::movement;
use crate::{PlayerId, Rejection, SettlerJob, Target, World};

/// Sending buildings and interceptors are closer than this (MIL-ATK-1.1).
pub(super) const REACH: u32 = 24;

/// The fractions of the dialog's four count buttons (MIL-ATK-1.4).
pub const COUNT_FRACTIONS: [f32; 4] = [0.25, 0.5, 0.75, 1.0];

/// The number the dialog puts into the order for the fraction `s` of
/// `available` attackers: `trunc(s x (A - 1) + 1.5)` (MIL-ATK-1.4).
pub fn dialog_count(available: u32, fraction: f32) -> u32 {
    (fraction * (available as f32 - 1.0) + 1.5) as u32
}

impl World {
    /// (settler id, rank, health) of the idle present soldiers of the building
    /// on `at`, in list order (MIL-SOL-2.4).
    pub(super) fn idle_soldiers(&self, at: Point) -> Vec<(usize, usize, u32)> {
        let Some(m) = self.military.get(&at) else {
            return Vec::new();
        };
        m.soldiers
            .iter()
            .filter_map(|&id| {
                let s = self.settlers.get(id)?.as_ref()?;
                let SettlerJob::Garrison { health, .. } = s.job else {
                    return None;
                };
                Some((id, self.soldier_rank(s.profession)?, health))
            })
            .collect()
    }

    /// MIL-ATK-1.1 item 3: some soldier has the building on `at` as his attack
    /// target.
    pub(crate) fn is_attack_target(&self, at: Point) -> bool {
        self.attackers.iter().any(|r| r.target.at == at)
    }

    /// The soldiers the building on `from` can send against the target on
    /// `target` (MIL-ATK-1.1).
    fn sendable(&self, player: PlayerId, from: Point, target: Point) -> u32 {
        let Some(building) = self.building_at(from) else {
            return 0;
        };
        let kind = &self.building_types[&building.building_type];
        if building.owner != player
            || building.under_construction
            || kind.territory_range == 0
            || kind.warehouse
            || !self.military.contains_key(&from)
        {
            return 0;
        }
        let d = grid::distance(from, target);
        if d >= REACH {
            return 0;
        }
        let n = self.idle_soldiers(from).len();
        if n == 0 {
            return 0;
        }
        // Item 7 (MIL-ATK T23): times the distance factor f(d) = min(36 - d, 24) / 24,
        // a float32 made as min(36 - d, 24) times the float32 1/24; (n - 1) x
        // attackStrength x f(d) is then truncated, the product unrounded (exact
        // in f64 for these float32 factors and a soldier count).
        let factor = (36u32.saturating_sub(d)).min(24) as f32 * (1.0f32 / 24.0);
        let strength = self.military_settings(player).attack_strength();
        let k = ((n as f64 - 1.0) * f64::from(strength) * f64::from(factor)) as u32;
        // Item 3 (MIL-ATK T45): B is not itself attacked; its own interceptors out do
        // not stop it.
        if k == 0 || self.is_attack_target(from) {
            return 0;
        }
        // Conditions 4 and 6: a free path from the target to the building,
        // shorter than 2 x d (which also puts them on one land region).
        match movement::free_walk_steps(&self.terrain, target, from) {
            Some(steps) if (steps as u32) < 2 * d => k,
            _ => 0,
        }
    }

    /// The attackers `player` can send against the building on `target`
    /// (MIL-ATK-1.2).
    pub fn attack_available(&self, player: PlayerId, target: Point) -> u32 {
        let Some(building) = self.building_at(target) else {
            return 0;
        };
        if building.under_construction || !self.military.contains_key(&target) {
            return 0;
        }
        let range = self.building_types[&building.building_type].territory_range;
        if range == 0 {
            return 0;
        }
        let (width, height) = (self.terrain.width, self.terrain.height);
        let ring = grid::ring(target, range + 1, width, height);
        if !ring.iter().any(|&f| self.field_owner(f) == Some(player)) {
            return 0;
        }
        self.military_order()
            .into_iter()
            .map(|at| self.sendable(player, at, target))
            .sum()
    }

    /// The four counts of the dialog's buttons (MIL-ATK-1.4).
    pub fn attack_counts(&self, player: PlayerId, target: Point) -> [u32; 4] {
        let available = self.attack_available(player, target);
        COUNT_FRACTIONS.map(|s| dialog_count(available, s))
    }

    pub(crate) fn attack(
        &mut self,
        player: PlayerId,
        target_at: Point,
        count: u32,
        strong_first: bool,
    ) -> Result<(), Rejection> {
        let building = *self.building_at(target_at).ok_or(Rejection::NoBuilding)?;
        if !self.are_enemies(player, building.owner) {
            return Err(Rejection::NotAnEnemy);
        }
        let available = self.attack_available(player, target_at);
        if available == 0 {
            return Ok(());
        }
        let target = self.target_of(target_at).expect("a building");
        let mut left = count.min(available);
        // 2.1: by distance, within one distance in list order.
        let mut levels: Vec<(u32, Point)> = self
            .military_order()
            .into_iter()
            .filter(|&at| self.building_at(at).is_some_and(|b| b.owner == player))
            .map(|at| (grid::distance(at, target_at), at))
            .filter(|&(d, _)| d < REACH)
            .collect();
        levels.sort_by_key(|&(d, _)| d);
        for (_, at) in levels {
            if left == 0 {
                break;
            }
            let share = self.sendable(player, at, target_at).min(left);
            if share > 0 {
                left -= self.send_attackers(at, target, share as usize, strong_first);
            }
        }
        self.intercept(target);
        Ok(())
    }

    /// `share` soldiers of the building on `at` go (MIL-ATK-2.2, 2.3).
    fn send_attackers(&mut self, at: Point, target: Target, share: usize, strong: bool) -> u32 {
        let mut idle = self.idle_soldiers(at);
        let ranks: Vec<usize> = if strong {
            (0..crate::SOLDIER_RANKS).rev().collect()
        } else {
            (0..crate::SOLDIER_RANKS).collect()
        };
        let mut chosen: Vec<usize> = Vec::new();
        'ranks: for rank in ranks {
            while chosen.len() < share {
                // The highest health of this rank, the first on a tie.
                let mut best: Option<usize> = None;
                for (i, &(_, r, health)) in idle.iter().enumerate() {
                    if r == rank && best.is_none_or(|b| health > idle[b].2) {
                        best = Some(i);
                    }
                }
                let Some(i) = best else { continue 'ranks };
                chosen.push(idle.remove(i).0);
            }
        }
        let home = self.target_of(at).expect("a building");
        // MIL-ATK-2.3: he stays on his home's soldier list, counted there
        // (MIL-SOL-4.2) but not present (MIL-SOL-2.4).
        for &id in &chosen {
            let settler = self.settlers[id].as_mut().expect("a soldier");
            let health = health_of(settler).expect("a garrison soldier");
            settler.job = SettlerJob::Attack {
                home,
                health,
                step: AttackStep::Leaving,
            };
            settler.timer = LEAVE_DELAY;
            let counter = (u64::from(self.rng.draw()) % 2) as u32;
            self.attackers.push(AttackRecord {
                soldier: id,
                target,
                counter,
                field: None,
                opponent: None,
                hit: false,
                offset: None,
                paired: 0,
            });
        }
        chosen.len() as u32
    }
}
