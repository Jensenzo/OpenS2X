//! The checks a world read from a snapshot passes before it is played
//! (`docs/snapshot.md`, "The checks"). The snapshot reader checks bytes:
//! lengths, variants, cut-short files. These check that what decoded hangs
//! together, so that a save damaged on the disk or made by hand is refused
//! with a reason instead of panicking in the first tick:
//!
//! - `shape`: the map's size, 1 to [`MAX_SIDE`] fields a side, and every
//!   per-field layer of that length (run before the format migrations,
//!   which walk the layers);
//! - `references`: players below 8, every field named inside the map, every
//!   road, carrier, ware and building index pointing at an entry;
//! - after the migrations, the soak runs' structural invariants
//!   (`invariants.rs`: settlers' places, one job each, the road graph).
//!
//! None of this is a game rule; a world the rules made passes all of it.

use crate::grid::Point;
use crate::snap::SnapError;
use crate::{PlayerId, World};

use crate::map::MAX_SIDE;

/// How many players a game can hold (the territory's bits, ids 0 to 7).
const PLAYERS: u8 = 8;

fn check_player(p: PlayerId, what: &str) -> Result<(), SnapError> {
    if p.0 < PLAYERS {
        Ok(())
    } else {
        Err(broken(format!("{what} names player {}", p.0)))
    }
}

fn broken(what: String) -> SnapError {
    SnapError(format!("the game does not hang together: {what}"))
}

/// The buildings a settler's job names: where it goes, works, lives or
/// defends.
fn job_targets(job: &crate::settlers::SettlerJob) -> Vec<crate::requests::Target> {
    use crate::settlers::SettlerJob as J;
    match *job {
        J::ToSite { target, .. }
        | J::ToBuilding { target }
        | J::Worker { target, .. }
        | J::Home { target }
        | J::ToMilitary { target, .. }
        | J::Garrison { target, .. } => vec![target],
        J::Attack { home, .. } => vec![home],
        J::Defend { home, defends, .. } => std::iter::once(home).chain(defends).collect(),
        _ => Vec::new(),
    }
}

/// Whether a worker at this step holds the ware he made: he waits with it
/// inside, walks it to the flag or puts it down there, and his next steps
/// take it from his hands.
fn holds_his_ware(work: &crate::Work) -> bool {
    use crate::Work as W;
    matches!(
        work,
        W::WaitRoom { .. }
            | W::Out { spot: None }
            | W::AtFlag
            | W::WaitFlag
            | W::PutDown { second: false }
    )
}

impl World {
    /// The map's size and the per-field layers' lengths.
    pub(crate) fn validate_shape(&self) -> Result<(), SnapError> {
        let t = &self.terrain;
        if !(1..=MAX_SIDE).contains(&t.width) || !(1..=MAX_SIDE).contains(&t.height) {
            return Err(broken(format!(
                "a map of {} x {} fields",
                t.width, t.height
            )));
        }
        let n = t.len();
        let samples = (4 * t.width as usize + 1) * (4 * t.height as usize + 1);
        let layers = [
            ("heights", t.heights.len(), false),
            ("states", t.states.len(), false),
            ("owners", self.owners.len(), false),
            ("explored", self.explored.len(), false),
            ("flags", self.flags.len(), false),
            ("buildings", self.buildings.len(), false),
            ("streets", self.streets.len(), false),
            ("placement", self.placement.len(), false),
            ("resources", self.resources.len(), true),
            ("ground", self.ground.len(), true),
            ("regions", self.regions.len(), true),
            ("continents", self.continents.len(), true),
        ];
        for (name, len, may_be_empty) in layers {
            if len != n && !(may_be_empty && len == 0) {
                return Err(broken(format!(
                    "the {name} layer has {len} fields, the map {n}"
                )));
            }
        }
        if !t.samples.is_empty() && t.samples.len() != samples {
            return Err(broken(format!(
                "{} height samples, the map has {samples}",
                t.samples.len()
            )));
        }
        Ok(())
    }

    /// Players, fields and indices named anywhere point at something.
    pub(crate) fn validate_references(&self) -> Result<(), SnapError> {
        self.validate_players()?;
        self.validate_buildings()?;
        self.validate_transport()?;
        self.validate_settlers()?;
        self.validate_keyed_maps()
    }

    /// Every player named, in the game's lists and its tables, is below 8.
    fn validate_players(&self) -> Result<(), SnapError> {
        check_player(self.local_player, "the local player")?;
        for &p in &self.players {
            check_player(p, "the game's players")?;
        }
        for p in self.owners.iter().chain(&self.flags).flatten() {
            check_player(*p, "a field")?;
        }
        for p in self
            .ranks
            .keys()
            .chain(self.tables.keys())
            .chain(self.tribes.keys())
            .chain(self.order_groups.keys())
            .chain(self.tool_priorities.keys())
            .chain(self.military_settings.keys())
            .chain(self.kills.keys())
            .chain(self.teams.keys())
            .chain(self.routes.keys())
            .chain(self.statistics.keys())
        {
            check_player(*p, "a player's table")?;
        }
        Ok(())
    }

