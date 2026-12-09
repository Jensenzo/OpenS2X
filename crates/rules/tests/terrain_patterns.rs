//! Test cases GFX-PAT T1 to T5 of `specs/GFX-terrain-patterns.md` against the
//! player's own install (`S2_GAME_DIR`; skipped when unset).

use s2_assets::terrain_patterns::TerrainPatterns;
use s2_assets::{rc00, GameDir, GameDirError};
use s2_rules::RuleSet;

const LIST: &str = "data/settings/terrain_static_data.xml";

fn install() -> Option<(GameDir, RuleSet, TerrainPatterns)> {
    let dir = match GameDir::from_env() {
        Ok(dir) => dir,
        Err(GameDirError::NotSet) => {
            s2_assets::skip_test!("S2_GAME_DIR is not set");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    let (rules, _) = s2_rules::load(&dir).unwrap_or_else(|e| panic!("{e}"));
    let path = s2_rules::resolve(dir.root(), LIST).unwrap();
    let data = std::fs::read(&path).unwrap();
    let plain = if rc00::is_wrapped(&data) {
        rc00::decode(path.to_str().unwrap(), &data).unwrap()
    } else {
        data
    };
    let list = TerrainPatterns::parse(&String::from_utf8_lossy(&plain));
    Some((dir, rules, list))
}

/// The file name (lower case) the texture path of a lookup ends in.
fn file_of(texture: &str) -> String {
    texture
        .rsplit(['\\', '/'])
        .next()
        .unwrap()
        .to_ascii_lowercase()
}

// spec: GFX-PAT-2.2, GFX-PAT-2.3 (GFX-PAT T1)
#[test]
fn rock_01_borrows_rock_00_at_its_own_scale() {
    let Some((_, _, list)) = install() else {
        return;
    };
    let found = list.resolve("z_rock_01").unwrap();
    assert_eq!(file_of(&found.texture), "z_rock_00.dds");
    assert_eq!(found.tex_scale, [0.062, 0.062]);
}

// spec: GFX-PAT-2.2 (GFX-PAT T2)
#[test]
fn l_rock_00_uses_l_ground_00() {
    let Some((_, _, list)) = install() else {
        return;
    };
    let found = list.resolve("l_rock_00").unwrap();
    assert_eq!(file_of(&found.texture), "l_ground_00.dds");
    assert_eq!(found.tex_scale, [0.085, 0.085]);
}

// GFX-PAT T3, 2.4
#[test]
fn sand_01_is_an_alias_of_seaground() {
    let Some((_, _, list)) = install() else {
        return;
    };
    let found = list.resolve("z_sand_01").unwrap();
    assert_eq!(file_of(&found.texture), "z_seaground_00.dds");
    assert_eq!(found.tex_scale, [0.06, 0.06]);
}

// spec: GFX-PAT-2.3, GFX-PAT-3.2 (GFX-PAT T4)
#[test]
fn rock_04_scales_differently_along_and_across() {
    let Some((_, _, list)) = install() else {
        return;
    };
    let found = list.resolve("z_rock_04").unwrap();
    assert_eq!(file_of(&found.texture), "z_rock_00.dds");
    assert_eq!(found.tex_scale, [0.09, 0.16]);
}

// GFX-PAT T5, 1.3: every gfx name of patterns.lua resolves to a file.
#[test]
fn every_gfx_name_resolves_to_an_existing_file() {
    let Some((dir, rules, list)) = install() else {
        return;
    };
    let names: std::collections::BTreeSet<&str> = rules
        .patterns
        .iter()
        .filter_map(|p| p.gfx_name.as_deref())
        .collect();
    assert_eq!(names.len(), 73);
    for name in names {
        let found = list
            .resolve(name)
            .unwrap_or_else(|| panic!("{name}: no entry"));
        let path = found.texture.replace('\\', "/");
        let file = s2_rules::resolve(dir.root(), &path).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(file.is_file(), "{name}: {}", file.display());
    }
}

/// Every sea-ground entry and `z_water_00` has render type 1, the underwater
/// ground; the other types are 2 (swamp), 3 (specular) and 4, 5 (lava), and an
/// entry without a type has 0.
// spec: GFX-WATER-2.1
#[test]
fn the_sea_ground_is_render_type_1() {
    let Some((_, _, list)) = install() else {
        return;
    };
    let mut underwater: Vec<&str> = list
        .entries
        .iter()
        .filter(|e| e.kind == 1)
        .map(|e| e.name.as_str())
        .collect();
    underwater.sort_unstable();
    assert_eq!(
        underwater,
        [
            "m_seaground_00",
            "m_seaground_01",
            "z_seaground_00",
            "z_seaground_01",
            "z_seaground_02",
            "z_seaground_03",
            "z_seaground_04",
            "z_seaground_05",
            "z_water_00"
        ]
    );
    assert!(list.entries.iter().all(|e| e.kind <= 5), "types 0 to 5");
    for kind in [0, 2, 3, 4, 5] {
        assert!(list.entries.iter().any(|e| e.kind == kind), "type {kind}");
    }
}

/// The spec's pattern table, row by row: gfx name, texture file, texScale u
/// and v, fields per repeat along a row and rows per repeat.
const TABLE: [(&str, &str, f32, f32, f32, f32); 73] = [
    ("z_border_00", "plates.dds", 0.15, 0.15, 1.11, 1.28),
    ("z_water_00", "waterground.dds", 0.15, 0.15, 1.11, 1.28),
    ("z_acre_00", "z_acre_00.dds", 0.13, 0.13, 1.28, 1.48),
    ("z_meadow_00", "z_meadow_00.dds", 0.065, 0.065, 2.56, 2.96),
    ("z_meadow_01", "z_meadow_01.dds", 0.06, 0.06, 2.78, 3.21),
    ("z_meadow_02", "z_meadow_02.dds", 0.08, 0.08, 2.08, 2.41),
    ("z_meadow_03", "z_meadow_03.dds", 0.055, 0.055, 3.03, 3.50),
    ("z_meadow_04", "z_meadow_04.dds", 0.13, 0.13, 1.28, 1.48),
    ("z_meadow_05", "z_meadow_05.dds", 0.13, 0.13, 1.28, 1.48),
    ("z_meadow_06", "z_meadow_06.dds", 0.13, 0.13, 1.28, 1.48),
    ("z_meadow_07", "z_meadow_07.dds", 0.06, 0.06, 2.78, 3.21),
    ("z_meadow_09", "z_meadow_09.dds", 0.08, 0.08, 2.08, 2.41),
    ("z_sand_00", "z_sand_00.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_sand_01", "z_seaground_00.dds", 0.06, 0.06, 2.78, 3.21),
    ("z_sand_02", "z_sand_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_sand_03", "z_sand_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_sand_04", "z_sand_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_sand_05", "z_sand_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_sand_06", "z_sand_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("z_earth_01", "z_earth_01.dds", 0.08, 0.08, 2.08, 2.41),
    ("z_rock_00", "z_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("z_rock_01", "z_rock_00.dds", 0.062, 0.062, 2.69, 3.10),
    ("z_rock_02", "z_rock_00.dds", 0.13, 0.13, 1.28, 1.48),
    ("z_rock_03", "z_rock_03.dds", 0.075, 0.075, 2.22, 2.57),
    ("z_rock_04", "z_rock_00.dds", 0.09, 0.16, 1.85, 1.20),
    ("z_rock_05", "z_rock_00.dds", 0.16, 0.09, 1.04, 2.14),
    ("z_rock_06", "z_rock_03.dds", 0.045, 0.045, 3.70, 4.28),
    ("z_rock_07", "z_rock_04.dds", 0.075, 0.075, 2.22, 2.57),
    ("z_rock_08", "z_rock_05.dds", 0.075, 0.075, 2.22, 2.57),
    ("z_rock_09", "z_rock_06.dds", 0.075, 0.075, 2.22, 2.57),
    ("z_snow_00", "z_snow_00.dds", 0.1, 0.1, 1.67, 1.92),
    (
        "z_seaground_00",
        "z_seaground_00.dds",
        0.06,
        0.06,
        2.78,
        3.21,
    ),
    (
        "z_seaground_01",
        "z_seaground_01.dds",
        0.13,
        0.13,
        1.28,
        1.48,
    ),
    ("z_seaground_02", "z_sand_00.dds", 0.085, 0.085, 1.96, 2.26),
    (
        "z_seaground_03",
        "z_seaground_03.dds",
        0.13,
        0.13,
        1.28,
        1.48,
    ),
    ("z_seaground_04", "z_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("z_seaground_05", "z_rock_03.dds", 0.09, 0.09, 1.85, 2.14),
    ("z_swamp_00", "z_swamp_00.dds", 0.035, 0.035, 4.76, 5.50),
    ("z_swamp_01", "z_swamp_01.dds", 0.07, 0.07, 2.38, 2.75),
    ("z_swamp_02", "z_swamp_02.dds", 0.065, 0.065, 2.56, 2.96),
    ("z_pavement_00", "z_pavement_00.dds", 0.15, 0.15, 1.11, 1.28),
    ("z_ground_00", "z_ground_00.dds", 0.08, 0.08, 2.08, 2.41),
    ("l_ground_00", "l_ground_00.dds", 0.085, 0.085, 1.96, 2.26),
    ("l_ground_01", "l_ground_01.dds", 0.095, 0.095, 1.75, 2.03),
    ("l_rock_00", "l_ground_00.dds", 0.085, 0.085, 1.96, 2.26),
    ("l_rock_01", "l_ground_00.dds", 0.075, 0.075, 2.22, 2.57),
    ("l_rock_02", "l_ground_00.dds", 0.085, 0.065, 1.96, 2.96),
    ("l_rock_03", "l_rock_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("l_ground_02", "l_ground_02.dds", 0.06, 0.06, 2.78, 3.21),
    ("l_ground_03", "l_ground_03.dds", 0.095, 0.095, 1.75, 2.03),
    ("l_ground_04", "l_ground_00.dds", 0.085, 0.085, 1.96, 2.26),
    ("l_ground_05", "l_ground_01.dds", 0.095, 0.095, 1.75, 2.03),
    ("l_sand_00", "l_sand_00.dds", 0.085, 0.085, 1.96, 2.26),
    ("l_meadow_00", "l_meadow_00.dds", 0.075, 0.075, 2.22, 2.57),
    ("m_meadow_00", "m_meadow_00.dds", 0.08, 0.08, 2.08, 2.41),
    ("m_meadow_01", "m_meadow_01.dds", 0.07, 0.07, 2.38, 2.75),
    ("m_meadow_02", "m_meadow_02.dds", 0.07, 0.07, 2.38, 2.75),
    ("m_meadow_03", "m_meadow_02.dds", 0.08, 0.08, 2.08, 2.41),
    ("m_ground_00", "m_ground_00.dds", 0.08, 0.08, 2.08, 2.41),
    ("m_ground_01", "m_ground_01.dds", 0.07, 0.07, 2.38, 2.75),
    ("m_rock_00", "m_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("m_rock_01", "m_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("m_rock_02", "m_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("m_rock_03", "m_rock_01.dds", 0.055, 0.055, 3.03, 3.50),
    ("m_rock_04", "m_rock_01.dds", 0.085, 0.085, 1.96, 2.26),
    ("m_rock_05", "m_rock_01.dds", 0.04, 0.04, 4.17, 4.81),
    ("m_seaground_00", "m_rock_00.dds", 0.09, 0.09, 1.85, 2.14),
    ("m_seaground_01", "m_rock_01.dds", 0.055, 0.055, 3.03, 3.50),
    ("m_rock_06", "m_rock_09.dds", 0.045, 0.045, 3.70, 4.28),
    ("m_rock_07", "m_rock_07.dds", 0.075, 0.075, 2.22, 2.57),
    ("m_rock_08", "m_rock_08.dds", 0.075, 0.075, 2.22, 2.57),
    ("m_rock_09", "m_rock_09.dds", 0.075, 0.075, 2.22, 2.57),
    ("m_rock_10", "m_rock_10.dds", 0.075, 0.075, 2.22, 2.57),
];

/// Every gfx name of the spec's table draws with the texture file and
/// texScale it gives (through an alias where it has one), and the repeats
/// follow from the scale: 1 / (6 u) fields along a row, 1 / (5.19615 v) rows.
// spec: GFX-PAT-4, GFX-PAT-3.2
#[test]
fn every_pattern_of_the_table() {
    let Some((_, _, list)) = install() else {
        return;
    };
    assert_eq!(list.entries.len(), TABLE.len());
    let two = |x: f32| (x * 100.0).round() / 100.0;
    for (name, file, u, v, fields, rows) in TABLE {
        let found = list.resolve(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(file_of(&found.texture), file.to_ascii_lowercase(), "{name}");
        assert_eq!(found.tex_scale, [u, v], "{name}");
        assert_eq!(two(1.0 / (6.0 * u)), fields, "{name}");
        assert_eq!(two(1.0 / (5.196_15 * v)), rows, "{name}");
    }
}
