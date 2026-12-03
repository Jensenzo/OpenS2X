//! `AI System`: what the computer players know and plan (FMT-SAV-3.10).

use super::{count_of, cursor, id, Failed, SaveGame};
use crate::s2m::{FieldPos, Reader, S2mError};

/// FMT-SAV-3.10b `Ai ConstructionOrder`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedAiOrder {
    pub mode: u32,
    /// The 16 x 16 cell, (-1, -1) none.
    pub cell: (i32, i32),
    pub point: Option<FieldPos>,
    pub radius: u32,
    /// The building type's id, -1 none.
    pub building: i32,
    pub weight: u32,
    /// Game seconds when it was made.
    pub time: f32,
}

/// FMT-SAV-3.10b `Ai ExpansionTarget`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedAiTarget {
    /// 0: none.
    pub kind: u32,
    pub at: Option<FieldPos>,
    pub time: f32,
}

/// A cell marker (FMT-SAV-3.10b).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedAiMarker {
    pub set: bool,
    pub time: f32,
    pub weight: f32,
}

/// FMT-SAV-3.10d `Ai Building`: its own id is its building's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAiBuilding {
    pub id: u64,
    pub building: u64,
    pub cell: u64,
    pub needs: Vec<u64>,
    pub productions: Vec<u64>,
}

/// FMT-SAV-3.10d `Ai Need`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAiNeed {
    pub id: u64,
    pub good: u32,
    pub cell: u64,
    pub production: u64,
    pub consumer: u64,
    /// The resource square, (-1, -1) none.
    pub square: (i32, i32),
    pub waiting: bool,
    pub food: u64,
    pub need: u64,
}

/// FMT-SAV-3.10d `Ai Production`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedAiProduction {
    pub id: u64,
    pub good: u32,
    pub cell: u64,
    pub building: u64,
    pub need: u64,
}

/// FMT-SAV-3.10e `Ai Cell`.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedAiCell {
    pub id: u64,
    pub pos: (i32, i32),
    /// The centre the record names (AI-CON-1.1a's position).
    pub centre: Option<FieldPos>,
    pub depots: Vec<u64>,
    pub ordinary: Vec<u64>,
    pub military: Vec<u64>,
    pub productions: Vec<u64>,
    pub needs: Vec<u64>,
    pub crowded: SavedAiMarker,
    pub depot_wanted: SavedAiMarker,
    /// `AI CellFull`: good, its marker, its count.
    pub full: Vec<(u32, SavedAiMarker, u32)>,
    pub clearing: SavedAiMarker,
    pub clear_size: u32,
    pub forester: u64,
    pub harbours: Vec<u64>,
    pub landmass: u32,
    pub harbour_wanted: SavedAiMarker,
    pub hunter: u64,
}

/// An element of `Ai TerritoryMap` (FMT-SAV-3.10e).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedAiTerritory {
    pub building: u64,
    pub penalty: u32,
    pub results: u32,
    pub catapults: u32,
    pub attempts: u32,
}

/// The construction orders of FMT-SAV-3.10a, c, e, f: each source's order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedAiOrders {
    /// `Ai ConstructionSystem`: the order being carried out.
    pub current: Option<SavedAiOrder>,
    pub needs: Option<SavedAiOrder>,
    pub forester: Option<SavedAiOrder>,
    pub ship: Option<SavedAiOrder>,
    pub hunter: Option<SavedAiOrder>,
    pub depot: Option<SavedAiOrder>,
    pub clearing: Option<SavedAiOrder>,
    pub harbour: Option<SavedAiOrder>,
    pub military: Option<SavedAiOrder>,
    pub catapult: Option<SavedAiOrder>,
}

