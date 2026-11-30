//! The test set of our own (`docs/extending.md`, "A set of the project's
//! own"; not part of the original game): the least a content set needs
//! for the program to start with no original present, show its menu, list
//! a map and open it. Every file is made here by code; nothing of the
//! original is in it. Kept in `tests/fixtures/content-test`, which a test
//! checks against this code (`S2_BLESS_TEST_SET=1` writes it anew).

use s2_assets::s2m::{self, state, Continent, FieldPos, HeightGrid, Map, MapInfo, Resource};
use s2_assets::tga::Image;
use std::path::Path;

/// The test set's map: its name and its folder below `data/maps` (a
/// folder of the project's own, not one of the original's).
pub const TEST_MAP: &str = "Test_Meadow";
pub const TEST_MAP_FOLDER: &str = "own";
/// The map's size in fields.
const SIZE: u32 = 40;
/// The one terrain type id of the map. No rules know it, so it is drawn in
/// the colour generated from its number: 62's is a meadow green.
const MEADOW: u32 = 62;

/// The texts of the menus, in our own words: every key our menus ask for
/// (`menus/menu`), each with its own words (the key without its `!`,
/// `_` as a space).
const MENU_KEYS: &[&str] = &[
    "!1 Hour",
    "!1 Minute",
    "!10 Minutes",
    "!20 Minutes",
    "!45 Minutes",
    "!5 Minute",
    "!AI",
    "!AUTOSAVE",
    "!Activated",
    "!Autosave...",
    "!BACK",
    "!BORDER SCROLLING",
    "!Back",
    "!CALLSIGN",
    "!CLOSED",
    "!CONTINUE",
    "!CREDITS",
    "!Close this dialog.",
    "!Conquer 3/4 of the Map",
    "!DSL/CABLE",
    "!DayNightCycle",
    "!Delete",
    "!Destroy all enemies",
    "!Disk Full!",
    "!EXIT",
    "!Endless",
    "!Engine Settings",
    "!Engine settings",
    "!Exit to Desktop",
    "!Exit to Title",
    "!Exit to desktop?",
    "!Exit to title?",
    "!FOW",
    "!FREE CAMERA",
    "!Fullscreen",
    "!GRAPHIC QUALITY",
    "!Game Menu",
    "!Game Settings",
    "!Game settings",
    "!Gfx Settings",
    "!Graphics settings",
    "!HQ1",
    "!HQ2",
    "!HQ3",
    "!HQ4",
    "!HQ5",
    "!HQ6",
    "!HQ7",
    "!HQ8",
    "!High",
    "!INTERNET SPEED",
    "!INVALID_FILE",
    "!INVALID_MAP",
    "!ISDN",
    "!Infowindow",
    "!Input Settings",
    "!Input settings",
    "!Inverted",
    "!LAN",
    "!LOAD GAME",
    "!Load",
    "!Load Game",
    "!Low",
    "!MASTER VOLUME",
    "!MIRROR DETAILS",
    "!MIRROR QUALITY",
    "!MODE",
    "!MODEM",
    "!MOUSE SCROLLING",
    "!MULTIPLAYER",
    "!MUSIC VOLUME",
    "!Map Size",
    "!Map Size:",
    "!Map:",
    "!Medium",
    "!NONE",
    "!Network Settings",
    "!Network settings",
    "!No",
    "!Not Activated",
    "!Not Inverted",
    "!OBJ DRAW DISTANCE",
    "!OBJECT DETAILS",
    "!Off",
    "!On",
    "!Players",
    "!Players:",
    "!READY_CHECK_TOOLTIP",
    "!READY_CHECK_UNUSABLE_TOOLTIP",
    "!RESOLUTION",
    "!Remove this file?",
    "!Request!",
    "!Reset",
    "!SCROLL SPEED",
    "!SETTINGS",
    "!SHADERDETAIL",
    "!SHADOW DETAIL",
    "!SHADOW QUALITY",
    "!SINGLE PLAYER",
    "!SMART CURSOR",
    "!SOUND VOLUME",
    "!START CAMPAIGN",
    "!START FREE GAME",
    "!Save",
    "!Save Game",
    "!Saving...",
    "!Select Map",
    "!Select colour",
    "!Select game state to load.",
    "!Select people",
    "!Select severity",
    "!Settings",
    "!Sound settings",
    "!SplashText0",
    "!SplashText1",
    "!Start",
    "!Start resources:",
    "!TERRAIN QUALITY",
    "!TEXTURE QUALITY",
    "!TUTORIAL",
    "!Team 1",
    "!Team 2",
    "!Team 3",
    "!Team 4",
    "!Team 5",
    "!Team 6",
    "!Team 7",
    "!Team 8",
    "!UI VOLUME",
    "!Victory condition:",
    "!Windowed",
    "!Yes",
    "!produce 100 coins",
];

