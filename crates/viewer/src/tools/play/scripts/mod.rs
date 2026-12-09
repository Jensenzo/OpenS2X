//! The play scripts, a file for each group, and the helpers they share. Each
//! step names the spec rules it checks.

use super::*;

mod campaign;
mod first_ten_minutes;
mod menus;
mod panning;
mod saves;
mod tutorial;

pub use campaign::*;
pub use first_ten_minutes::*;
pub use menus::*;
pub use panning::*;
pub use saves::*;
pub use tutorial::*;

pub(crate) fn field(
    name: &'static str,
    f: impl Fn(&PlayView, &Named) -> Result<Point, String> + Send + Sync + 'static,
) -> Act {
    Act::Field(name, Box::new(f))
}

pub(crate) fn button(
    name: &'static str,
    f: impl Fn(&PlayView, &Named, &Action, Option<&str>) -> bool + Send + Sync + 'static,
) -> Act {
    Act::Button(name, Box::new(f))
}

pub(crate) fn named(named: &Named, name: &str) -> Result<Point, String> {
    named
        .get(name)
        .copied()
        .ok_or_else(|| format!("no field {name} was chosen"))
}

/// GFX-VIEW-3.1: the 3D camera is at zoom step `want`.
pub(crate) fn zoom_is(v: &PlayView, want: u8) -> Result<(), String> {
    let zoom = v.view3d.rig.zoom;
    if zoom == want {
        Ok(())
    } else {
        Err(format!("the zoom step is {zoom}, not {want}"))
    }
}

pub(crate) fn keys(code: KeyCode, key: Key, n: usize) -> Vec<Act> {
    std::iter::repeat_with(|| Act::Key(code, key.clone()))
        .take(n)
        .collect()
}

pub(crate) fn hq_flag(v: &PlayView, _: &Named) -> Result<Point, String> {
    Ok(v.flag_of(v.headquarters()?))
}

/// A placed flag is one of the player's.
pub(crate) fn flag_placed(v: &PlayView, at: Point) -> Result<(), String> {
    if v.world.flag_at(at) == Some(v.player) {
        Ok(())
    } else {
        Err(format!("no flag at ({}, {})", at.0, at.1))
    }
}

/// The context panel offers an enabled button that places a flag on `at`.
pub(crate) fn flag_button_offered(v: &PlayView, at: Point) -> Result<(), String> {
    let found = v
        .button(&|a, _| matches!(a, Action::Command(Command::PlaceFlag { at: f, .. }) if *f == at));
    match found {
        Some(_) => Ok(()),
        None => Err(format!(
            "the dialog offers no flag button for ({}, {}); context {:?}",
            at.0, at.1, v.ui.context
        )),
    }
}

/// UI-GAME-1.10a: the system's pointer is on the screen point of `at` (within 3
/// px), as a map menu leaves it when it closes.
pub(crate) fn pointer_on(v: &PlayView, at: Point, what: &str) -> Result<(), String> {
    let p = v
        .screen(at)
        .ok_or_else(|| format!("{what} is not on screen"))?;
    match v.cursor {
        Some(c) if (c[0] - p[0]).abs() <= 3.0 && (c[1] - p[1]).abs() <= 3.0 => Ok(()),
        c => Err(format!("the pointer is at {c:?}, {what} at {p:?}")),
    }
}

/// The scripts by name.
pub fn script(name: &str) -> Option<Vec<Step>> {
    match name {
        "main-exit" => Some(main_exit()),
        "panning" => Some(panning()),
        "campaign-state-write" => Some(campaign_state_write()),
        "campaign-state-read" => Some(campaign_state_read()),
        "mission-after-free-game" => Some(mission_after_free_game()),
        "tutorial-one" => Some(tutorial_one()),
        "tutorial-two" => Some(tutorial_two()),
        "tutorial-three" => Some(tutorial_three()),
        "tutorial-four" => Some(tutorial_four()),
        "mission-end" => Some(mission_end()),
        "mission-defeat" => Some(mission_defeat()),
        "mission-save" => Some(mission_save()),
        "mission-load" => Some(mission_load()),
        "first-ten-minutes" => Some(first_ten_minutes()),
        "select-map" => Some(select_map()),
        "save-game" => Some(save_game()),
        "load-game" => Some(load_game()),
        "continue-game" => Some(continue_game()),
        _ => None,
    }
}
