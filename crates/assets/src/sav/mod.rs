//! Save games of the original (`specs/FMT-savegame.md`): the map part is
//! the map format of `s2m` with the live values (FMT-SAV-2); the game block
//! after it (FMT-SAV-3) is read here, keeping what a game can be rebuilt
//! from and checking the rest only for its layout.

mod buildings;
mod computer;
mod fleet;
mod military;
mod settlers;
mod transport;

use crate::rc00;
use crate::s2m::{self, FieldPos, Map, Reader, S2mError};

pub use buildings::{SavedBuilding, SavedRequest, SavedUpgrade};
pub use computer::{
    SavedAiBuilding, SavedAiCell, SavedAiMarker, SavedAiNeed, SavedAiOrder, SavedAiOrders,
    SavedAiProduction, SavedAiProgress, SavedAiStreets, SavedAiTarget, SavedAiTerritory,
    SavedComputer,
};
pub use fleet::SavedShip;
pub use military::{SavedDefender, SavedFighters};
pub use settlers::{
    state, step, LivePoints, SavedAnimation, SavedHunt, SavedMovement, SavedSettler, SavedSoldier,
    SETTLER_LISTS,
};
pub use transport::{SavedFlag, SavedOrder, SavedPackage, SavedRoutes, SavedStreet, NO_ROUTE};

use buildings::villages;
use computer::ai;
use fleet::navy;
use military::military;
use settlers::settlers;
use transport::{net, transport};

/// The "none" object id (FMT-S2M-1.5).
pub const NO_ID: u64 = u64::MAX;

/// A player of `PlayerSystem` (FMT-SAV-3.3).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPlayer {
    /// `Player Military` (FMT-SAV-6.11).
    pub military: SavedMilitarySettings,
    pub index: u32,
    pub active: bool,
    pub name: String,
    /// FMT-SAV-3.3: the player's two global stocks (good id, amount).
    pub stocks: Vec<Vec<(u32, u32)>>,
}

/// FMT-SAV-6.11 (MIL-SOL-7.1): a player's military settings, in the save's
/// order.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SavedMilitarySettings {
    pub recruit_count: f32,
    pub far: f32,
    pub medium: f32,
    pub near: f32,
    pub attack: f32,
    /// 1: prefer strong soldiers.
    pub defense_type: u32,
    pub intercepting: f32,
}

/// A save game read as far as it goes: the map part, then the game block's
/// sections in order; `error` names the section the reading stopped in.
#[derive(Debug, Clone, Default)]
pub struct SaveGame {
    pub map: Option<Map>,
    pub random: Option<[u8; 8]>,
    pub players: Vec<SavedPlayer>,
    pub buildings: Vec<SavedBuilding>,
    pub remains: usize,
    pub orders: usize,
    /// Those orders, the open settler requests in queue order, and the
    /// round-robin cursor (FMT-SAV-6.8).
    pub requests: Vec<SavedRequest>,
    pub request_cursor: Option<u32>,
    pub settlers: [Vec<SavedSettler>; 6],
    pub packages: Vec<SavedPackage>,
    pub package_needs: usize,
    /// FMT-SAV-3.6: `Transport PackageNeedTarget`: a package and the
    /// warehouse it is taken to for storage (none while none is found).
    pub package_targets: Vec<(u64, u64)>,
    pub building_needs: usize,
    /// Each `Transport BuildingNeedGood`'s building and good id (FMT-SAV-3.6).
    pub building_need_goods: Vec<(u64, u32)>,
    /// The same orders with their serving package and stamp (FMT-SAV-3.6).
    pub building_orders: Vec<SavedOrder>,
    pub military_recruiting: Option<u32>,
    /// The counters of the recruiting, distance, allocation and training
    /// updates (FMT-SAV-6.9).
    pub military_counters: Option<[u32; 4]>,
    /// FMT-SAV-3.7, 3.7a: the fight records: the attackers' pairings not
    /// yet fighting (list 1), the fighting pairs in their duel order (list
    /// 2) and the interceptors (list 3).
    pub fight_pairings: Vec<SavedFighters>,
    pub fight_duels: Vec<SavedFighters>,
    pub fight_defenders: Vec<SavedDefender>,
    pub ships: usize,
    pub saved_ships: Vec<SavedShip>,
    pub flags: Vec<SavedFlag>,
    pub streets: Vec<SavedStreet>,
    /// Each player's three routing tables, the stores of network kinds 0, 1
    /// and 2 (FMT-SAV-3.9).
    pub routing: Vec<[Vec<SavedRoutes>; 3]>,
    pub ai_think: Option<u32>,
    pub ai_enabled: Option<bool>,
    /// The active computer players: slot, profile (3 for "Hard") and home field
    /// (FMT-SAV-3.10, 3.10a).
    pub computer_players: Vec<SavedComputer>,
    /// The samples of each player's first series (FMT-SAV-3.11).
    pub statistic_samples: Vec<usize>,
    /// Each player's 8 series, then 14 series, oldest sample first
    /// (FMT-SAV-3.11).
    pub statistics: Vec<Vec<Vec<u32>>>,
    /// The count of the 600-tick productivity decay (ECO-OUT-3.11), not the
    /// statistics' sampling (FMT-SAV-3.11).
    pub statistics_cycle: Option<u32>,
    /// The buildings' productivity values, by building id (FMT-SAV-6.15).
    pub productivity: Vec<(u64, f32)>,
    /// Each player's coins produced so far, frags so far and owned field count
    /// (FMT-SAV-3.11).
    pub statistic_totals: Vec<[u32; 3]>,
    pub script: Option<String>,
    pub padding: Option<usize>,
    /// The sections read completely, in order.
    pub sections: Vec<&'static str>,
    /// The parts that did not read, in file order. Reading goes on at the
    /// next section found after each, so a save loads what it can.
    pub problems: Vec<SaveProblem>,
}

