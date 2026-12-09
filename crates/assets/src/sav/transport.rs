//! `Transport System` and `Net System`: the packages with their orders, the
//! flags, the streets and the routing tables (FMT-SAV-3.6, 3.9).

use super::buildings::order_container;
use super::{count_of, cursor, id, records, settlers_container, Failed, SaveGame};
use crate::s2m::{FieldPos, Reader, S2mError};

/// A ware on its way, its fields in save order (FMT-SAV-3.6).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedPackage {
    pub id: u64,
    /// Set exactly when a destination is set (an order or a warehouse
    /// took it).
    pub has_target: bool,
    pub has_next: bool,
    /// The destination building.
    pub destination: u64,
    /// The carrier who claimed it at its flag, or who carries it now.
    pub carrier: u64,
    /// The flag in whose ware list it is: where it lies, or, while carried,
    /// the flag it is carried to (its place there).
    pub flag: u64,
    pub good: u32,
    /// Its next flag (TRN-CARRY-5).
    pub next: Option<FieldPos>,
    /// 1 on the ground at its flag, 0 in a carrier's hands.
    pub lying: bool,
    /// ECO-DIST's recheck counter and TRN-CARRY-3.2's wait score.
    pub recheck: u32,
    pub wait_score: u32,
}

/// `Transport BuildingNeedGood`, a building's order: the building, the good,
/// the package serving it and the tick it was filed (FMT-SAV-3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedOrder {
    pub building: u64,
    pub good: u32,
    pub package: u64,
    pub stamp: u32,
}

/// A flag of the net (FMT-SAV-3.9).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedFlag {
    pub owner: u32,
    pub id: u64,
    /// Its network id, the record's second ref: the name the routing tables
    /// give it (FMT-SAV-3.9).
    pub net: u64,
    pub field: FieldPos,
    pub links: usize,
    /// The flag's `Package Container`, the ids of the packages (`Transport
    /// Package`) lying at it (FMT-SAV-3.6, 3.9).
    pub packages: Vec<u64>,
    /// FMT-SAV-6.19: the closing `i32`, the flag's bar of TRN-CARRY-4.4 (-1
    /// none).
    pub bar: i32,
}

/// FMT-SAV-3.9: a street of the net: its fields from end to end, its end
/// flags and its carriers (the last two of its four refs).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedStreet {
    pub owner: u32,
    pub street_type: u32,
    pub id: u64,
    pub fields: Vec<FieldPos>,
    pub flags: [u64; 2],
    pub carriers: [u64; 2],
}

/// A node of a routing table: the flag a cost was first asked from and each
/// other flag with its cost, the flags by their network ids; a cost of
/// [`NO_ROUTE`] means no route (FMT-SAV-3.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRoutes {
    pub from: u64,
    pub costs: Vec<(u64, u32)>,
}

/// A stored cost meaning "no route" (FMT-SAV-3.9).
pub const NO_ROUTE: u32 = 0xffff_fffe;

/// `Transport System` (FMT-SAV-3.6).
pub(super) fn transport(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("Transport System", 0)?;
    r.bool()?;
    r.marker("Package System", 0)?;
    r.bool()?;
    records(r, "package", &mut save.packages, |r| {
        r.u32()?;
        r.marker("Transport Package", 1)?;
        let own = id(r)?;
        let has_target = r.bool()?;
        let has_next = r.bool()?;
        let destination = id(r)?;
        let carrier = id(r)?;
        let flag = id(r)?;
        let good = r.u32()?;
        let next = cursor(r)?;
        let lying = r.bool()?;
        let recheck = r.u32()?;
        let wait_score = r.u32()?;
        // Two cursors and a ref, reset whenever the destination or the
        // next flag changes.
        cursor(r)?;
        cursor(r)?;
        id(r)?;
        Ok(SavedPackage {
            id: own,
            has_target,
            has_next,
            destination,
            carrier,
            flag,
            good,
            next,
            lying,
            recheck,
            wait_score,
        })
    })?;
    r.marker("Transport PackageNeedSystem", 0)?;
    r.bool()?;
    save.package_targets = count_of(r, |r| {
        r.marker("Transport PackageNeedTarget", 0)?;
        Ok((id(r)?, id(r)?))
    })?;
    save.package_needs = save.package_targets.len();
    r.marker("Transport BuildingNeedSystem", 0)?;
    r.bool()?;
    save.building_orders = count_of(r, |r| {
        r.marker("Transport BuildingNeedGood", 1)?;
        let building = id(r)?;
        let good = r.u32()?;
        let package = id(r)?;
        let stamp = r.u32()?;
        id(r)?;
        Ok(SavedOrder {
            building,
            good,
            package,
            stamp,
        })
    })?;
    save.building_need_goods = save
        .building_orders
        .iter()
        .map(|o| (o.building, o.good))
        .collect();
    save.building_needs = save.building_need_goods.len();
    Ok(())
}

/// `Net System`: flags, streets, routing tables (FMT-SAV-3.9).
pub(super) fn net(r: &mut Reader, save: &mut SaveGame) -> Result<(), Failed> {
    r.marker("Net System", 1)?;
    r.bool()?;
    records(r, "flag", &mut save.flags, |r| {
        let owner = r.u32()?;
        r.marker("Flag", 1)?;
        let own = id(r)?;
        let net = id(r)?;
        let offset = r.pos;
        let field = cursor(r)?.ok_or(S2mError::OutOfRange {
            offset,
            what: "flag field",
            x: u32::MAX,
            y: u32::MAX,
        })?;
        let links = count_of(r, |r| {
            r.marker("Net FlagLink", 0)?;
            id(r)?;
            id(r)
        })?
        .len();
        for _ in 0..3 {
            id(r)?;
        }
        // FMT-SAV-3.6: the flag's packages, as object ids (their class is
        // open in the spec, Q-100; the autosave holds ids, Q-204).
        r.marker("Package Container", 0)?;
        r.bool()?;
        let packages = count_of(r, id)?;
        r.marker("Net Specialist", 0)?;
        settlers_container(r)?;
        order_container(r)?;
        let bar = r.i32()?;
        Ok(SavedFlag {
            owner,
            id: own,
            net,
            field,
            links,
            packages,
            bar,
        })
    })?;
    records(r, "street", &mut save.streets, |r| {
        let owner = r.u32()?;
        let street_type = r.u32()?;
        r.marker("NetStreet", 1)?;
        let own = id(r)?;
        let fields = count_of(r, cursor)?.into_iter().flatten().collect();
        r.u32()?;
        let flags = [id(r)?, id(r)?];
        let carriers = [id(r)?, id(r)?];
        r.marker("Net Street Map Updater", 0)?;
        order_container(r)?;
        r.u32()?;
        r.u32()?;
        r.f32()?;
        for _ in 0..5 {
            r.bool()?;
        }
        Ok(SavedStreet {
            owner,
            street_type,
            id: own,
            fields,
            flags,
            carriers,
        })
    })?;
    for _ in 0..8 {
        let mut tables: [Vec<SavedRoutes>; 3] = Default::default();
        for table in tables.iter_mut() {
            *table = count_of(r, |r| {
                let from = id(r)?;
                let costs = count_of(r, |r| Ok((id(r)?, r.u32()?)))?;
                Ok(SavedRoutes { from, costs })
            })?;
        }
        save.routing.push(tables);
    }
    Ok(())
}