/// An active computer player (`AI Player` with its body), its records as they
/// stand in the file: ids and refs, FMT-SAV-3.10b (FMT-SAV-3.10a).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SavedComputer {
    pub slot: u32,
    pub profile: i32,
    pub home: Option<FieldPos>,
    pub orders: SavedAiOrders,
    /// `Ai LowResResourceMapAdds`: the expansion attempts per 16 x 16 cell.
    pub attempts: Vec<u32>,
    pub buildings: Vec<SavedAiBuilding>,
    pub needs: Vec<SavedAiNeed>,
    pub food_needs: Vec<SavedAiNeed>,
    pub productions: Vec<SavedAiProduction>,
    /// `Ai TerritoryMap`: its width, its height, its cells.
    pub territory: (u32, u32, Vec<SavedAiTerritory>),
    pub cells: Vec<SavedAiCell>,
    /// `Ai CellExpansion`, `Ai NeedsArrangement`: their targets.
    pub cell_target: Option<SavedAiTarget>,
    pub needs_target: Option<SavedAiTarget>,
    /// `Ai ExpansionSystem`: the current target, and the other it holds.
    pub current_target: Option<SavedAiTarget>,
    pub other_target: Option<SavedAiTarget>,
    /// `Ai MilitaryBuildingCreation`: the remembered target.
    pub remembered_target: Option<SavedAiTarget>,
    /// `Ai ResourceSystem`: the waiting list of needs without a cell, and
    /// the waiting need's target.
    pub waiting: Vec<u64>,
    pub waiting_target: Option<SavedAiTarget>,
    /// `Ai AttackExecution`: the target of a failed attack.
    pub attack_target: Option<SavedAiTarget>,
    /// `AI NeedsConstruction`: the need its order is for.
    pub order_need: u64,
    /// `AI ConstructionHunter`: the cell cursor of the hunter search.
    pub hunter_cursor: u32,
    /// `AI CellValidator`: the scan cursor.
    pub cell_scan: (i32, i32),
    /// `Ai ConqueredContinents`.
    pub conquered: Vec<u32>,
    /// The values of the periodic parts (FMT-SAV-3.10h).
    pub progress: SavedAiProgress,
    /// The road parts' state (FMT-SAV-3.10c).
    pub streets: SavedAiStreets,
}

/// `AI StreetConstruction`, `AI StreetOptimizer` and `AI StreetRouteOptimizer`
/// (FMT-SAV-3.10c, AI-CON-8.1 to 8.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedAiStreets {
    /// Street construction: the flag cursor (the place in the player's
    /// flags in creation order).
    pub cursor: u32,
    /// The flag in work, by the id its building gives its flag (the flag's
    /// handle); none when all bits are set.
    pub flag: Option<u64>,
    pub give_ups: u32,
    /// The excluded fields: the flag in work itself first, then the targets
    /// given up.
    pub excluded: Vec<Option<FieldPos>>,
    pub waypoint: Option<FieldPos>,
    /// The best length, the second leg's best length, the best strategy and
    /// the attempt count.
    pub length: u32,
    pub length2: u32,
    pub best: u32,
    pub attempts: u32,
    /// The target T.
    pub target: Option<FieldPos>,
    /// Street optimizer: the road cursor.
    pub optimizer_cursor: u32,
    /// Route optimizer: the building it works on (its cursor), its list X
    /// and k, i, t, w.
    pub route_building: u64,
    pub route_list: Vec<Option<FieldPos>>,
    pub route_k: u32,
    pub route_i: u32,
    pub route_t: u32,
    pub route_w: u32,
}

/// What a computer player's periodic parts have reached (FMT-SAV-3.10h).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SavedAiProgress {
    /// `Ai ExpansionSystem`: the source of the target in progress: 0 none,
    /// 1 waiting need, 2 crowded cell, 3 anywhere, 4 attack.
    pub expansion_source: u32,
    /// `Ai DestructionSystem`: the flag cursor and the last building's id.
    pub destruction_flag: u32,
    pub destruction_building: u64,
    /// `AI NeedCreation`: the stage and n of the doubling stock check.
    pub need_stage: u32,
    pub stock_check: u32,
    /// `AI LockSmith`: the last tool handled.
    pub last_tool: u32,
    /// `AI GoodsArrangement`: the step.
    pub goods_step: u32,
    /// `AI ProductionControl`: the last entry visited, a key of the property
    /// table of goods and professions.
    pub control_entry: u32,
    /// `AI ForesterConstruction`: the run's list index.
    pub forester_index: u32,
    /// `Ai MilitaryBuildingCreation`: the 3-run cooldown and the attempt count.
    pub military_cooldown: u32,
    pub military_attempts: u32,
    /// `AI MilitarySettings`: the countdown.
    pub settings_countdown: u32,
    /// `AI WeaponProduction`, `AI CoinProduction`: (k, t0).
    pub weapon_gate: (u32, f32),
    pub coin_gate: (u32, f32),
    /// `AI MilitaryUpgrade`: the cursor.
    pub upgrade_cursor: u32,
}

