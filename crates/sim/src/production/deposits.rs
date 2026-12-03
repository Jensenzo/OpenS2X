//! The deposits on the land: trees, stone, grain and ore as they are made, grow,
//! are worked at and go (ECO-OUT-1, 3.5, 4.7, 6).

use super::{Deposit, DepositState, Ground, Work, WorkCycle, FALL_AFTER_WORK};
use crate::grid::Point;
use crate::map::state;
use crate::{SettlerJob, Target, Tick, World};

/// ECO-OUT-6.4: a removed deposit is gone this many ticks after the harvest
/// (counter 1 to 20; settlers are updated before resources, so it reaches 2
/// in the harvest tick).
pub(super) const REMOVAL_TICKS: Tick = 18;

/// ECO-OUT-6.5: a withered grain field is removed as a harvested one is,
/// counted from the tick its life ran out (the counter starts at 1 there,
/// without a second step in the same tick).
const WITHER_REMOVAL_TICKS: Tick = 19;

/// The field bits that keep a tree or grain off a field (ECO-OUT-4.3).
pub(super) const NOT_FOR_TREES: u32 = state::BLOCKED
    | state::STREET
    | state::WATER
    | state::COAST
    | state::ELEVATION_BLOCKED
    | state::DEPOSIT_BLOCKED
    | state::MOVEMENT_BLOCKED
    | state::DOODAD_BLOCKED;

impl World {
    /// ECO-OUT-3.5, 6.4: a felled tree's fall: the tick it starts to fall
    /// ([`FALL_AFTER_WORK`] after the harvest) and the tick it is gone.
    /// `None` for anything else: trees are the deposits that neither block
    /// nor have a lifetime (ECO-OUT-1.5, 6.5); a stone pile's last stone
    /// and a withered field do not fall.
    pub fn fall_of(&self, field: Point) -> Option<(Tick, Tick)> {
        let deposit = self.deposits.get(&field)?;
        let DepositState::Removing { gone_at, .. } = deposit.state else {
            return None;
        };
        let kind = self.deposit_kinds.get(&deposit.kind)?;
        if kind.blocking || kind.life_time.is_some() {
            return None;
        }
        let harvest = gone_at.checked_sub(REMOVAL_TICKS)?;
        Some((harvest + FALL_AFTER_WORK, gone_at))
    }

    /// GFX-ANIM-3.8: a woodcutter starting his work at a tree arms its removal
    /// for work time + 5 ticks from now, so the tree goes even if he is
    /// interrupted. Trees are the deposits that neither block nor have a
    /// lifetime (ECO-OUT-1.5, 6.5).
    pub(super) fn arm_removal(&mut self, cycle: WorkCycle, work_ticks: u32, spot: Point) {
        self.arm_removal_from(self.tick, cycle, work_ticks, spot);
    }

    /// [`Self::arm_removal`] for work that began in tick `began`.
    pub(super) fn arm_removal_from(
        &mut self,
        began: Tick,
        cycle: WorkCycle,
        work_ticks: u32,
        spot: Point,
    ) {
        let tree = self
            .deposits
            .get(&spot)
            .and_then(|d| self.deposit_kinds.get(&d.kind))
            .is_some_and(|k| !k.blocking && k.life_time.is_none());
        if cycle == WorkCycle::Gatherer && tree {
            let at = began + Tick::from(work_ticks) + FALL_AFTER_WORK;
            self.removal_timers.insert(spot, at);
        }
    }

    /// GFX-ANIM-3.8a: the tick the woodcutter's work at the tree on `field`
    /// began (the work clip's start): from the worker at the tree, or, once
    /// it is felled, the harvest tick less his building's production time.
    /// `None` for anything but a tree being worked at or felled.
    pub fn felling_began(&self, field: Point) -> Option<Tick> {
        let deposit = self.deposits.get(&field)?;
        let kind = self.deposit_kinds.get(&deposit.kind)?;
        if kind.blocking || kind.life_time.is_some() {
            return None;
        }
        // Only a gatherer whose product is the tree's good fells it; a
        // forester at his sapling (ECO-OUT-4.7) is planting, not felling.
        let production = |target: &Target| {
            let building = self.building_at(target.at)?;
            let kind_of = self.building_types.get(&building.building_type)?;
            (kind_of.cycle == WorkCycle::Gatherer && kind_of.product == kind.good)
                .then_some(kind_of.production_ticks)
        };
        if let Some((start, _)) = self.fall_of(field) {
            let harvest = start - FALL_AFTER_WORK;
            // The gatherer whose product is the tree's good.
            let ticks = self
                .building_types
                .values()
                .find(|t| t.cycle == WorkCycle::Gatherer && t.product == kind.good)?
                .production_ticks;
            return harvest.checked_sub(Tick::from(ticks));
        }
        self.settlers.iter().flatten().find_map(|s| match &s.job {
            SettlerJob::Worker {
                target,
                work: Work::AtSpot { spot },
            } if *spot == field => {
                let done = production(target)?.saturating_sub(s.timer);
                self.tick.checked_sub(Tick::from(done))
            }
            _ => None,
        })
    }

