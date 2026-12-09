//! The scripts that save and load a free game: `save-game`, `load-game` and
//! `continue-game`.

use super::*;
use crate::game::{self, save};
use crate::menus::menu;

/// The name the save-quit-load scripts save under.
pub const HARNESS_SAVE: &str = "harness";

/// The keys that type `text` (lower-case letters).
fn type_keys(text: &str) -> Vec<Act> {
    text.chars()
        .filter_map(|c| {
            let code = match c {
                'a' => KeyCode::KeyA,
                'e' => KeyCode::KeyE,
                'h' => KeyCode::KeyH,
                'n' => KeyCode::KeyN,
                'r' => KeyCode::KeyR,
                's' => KeyCode::KeyS,
                _ => return None,
            };
            Some(Act::Key(code, Key::Character(c.to_string().into())))
        })
        .collect()
}

/// UI-MENU-3.1, 5.1: the first half of save-quit-load, in a free game: it
/// runs a while, Escape opens the game menu, Save Game the save dialog with
/// the proposed name, the name is typed over, `!Save` writes the game and
/// goes back to it. The script's end quits the program.
#[expect(clippy::too_many_lines)]
pub fn save_game() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::{Input, MenuAction};
    let mut type_name = vec![
        button("the save name input", |_, _, a, _| {
            matches!(a, Action::FocusInput(Input::SaveName, _))
        }),
        Act::Click,
        Act::Key(KeyCode::End, Key::End),
    ];
    type_name.extend(keys(KeyCode::Backspace, Key::Backspace, 64));
    type_name.extend(type_keys(HARNESS_SAVE));
    vec![
        step(
            "the game runs (ECO-TIME-1.2)",
            Vec::new(),
            3000,
            Box::new(|v, _| {
                if v.world.tick() >= 400 {
                    Ok(())
                } else {
                    Err(format!("tick {}", v.world.tick()))
                }
            }),
        ),
        menu_step(
            "Escape opens the game menu (UI-MENU-3.1)",
            vec![Act::Key(KeyCode::Escape, Key::Escape)],
            60,
            Box::new(|v, _| match v.menu.screen {
                Screen::GameMenu => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "Save Game opens the save dialog with the proposed name (UI-MENU-5.1, FMT-SAV-1.3)",
            vec![
                button("Save Game", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::SaveGame)
                }),
                Act::Click,
            ],
            60,
            Box::new(|v, _| {
                if v.menu.screen != Screen::Save {
                    return Err(format!("the screen is {:?}", v.menu.screen));
                }
                if v.menu.save_name.len() < 20 {
                    return Err(format!("the proposed name is {:?}", v.menu.save_name));
                }
                Ok(())
            }),
        ),
        menu_step(
            "the name is typed over (UI-MENU-5.3)",
            type_name,
            60,
            Box::new(|v, _| {
                if v.menu.save_name == HARNESS_SAVE {
                    Ok(())
                } else {
                    Err(format!("the name is {:?}", v.menu.save_name))
                }
            }),
        ),
        menu_step(
            "Save writes the game and goes back to it (UI-MENU-5.1)",
            vec![
                button("Save", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::WriteSave)
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match &v.menu.last_save {
                Some(saved)
                    if saved.path.is_file()
                        && game::map_name(&saved.path) == HARNESS_SAVE
                        && v.menu.screen == Screen::None =>
                {
                    eprintln!(
                        "saved tick {} state hash {:016x} computer players {:?}",
                        saved.tick, saved.world_hash, saved.ai_hash
                    );
                    Ok(())
                }
                s => Err(format!("saved {s:?}, the screen {:?}", v.menu.screen)),
            }),
        ),
        step(
            "the autosave is written after its interval (FMT-SAV-5.1, 5.2; --autosave 60)",
            Vec::new(),
            1500,
            Box::new(|v, _| {
                let folder = menu::save_folder().ok_or("no save folder")?;
                let name = menu::autosave_name(v.menu);
                let path = save::path_of(&folder, &name);
                if path.is_file() {
                    Ok(())
                } else {
                    Err(format!("no {} at tick {}", path.display(), v.world.tick()))
                }
            }),
        ),
    ]
}