/// Every file of the test set: its path below the set and its bytes.
pub fn test_set_files() -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let maps = format!("data/maps/{TEST_MAP_FOLDER}");
    let map = test_map();
    files.push((format!("{maps}/{TEST_MAP}.s2m"), s2m::write(&map)));
    files.push((
        format!("{maps}/{TEST_MAP}.bmp"),
        s2_assets::bmp::write(&preview(&map)),
    ));
    let texts: String = MENU_KEYS
        .iter()
        .map(|key| {
            let words = key.trim_start_matches('!').replace('_', " ");
            format!("{key}\t{words}\r\n")
        })
        .collect();
    let lang = format!("data/language/{}", crate::ui::LANGUAGE);
    files.push((format!("{lang}/controls.txt"), texts.into_bytes()));
    let font = s2_assets::pixel_font::font();
    let page = s2_assets::tga::write_grey(&Image {
        width: font.width,
        height: font.height,
        rgba: font.rgba.clone(),
    });
    for f in crate::ui::FONTS {
        let page_file = format!("{}{}", f.file(), s2_assets::pixel_font::PAGE_SUFFIX);
        files.push((
            format!("{lang}/fonts/{}.fnt", f.file()),
            s2_assets::pixel_font::fnt_text(&font, f.file(), &page_file).into_bytes(),
        ));
        files.push((format!("{lang}/fonts/{page_file}"), page.clone()));
    }
    files.push(("README.txt".to_owned(), README.as_bytes().to_vec()));
    files
}

const README: &str = "\
The test set of our own (docs/extending.md, \"A set of the project's own\").\r\n\
Made by code (crates/viewer/src/content.rs); nothing of the original game is in it.\r\n\
It is the least that lets the program start with no original present, show its\r\n\
menu, list a map and open it. Write it anew with S2_BLESS_TEST_SET=1 cargo test\r\n\
-p s2-viewer --lib content:: -- --test-threads=1.\r\n";

/// Write the test set into `dir`.
pub fn write_test_set(dir: &Path) -> std::io::Result<()> {
    for (rel, bytes) in test_set_files() {
        let path = dir.join(&rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)?;
    }
    Ok(())
}

/// The height of the sample `(x, y)`: a meadow above the water (0) with
/// one low hill in the middle, in whole units (1000 per world unit).
fn height(x: u32, y: u32) -> i32 {
    let centre = (2 * SIZE) as i32;
    let (dx, dy) = (x as i32 - centre, y as i32 - centre);
    let d2 = dx * dx + dy * dy;
    let radius2 = (SIZE as i32) * (SIZE as i32);
    let hill = if d2 < radius2 {
        3000 * (radius2 - d2) / radius2
    } else {
        0
    };
    2000 + hill
}

