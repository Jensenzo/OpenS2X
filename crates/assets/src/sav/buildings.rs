//! `VillageSystem`: the buildings with their construction, their soldiers and
//! their open requests (FMT-SAV-3.4).

use super::{
    count_of, cursor, id, peek, records, settlers_container, some_id, stock, Failed, SaveGame,
};
use crate::s2m::{FieldPos, Reader, S2mError};

/// An open settler request (`Village Order`): its own id, the good (the
/// profession asked for) and the building, road or site that asks
/// (FMT-SAV-6.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedRequest {
    pub id: u64,
    pub good: u32,
    pub requester: Option<u64>,
}

/// A building of `VillageSystem` (FMT-SAV-3.4a, 3.4b).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedBuilding {
    pub building_type: u32,
    pub owner: u32,
    pub id: u64,
    pub field: FieldPos,
    /// `VillageDepot`: its two stocks. The spec calls the first the wares
    /// held; in both samples the headquarters' wares are in the second and
    /// the first is empty (Q-204).
    pub held: Vec<(u32, u32)>,
    pub stock: Vec<(u32, u32)>,
    pub workers: Vec<u64>,
    /// `VillageConstruction`: the remaining work of the two construction
    /// parts (0, 0 when finished) and the materials delivered.
    pub construction_left: [f32; 2],
    pub delivered: Vec<(u32, u32)>,
    /// `VillageProduction`: the production switch.
    pub production_on: bool,
    /// `Blocking`: the size class (0 small .. 4 harbour).
    pub size_class: u32,
    pub door_flag: u64,
    /// `VillageBulldozing`: the levelling progress (1 = done).
    pub levelled: f32,
    /// `Village Military`: the soldiers inside.
    pub soldiers: Vec<u64>,
    pub harbour: bool,
    /// `VillageUpgrade`: the upgrade running, if one is.
    pub upgrade: Option<SavedUpgrade>,
    /// FMT-SAV-3.4b 1: the worker's reserved outdoor target (a deposit, tree
    /// or animal, by its object id); none while nothing is reserved.
    pub reserved: Option<u64>,
    /// `VillageGoodFlags`: a storehouse's goods with their stop and take-out
    /// flags (FMT-SAV-6.4).
    pub good_flags: Vec<(u32, bool, bool)>,
    /// FMT-SAV-6.7: the 101-tick timer's count (`ticker`'s first `u32`).
    pub timer: u32,
    /// `Village Territory Updater`: its territory is applied (FMT-SAV-6.10).
    pub territory_applied: bool,
    /// FMT-SAV-6.10: a military building's coin supply switch and its "move
    /// soldiers out" mark; none for another type.
    pub military_switches: Option<(bool, bool)>,
    /// FMT-SAV-6.16: the target-search counter (0 .. 100).
    pub search: u32,
}

/// FMT-SAV-3.4b `VillageUpgrade` while running: the target type, its own
/// `VillageConstruction` and `VillageBulldozing`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedUpgrade {
    pub target: u32,
    pub construction_left: [f32; 2],
    pub delivered: Vec<(u32, u32)>,
    pub levelled: f32,
}

/// `VillageSystem` (FMT-SAV-3.4).
pub(super) fn villages(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("VillageSystem", 0)?;
    r.bool()?;
    records(r, "building", &mut save.buildings, |r| {
        let building_type = r.u32()?;
        let owner = r.u32()?;
        building(r, building_type, owner)
    })?;
    let mut remains = Vec::new();
    records(r, "remains record", &mut remains, |r| {
        r.u32()?;
        r.u32()?;
        // FMT-SAV-3.4a: its own id, the building's field, a `u32`, a
        // `Blocking`, and from version 1 on a `u32`.
        r.marker("VillageRemains", 1)?;
        id(r)?;
        cursor(r)?;
        r.u32()?;
        blocking(r)?;
        r.u32()
    })?;
    save.remains = remains.len();
    r.marker("Order System", 2)?;
    r.bool()?;
    let mut orders = Vec::new();
    records(r, "order", &mut orders, village_order)?;
    save.orders = orders.len();
    save.requests = orders;
    save.request_cursor = Some(r.u32()?);
    Ok(())
}