impl SaveGame {
    /// The whole file was read.
    pub fn complete(&self) -> bool {
        self.problems.is_empty() && self.padding.is_some()
    }
}

/// A part of a save that did not read: its section, the record in it if a
/// list's record failed ("building 6 of 21"), the error and its offset in
/// the decoded file, and the section reading went on with (`None`: it
/// stopped there).
#[derive(Debug, Clone, PartialEq)]
pub struct SaveProblem {
    pub section: &'static str,
    pub record: Option<String>,
    pub offset: usize,
    pub error: S2mError,
    pub resumed: Option<&'static str>,
}

impl std::fmt::Display for SaveProblem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.section)?;
        if let Some(record) = &self.record {
            write!(f, ", {record}")?;
        }
        write!(f, " at offset {}: {}", self.offset, self.error)?;
        match self.resumed {
            Some(next) => write!(f, "; read on from {next}"),
            None => write!(f, "; nothing after it read"),
        }
    }
}

/// A section that did not read: the error, and the record of a list that
/// failed.
#[derive(Debug)]
struct Failed {
    record: Option<String>,
    error: S2mError,
}

impl From<S2mError> for Failed {
    fn from(error: S2mError) -> Self {
        Self {
            record: None,
            error,
        }
    }
}

/// A save file as stored (the rc00 container keyed by its file name), read as
/// far as it goes (FMT-SAV-1.2).
pub fn load(name: &str, file: &[u8]) -> Result<SaveGame, S2mError> {
    let data = rc00::decode(name, file)?;
    Ok(parse(&data))
}

/// FMT-SAV-2, 3: the decoded contents of a save, read as far as it goes.
/// A part that does not read is kept in [`SaveGame::problems`] and reading
/// goes on at the next section; without its map part nothing is read.
pub fn parse(data: &[u8]) -> SaveGame {
    let mut save = SaveGame::default();
    let stop = |error: S2mError| SaveProblem {
        section: "map part",
        record: None,
        offset: error.offset().unwrap_or(0),
        error,
        resumed: None,
    };
    let map = match s2m::parse(data) {
        Ok(map) => map,
        Err(e) => {
            save.problems.push(stop(e));
            return save;
        }
    };
    let Some(start) = map.game_block else {
        save.problems.push(stop(S2mError::WrongSection {
            offset: 0,
            expected: "MapInfo version 9",
        }));
        return save;
    };
    let fields = (map.info.width, map.info.height);
    save.map = Some(map);
    save.sections.push("map part");
    let mut r = Reader {
        data,
        pos: start,
        fields: Some(fields),
    };
    game_block(&mut r, &mut save);
    save
}

/// A section's reader.
type Section = fn(&mut Reader, &mut SaveGame) -> Result<(), Failed>;