/// FMT-SAV-3.10: `AI System`; an active computer player's body read record
/// by record (FMT-SAV-3.10a to 3.10g), with the records whose role the spec
/// names kept.
pub(super) fn ai(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("AI System", 2)?;
    r.bool()?;
    let exists: Vec<bool> = {
        let mut slots = vec![false; 8];
        for p in &save.players {
            if let Some(s) = slots.get_mut(p.index as usize) {
                *s = true;
            }
        }
        slots
    };
    for (slot, player_exists) in exists.into_iter().enumerate() {
        r.marker("AI Player", 6)?;
        let active = r.bool()?;
        let profile = r.i32()?;
        if active {
            let body = ai_body(r).map_err(|e| Failed {
                record: Some(format!("the computer player of slot {slot}")),
                error: e,
            })?;
            save.computer_players.push(SavedComputer {
                slot: slot as u32,
                profile,
                ..body
            });
        }
        if player_exists {
            r.marker("Ai Military Map", 0)?;
            r.bool()?;
            let (w, h) = (r.u32()?, r.u32()?);
            for _ in 0..u64::from(w) * u64::from(h) {
                r.marker("AI Military Map Element", 0)?;
                r.u32()?;
                r.u32()?;
                r.u32()?;
            }
            r.u32()?;
            r.u32()?;
        }
    }
    save.ai_think = Some(r.u32()?);
    resource_map(r, "Ai ResourceMap", 1, 5)?;
    resource_map(r, "Ai LowResResourceMap", 0, 2)?;
    save.ai_enabled = Some(r.bool()?);
    Ok(())
}

/// FMT-SAV-3.10b: a pair, two `u32` without a marker; (-1, -1) is none.
fn pair(r: &mut Reader) -> Result<(i32, i32), S2mError> {
    Ok((r.u32()? as i32, r.u32()? as i32))
}

/// FMT-SAV-3.10b: `Ai ConstructionOrder` (v0).
fn ai_order(r: &mut Reader) -> Result<SavedAiOrder, S2mError> {
    r.marker("Ai ConstructionOrder", 0)?;
    Ok(SavedAiOrder {
        mode: r.u32()?,
        cell: pair(r)?,
        point: cursor(r)?,
        radius: r.u32()?,
        building: r.i32()?,
        weight: r.u32()?,
        time: r.f32()?,
    })
}

/// FMT-SAV-3.10b: `Ai ExpansionTarget` (v0).
fn ai_target(r: &mut Reader) -> Result<SavedAiTarget, S2mError> {
    r.marker("Ai ExpansionTarget", 0)?;
    Ok(SavedAiTarget {
        kind: r.u32()?,
        at: cursor(r)?,
        time: r.f32()?,
    })
}

/// A cell marker, written as `Ai Cell` version 1 (FMT-SAV-3.10b).
fn ai_marker(r: &mut Reader) -> Result<SavedAiMarker, S2mError> {
    r.marker("Ai Cell", 1)?;
    Ok(SavedAiMarker {
        set: r.bool()?,
        time: r.f32()?,
        weight: r.f32()?,
    })
}

/// `Ai ReferncesNeed`, `Ai ReferncesProduction`, `Ai ReferncesBuilding` (v0,
/// names as written): a list of refs (FMT-SAV-3.10b).
fn ai_refs(r: &mut Reader, class: &'static str) -> Result<Vec<u64>, S2mError> {
    r.marker(class, 0)?;
    count_of(r, id)
}

/// FMT-SAV-3.10d: `Ai Need` (v0).
fn ai_need(r: &mut Reader) -> Result<SavedAiNeed, S2mError> {
    r.marker("Ai Need", 0)?;
    r.bool()?;
    Ok(SavedAiNeed {
        id: id(r)?,
        good: r.u32()?,
        cell: id(r)?,
        production: id(r)?,
        consumer: id(r)?,
        square: pair(r)?,
        waiting: r.bool()?,
        food: id(r)?,
        need: id(r)?,
    })
}