/// `Blocking`: active, the field and, returned, the size class (0 small;
/// FMT-SAV-3.4a).
fn blocking(r: &mut Reader) -> Result<u32, S2mError> {
    r.marker("Blocking", 0)?;
    r.bool()?;
    cursor(r)?;
    r.u32()
}

/// FMT-SAV-3.4b `Village Order` (v3).
fn village_order(r: &mut Reader) -> Result<SavedRequest, S2mError> {
    r.marker("Village Order", 3)?;
    let own = id(r)?;
    let good = r.u32()?;
    r.bool()?;
    let requester = some_id(r)?;
    for _ in 0..3 {
        id(r)?;
    }
    Ok(SavedRequest {
        id: own,
        good,
        requester,
    })
}

/// `Order Container` (v0): the open orders as a list of object ids (the
/// spec says `Village Order` objects; both samples hold ids, Q-204).
pub(super) fn order_container(r: &mut Reader) -> Result<usize, S2mError> {
    r.marker("Order Container", 0)?;
    Ok(count_of(r, id)?.len())
}

/// The remaining work of the two construction parts and the materials
/// delivered.
type Construction = ([f32; 2], Stock);

/// FMT-SAV-3.4b 3: `VillageConstruction` (v2): the remaining work of the two
/// parts, the builder at work, the materials delivered, the type id.
fn construction(r: &mut Reader) -> Result<Construction, S2mError> {
    r.marker("VillageConstruction", 2)?;
    let left = [r.f32()?, r.f32()?];
    id(r)?;
    let delivered = stock(r)?;
    r.u32()?;
    Ok((left, delivered))
}

/// FMT-SAV-3.4b 10: `VillageBulldozing` (v1): the levelling progress, the
/// leveller, 2, the type id.
fn bulldozing(r: &mut Reader) -> Result<f32, S2mError> {
    r.marker("VillageBulldozing", 1)?;
    let levelled = r.f32()?;
    id(r)?;
    r.u32()?;
    r.u32()?;
    Ok(levelled)
}

/// `VillageBuilding`, its parts in the file's order (FMT-SAV-3.4a, 3.4b).
fn building(r: &mut Reader, building_type: u32, owner: u32) -> Result<SavedBuilding, S2mError> {
    r.marker("VillageBuilding", 6)?;
    let own = id(r)?;
    let field_at = r.pos;
    let field = cursor(r)?.ok_or(S2mError::OutOfRange {
        offset: field_at,
        what: "building field",
        x: u32::MAX,
        y: u32::MAX,
    })?;
    r.marker("ticker", 0)?;
    let timer = r.u32()?;
    r.u32()?;
    let (held, stock) = depot(r)?;
    let workers = workers(r)?;
    let reserved = some_id(r)?;
    // A second reservation.
    id(r)?;
    let (construction_left, delivered) = construction(r)?;
    let production_on = production(r)?;
    let size_class = blocking(r)?;
    r.u32()?;
    r.u32()?;
    let door_flag = id(r)?;
    let territory_applied = spawn_and_territory(r)?;
    let levelled = bulldozing(r)?;
    order_container(r)?;
    r.bool()?;
    let (soldiers, military_switches) = match peek(r, &["Village Military"]) {
        Some(_) => {
            let (soldiers, switches) = garrison(r)?;
            (soldiers, Some(switches))
        }
        None => (Vec::new(), None),
    };
    r.marker("Village CarrierRefresh", 0)?;
    r.u32()?;
    r.marker("VillageGoodFlags", 0)?;
    let good_flags = count_of(r, |r| Ok((r.u32()?, r.bool()?, r.bool()?)))?;
    let search = r.u32()?;
    r.u32()?;
    if peek(r, &["Village Catapult"]).is_some() {
        catapult(r)?;
    }
    let harbour = peek(r, &["Village Harbor"]).is_some();
    if harbour {
        skip_harbour(r)?;
    }
    Ok(SavedBuilding {
        building_type,
        owner,
        id: own,
        field,
        held,
        stock,
        workers,
        construction_left,
        delivered,
        production_on,
        size_class,
        door_flag,
        levelled,
        soldiers,
        harbour,
        upgrade: upgrade(r)?,
        reserved,
        good_flags,
        timer,
        territory_applied,
        military_switches,
        search,
    })
}