/// FMT-SAV-3.1: the sections of `Game File Logic`, in order (`Logic Random`
/// from its version 1).
const SECTIONS: [(&str, Section); 11] = [
    ("Logic Random", |r, save| {
        save.random = Some(random(r)?);
        Ok(())
    }),
    ("PlayerSystem", |r, save| {
        save.players = players(r)?;
        Ok(())
    }),
    ("VillageSystem", villages),
    ("SettlersSystem", settlers),
    ("Transport System", transport),
    ("MilitarySystem", military),
    ("Navy System", navy),
    ("Net System", net),
    ("AI System", ai),
    ("LogicStatistics", statistics),
    ("GameScript", |r, save| {
        save.script = Some(script(r)?);
        Ok(())
    }),
];

/// FMT-SAV-3.1: `Game File Logic` and its sections in order, then the zero
/// padding (FMT-S2M-1.8). A section that does not read is a problem, and
/// reading goes on at the first later section whose marker comes after
/// the place it stopped (a marker is its class name's CRC and length,
/// FMT-S2M-1.2), so a record the reader does not know costs the rest of its
/// section only.
fn game_block(r: &mut Reader, save: &mut SaveGame) {
    let mut next = 1;
    match r.marker_of("Game File Logic", &[2]) {
        Ok(version) if version >= 1 => next = 0,
        Ok(_) => {}
        Err(error) => {
            let failed = Failed::from(error);
            match resume(r, save, "Game File Logic", failed, 0) {
                Some(i) => next = i,
                None => return,
            }
        }
    }
    while let Some(&(name, read)) = SECTIONS.get(next) {
        match read(r, save) {
            Ok(()) => {
                save.sections.push(name);
                next += 1;
            }
            Err(failed) => match resume(r, save, name, failed, next + 1) {
                Some(i) => next = i,
                None => return,
            },
        }
    }
    match r.padding() {
        Ok(n) => save.padding = Some(n),
        Err(error) => save.problems.push(SaveProblem {
            section: "padding",
            record: None,
            offset: error.offset().unwrap_or(r.pos),
            error,
            resumed: None,
        }),
    }
}

/// Note the problem of `section` and move the reader to the first section
/// from `SECTIONS[from]` on whose marker follows; its index, or `None` when
/// none does.
fn resume(
    r: &mut Reader,
    save: &mut SaveGame,
    section: &'static str,
    failed: Failed,
    from: usize,
) -> Option<usize> {
    let offset = failed.error.offset().unwrap_or(r.pos);
    let found = SECTIONS
        .iter()
        .enumerate()
        .skip(from)
        .find_map(|(i, (name, _))| find_marker(r.data, r.pos, name).map(|at| (i, at)));
    save.problems.push(SaveProblem {
        section,
        record: failed.record,
        offset,
        error: failed.error,
        resumed: found.map(|(i, _)| SECTIONS[i].0),
    });
    let (i, at) = found?;
    r.pos = at;
    Some(i)
}

/// The offset of the first marker of class `name` at or after `from`
/// (FMT-S2M-1.2: version, the name's CRC-32, its length).
fn find_marker(data: &[u8], from: usize, name: &str) -> Option<usize> {
    let mut key = rc00::crc32(name.as_bytes()).to_le_bytes().to_vec();
    key.extend((name.len() as u32).to_le_bytes());
    let start = from.checked_add(4)?;
    data.get(start..)?
        .windows(key.len())
        .position(|w| w == key)
        .map(|p| start + p - 4)
}