    /// GFX-ANIM-3.8a: [`World::felling_began`] of every deposit for which it
    /// is some, in field order, with one pass over the settlers for all of
    /// them (the view asks it once a tick, the map holding thousands of
    /// trees and settlers).
    pub fn fellings(&self) -> Vec<(Point, Tick)> {
        // Per tree, what `felling_began`'s search finds first: the first
        // worker at its spot with an answer.
        let mut at_work: std::collections::BTreeMap<Point, Tick> = Default::default();
        for s in self.settlers.iter().flatten() {
            let SettlerJob::Worker {
                target,
                work: Work::AtSpot { spot },
            } = &s.job
            else {
                continue;
            };
            if at_work.contains_key(spot) {
                continue;
            }
            let Some(kind) = self
                .deposits
                .get(spot)
                .and_then(|d| self.deposit_kinds.get(&d.kind))
            else {
                continue;
            };
            if kind.blocking || kind.life_time.is_some() {
                continue;
            }
            let production = || {
                let building = self.building_at(target.at)?;
                let kind_of = self.building_types.get(&building.building_type)?;
                (kind_of.cycle == WorkCycle::Gatherer && kind_of.product == kind.good)
                    .then_some(kind_of.production_ticks)
            };
            let began = production().and_then(|p| {
                let done = p.saturating_sub(s.timer);
                self.tick.checked_sub(Tick::from(done))
            });
            if let Some(began) = began {
                at_work.insert(*spot, began);
            }
        }
        self.deposits
            .iter()
            .filter_map(|(&f, d)| {
                // A tree being removed is answered from its fall (no
                // search); one not being removed by its worker.
                let began = if matches!(d.state, DepositState::Removing { .. }) {
                    self.felling_began(f)
                } else {
                    at_work.get(&f).copied()
                };
                Some((f, began?))
            })
            .collect()
    }

    /// Put a deposit on a field (ECO-PLACE-1.5: DepositBlocked).
    pub(crate) fn add_deposit(&mut self, field: Point, deposit: Deposit) {
        let blocking = self
            .deposit_kinds
            .get(&deposit.kind)
            .is_some_and(|k| k.blocking);
        // GFX-OBJ-1.4a (iii) (GFX-OBJ T51): the skeleton of its field on
        // exactly its sample goes for good.
        if self
            .skeletons
            .get(&deposit.position)
            .is_some_and(|s| s.field == field)
        {
            self.skeletons.remove(&deposit.position);
        }
        self.deposits.insert(field, deposit);
        self.set_bits(field, state::DEPOSIT_BLOCKED, true);
        if blocking {
            // ECO-OUT-1.5
            self.set_bits(field, state::BLOCKED, true);
        }
        self.deposit_version += 1;
    }