/// FMT-SAV-3.10a: an active computer player's body; slot and profile are
/// the caller's.
fn ai_body(r: &mut Reader) -> Result<SavedComputer, S2mError> {
    let mut c = SavedComputer {
        home: cursor(r)?,
        ..SavedComputer::default()
    };
    ai_construction(r, &mut c)?;
    r.marker("AI NeedsArrangement", 0)?;
    r.bool()?;
    c.needs_target = Some(ai_target(r)?);
    r.marker("AI NeedsConstruction", 0)?;
    r.bool()?;
    c.orders.needs = Some(ai_order(r)?);
    c.order_need = id(r)?;
    r.marker("Ai ResourceMapAdds", 0)?;
    r.bool()?;
    count_of(r, |r| {
        r.marker("Ai ResourceMapAddsElement", 0)?;
        id(r)?;
        r.bool()
    })?;
    r.marker("Ai LowResResourceMapAdds", 0)?;
    r.bool()?;
    c.attempts = count_of(r, |r| {
        r.marker("Ai LowResResourceMapAddsElement", 0)?;
        r.u32()
    })?;
    // FMT-SAV-3.10d: buildings, needs, food needs, productions.
    c.buildings = count_of(r, |r| {
        r.marker("Ai Building", 1)?;
        r.bool()?;
        Ok(SavedAiBuilding {
            id: id(r)?,
            building: id(r)?,
            cell: id(r)?,
            needs: ai_refs(r, "Ai ReferncesNeed")?,
            productions: ai_refs(r, "Ai ReferncesProduction")?,
        })
    })?;
    c.needs = count_of(r, ai_need)?;
    c.food_needs = count_of(r, ai_need)?;
    c.productions = count_of(r, |r| {
        r.marker("Ai Production", 0)?;
        r.bool()?;
        Ok(SavedAiProduction {
            id: id(r)?,
            good: r.u32()?,
            cell: id(r)?,
            building: id(r)?,
            need: id(r)?,
        })
    })?;
    ai_territory(r, &mut c)?;
    ai_cells(r, &mut c)?;
    // FMT-SAV-3.10g, 3.10f: the other subsystems in their order.
    r.marker("Ai ExpansionSystem", 1)?;
    r.bool()?;
    c.current_target = Some(ai_target(r)?);
    c.other_target = Some(ai_target(r)?);
    c.progress.expansion_source = r.u32()?;
    r.marker("AI Expedition", 0)?;
    r.bool()?;
    ai_military(r, &mut c)?;
    r.marker("Ai ResourceSystem", 0)?;
    r.bool()?;
    c.waiting = ai_refs(r, "Ai ReferncesNeed")?;
    c.waiting_target = Some(ai_target(r)?);
    r.u32()?;
    r.marker("Ai DestructionSystem", 2)?;
    r.bool()?;
    c.progress.destruction_flag = r.u32()?;
    c.progress.destruction_building = r.u64()?;
    r.marker("AI NeedCreation", 0)?;
    r.bool()?;
    c.progress.need_stage = r.u32()?;
    c.progress.stock_check = r.u32()?;
    r.marker("AI LockSmith", 1)?;
    r.bool()?;
    id(r)?;
    c.progress.last_tool = r.u32()?;
    r.marker("AI FoodArrangement", 0)?;
    r.bool()?;
    r.marker("AI GoodsArrangement", 0)?;
    r.bool()?;
    c.progress.goods_step = r.u32()?;
    r.marker("AI ProductionControl", 0)?;
    r.bool()?;
    c.progress.control_entry = r.u32()?;
    r.marker("Ai ConqueredContinents", 0)?;
    r.bool()?;
    c.conquered = count_of(r, |r| r.u32())?;
    Ok(c)
}

