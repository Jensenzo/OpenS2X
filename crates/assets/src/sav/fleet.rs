//! `Navy System`: the ships, finished and being built (FMT-SAV-3.8).

use super::settlers::path_base;
use super::{count_of, cursor, id, some_id, stock, Failed, SaveGame};
use crate::s2m::{FieldPos, Reader};

/// A ship of `Navy System`: its owner, its construction (remaining main and
/// frame work, the shipwright, the coast field), its water field (the first
/// `Movement Base` cursor) and its state (FMT-SAV-3.8).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedShip {
    pub owner: u32,
    pub id: u64,
    pub main_left: f32,
    pub frame_left: f32,
    pub shipwright: u64,
    pub coast: Option<FieldPos>,
    pub water: Option<FieldPos>,
    pub state: u32,
    /// FMT-SAV-3.8: the expedition goods store (the `Stock` after the
    /// movement), the harbour it is docked at and the one it is sent to, the
    /// search counter, the expedition flag, the last port position and the
    /// ship's number (its name index).
    pub store: Vec<(u32, u32)>,
    pub harbour: Option<u64>,
    pub sent_to: Option<u64>,
    pub counter: u32,
    pub expedition: bool,
    pub port: Option<FieldPos>,
    pub number: u32,
}

/// `Navy System` and its ships (FMT-SAV-3.8).
pub(super) fn navy(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("Navy System", 2)?;
    r.bool()?;
    save.saved_ships = count_of(r, |r| {
        let owner = r.u32()?;
        r.marker("Navy Ship", 3)?;
        let own = id(r)?;
        r.marker("NavyConstruction", 1)?;
        let main_left = r.f32()?;
        let frame_left = r.f32()?;
        let shipwright = id(r)?;
        let coast = cursor(r)?;
        r.marker("Navy Movement", 1)?;
        r.marker("Navy Path", 0)?;
        path_base(r)?;
        r.bool()?;
        r.marker("Movement Base", 0)?;
        let water = cursor(r)?;
        for _ in 0..2 {
            cursor(r)?;
        }
        r.marker("Movement Interpolator", 0)?;
        r.f32()?;
        r.f32()?;
        r.f32()?;
        let store = stock(r)?;
        let state = r.u32()?;
        let harbour = some_id(r)?;
        let sent_to = some_id(r)?;
        let counter = r.u32()?;
        r.marker("Navy Expedition", 0)?;
        id(r)?;
        cursor(r)?;
        let expedition = r.bool()?;
        for _ in 0..6 {
            cursor(r)?;
        }
        id(r)?;
        count_of(r, id)?;
        let port = cursor(r)?;
        let number = r.u32()?;
        Ok(SavedShip {
            owner,
            id: own,
            main_left,
            frame_left,
            shipwright,
            coast,
            water,
            state,
            store,
            harbour,
            sent_to,
            counter,
            expedition,
            port,
            number,
        })
    })?;
    save.ships = save.saved_ships.len();
    Ok(())
}
