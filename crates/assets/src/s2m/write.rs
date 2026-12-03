//! Writing a [`Map`] back out in the layout [`super::parse`] reads
//! (`specs/FMT-s2m-map.md`). Not part of the original game's tools: it
//! lets our own code make map files (the test set of our own,
//! `crate::own_set`). It writes what the map holds and computes nothing:
//! the field states, continents and the rest are taken as given.

use super::*;

/// The unwrapped contents of `map` as a map file (FMT-S2M-1 to 6): the
/// header in version 7 (a map, FMT-S2M-1.6), every section in the version
/// the reader takes, the zero padding to a multiple of 128 (FMT-S2M-1.8).
/// A map with a save game's header (`info.save`) is written with it
/// (version 9, FMT-SAV-2.1) and its exploration in version 1, but without
/// the game block or padding: only its map part.
#[expect(clippy::too_many_lines)]
pub fn write(map: &Map) -> Vec<u8> {
    let mut w = Out::default();
    let info = &map.info;
    let save = info.save.as_ref();

    // FMT-S2M-2
    w.marker("MapInfo", if save.is_some() { 9 } else { 7 });
    w.u32(info.start_positions.len() as u32);
    for p in &info.start_positions {
        w.field(*p);
    }
    w.string(&info.name);
    w.u32(info.width);
    w.u32(info.height);
    for v in info.player_types {
        w.i32(v);
    }
    for v in info.player_records.iter().flatten() {
        w.i32(*v);
    }
    for v in info.info_values {
        w.i32(v);
    }
    w.system("Core UUID", 0);
    w.bytes.extend_from_slice(&info.uuid);
    if let Some(header) = save {
        w.u32(u32::from(header.flag));
        for name in &header.player_names {
            w.string(name);
        }
        w.u32(header.value);
    }

    // FMT-S2M-3
    w.marker("LogicSystem", 7);
    w.u64(map.logic.next_unique_id);
    w.u32(1);
    for v in map.logic.clock {
        w.f32(v);
    }
    w.system("TriggerSystem", 0);
    w.u32(map.triggers.len() as u32);
    for t in &map.triggers {
        w.system("TriggerObject", 1);
        w.id(t.id);
        w.u32(t.kind);
        w.field(t.position);
        w.u32(t.reserved);
        w.u32(u32::from(t.active));
        w.string(&t.name);
        w.u32(t.player);
        w.f32(t.timer);
    }
    w.i32(map.logic.tick);

    // FMT-S2M-4
    let size = |w: &mut Out| {
        w.u32(info.width);
        w.u32(info.height);
    };
    w.system("MapSystem", 0);
    size(&mut w);
    w.system("ElevationMap", 1);
    w.i32(map.heights.floor);
    w.u32(map.heights.width);
    w.u32(map.heights.height);
    map.heights.samples.iter().for_each(|v| w.i32(*v));
    w.system("PatternMap", 0);
    w.u32(map.patterns.len() as u32);
    map.patterns.iter().for_each(|v| w.u32(*v));
    w.system("GridStatesMap", 0);
    w.u32(map.states.len() as u32);
    map.states.iter().for_each(|v| w.u32(*v));
    w.system("Map Resources", 0);
    size(&mut w);
    for r in &map.resources {
        w.u32(r.amount);
        w.u32(r.good);
    }
    w.system("Map Territory", 0);
    size(&mut w);
    map.territory.iter().for_each(|v| w.i32(*v));
    w.system("Map Exploration", u32::from(save.is_some()));
    size(&mut w);
    map.exploration.iter().flatten().for_each(|v| w.i32(*v));
    w.system("Map Continents", 1);
    size(&mut w);
    map.continent_of.iter().for_each(|v| w.i32(*v));
    w.u32(map.continents.len() as u32);
    for c in &map.continents {
        w.marker("Map Continent", 3);
        w.u32(c.field_count);
        w.u32(u32::from(c.is_water));
        w.u32(c.index);
        c.bounds.iter().for_each(|v| w.i32(*v));
        w.u32(c.positions.len() as u32);
        c.positions.iter().for_each(|p| w.field(*p));
        w.u32(c.links.len() as u32);
        c.links.iter().for_each(|v| w.i32(*v));
    }
    w.u32(map.continents_trailer);

    // FMT-S2M-5
    w.system("resources", 4);
    w.u32(map.deposits.len() as u32);
    for d in &map.deposits {
        w.u32(d.type_id);
        w.marker("deposit", 1);
        w.id(d.id);
        w.field(d.field);
        w.id(d.linked_id);
        w.fine(d.position);
        w.f32(d.size);
        w.i32(d.unknown_a);
        w.i32(d.unknown_b);
    }
    w.u32(map.animals.len() as u32);
    for a in &map.animals {
        w.u32(a.type_id);
        w.marker("Resources Animal", 2);
        w.id(a.id);
        w.f32(a.walk_start);
        w.field(a.home);
        w.marker("Navy Movement", 1);
        w.marker("Resources Path", 0);
        w.marker("Movement Path Base", 1);
        w.u32(u32::from(a.path.is_some()));
        if let Some(path) = &a.path {
            w.u32(path.fields.len() as u32);
            path.fields.iter().for_each(|p| w.field(*p));
            w.u32(u32::from(path.unknown_a));
            w.u32(path.index);
            w.u32(u32::from(path.unknown_b));
        }
        w.field(a.position);
        w.marker("Movement Base", 0);
        w.field(a.current);
        w.field(a.destination);
        match a.step_target {
            Some(p) => w.field(p),
            None => w.field(FieldPos {
                x: u32::MAX,
                y: u32::MAX,
            }),
        }
        w.marker("Movement Interpolator", 0);
        w.f32(a.progress);
        w.f32(a.carry_over);
        w.f32(a.progress_per_tick);
        a.counters.iter().for_each(|v| w.i32(*v));
        w.id(a.linked_id);
    }
    w.system("Resources AnimalRespawn", 0);
    w.u32(map.animal_respawn.counter);
    w.u32(map.animal_respawn.target_population);
    map.animal_respawn.timer.iter().for_each(|v| w.i32(*v));
    map.resources_trailer.iter().for_each(|v| w.u32(*v));

    // FMT-S2M-6
    w.system("DoodadsSystem", 0);
    for list in [
        &map.doodads.non_blocking,
        &map.doodads.unknown,
        &map.doodads.blocking,
    ] {
        w.u32(list.len() as u32);
        for d in list {
            w.u32(d.type_id);
            w.marker("DoodadsObject", 1);
            w.id(d.id);
            w.fine(d.position);
        }
    }
    w.system("Logic Ambients", 0);
    w.u32(map.ambients.len() as u32);
    for a in &map.ambients {
        w.u32(a.sound_id);
        w.field(a.field);
    }

    // FMT-S2M-1.8
    if save.is_none() {
        let rest = w.bytes.len() % PADDING_BLOCK;
        if rest != 0 {
            w.bytes.resize(w.bytes.len() + PADDING_BLOCK - rest, 0);
        }
    }
    w.bytes
}