/// UI-MENU-1.5: a third start of the program: CONTINUE on the
/// single-player page loads the autosave, the game as it was autosaved.
pub fn continue_game() -> Vec<Step> {
    use crate::ui::widgets::MenuAction;
    vec![
        menu_step(
            "CONTINUE loads the autosave as it was saved (UI-MENU-1.5, FMT-SAV-5.1)",
            vec![
                button("CONTINUE", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::Continue)
                }),
                Act::Click,
            ],
            600,
            Box::new(|v, _| match &v.menu.last_load {
                Some(check)
                    if check.same()
                        && game::map_name(&check.path) == menu::autosave_name(v.menu) =>
                {
                    eprintln!(
                        "continued tick {} state hash {:016x}",
                        check.tick, check.loaded.0
                    );
                    Ok(())
                }
                Some(check) => Err(format!("loaded {check:?}")),
                None => Err(format!("nothing loaded; the notice {:?}", v.menu.notice)),
            }),
        ),
        step(
            "the continued game plays on (UI-MENU-1.5, ECO-TIME-1.2)",
            Vec::new(),
            3000,
            Box::new(|v, _| {
                let from = v.menu.last_load.as_ref().map_or(0, |c| c.tick);
                if v.world.tick() >= from + 200 {
                    Ok(())
                } else {
                    Err(format!("tick {} (loaded at {from})", v.world.tick()))
                }
            }),
        ),
    ]
}

/// UI-MENU-1.5, 5.2: the second half of save-quit-load, from the
/// single-player page of a new start of the program: LOAD GAME lists the
/// save, Load continues it, and the game loaded has the state hashes the
/// game had when it was saved; then it plays on.
pub fn load_game() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction;
    vec![
        menu_step(
            "LOAD GAME lists the saves (UI-MENU-1.5, 5.2, 6.1)",
            vec![
                button("LOAD GAME", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::LoadGame)
                }),
                Act::Click,
            ],
            60,
            Box::new(|v, _| {
                if !matches!(v.menu.screen, Screen::Load { .. }) {
                    return Err(format!("the screen is {:?}", v.menu.screen));
                }
                if v.menu
                    .saves
                    .iter()
                    .any(|e| e.ours && e.name == HARNESS_SAVE)
                {
                    Ok(())
                } else {
                    Err(format!("the list is {:?}", v.menu.saves))
                }
            }),
        ),
        menu_step(
            "a click chooses the save (UI-MENU-5.2)",
            vec![
                button("the harness's save", |v, _, a, _| match a {
                    Action::Menu(MenuAction::SelectSave(i)) => v
                        .menu
                        .saves
                        .get(*i)
                        .is_some_and(|e| e.ours && e.name == HARNESS_SAVE),
                    _ => false,
                }),
                Act::Click,
            ],
            30,
            Box::new(|v, _| match v.menu.saves.get(v.menu.save_choice) {
                Some(e) if e.name == HARNESS_SAVE => Ok(()),
                e => Err(format!("chosen {e:?}")),
            }),
        ),
        menu_step(
            "Load continues the game as it was saved: the same state hashes (UI-MENU-5.2)",
            vec![
                button("Load", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::LoadSave)
                }),
                Act::Click,
            ],
            600,
            Box::new(|v, _| match &v.menu.last_load {
                Some(check) if check.same() => {
                    eprintln!(
                        "loaded tick {} state hash {:016x} computer players {:?}",
                        check.tick, check.loaded.0, check.loaded.1
                    );
                    Ok(())
                }
                Some(check) => Err(format!(
                    "saved with {:?}, loaded as {:?}",
                    check.saved, check.loaded
                )),
                None => Err(format!("nothing loaded; the notice {:?}", v.menu.notice)),
            }),
        ),
        step(
            "the loaded game plays on (UI-MENU-5.2, ECO-TIME-1.2)",
            Vec::new(),
            3000,
            Box::new(|v, _| {
                let from = v.menu.last_load.as_ref().map_or(0, |c| c.tick);
                if v.world.tick() >= from + 200 {
                    Ok(())
                } else {
                    Err(format!("tick {} (loaded at {from})", v.world.tick()))
                }
            }),
        ),
    ]
}
