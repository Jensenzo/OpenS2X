//! The program: the map viewer (`s2-viewer`, 2D and 3D, with the debug
//! panels) and the game (`OpenS2X`, the original menus and interface).
//! Bevy does the drawing and the input and nothing else: the rules are the
//! simulation's (`s2-sim`), files are read by `s2-assets`, the rule set
//! comes from `s2-rules`, computer players from `s2-ai`.
//!
//! One directory per job (`docs/architecture.md`, "The viewer"):
//!
//! | Module | Job |
//! |---|---|
//! | `app` | command-line options, the Bevy app with its plugins and systems |
//! | `game` | the viewer's state, loading a map, the game clock and the step of the world |
//! | `input` | the 2D view's input and the debug mode's keyboard editing |
//! | `render` | drawing: the 3D view, terrain, models, textures, the 2D map view |
//! | `world` | scene building: what the 3D view draws from the simulation |
//! | `animation` | clips, poses, which clip a settler or object plays |
//! | `ui` | the in-game interface and the debug panels |
//! | `menus` | the menus outside the game, campaign, the settings file |
//! | `audio` | sound effects and music |
//! | `films` | the films and their subtitles |
//! | `tools` | the play harness, colour probe, model view, screenshots and scenes |
//! | `extend` | the extension points a project builds on (`docs/extending.md`) |
//! | `content` | the test set of our own, a content set made by code |
//! | `standin` | stand-ins for the files a content set does not have |
//! | `files` | models, sounds and textures read ahead off the main thread |
//!
//! A directory module keeps its types and entry points in `mod.rs` and
//! re-exports its parts' items, so a path such as `crate::game::load_map`
//! does not name the file the item is in.

mod animation;
mod app;
mod audio;
mod content;
pub mod extend;
mod files;
mod films;
mod game;
mod input;
mod menus;
mod render;
mod standin;
mod tools;
mod ui;
mod world;

pub use app::{run, run_with};

/// The player's folders (SET-1.1) and the game folder, as the game finds
/// them.
pub mod paths {
    pub use crate::app::game_dir;
    pub use crate::menus::settings::{documents, users_folder};
}
/// The engine the viewer draws with, for [`Extensions::plugins`].
pub use bevy;
pub use extend::{
    BarButton, BuildClass, BuildPlace, CameraFollow, Captions, DayLight, DayLightHook, EffectRule,
    Extensions, InterfaceClaims, InterfaceCommand, InterfacePart, InterfaceScreen, InterfaceState,
    MapBuilding, MapCamera, MapFrame, MapFrameSet, MapHit, MapSun, MapThing, MapThings,
    MenuCommand, MinimapPicture, ModelOptions, ModelReplacement, ModelTarget, MusicSlot,
    RenderOptions, SceneValues, SettingsOptions, ShadowFilter, Surface, SurfacePipeline,
    TreeGrowth, FIGURE_FAR_BELOW, MAX_SHADOW_MAP, TREE_FAR_BELOW,
};