/// Goods and their amounts.
type Stock = Vec<(u32, u32)>;

/// `VillageDepot` with its two stocks, and the two lists of goods needed and
/// given back, which are not kept.
fn depot(r: &mut Reader) -> Result<(Stock, Stock), S2mError> {
    r.marker("VillageDepot", 0)?;
    let held = stock(r)?;
    let second = stock(r)?;
    r.marker("Need Good System", 0)?;
    count_of(r, |r| {
        r.u32()?;
        id(r)
    })?;
    r.marker("Returning Good System", 0)?;
    count_of(r, id)?;
    Ok((held, second))
}

/// `VillageWorkers`: the ids of the building's workers.
fn workers(r: &mut Reader) -> Result<Vec<u64>, S2mError> {
    r.marker("VillageWorkers", 0)?;
    count_of(r, id)
}

/// `VillageProduction`: whether the player lets the building produce.
fn production(r: &mut Reader) -> Result<bool, S2mError> {
    r.marker("VillageProduction", 1)?;
    let on = r.bool()?;
    r.u32()?;
    r.bool()?;
    Ok(on)
}

/// `Village SettlerSpawn`, and whether the building's territory is applied
/// (FMT-SAV-3.4b 8, 9).
fn spawn_and_territory(r: &mut Reader) -> Result<bool, S2mError> {
    r.marker("Village SettlerSpawn", 0)?;
    r.u32()?;
    cursor(r)?;
    r.marker("Village Territory Updater", 0)?;
    r.bool()
}

/// `Village Military`, which only military types have: the soldiers at home
/// and the building's two switches, the first of them the coins'
/// (FMT-SAV-3.4b 12).
fn garrison(r: &mut Reader) -> Result<(Vec<u64>, (bool, bool)), S2mError> {
    r.marker("Village Military", 2)?;
    r.marker("VillageSoldiers", 0)?;
    let soldiers = settlers_container(r)?;
    r.marker("Village Attackers", 0)?;
    settlers_container(r)?;
    r.u32()?;
    r.f32()?;
    let coins = r.bool()?;
    r.u32()?;
    // One counter for each of the five ranks.
    for _ in 0..5 {
        r.u32()?;
    }
    r.marker("Village Interceptors", 0)?;
    settlers_container(r)?;
    Ok((soldiers, (coins, r.bool()?)))
}

/// `Village Catapult`, of which nothing is kept (FMT-SAV-3.4b 14).
fn catapult(r: &mut Reader) -> Result<(), S2mError> {
    r.marker("Village Catapult", 0)?;
    cursor(r)?;
    cursor(r)?;
    r.f32()?;
    r.f32()?;
    r.u32()?;
    r.u32()?;
    Ok(())
}

/// `Village Harbor`, of which nothing is kept (FMT-SAV-3.4b 14).
fn skip_harbour(r: &mut Reader) -> Result<(), S2mError> {
    r.marker("Village Harbor", 6)?;
    r.bool()?;
    count_of(r, |r| {
        r.marker("Village Landing Position", 0)?;
        id(r)?;
        id(r)?;
        cursor(r)
    })?;
    count_of(r, id)?;
    r.marker("Village Expedition", 0)?;
    r.u32()?;
    stock(r)?;
    id(r)?;
    r.u32()?;
    order_container(r)?;
    count_of(r, id)?;
    id(r)?;
    settlers_container(r)?;
    r.u32()?;
    for _ in 0..3 {
        r.marker("Village HarborNeedsTransfer", 5)?;
    }
    Ok(())
}

/// `VillageUpgrade`: while one runs, the target type and the upgrade's own
/// construction and levelling.
fn upgrade(r: &mut Reader) -> Result<Option<SavedUpgrade>, S2mError> {
    r.marker("VillageUpgrade", 0)?;
    if !r.bool()? {
        return Ok(None);
    }
    let target = r.u32()?;
    let (construction_left, delivered) = construction(r)?;
    Ok(Some(SavedUpgrade {
        target,
        construction_left,
        delivered,
        levelled: bulldozing(r)?,
    }))
}
