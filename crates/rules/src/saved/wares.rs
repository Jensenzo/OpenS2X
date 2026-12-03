//! The wares of a save of the original: at the flags, in the carriers' hands
//! and in the workers' hands.

use std::collections::{BTreeMap, HashMap, HashSet};

use s2_assets::sav::{SaveGame, SavedPackage, NO_ID};
use s2_sim::{PlayerId, RestoredWare};

use super::{player, point};

/// The wares lying at the flags, in each flag's order: the owner, the flag's
/// field and the good. A flag's list also names the packages carried to it, which
/// are not among these (FMT-SAV-3.6).
pub fn saved_wares(save: &SaveGame) -> Vec<(PlayerId, (u32, u32), u32)> {
    let lying: BTreeMap<u64, u32> = save
        .packages
        .iter()
        .filter(|p| p.lying)
        .map(|p| (p.id, p.good))
        .collect();
    save.flags
        .iter()
        .flat_map(|f| {
            f.packages
                .iter()
                .filter_map(|id| lying.get(id))
                .map(move |&good| (player(f.owner), point(f.field), good))
        })
        .collect()
}

/// The packages in hands whose carrier is a worker a building names: that
/// building's field and the good (FMT-SAV-3.5a).
pub fn saved_products(save: &SaveGame) -> Vec<((u32, u32), u32)> {
    let named: HashMap<u64, (u32, u32)> = save
        .buildings
        .iter()
        .flat_map(|b| b.workers.iter().map(move |&w| (w, point(b.field))))
        .collect();
    let workers: HashSet<u64> = save.settlers[0].iter().map(|s| s.id).collect();
    save.packages
        .iter()
        .filter(|p| !p.lying && workers.contains(&p.carrier))
        .filter_map(|p| Some((*named.get(&p.carrier)?, p.good)))
        .collect()
}

/// The save's packages for `World::restore` (FMT-SAV-3.6): each flag's list in
/// its order, then the packages in carriers' hands with no flag place. Those of a
/// flag's list lie there, or are in the hands of the carrier their carrier ref
/// names, carried to that flag.
pub fn restored_wares(save: &SaveGame) -> Vec<RestoredWare> {
    let links = Links::of(save);
    // One in a named worker's hands is his product (`saved_products`), not a ware
    // yet, whether a flag's list names it or not (FMT-SAV-3.5a).
    let workers: HashSet<u64> = save
        .buildings
        .iter()
        .flat_map(|b| b.workers.iter().copied())
        .collect();
    let packages: HashMap<u64, &SavedPackage> = save
        .packages
        .iter()
        .filter(|p| p.lying || !workers.contains(&p.carrier))
        .map(|p| (p.id, p))
        .collect();
    let mut listed = HashSet::new();
    let mut out = Vec::new();
    for f in &save.flags {
        for id in &f.packages {
            if let Some(p) = packages.get(id) {
                if listed.insert(*id) {
                    out.push(links.ware(p, Some((point(f.field), f.owner))));
                }
            }
        }
    }
    out.extend(
        save.packages
            .iter()
            .filter(|p| !listed.contains(&p.id) && packages.contains_key(&p.id))
            .map(|p| links.ware(p, None)),
    );
    out
}

/// A field and the player who owns what stands there.
type Place = ((u32, u32), u32);

/// What the packages of a save name, by the ids they name it by.
struct Links {
    buildings: HashMap<u64, Place>,
    flags: HashMap<u64, Place>,
    /// Each carrier's street, whether he is its donkey, and the street's owner.
    streets: HashMap<u64, (usize, bool, u32)>,
    /// The stamp of the order a package serves (`BuildingNeedGood`).
    stamps: HashMap<u64, u32>,
    /// The warehouse a package is to be stored in (`PackageNeedTarget`).
    stored: HashMap<u64, u64>,
}

impl Links {
    fn of(save: &SaveGame) -> Self {
        let carriers: HashSet<u64> = save.settlers[2].iter().map(|s| s.id).collect();
        Self {
            buildings: save
                .buildings
                .iter()
                .map(|b| (b.id, (point(b.field), b.owner)))
                .collect(),
            flags: save
                .flags
                .iter()
                .map(|f| (f.id, (point(f.field), f.owner)))
                .collect(),
            streets: save
                .streets
                .iter()
                .enumerate()
                .flat_map(|(i, s)| {
                    [(s.carriers[0], false), (s.carriers[1], true)]
                        .into_iter()
                        .filter(|(id, _)| *id != NO_ID && carriers.contains(id))
                        .map(move |(id, donkey)| (id, (i, donkey, s.owner)))
                })
                .collect(),
            stamps: save
                .building_orders
                .iter()
                .filter(|o| o.package != NO_ID)
                .map(|o| (o.package, o.stamp))
                .collect(),
            stored: save
                .package_targets
                .iter()
                .filter(|(_, warehouse)| *warehouse != NO_ID)
                .copied()
                .collect(),
        }
    }

    /// Where the package is to go, and whether it is to be stored there. A
    /// warehouse comes before the building of an order.
    fn destination(&self, p: &SavedPackage) -> Option<(Place, bool)> {
        let warehouse = self.stored.get(&p.id).and_then(|w| self.buildings.get(w));
        let building = (p.destination != NO_ID)
            .then(|| self.buildings.get(&p.destination))
            .flatten();
        match (warehouse, building) {
            (Some(w), _) => Some((*w, true)),
            (None, Some(b)) if p.has_target => Some((*b, false)),
            _ => None,
        }
    }

    /// The package as a ware, at the flag whose list names it, else at the one
    /// its flag ref names. The owner is the flag's, else the carrier's street's,
    /// else the destination's.
    fn ware(&self, p: &SavedPackage, listed_at: Option<Place>) -> RestoredWare {
        let flag = listed_at.or_else(|| {
            (p.flag != NO_ID)
                .then(|| self.flags.get(&p.flag))
                .flatten()
                .copied()
        });
        let carrier = self.streets.get(&p.carrier).copied();
        let carried = carrier.filter(|_| !p.lying);
        let destination = self.destination(p);
        let owner = flag
            .map(|f| f.1)
            .or(carried.map(|c| c.2))
            .or(destination.map(|d| d.0 .1))
            .unwrap_or(u32::MAX);
        RestoredWare {
            player: player(owner),
            good: p.good,
            lying_at: flag.filter(|_| p.lying).map(|f| f.0),
            carried_by: carried.map(|c| (c.0, c.1)),
            claimed_by: carrier.filter(|_| p.lying).map(|c| (c.0, c.1)),
            to: flag.filter(|_| !p.lying).map(|f| f.0),
            next: p.next.filter(|_| p.has_next).map(point),
            destination: destination.map(|((at, _), storage)| (at, storage)),
            order_stamp: destination
                .filter(|(_, storage)| !storage)
                .and(self.stamps.get(&p.id))
                .map(|&s| u64::from(s)),
            recheck: p.recheck,
            wait_score: p.wait_score,
        }
    }
}
