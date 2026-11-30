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

fn broken(what: String) -> SnapError {
    SnapError(format!("the game does not hang together: {what}"))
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
        let t = &self.terrain;
        let player = |p: PlayerId, what: &str| {
            if p.0 < PLAYERS {
                Ok(())
            } else {
                Err(broken(format!("{what} names player {}", p.0)))
            }
        };
        let field = |at: Point, what: &str| {
            if t.contains(at) {
                Ok(())
            } else {
                Err(broken(format!("{what} at {at:?}, off the map")))
            }
        };
        player(self.local_player, "the local player")?;
        for &p in &self.players {
            player(p, "the game's players")?;
        }
        for p in self.owners.iter().chain(&self.flags).flatten() {
            player(*p, "a field")?;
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
            player(*p, "a player's table")?;
        }
        // Buildings: each on its own field, the building list naming them.
        for (i, b) in self.buildings.iter().enumerate() {
            let Some(b) = b else { continue };
            player(b.owner, "a building")?;
            field(b.at, "a building")?;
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
        // Roads, streets, carriers and wares.
        for (id, road) in self.roads.iter().enumerate() {
            let Some(road) = road else { continue };
            player(road.owner, "a road")?;
            if road.path.len() < 2 {
                return Err(broken(format!("road {id} has {} fields", road.path.len())));
            }
            for &at in &road.path {
                field(at, &format!("road {id}"))?;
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
        let ware = |w: usize, what: &str| {
            if w < self.wares.len() {
                Ok(())
            } else {
                Err(broken(format!(
                    "{what} names ware {w}, which does not exist"
                )))
            }
        };
        for (c, carrier) in self.carriers.iter().enumerate() {
            field(carrier.walker.at, &format!("carrier {c}"))?;
            if let Some(next) = carrier.walker.next {
                field(next, &format!("carrier {c}'s next step"))?;
            }
            if carrier.road >= self.roads.len() {
                return Err(broken(format!("carrier {c} works road {}", carrier.road)));
            }
            for w in carrier.ware.iter().chain(&carrier.bound) {
                ware(*w, &format!("carrier {c}"))?;
            }
        }
        for (id, w) in self.wares.iter().enumerate() {
            let Some(w) = w else { continue };
            match w.location {
                crate::transport::WareLocation::Flag(at) => field(at, &format!("ware {id}"))?,
                crate::transport::WareLocation::Carried(c) if c >= self.carriers.len() => {
                    return Err(broken(format!("ware {id} is carried by carrier {c}")));
                }
                crate::transport::WareLocation::Carried(_) => {}
            }
            if let Some(at) = w.destination {
                field(at, &format!("ware {id}'s destination"))?;
            }
            if let Some(c) = w.claimed_by {
                if c >= self.carriers.len() {
                    return Err(broken(format!("ware {id} is claimed by carrier {c}")));
                }
            }
        }
        for (&at, list) in &self.flag_wares {
            field(at, "a flag's wares")?;
            for &w in list {
                ware(w, "a flag")?;
            }
        }
        // Settlers and animals stand on the map.
        for (id, s) in self.settlers.iter().enumerate() {
            let Some(s) = s else { continue };
            player(s.player, &format!("settler {id}"))?;
            field(s.walker.at, &format!("settler {id}"))?;
            if let Some(next) = s.walker.next {
                field(next, &format!("settler {id}'s next step"))?;
            }
        }
        for (id, a) in self.animals.iter().enumerate() {
            let Some(a) = a else { continue };
            field(a.at, &format!("animal {id}"))?;
            field(a.home, &format!("animal {id}'s home"))?;
        }
        for (s, m) in &self.military {
            field(*s, "a military building")?;
            for &soldier in &m.soldiers {
                if soldier >= self.settlers.len() {
                    return Err(broken(format!(
                        "the building at {s:?} lists settler {soldier}"
                    )));
                }
            }
        }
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
            (
                "chosen recipes",
                self.chosen_recipes.keys().copied().collect(),
            ),
            (
                "mine deepenings",
                self.mine_deepenings.keys().copied().collect(),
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
                field(at, what)?;
            }
        }
        for (&at, &animal) in &self.hunted {
            if animal >= self.animals.len() {
                return Err(broken(format!("the hunt at {at:?} names animal {animal}")));
            }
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
