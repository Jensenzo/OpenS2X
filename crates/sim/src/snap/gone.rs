//! Fields the state no longer has, whose places stay in the bytes, so that
//! this format's saves are read and written as before. Each was a map, a set
//! or an option that only a game with a project's own rules ever filled: its
//! empty value is the one byte 0, which is written for it. A save that holds
//! something there needs rules this build does not have, and is refused.

use super::{Reader, Shape, SnapError, Writer};

/// The place of a field that is gone.
pub struct Field {
    name: &'static str,
    /// The format it came with: older bytes have no place for it.
    since: u32,
    /// What it held, as the format's description ([`Shape`]) says it.
    held: &'static str,
}

const fn field(name: &'static str, since: u32, held: &'static str) -> Field {
    Field { name, since, held }
}

/// The places after `recipes` in the world.
pub const WORLD: &[Field] = &[
    field("recipe_sets", 76, "map<u32, seq<s2_sim::rules::Recipe>>"),
    field("chosen_recipes", 76, "map<(u32, u32), u32>"),
    field("deepenings", 77, "map<u32, s2_sim::deepening::Deepening>"),
    field(
        "first_resources",
        77,
        "map<(u32, u32), s2_sim::workshop::FieldResource>",
    ),
    field(
        "mine_deepenings",
        77,
        "map<(u32, u32), s2_sim::deepening::MineDeepening>",
    ),
    field("recipe_groups", 78, "map<u32, seq<u32>>"),
    field("recipe_keep", 78, "map<u32, u32>"),
    field("paving_rule", 79, "Option<s2_sim::paving::PavingRule>"),
    field("pavings", 79, "map<u32, s2_sim::paving::PavingWork>"),
    field("paved", 79, "seq<u32>"),
];

/// The places after `recipes` in the rules.
pub const RULES: &[Field] = &[
    field("recipe_sets", 76, "map<u32, seq<s2_sim::rules::Recipe>>"),
    field("deepenings", 77, "map<u32, s2_sim::deepening::Deepening>"),
    field("recipe_groups", 78, "map<u32, seq<u32>>"),
    field("recipe_keep", 78, "map<u32, u32>"),
    field("paving", 79, "Option<s2_sim::paving::PavingRule>"),
];

/// The types those fields held, for the format's description.
const TYPES: &[(&str, &[&str])] = &[
    (
        "s2_sim::rules::Recipe",
        &["product: u32", "inputs: seq<(u32, u32)>"],
    ),
    (
        "s2_sim::deepening::Deepening",
        &[
            "share_per_mille: u32",
            "most: u32",
            "costs: seq<(u32, u32)>",
            "food: seq<u32>",
        ],
    ),
    (
        "s2_sim::deepening::MineDeepening",
        &["done: u32", "under_way: bool"],
    ),
    (
        "s2_sim::paving::PavingRule",
        &["good: u32", "per_field: u32", "speed_percent: u32"],
    ),
    (
        "s2_sim::paving::PavingWork",
        &["needed: u32", "sent: u32", "laid: u32"],
    ),
];

/// Writes each place as empty.
pub fn put(fields: &[Field], w: &mut Writer) {
    w.bytes.extend(fields.iter().map(|_| 0));
}

/// Reads the places these bytes have, which must be empty.
pub fn get(fields: &[Field], r: &mut Reader) -> Result<(), SnapError> {
    for f in fields {
        if r.format() >= f.since && r.get::<u8>()? != 0 {
            return Err(r.error(&format!(
                "a project's rule this version does not have ({})",
                f.name
            )));
        }
    }
    Ok(())
}

/// The places' lines in the format's description.
pub fn shape(fields: &[Field], s: &mut Shape) -> Vec<String> {
    for (name, lines) in TYPES {
        s.define(name, |_| lines.iter().map(|l| l.to_string()).collect());
    }
    fields
        .iter()
        .map(|f| format!("{} @{}: {}", f.name, f.since, f.held))
        .collect()
}