    /// One tick of the deposits: lifetimes count down while unreserved, removed
    /// ones disappear and their field is free again (ECO-OUT-6.4, 6.5).
    pub(crate) fn update_deposits(&mut self) {
        let now = self.tick;
        let mut withered = false;
        for deposit in self.deposits.values_mut() {
            if let (Some(left), None, DepositState::Growing { .. } | DepositState::Sapling) =
                (deposit.life_left, deposit.reserved_by, deposit.state)
            {
                // ECO-OUT-6.5: in every state but removal, a field never
                // planted too.
                if left <= 1 {
                    deposit.life_left = None;
                    deposit.state = DepositState::Removing {
                        since: now,
                        gone_at: now + WITHER_REMOVAL_TICKS,
                    };
                    withered = true;
                } else {
                    deposit.life_left = Some(left - 1);
                }
            }
        }
        // GFX-ANIM-3.8: an armed tree not harvested by its time starts
        // being removed (the counter starts at 1, as for a withered field).
        let due: Vec<Point> = self
            .removal_timers
            .iter()
            .filter(|(_, &at)| now >= at)
            .map(|(&f, _)| f)
            .collect();
        for field in due {
            self.removal_timers.remove(&field);
            if let Some(deposit) = self.deposits.get_mut(&field) {
                if !matches!(deposit.state, DepositState::Removing { .. }) {
                    deposit.state = DepositState::Removing {
                        since: now,
                        gone_at: now + WITHER_REMOVAL_TICKS,
                    };
                    deposit.reserved_by = None;
                    withered = true;
                }
            }
        }
        if withered {
            self.deposit_version += 1;
        }
        let gone: Vec<Point> = self
            .deposits
            .iter()
            .filter(
                |(_, d)| matches!(d.state, DepositState::Removing { gone_at, .. } if now >= gone_at),
            )
            .map(|(&f, _)| f)
            .collect();
        for field in gone {
            let blocking = self
                .deposits
                .remove(&field)
                .and_then(|d| self.deposit_kinds.get(&d.kind))
                .is_some_and(|k| k.blocking);
            self.set_bits(field, state::DEPOSIT_BLOCKED, false);
            if blocking {
                self.set_bits(field, state::BLOCKED, false);
            }
            self.changed(&[field]);
            self.deposit_version += 1;
        }
    }

    /// ECO-OUT-4.3 with the grain flag, without the radius and the
    /// Blocked-neighbour conditions (the farm's site value, AI-CON-6.3): no
    /// flag, none of the eight blocking bits, terrain neither for mining nor
    /// harbour ground, and for planting.
    pub fn grain_plantable(&self, field: Point) -> bool {
        self.terrain.contains(field)
            && self.flag_at(field).is_none()
            && !self.terrain.has(field, NOT_FOR_TREES)
            && self.ground_at(field).plantable
            && self.ground_at(field).for_planting
    }

    /// What the terrain of a field allows (ECO-OUT-4.3).
    pub fn ground_at(&self, field: Point) -> Ground {
        self.ground
            .get(self.terrain.index(field))
            .copied()
            .unwrap_or(Ground {
                plantable: true,
                for_planting: true,
                tree_type: None,
            })
    }

    /// A random kind of the tree family of the field's terrain (ECO-OUT-4.5).
    pub(super) fn sapling_kind(&mut self, field: Point) -> Option<u32> {
        let family = match self.ground_at(field).tree_type {
            Some(t) => self.tree_families.get(usize::from(t)).cloned(),
            None => None,
        };
        let family = family
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| self.default_tree.into_iter().collect());
        if family.is_empty() {
            return None;
        }
        let pick = (u64::from(self.rng.draw()) % family.len() as u64) as usize;
        Some(family[pick])
    }

    /// ECO-OUT-4.7: planting ends; the tree starts growing. False when the
    /// spot's deposit is gone.
    pub(super) fn plant(&mut self, spot: Point) -> bool {
        let now = self.tick;
        let Some(deposit) = self.deposits.get_mut(&spot) else {
            return false;
        };
        let grow = self
            .deposit_kinds
            .get(&deposit.kind)
            .map_or(0, |k| k.grow_ticks);
        deposit.state = DepositState::Growing {
            ripe_at: now + Tick::from(grow),
        };
        deposit.reserved_by = None;
        self.deposit_version += 1;
        true
    }

    /// ECO-OUT-3.6: the reservation ends; a tree is felled, a stone pile
    /// becomes the next smaller one or, the last, is removed.
    pub(super) fn harvest(&mut self, building: Point, spot: Point) {
        self.targets.remove(&building);
        // GFX-ANIM-3.8: harvested in time, the armed removal is not needed.
        self.removal_timers.remove(&spot);
        let now = self.tick;
        let Some(deposit) = self.deposits.get_mut(&spot) else {
            return;
        };
        deposit.reserved_by = None;
        let next = self.deposit_kinds.get(&deposit.kind).and_then(|k| k.next);
        match next {
            Some(next) => {
                // ECO-OUT-3.6: the smaller pile is a new deposit on the same
                // field and position (no draw), taking the next object number
                // now, before the stone's at the pick-up.
                deposit.kind = next;
                self.new_number();
            }
            None => {
                deposit.state = DepositState::Removing {
                    since: now,
                    gone_at: now + REMOVAL_TICKS,
                }
            }
        }
        self.deposit_version += 1;
    }
}