    /// Each building on its own field, of a known type; the upgrades and the
    /// building list name buildings.
    fn validate_buildings(&self) -> Result<(), SnapError> {
        let t = &self.terrain;
        for (i, b) in self.buildings.iter().enumerate() {
            let Some(b) = b else { continue };
            check_player(b.owner, "a building")?;
            self.check_field(b.at, "a building")?;
            if !self.building_types.contains_key(&b.building_type) {
                return Err(broken(format!(
                    "the building at {:?} is of no known type",
                    b.at
                )));
            }
            if t.index(b.at) != i {
                return Err(broken(format!(
                    "the building of field {i} says it is at {:?}",
                    b.at
                )));
            }
        }
        for (at, to) in &self.upgrades {
            if !self.building_types.contains_key(to)
                || !t.contains(*at)
                || self.building_at(*at).is_none()
            {
                return Err(broken(format!("the upgrade at {at:?} does not fit")));
            }
        }
        for &i in &self.building_index {
            if self.buildings.get(i as usize).is_none_or(Option::is_none) {
                return Err(broken(format!(
                    "the building list names field {i}, which has none"
                )));
            }
        }
        Ok(())
    }

    /// Roads, streets, carriers and wares name each other and the map, and
    /// a carrier carries to a flag.
    fn validate_transport(&self) -> Result<(), SnapError> {
        for (id, road) in self.roads.iter().enumerate() {
            let Some(road) = road else { continue };
            check_player(road.owner, "a road")?;
            if road.path.len() < 2 {
                return Err(broken(format!("road {id} has {} fields", road.path.len())));
            }
            for &at in &road.path {
                self.check_field(at, &format!("road {id}"))?;
            }
            for c in road.carrier.iter().chain(&road.donkey) {
                if *c >= self.carriers.len() {
                    return Err(broken(format!("road {id} names carrier {c}")));
                }
            }
        }
        for s in self.streets.iter().flatten() {
            if self.roads.get(*s).is_none_or(Option::is_none) {
                return Err(broken(format!(
                    "a street names road {s}, which does not exist"
                )));
            }
        }
        for (c, carrier) in self.carriers.iter().enumerate() {
            self.check_walker(&carrier.walker, &format!("carrier {c}'s walk"))?;
            if carrier.road >= self.roads.len() {
                return Err(broken(format!("carrier {c} works road {}", carrier.road)));
            }
            for w in carrier.ware.iter().chain(&carrier.bound) {
                self.check_ware(*w, &format!("carrier {c}"))?;
            }
            // A carrier carries to a flag: a removed flag takes its roads,
            // and their carriers stop carrying.
            if let crate::transport::CarrierTask::Carry { to, .. } = carrier.task {
                if self.flag_at(to).is_none() {
                    return Err(broken(format!(
                        "carrier {c} carries to {to:?}, where no flag stands"
                    )));
                }
            }
        }
        for (id, w) in self.wares.iter().enumerate() {
            let Some(w) = w else { continue };
            match w.location {
                crate::transport::WareLocation::Flag(at) => {
                    self.check_field(at, &format!("ware {id}"))?
                }
                crate::transport::WareLocation::Carried(c) if c >= self.carriers.len() => {
                    return Err(broken(format!("ware {id} is carried by carrier {c}")));
                }
                crate::transport::WareLocation::Carried(_) => {}
            }
            if let Some(at) = w.destination {
                self.check_field(at, &format!("ware {id}'s destination"))?;
            }
            if let Some(c) = w.claimed_by {
                if c >= self.carriers.len() {
                    return Err(broken(format!("ware {id} is claimed by carrier {c}")));
                }
            }
        }
        for (&at, list) in &self.flag_wares {
            self.check_field(at, "a flag's wares")?;
            for &w in list {
                self.check_ware(w, "a flag")?;
            }
        }
        Ok(())
    }

    /// Settlers and animals stand on the map; a job's building has a field
    /// for its flag; a worker bringing out his ware holds one; a military
    /// building lists settlers that exist.
    fn validate_settlers(&self) -> Result<(), SnapError> {
        let t = &self.terrain;
        for (id, s) in self.settlers.iter().enumerate() {
            let Some(s) = s else { continue };
            check_player(s.player, &format!("settler {id}"))?;
            self.check_walker(&s.walker, &format!("settler {id}'s walk"))?;
            // The building a job names may be gone, but its field is one a
            // building can stand on: on the map, with a field for its flag.
            for target in job_targets(&s.job) {
                let has_flag = self
                    .terrain
                    .neighbour(target.at, crate::grid::direction::FLAG_DIRECTION)
                    .is_some();
                if !t.contains(target.at) || !has_flag {
                    return Err(broken(format!(
                        "settler {id}'s job names a building at {:?}, which has no flag field",
                        target.at
                    )));
                }
            }
            if let crate::settlers::SettlerJob::Worker { work, .. } = &s.job {
                if holds_his_ware(work) && s.carrying.is_none() {
                    return Err(broken(format!(
                        "settler {id} brings out his ware ({work:?}) but holds none"
                    )));
                }
            }
        }
        for (id, a) in self.animals.iter().enumerate() {
            let Some(a) = a else { continue };
            self.check_field(a.at, &format!("animal {id}"))?;
            self.check_field(a.home, &format!("animal {id}'s home"))?;
        }
        for (s, m) in &self.military {
            self.check_field(*s, "a military building")?;
            for &soldier in &m.soldiers {
                if soldier >= self.settlers.len() {
                    return Err(broken(format!(
                        "the building at {s:?} lists settler {soldier}"
                    )));
                }
            }
        }
        Ok(())
    }