/// The test set's map: 40 x 40 fields of one meadow, buildable, one land,
/// two start places, nothing on it (FMT-S2M-2 to 6, the values of a fresh
/// map).
pub fn test_map() -> Map {
    let cells = (SIZE * SIZE) as usize;
    let samples = 4 * SIZE + 1;
    let mut uuid = [0u8; 16];
    uuid.copy_from_slice(b"own-test-meadow1");
    let mut player_records = [[0, 0, -1, 1]; s2m::MAX_PLAYERS];
    for (i, r) in player_records.iter_mut().enumerate() {
        r[1] = i as i32;
    }
    Map {
        info: MapInfo {
            start_positions: vec![FieldPos { x: 10, y: 10 }, FieldPos { x: 30, y: 30 }],
            name: TEST_MAP.to_owned(),
            width: SIZE,
            height: SIZE,
            player_types: [0; s2m::MAX_PLAYERS],
            player_records,
            info_values: [0, 0, 10],
            uuid,
            save: None,
        },
        logic: s2m::LogicState {
            next_unique_id: 1,
            clock: [0.0; 3],
            tick: -1,
        },
        triggers: Vec::new(),
        heights: HeightGrid {
            floor: 0,
            width: samples,
            height: samples,
            samples: (0..samples)
                .flat_map(|y| (0..samples).map(move |x| height(x, y)))
                .collect(),
        },
        patterns: vec![MEADOW; cells],
        states: vec![state::FOR_BUILDING; cells],
        resources: vec![
            Resource {
                amount: 0,
                good: s2m::NO_GOOD,
            };
            cells
        ],
        territory: vec![-1; cells],
        exploration: vec![vec![0; cells]; s2m::MAX_PLAYERS],
        continent_of: vec![0; cells],
        continents: vec![Continent {
            field_count: SIZE * SIZE,
            is_water: false,
            index: 0,
            bounds: [0, 0, SIZE as i32 - 1, SIZE as i32 - 1],
            positions: Vec::new(),
            links: Vec::new(),
        }],
        continents_trailer: 0,
        deposits: Vec::new(),
        animals: Vec::new(),
        animal_respawn: s2m::AnimalRespawn {
            counter: 0,
            target_population: 8,
            timer: [0, 0],
        },
        resources_trailer: [0, 0],
        doodads: Default::default(),
        ambients: Vec::new(),
        padding: 0,
        game_block: None,
    }
}

/// The map's preview: a picture of its fields, green, lighter up the hill.
fn preview(map: &Map) -> Image {
    let (w, h) = (map.info.width, map.info.height);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let z = map.field_height(FieldPos { x, y }).unwrap_or(0);
            let lift = ((z - 2000).max(0) / 40) as u8;
            rgba.extend_from_slice(&[60 + lift / 2, 120 + lift, 50, 255]);
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/content-test")
    }

    // spec: none (the test set of our own, docs/extending.md "A set of the project's own"; its map is FMT-S2M's layout, written by s2m::write)
    #[test]
    fn the_fixture_is_the_test_set_this_code_makes() {
        let dir = fixture();
        if std::env::var_os("S2_BLESS_TEST_SET").is_some() {
            let _ = std::fs::remove_dir_all(&dir);
            write_test_set(&dir).unwrap();
        }
        let files = test_set_files();
        for (rel, bytes) in &files {
            let on_disk = std::fs::read(dir.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            assert!(
                &on_disk == bytes,
                "{rel} differs from the code (S2_BLESS_TEST_SET=1 writes it anew)"
            );
        }
        let mut count = 0;
        let mut pending = vec![dir.clone()];
        while let Some(d) = pending.pop() {
            for entry in std::fs::read_dir(&d).unwrap().flatten() {
                if entry.path().is_dir() {
                    pending.push(entry.path());
                } else {
                    count += 1;
                }
            }
        }
        assert_eq!(
            count,
            files.len(),
            "a file in the fixture the code does not make"
        );
    }

    // spec: FMT-S2M-2.1, FMT-S2M-4.1 (the test set's map reads back); UI-MENU-2.1 (it is listed)
    #[test]
    fn the_test_sets_map_reads_back_and_is_listed() {
        let map = test_map();
        let parsed = s2m::parse(&s2m::write(&map)).unwrap();
        // The reader counts the padding the writer adds (FMT-S2M-1.8).
        assert!(parsed.padding < s2m::PADDING_BLOCK);
        assert!(
            parsed
                == Map {
                    padding: parsed.padding,
                    ..map
                }
        );
        assert_eq!(parsed.terrain().width, SIZE);
        let set = fixture();
        let dir = s2_assets::GameDir::of(None, Some(&set)).unwrap();
        let maps = crate::app::all_maps(&dir);
        assert_eq!(maps.len(), 1);
        assert!(maps[0].ends_with(format!("{TEST_MAP}.s2m")));
        let folders = crate::app::project_map_folders(&dir);
        let free = crate::menus::menu::free_maps_of(&maps, &folders);
        assert_eq!(free, maps);
        assert_eq!(
            s2_assets::find_map(&dir, TEST_MAP).as_deref(),
            Some(maps[0].as_path())
        );
        // The preview beside it reads.
        let bmp = std::fs::read(maps[0].with_extension("bmp")).unwrap();
        assert_eq!(s2_assets::bmp::read(&bmp).unwrap().width, SIZE);
    }
}
