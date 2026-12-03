//! Game rule tables, set up by running the original property scripts
//! (`specs/LUA-properties-api.md`) in an embedded Lua.
//!
//! [`load`] runs `data/scripts/properties/data.lua` of the player's install and
//! returns a [`RuleSet`]: goods, professions, buildings, terrain types,
//! deposits, doodads, animals, sounds, AI profiles and global settings, keyed
//! by the scripts' ids.

pub mod mission;
pub mod model;
mod saved;
pub mod scenario;
pub mod script;
mod setup;
mod sim_rules;

use std::path::PathBuf;
use std::rc::Rc;

use s2_assets::{rc00, GameDir};

pub use model::RuleSet;
pub use saved::{
    computer_players, random_words, restore_game, restored_wares, saved_builder_units,
    saved_builder_walks, saved_builders, saved_fights, saved_homeward, saved_products,
    saved_requests, saved_steps, saved_wares, saved_workers_back, saved_workers_back_fine,
    saved_workers_on_way, saved_workers_outdoors, saved_workers_resting, saved_workers_waiting,
    saved_workers_working,
};
pub use script::{LoadReport, Overlay, ScriptError, ScriptSource};
pub use setup::{game_setup, new_game, new_world, setup_of_players, SetupPlayer};
pub use sim_rules::{
    grow_ticks, DistributionTable, CONSTRUCTION, DEFAULT_TREE, DISTRIBUTION, FOUND_MESSAGES,
    GROWING_SPEED, GROWING_START, HEADQUARTERS, MINE_FOOD, OWN_CYCLES, PRODUCTION_COUNTERS,
    START_STOCK, TOOLS_GROUP, TOOL_SLOTS, TREE_FAMILIES,
};

/// The entry point, as a game-relative path (LUA-PROP-1.2).
pub const ENTRY_SCRIPT: &str = r"data\scripts\properties\data.lua";

/// Run the property scripts of an install.
pub fn load(game_dir: &GameDir) -> Result<(RuleSet, LoadReport), ScriptError> {
    let source = InstallSource::of(game_dir);
    script::run(Rc::new(source), ENTRY_SCRIPT)
}

/// Run the property scripts of an install, then `overlays` in the same
/// environment (see [`script::Overlay`]).
pub fn load_with_overlays(
    game_dir: &GameDir,
    overlays: &[script::Overlay],
) -> Result<(RuleSet, LoadReport), ScriptError> {
    let source = InstallSource::of(game_dir);
    script::run_with_overlays(Rc::new(source), ENTRY_SCRIPT, overlays)
}

/// Scripts read from an install: file names matched without regard to case
/// (LUA-PROP-1.3) and unwrapped from the rc00 container (FMT-RC). A script
/// in one of `overlays` (the [`GameDir`]'s, `docs/extending.md`) takes the
/// place of the install's script of the same path.
pub struct InstallSource {
    pub root: PathBuf,
    pub overlays: Vec<PathBuf>,
}

impl InstallSource {
    /// The scripts of `game_dir`, with its overlay folders.
    pub fn of(game_dir: &GameDir) -> Self {
        Self {
            root: game_dir.root().to_path_buf(),
            overlays: game_dir.overlays().to_vec(),
        }
    }
}

impl ScriptSource for InstallSource {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let file = s2_assets::find_in(&self.overlays, &self.root, path)?;
        let data = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        if rc00::is_wrapped(&data) {
            // The key depends on the file's own name (FMT-RC-2), so decode
            // with the name found on disk.
            let name = file.to_str().ok_or("path is not valid UTF-8")?;
            rc00::decode(name, &data).map_err(|e| format!("{path}: {e}"))
        } else {
            Ok(data)
        }
    }
}

/// The case-insensitive file lookup, now in `s2_assets` (kept here for
/// the crates that call it by this path).
pub use s2_assets::resolve;