/// The class name whose marker is next, if it is one of `names`, without
/// reading it.
fn peek(r: &Reader, names: &[&'static str]) -> Option<&'static str> {
    let at = r.pos;
    let word = |k: usize| {
        r.data
            .get(at + 4 * k..at + 4 * k + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (crc, len) = (word(1)?, word(2)?);
    names
        .iter()
        .copied()
        .find(|n| rc00::crc32(n.as_bytes()) == crc && n.len() as u32 == len)
}

/// `u32` count, then that many records called `what` into `out`. The
/// records read stay in `out` when one fails, and the failure names it.
fn records<T>(
    r: &mut Reader,
    what: &str,
    out: &mut Vec<T>,
    mut item: impl FnMut(&mut Reader) -> Result<T, S2mError>,
) -> Result<(), Failed> {
    out.clear();
    let count = r.u32()?;
    r.byte_len(u64::from(count), 4)?;
    for n in 1..=count {
        match item(r) {
            Ok(v) => out.push(v),
            Err(error) => {
                return Err(Failed {
                    record: Some(format!("{what} {n} of {count}")),
                    error,
                })
            }
        }
    }
    Ok(())
}

/// `u32` count, then that many items.
fn count_of<T>(
    r: &mut Reader,
    mut item: impl FnMut(&mut Reader) -> Result<T, S2mError>,
) -> Result<Vec<T>, S2mError> {
    r.list(4, |r| item(r))
}

/// FMT-S2M-1.5 (FMT-SAV-3.5a `ref`).
fn id(r: &mut Reader) -> Result<u64, S2mError> {
    r.object_id()
}

/// FMT-SAV-3.5a: a `ref` that may be none (all ones).
fn some_id(r: &mut Reader) -> Result<Option<u64>, S2mError> {
    let id = r.object_id()?;
    Ok((id != crate::s2m::NO_OBJECT).then_some(id))
}

/// FMT-SAV-3.3a `Stock` (v0): `bool`, `i32`, n x (good id, amount).
fn stock(r: &mut Reader) -> Result<Vec<(u32, u32)>, S2mError> {
    r.marker("Stock", 0)?;
    r.bool()?;
    r.i32()?;
    count_of(r, |r| Ok((r.u32()?, r.u32()?)))
}

/// FMT-SAV-3.5a `good`: (`u32` valid flag, `u32` good id).
fn good(r: &mut Reader) -> Result<Option<u32>, S2mError> {
    let valid = r.u32()?;
    let good = r.u32()?;
    Ok((valid != 0).then_some(good))
}

/// A field cursor where none is allowed (FMT-S2M-1.3, in a save).
fn cursor(r: &mut Reader) -> Result<Option<FieldPos>, S2mError> {
    r.optional_field_cursor()
}

/// A fine cursor where none is allowed (FMT-S2M-1.4, in a save).
fn fine(r: &mut Reader) -> Result<Option<(u32, u32)>, S2mError> {
    r.marker("ElevationCursor", 0)?;
    let x = r.u32()?;
    let y = r.u32()?;
    Ok((x != u32::MAX && y != u32::MAX).then_some((x, y)))
}

/// `Settlers Container` (v0): a list of object ids.
fn settlers_container(r: &mut Reader) -> Result<Vec<u64>, S2mError> {
    r.marker("Settlers Container", 0)?;
    count_of(r, id)
}

/// FMT-SAV-3.2
fn random(r: &mut Reader) -> Result<[u8; 8], S2mError> {
    r.marker("Logic Random", 0)?;
    r.bool()?;
    r.array::<8>()
}

/// `PlayerSystem` with its 8 slots (FMT-SAV-3.3).
fn players(r: &mut Reader) -> Result<Vec<SavedPlayer>, S2mError> {
    r.marker("PlayerSystem", 0)?;
    r.bool()?;
    let mut out = Vec::new();
    for _ in 0..8 {
        if r.i32()? == -1 {
            continue;
        }
        out.push(player(r)?);
    }
    Ok(out)
}

/// FMT-SAV-3.3 `PlayerObject` (v5).
fn player(r: &mut Reader) -> Result<SavedPlayer, S2mError> {
    r.marker("PlayerObject", 5)?;
    let active = r.bool()?;
    let name = r.string()?;
    let index = r.u32()?;
    for _ in 0..3 {
        r.u32()?;
    }
    r.marker("PlayerLocksmith", 1)?;
    for _ in 0..12 {
        r.f32()?;
        r.f32()?;
    }
    r.u32()?;
    r.marker("Good Priorities", 0)?;
    if r.bool()? {
        count_of(r, |r| {
            r.marker("Good Priority", 0)?;
            Ok((r.u32()?, r.u32()?))
        })?;
    }
    r.marker("Good Arrangement", 0)?;
    r.bool()?;
    count_of(r, |r| {
        r.marker("Player GoodArrangementGroup", 0)?;
        r.bool()?;
        r.marker("Player ArrangementBase", 0)?;
        count_of(r, |r| {
            r.marker("Player ArrangementObject", 0)?;
            Ok((r.f32()?, r.f32()?, r.u32()?))
        })?;
        r.u32()
    })?;
    r.marker("Player Military", 0)?;
    let military = SavedMilitarySettings {
        recruit_count: r.f32()?,
        far: r.f32()?,
        medium: r.f32()?,
        near: r.f32()?,
        attack: r.f32()?,
        defense_type: r.u32()?,
        intercepting: r.f32()?,
    };
    r.marker("Messages", 0)?;
    count_of(r, |r| {
        r.marker("Message", 2)?;
        r.f32()?;
        cursor(r)?;
        r.string()?;
        r.string()?;
        r.u32()?;
        r.u32()?;
        r.marker("uniqueId", 0)?;
        r.u64()?;
        r.string()
    })?;
    let mut stocks = Vec::new();
    if active {
        stocks.push(stock(r)?);
        r.u32()?;
        r.marker("Player ShipNames", 0)?;
        r.u32()?;
        r.u32()?;
        for _ in 0..16 {
            r.bool()?;
        }
        stocks.push(stock(r)?);
    }
    Ok(SavedPlayer {
        military,
        index,
        active,
        name,
        stocks,
    })
}

/// `LogicStatistics` (FMT-SAV-3.11).
fn statistics(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("LogicStatistics", 0)?;
    save.statistics_cycle = Some(r.u32()?);
    save.productivity = count_of(r, |r| {
        let building = id(r)?;
        r.u32()?;
        let value = r.f32()?;
        r.u32()?;
        Ok((building, value))
    })?;
    for _ in 0..8 {
        r.marker("LogicPlayerStatistics", 2)?;
        let mut series = Vec::with_capacity(8 + 14);
        for _ in 0..8 + 14 {
            series.push(count_of(r, |r| r.u32())?);
        }
        save.statistic_samples
            .push(series.first().map_or(0, Vec::len));
        save.statistics.push(series);
        save.statistic_totals.push([r.u32()?, r.u32()?, r.u32()?]);
    }
    Ok(())
}

/// FMT-SAV-3.12: `GameScript`: the script path; the variables are read
/// and dropped.
fn script(r: &mut Reader) -> Result<String, S2mError> {
    r.marker("GameScript", 0)?;
    r.bool()?;
    let path = r.string()?;
    count_of(r, |r| {
        r.string()?;
        r.u32()
    })?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A class marker (FMT-S2M-1.2): version, the name's CRC-32, its length.
    fn marker(out: &mut Vec<u8>, name: &str, version: u32) {
        out.extend(version.to_le_bytes());
        out.extend(rc00::crc32(name.as_bytes()).to_le_bytes());
        out.extend((name.len() as u32).to_le_bytes());
    }

    fn words(out: &mut Vec<u8>, values: &[u32]) {
        for v in values {
            out.extend(v.to_le_bytes());
        }
    }

    // A section that does not read is a problem with its record and offset,
    // and reading goes on at the next section whose marker follows: here a
    // PlayerSystem of an unknown version, a VillageSystem whose first
    // building is not one, a SettlersSystem that reads, and a
    // Transport System after which no section follows.
    // spec: FMT-SAV-3.1, FMT-S2M-1.2 (the sections and their markers)
    #[test]
    fn a_section_that_does_not_read_is_skipped_to_the_next() {
        let mut data = Vec::new();
        marker(&mut data, "Game File Logic", 2);
        marker(&mut data, "Logic Random", 0);
        words(&mut data, &[1]);
        data.extend([1, 2, 3, 4, 5, 6, 7, 8]);
        let players_at = data.len();
        marker(&mut data, "PlayerSystem", 9);
        data.extend([0xee; 13]);
        marker(&mut data, "VillageSystem", 0);
        words(&mut data, &[0, 2, 0x1234, 0]);
        let building_at = data.len();
        marker(&mut data, "Stock", 0);
        data.extend([0xee; 7]);
        marker(&mut data, "SettlersSystem", 0);
        words(&mut data, &[1, 0, 0, 0, 0, 0, 0]);
        let transport_at = data.len();
        marker(&mut data, "Transport System", 0);
        words(&mut data, &[5]);
        let mut save = SaveGame::default();
        let mut r = Reader {
            data: &data,
            pos: 0,
            fields: Some((4, 4)),
        };
        game_block(&mut r, &mut save);
        assert_eq!(save.random, Some([1, 2, 3, 4, 5, 6, 7, 8]));
        assert_eq!(save.sections, ["Logic Random", "SettlersSystem"]);
        let found: Vec<_> = save
            .problems
            .iter()
            .map(|p| (p.section, p.record.as_deref(), p.offset, p.resumed))
            .collect();
        assert_eq!(
            found,
            [
                // An unknown version has no offset of its own: the place
                // after the marker.
                ("PlayerSystem", None, players_at + 12, Some("VillageSystem")),
                (
                    "VillageSystem",
                    Some("building 1 of 2"),
                    building_at,
                    Some("SettlersSystem")
                ),
                ("Transport System", None, transport_at + 12, None),
            ]
        );
        assert!(save.buildings.is_empty());
        assert!(!save.complete());
        assert_eq!(
            save.problems[1].to_string(),
            format!(
                "VillageSystem, building 1 of 2 at offset {building_at}: expected section \
                 `VillageBuilding` at offset {building_at}; read on from SettlersSystem"
            )
        );
    }

    fn string(out: &mut Vec<u8>, text: &str) {
        words(out, &[text.len() as u32]);
        out.extend(text.as_bytes());
    }

    fn floats(out: &mut Vec<u8>, values: &[f32]) {
        for v in values {
            out.extend(v.to_le_bytes());
        }
    }

    /// A `Stock` (FMT-SAV-3.3a): `bool`, `i32`, then the (good, amount) list.
    fn stock_of(out: &mut Vec<u8>, goods: &[(u32, u32)]) {
        marker(out, "Stock", 0);
        words(out, &[1, 0, goods.len() as u32]);
        for &(good, amount) in goods {
            words(out, &[good, amount]);
        }
    }

    /// A `PlayerObject` (v5) up to its stocks: no priorities, no
    /// arrangement groups, no messages.
    fn player_object(out: &mut Vec<u8>, active: bool, name: &str, index: u32) {
        marker(out, "PlayerObject", 5);
        words(out, &[u32::from(active)]);
        string(out, name);
        words(out, &[index, 0, 0, 0]);
        marker(out, "PlayerLocksmith", 1);
        floats(out, &[1.0; 24]);
        words(out, &[0]);
        marker(out, "Good Priorities", 0);
        words(out, &[0]);
        marker(out, "Good Arrangement", 0);
        words(out, &[1, 0]);
        marker(out, "Player Military", 0);
        floats(out, &[0.5, 0.1, 0.3, 1.0, 0.75]);
        words(out, &[2]);
        floats(out, &[0.25]);
        marker(out, "Messages", 0);
        words(out, &[0]);
    }

    // FMT-SAV-3.3: of the eight slots of a `PlayerSystem`, -1 is an empty
    // slot with nothing after it; a used slot holds a `PlayerObject`, whose
    // two global stocks (3.3a) follow only while the player is active.
    // spec: FMT-SAV-3.3, FMT-SAV-3.3a
    #[test]
    fn the_player_system_reads_its_used_slots() {
        let mut data = Vec::new();
        marker(&mut data, "PlayerSystem", 0);
        words(&mut data, &[1]);
        for slot in 0..8u32 {
            match slot {
                0 => {
                    words(&mut data, &[0]);
                    player_object(&mut data, true, "default", 0);
                    stock_of(&mut data, &[(0x8198_bf23, 12), (7, 3)]);
                    words(&mut data, &[0]);
                    marker(&mut data, "Player ShipNames", 0);
                    words(&mut data, &[4, 0]);
                    words(&mut data, &[0; 16]);
                    stock_of(&mut data, &[]);
                }
                3 => {
                    words(&mut data, &[3]);
                    player_object(&mut data, false, "AI", 3);
                }
                _ => data.extend((-1i32).to_le_bytes()),
            }
        }
        let mut r = Reader {
            data: &data,
            pos: 0,
            fields: Some((4, 4)),
        };
        let read = players(&mut r).expect("the player system");
        assert_eq!(r.pos, data.len(), "read to its end");
        let rows: Vec<_> = read
            .iter()
            .map(|p| (p.index, p.active, p.name.as_str(), p.stocks.clone()))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    0,
                    true,
                    "default",
                    vec![vec![(0x8198_bf23, 12), (7, 3)], vec![]]
                ),
                (3, false, "AI", vec![]),
            ]
        );
        assert_eq!(read[0].military.defense_type, 2);
        assert_eq!(read[0].military.intercepting, 0.25);
    }

    /// A `logic UniqueId` (FMT-S2M-1.5).
    fn object(out: &mut Vec<u8>, id: u64) {
        marker(out, "logic UniqueId", 0);
        out.extend(id.to_le_bytes());
    }

    /// A field cursor (FMT-S2M-1.3); none is all ones.
    fn field(out: &mut Vec<u8>, at: Option<(u32, u32)>) {
        marker(out, "PatternCursor", 0);
        let (x, y) = at.unwrap_or((u32::MAX, u32::MAX));
        words(out, &[x, y]);
    }

    // FMT-SAV-3.7a (FMT-SAV T16): a `Military Fight` block (v1) with an older
    // pairing on its way (a v0 record, its refs bare) in list 1, one fighting
    // pair in list 2 (both arrived, counter 3, hit pending) and one interceptor
    // in list 3 is read, record by record, and reading goes on to `Military
    // Attack` and `Military Training`.
    // spec: FMT-SAV-3.7, FMT-SAV-3.7a
    #[test]
    fn a_fight_in_progress_is_read() {
        let none = u64::MAX;
        let mut data = Vec::new();
        marker(&mut data, "MilitarySystem", 0);
        words(&mut data, &[1]);
        marker(&mut data, "Military Recruting", 0);
        words(&mut data, &[10]);
        marker(&mut data, "Military Distances", 0);
        words(&mut data, &[0]);
        marker(&mut data, "Military Allocation", 0);
        words(&mut data, &[0]);
        marker(&mut data, "Military Fight", 1);
        // List 1: a v0 record.
        words(&mut data, &[1]);
        marker(&mut data, "Military Fighters", 0);
        words(&mut data, &[1]);
        for id in [501, none, 900] {
            object(&mut data, id);
        }
        words(&mut data, &[0, 0, 0]);
        field(&mut data, None);
        words(&mut data, &[0]);
        // List 2: a fighting pair.
        words(&mut data, &[1]);
        marker(&mut data, "Military Fighters", 2);
        words(&mut data, &[1]);
        marker(&mut data, "Military FightConnections", 0);
        words(&mut data, &[1]);
        for id in [502, 601, 900] {
            object(&mut data, id);
        }
        words(&mut data, &[3, 1, 1]);
        field(&mut data, Some((2, 3)));
        words(&mut data, &[0, 1]);
        // List 3: an interceptor.
        words(&mut data, &[1]);
        marker(&mut data, "Military Defender", 0);
        words(&mut data, &[1]);
        marker(&mut data, "Military FightConnections", 0);
        words(&mut data, &[1]);
        for id in [501, 602, 900] {
            object(&mut data, id);
        }
        words(&mut data, &[1]);
        field(&mut data, Some((1, 1)));
        marker(&mut data, "Military Attack", 0);
        marker(&mut data, "Military Training", 0);
        words(&mut data, &[7]);
        let mut save = SaveGame::default();
        let mut r = Reader {
            data: &data,
            pos: 0,
            fields: Some((4, 4)),
        };
        military(&mut r, &mut save).expect("the block reads");
        assert_eq!(r.pos, data.len());
        assert_eq!(save.military_recruiting, Some(10));
        let at = |x, y| Some(FieldPos { x, y });
        assert_eq!(
            save.fight_pairings,
            [SavedFighters {
                attacker: Some(501),
                opponent: None,
                target: Some(900),
                counter: 0,
                attacker_arrived: false,
                opponent_arrived: false,
                waiting: None,
                hit_pending: false,
            }]
        );
        assert_eq!(
            save.fight_duels,
            [SavedFighters {
                attacker: Some(502),
                opponent: Some(601),
                target: Some(900),
                counter: 3,
                attacker_arrived: true,
                opponent_arrived: true,
                waiting: at(2, 3),
                hit_pending: true,
            }]
        );
        assert_eq!(
            save.fight_defenders,
            [SavedDefender {
                attacker: Some(501),
                interceptor: Some(602),
                target: Some(900),
                home_attacked: 1,
                meeting: at(1, 1),
            }]
        );
    }

    // A list keeps the records read before the one that fails.
    // spec: FMT-SAV-3.4a (the building list)
    #[test]
    fn records_before_a_failing_one_are_kept() {
        let mut data = Vec::new();
        words(&mut data, &[3, 7, 8, 0xbad]);
        let mut r = Reader {
            data: &data,
            pos: 0,
            fields: None,
        };
        let mut out = Vec::new();
        let failed = records(&mut r, "value", &mut out, |r| match r.u32()? {
            0xbad => Err(S2mError::InvalidBool {
                offset: r.pos - 4,
                value: 0xbad,
            }),
            v => Ok(v),
        })
        .unwrap_err();
        assert_eq!(out, [7, 8]);
        assert_eq!(failed.record.as_deref(), Some("value 3 of 3"));
        assert_eq!(failed.error.offset(), Some(12));
    }
}