/// `Ai ConstructionSystem` (v3) and its seven parts (FMT-SAV-3.10c).
fn ai_construction(r: &mut Reader, c: &mut SavedComputer) -> Result<(), S2mError> {
    r.marker("Ai ConstructionSystem", 3)?;
    r.bool()?;
    c.orders.current = Some(ai_order(r)?);
    r.u32()?;
    r.marker("AI BuildingConstruction", 0)?;
    r.bool()?;
    r.u32()?;
    ai_order(r)?;
    r.marker("AI SearchConstructionPlace", 0)?;
    r.i32()?;
    r.bool()?;
    r.marker("AI CellPositionItertator", 0)?;
    pair(r)?;
    cursor(r)?;
    r.u32()?;
    r.u32()?;
    for _ in 0..4 {
        r.u32()?;
    }
    for _ in 0..3 {
        cursor(r)?;
    }
    r.u32()?;
    r.f32()?;
    r.u32()?;
    cursor(r)?;
    r.marker("AI StreetConstruction", 2)?;
    r.bool()?;
    let st = &mut c.streets;
    st.cursor = r.u32()?;
    let flag = r.u64()?;
    st.flag = (flag != u64::MAX).then_some(flag);
    st.give_ups = r.u32()?;
    st.excluded = count_of(r, cursor)?;
    // The m records after their `u32` are not named (FMT-SAV-3.10c);
    // only an empty list reads.
    let offset = r.pos;
    if r.u32()? != 0 {
        return Err(S2mError::WrongSection {
            offset,
            expected: "no street construction records (their class is not specified)",
        });
    }
    let st = &mut c.streets;
    st.waypoint = cursor(r)?;
    st.length = r.u32()?;
    st.length2 = r.u32()?;
    st.best = r.u32()?;
    st.attempts = r.u32()?;
    st.target = cursor(r)?;
    r.marker("AI ForesterConstruction", 1)?;
    r.bool()?;
    c.orders.forester = Some(ai_order(r)?);
    c.progress.forester_index = r.u32()?;
    r.marker("AI StreetOptimizer", 1)?;
    r.bool()?;
    c.streets.optimizer_cursor = r.u32()?;
    r.marker("AI StreetRouteOptimizer", 1)?;
    r.bool()?;
    let st = &mut c.streets;
    st.route_building = r.u64()?;
    st.route_list = count_of(r, cursor)?;
    st.route_k = r.u32()?;
    st.route_i = r.u32()?;
    st.route_t = r.u32()?;
    st.route_w = r.u32()?;
    r.marker("AI ShipConstruction", 0)?;
    r.bool()?;
    c.orders.ship = Some(ai_order(r)?);
    id(r)?;
    r.marker("AI ConstructionHunter", 0)?;
    r.bool()?;
    c.orders.hunter = Some(ai_order(r)?);
    c.hunter_cursor = r.u32()?;
    Ok(())
}

/// FMT-SAV-3.10e: `Ai TerritoryMap` (v0).
fn ai_territory(r: &mut Reader, c: &mut SavedComputer) -> Result<(), S2mError> {
    r.marker("Ai TerritoryMap", 0)?;
    r.bool()?;
    let (w, h) = (r.u32()?, r.u32()?);
    let mut cells = Vec::new();
    for _ in 0..u64::from(w) * u64::from(h) {
        r.marker("AI TerritoryMap Element", 2)?;
        cells.push(SavedAiTerritory {
            building: id(r)?,
            penalty: r.u32()?,
            results: r.u32()?,
            catapults: r.u32()?,
            attempts: r.u32()?,
        });
    }
    c.territory = (w, h, cells);
    Ok(())
}