/// The stream primitives of FMT-S2M-1.
#[derive(Default)]
struct Out {
    bytes: Vec<u8>,
}

impl Out {
    fn u32(&mut self, v: u32) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.bytes.extend_from_slice(&v.to_le_bytes());
    }
    /// FMT-S2M-1.1: Latin-1 bytes with a length prefix (a character
    /// above 255 is written as `?`).
    fn string(&mut self, s: &str) {
        let bytes: Vec<u8> = s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect();
        self.u32(bytes.len() as u32);
        self.bytes.extend_from_slice(&bytes);
    }
    /// FMT-S2M-1.2
    fn marker(&mut self, section: &str, version: u32) {
        self.u32(version);
        self.u32(rc00::crc32(section.as_bytes()));
        self.u32(section.len() as u32);
    }
    /// A marker followed by its set flag.
    fn system(&mut self, section: &str, version: u32) {
        self.marker(section, version);
        self.u32(1);
    }
    /// FMT-S2M-1.3
    fn field(&mut self, p: FieldPos) {
        self.marker("PatternCursor", 0);
        self.u32(p.x);
        self.u32(p.y);
    }
    /// FMT-S2M-1.4
    fn fine(&mut self, p: SamplePos) {
        self.marker("ElevationCursor", 0);
        self.u32(p.x);
        self.u32(p.y);
    }
    /// FMT-S2M-1.5
    fn id(&mut self, id: u64) {
        self.marker("logic UniqueId", 0);
        self.u64(id);
    }
}
