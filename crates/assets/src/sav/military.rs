//! `MilitarySystem`: the fights in progress and the counters of the periodic
//! parts (FMT-SAV-3.7).

use super::{count_of, cursor, some_id, Failed, SaveGame};
use crate::s2m::{FieldPos, Reader, S2mError};

/// FMT-SAV-3.7a: `Military Fighters`, one attacker's pairing (MIL-ATK-2.3 ..
/// 6): the link's attacker, opponent (none until paired) and target
/// building; the round counter (MIL-ATK-6.2); whether the attacker and the
/// opponent have arrived; the attacker's waiting field (MIL-ATK-4.3); the
/// hit pending from the last round (MIL-ATK-6.3 step 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedFighters {
    pub attacker: Option<u64>,
    pub opponent: Option<u64>,
    pub target: Option<u64>,
    pub counter: u32,
    pub attacker_arrived: bool,
    pub opponent_arrived: bool,
    pub waiting: Option<FieldPos>,
    pub hit_pending: bool,
}

/// FMT-SAV-3.7a: `Military Defender`, one interceptor (MIL-ATK-3): the
/// link's attacker he is paired with (none until paired), the interceptor
/// himself and the building he defends; 1 when that is his own home (never
/// read by the fight); his meeting field (MIL-ATK-3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedDefender {
    pub attacker: Option<u64>,
    pub interceptor: Option<u64>,
    pub target: Option<u64>,
    pub home_attacked: u32,
    pub meeting: Option<FieldPos>,
}

/// `Military FightConnections`, the link of a fight record: in use, then
/// attacker, opponent and target (FMT-SAV-3.7a).
fn fight_link(r: &mut Reader) -> Result<[Option<u64>; 3], S2mError> {
    r.marker("Military FightConnections", 0)?;
    r.bool()?;
    Ok([some_id(r)?, some_id(r)?, some_id(r)?])
}

/// FMT-SAV-3.7a: a `Military Fighters` record: v0 has the three `ref`s
/// bare where v1 and v2 have the link record; v0 and v1 lack the always-0
/// `bool` after the field cursor (ignored on reading).
fn fighters(r: &mut Reader) -> Result<SavedFighters, S2mError> {
    let version = r.marker_of("Military Fighters", &[0, 1, 2])?;
    r.bool()?;
    let [attacker, opponent, target] = if version == 0 {
        [some_id(r)?, some_id(r)?, some_id(r)?]
    } else {
        fight_link(r)?
    };
    let counter = r.u32()?;
    let attacker_arrived = r.bool()?;
    let opponent_arrived = r.bool()?;
    let waiting = cursor(r)?;
    if version >= 2 {
        r.bool()?;
    }
    Ok(SavedFighters {
        attacker,
        opponent,
        target,
        counter,
        attacker_arrived,
        opponent_arrived,
        waiting,
        hit_pending: r.bool()?,
    })
}

/// A `Military Defender` record (FMT-SAV-3.7a).
fn defender(r: &mut Reader) -> Result<SavedDefender, S2mError> {
    r.marker("Military Defender", 0)?;
    r.bool()?;
    let [attacker, interceptor, target] = fight_link(r)?;
    Ok(SavedDefender {
        attacker,
        interceptor,
        target,
        home_attacked: r.u32()?,
        meeting: cursor(r)?,
    })
}

/// FMT-SAV-3.7: `MilitarySystem`; (3.7a) the fight records of a fight in
/// progress are read into the save (the third list from `Military Fight` v1
/// on), and reading goes on to `Military Attack` and `Military Training`.
pub(super) fn military(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("MilitarySystem", 0)?;
    r.bool()?;
    r.marker("Military Recruting", 0)?;
    let recruiting = r.u32()?;
    save.military_recruiting = Some(recruiting);
    r.marker("Military Distances", 0)?;
    let distances = r.u32()?;
    r.marker("Military Allocation", 0)?;
    let allocation = r.u32()?;
    let version = r.marker_of("Military Fight", &[0, 1])?;
    save.fight_pairings = count_of(r, fighters)?;
    save.fight_duels = count_of(r, fighters)?;
    if version >= 1 {
        save.fight_defenders = count_of(r, defender)?;
    }
    r.marker("Military Attack", 0)?;
    r.marker("Military Training", 0)?;
    save.military_counters = Some([recruiting, distances, allocation, r.u32()?]);
    Ok(())
}