/// `Ai CellSystem` (v3) and its cells (FMT-SAV-3.10e).
fn ai_cells(r: &mut Reader, c: &mut SavedComputer) -> Result<(), S2mError> {
    r.marker("Ai CellSystem", 3)?;
    r.bool()?;
    r.marker("Ai CellDepotCreation", 0)?;
    r.bool()?;
    c.orders.depot = Some(ai_order(r)?);
    r.marker("Ai CellExpansion", 0)?;
    r.bool()?;
    c.cell_target = Some(ai_target(r)?);
    c.cells = count_of(r, |r| {
        r.marker("Ai Cell", 5)?;
        r.bool()?;
        Ok(SavedAiCell {
            id: id(r)?,
            pos: pair(r)?,
            centre: cursor(r)?,
            depots: ai_refs(r, "Ai ReferncesBuilding")?,
            ordinary: ai_refs(r, "Ai ReferncesBuilding")?,
            military: ai_refs(r, "Ai ReferncesBuilding")?,
            productions: ai_refs(r, "Ai ReferncesProduction")?,
            needs: ai_refs(r, "Ai ReferncesNeed")?,
            crowded: ai_marker(r)?,
            depot_wanted: ai_marker(r)?,
            full: {
                r.marker("AI CellFull", 0)?;
                r.bool()?;
                count_of(r, |r| {
                    let good = r.u32()?;
                    r.marker("AI CellFullElement", 0)?;
                    Ok((good, ai_marker(r)?, r.u32()?))
                })?
            },
            clearing: ai_marker(r)?,
            clear_size: r.u32()?,
            forester: id(r)?,
            harbours: ai_refs(r, "Ai ReferncesBuilding")?,
            landmass: r.u32()?,
            harbour_wanted: ai_marker(r)?,
            hunter: id(r)?,
        })
    })?;
    r.marker("AI CellValidator", 0)?;
    r.bool()?;
    c.cell_scan = pair(r)?;
    pair(r)?;
    r.marker("AI CellClearing", 0)?;
    r.bool()?;
    pair(r)?;
    pair(r)?;
    c.orders.clearing = Some(ai_order(r)?);
    r.marker("Ai HarborCreation", 1)?;
    r.bool()?;
    c.orders.harbour = Some(ai_order(r)?);
    r.bool()?;
    Ok(())
}

/// `Ai MilitarySystem` (v8) and its ten parts (FMT-SAV-3.10f).
fn ai_military(r: &mut Reader, c: &mut SavedComputer) -> Result<(), S2mError> {
    r.marker("Ai MilitarySystem", 8)?;
    r.bool()?;
    r.marker("Ai MilitaryBuildingCreation", 0)?;
    r.bool()?;
    c.orders.military = Some(ai_order(r)?);
    c.remembered_target = Some(ai_target(r)?);
    c.progress.military_cooldown = r.u32()?;
    c.progress.military_attempts = r.u32()?;
    r.marker("AI MilitarySettings", 0)?;
    r.bool()?;
    c.progress.settings_countdown = r.u32()?;
    r.marker("Ai AttackSystem", 1)?;
    r.bool()?;
    r.marker("Ai AttackTargetSelection", 0)?;
    r.bool()?;
    r.marker("Ai AttackTarget", 0)?;
    pair(r)?;
    r.u32()?;
    r.f32()?;
    r.u32()?;
    r.marker("Ai AttackExecution", 1)?;
    r.bool()?;
    cursor(r)?;
    c.attack_target = Some(ai_target(r)?);
    r.u32()?;
    r.marker("AI SoldierCreation", 0)?;
    r.bool()?;
    r.marker("AI CatapultConstruction", 0)?;
    r.bool()?;
    pair(r)?;
    r.f32()?;
    pair(r)?;
    r.u32()?;
    c.orders.catapult = Some(ai_order(r)?);
    r.marker("AI CastleSettings", 0)?;
    r.bool()?;
    r.marker("AI WeaponProduction", 0)?;
    r.bool()?;
    c.progress.weapon_gate = (r.u32()?, r.f32()?);
    r.marker("AI CoinProduction", 0)?;
    r.bool()?;
    c.progress.coin_gate = (r.u32()?, r.f32()?);
    r.marker("AI CoinArrangement", 0)?;
    r.bool()?;
    r.marker("AI MilitaryUpgrade", 1)?;
    r.bool()?;
    c.progress.upgrade_cursor = r.u32()?;
    Ok(())
}

/// A resource map: `bool`, w, h, w x h cell lists, then `tail` plain `u32`
/// (FMT-SAV-3.10).
fn resource_map(
    r: &mut Reader,
    class: &'static str,
    version: u32,
    tail: usize,
) -> Result<(), S2mError> {
    r.marker(class, version)?;
    r.bool()?;
    let (w, h) = (r.u32()?, r.u32()?);
    for _ in 0..u64::from(w) * u64::from(h) {
        r.marker("AI ResourceMapElements", 0)?;
        count_of(r, |r| {
            r.marker("AI ResourceMapElement", 0)?;
            r.u32()?;
            r.u32()?;
            r.u32()?;
            r.i32()
        })?;
    }
    for _ in 0..tail {
        r.u32()?;
    }
    Ok(())
}