    /// Every map keyed by a field names a field of the map, and those of a
    /// building name one that stands.
    fn validate_keyed_maps(&self) -> Result<(), SnapError> {
        // Every map keyed by a field.
        let keyed: Vec<(&str, Vec<Point>)> = vec![
            (
                "flag reservations",
                self.flag_reserved.keys().copied().collect(),
            ),
            ("flag bars", self.flag_bar.keys().copied().collect()),
            ("warehouses", self.warehouses.keys().copied().collect()),
            ("sites", self.sites.keys().copied().collect()),
            ("upgrades", self.upgrades.keys().copied().collect()),
            (
                "builder links",
                self.builder_links.keys().copied().collect(),
            ),
            ("deposits", self.deposits.keys().copied().collect()),
            (
                "ore fields",
                self.ore_fields.iter().flat_map(|(a, b)| [*a, *b]).collect(),
            ),
            (
                "targets",
                self.targets.iter().flat_map(|(a, b)| [*a, *b]).collect(),
            ),
            (
                "removal timers",
                self.removal_timers.keys().copied().collect(),
            ),
            (
                "cleared decorations",
                self.decorations_cleared.iter().copied().collect(),
            ),
            (
                "removed doodads",
                self.doodads_removed.keys().copied().collect(),
            ),
            ("field marks", self.field_marks.keys().copied().collect()),
            ("inputs", self.inputs.keys().copied().collect()),
            ("catapults", self.catapults.keys().copied().collect()),
            ("hunted animals", self.hunted.keys().copied().collect()),
            (
                "search timers",
                self.search_timers.keys().copied().collect(),
            ),
            (
                "fish fields",
                self.fish_fields
                    .iter()
                    .flat_map(|(a, b)| [*a, *b])
                    .collect(),
            ),
            ("signs", self.signs.keys().copied().collect()),
            ("the flag order", self.flag_order.clone()),
            ("harbour spots", self.harbour_spots.clone()),
            (
                "the military buildings",
                self.military.keys().copied().collect(),
            ),
        ];
        for (what, fields) in keyed {
            for at in fields {
                self.check_field(at, what)?;
            }
        }
        // A site, a warehouse and a military building's soldiers belong to
        // the building on their field.
        let building_keyed = [
            ("a site", self.sites.keys().copied().collect::<Vec<_>>()),
            ("a warehouse", self.warehouses.keys().copied().collect()),
            (
                "a military building",
                self.military.keys().copied().collect(),
            ),
        ];
        for (what, fields) in building_keyed {
            for at in fields {
                if self.building_at(at).is_none() {
                    return Err(broken(format!("{what} at {at:?} has no building")));
                }
            }
        }
        for (&at, &animal) in &self.hunted {
            if animal >= self.animals.len() {
                return Err(broken(format!("the hunt at {at:?} names animal {animal}")));
            }
        }
        Ok(())
    }

    fn check_field(&self, at: Point, what: &str) -> Result<(), SnapError> {
        if self.terrain.contains(at) {
            Ok(())
        } else {
            Err(broken(format!("{what} at {at:?}, off the map")))
        }
    }

    fn check_ware(&self, w: usize, what: &str) -> Result<(), SnapError> {
        if w < self.wares.len() {
            Ok(())
        } else {
            Err(broken(format!(
                "{what} names ware {w}, which does not exist"
            )))
        }
    }

    /// A walker's whole walk: where it stands, its step and the fields still
    /// to come, where it pauses and the flag its road walk goes to.
    fn check_walker(&self, w: &crate::movement::Walker, what: &str) -> Result<(), SnapError> {
        let fields = [Some(w.at), w.next, w.road_to].into_iter().flatten();
        for at in fields
            .chain(w.path.iter().copied())
            .chain(w.pauses.iter().copied())
        {
            self.check_field(at, what)?;
        }
        Ok(())
    }

    /// The soak runs' structural invariants: settlers' places, one job
    /// each, the road graph.
    pub(crate) fn validate_structure(&self) -> Result<(), SnapError> {
        match crate::invariants::structure(self).into_iter().next() {
            None => Ok(()),
            Some(v) => Err(broken(format!("{}: {}", v.invariant, v.detail))),
        }
    }
}
