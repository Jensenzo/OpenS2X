//! The scripts of the campaign: a mission's end, defeat, save and load, and
//! the campaign's state in the profile.

use super::*;
use crate::game::save;
use crate::menus::menu;

/// A book is open with these pages, and its panel on screen (CAM-1.3).
fn book_is(v: &PlayView, first: &str, debriefing: bool) -> Result<(), String> {
    let Some(book) = &v.mission.book else {
        return Err(format!("no book at tick {}", v.world.tick()));
    };
    if book.pages.first().map(String::as_str) != Some(first) || book.debriefing != debriefing {
        return Err(format!("the book is {book:?}"));
    }
    if !v.panels.iter().any(|p| p.id == PanelId::Book) {
        return Err("its panel is not on screen".into());
    }
    Ok(())
}

/// The book's next page, then its CONTINUE (CAM-1.3): the pointer and clicks.
fn book_through() -> Vec<Act> {
    use crate::ui::widgets::MenuAction as M;
    vec![
        button("Next Page", |_, _, a, _| {
            matches!(a, Action::Menu(M::BookPage(1)))
        }),
        Act::Click,
        button("CONTINUE", |_, _, a, _| {
            matches!(a, Action::Menu(M::CloseBook))
        }),
        Act::Click,
    ]
}

/// CAM-3.5, 3.6b, 4.2: mission 1 from the island map, its briefing read,
/// its completion prepared (CAM-3.7's `INeedSomeHelp`: playing to the gate
/// is the headless test's, `crates/viewer/src/menus/campaign_tests.rs`), the
/// victory book with the debriefing, the island map with mission 2 open, and
/// mission 2 started from its eagle. The profile is not written (`--play`).
#[expect(clippy::too_many_lines)]
pub fn mission_end() -> Vec<Step> {
    use crate::menus::campaign::{unlocked, EndScreen};
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    vec![
        menu_step(
            "START CAMPAIGN opens the island map (UI-MENU-1.5, UI-MENU-1.7)",
            vec![
                button("START CAMPAIGN", |_, _, a, _| {
                    matches!(a, Action::Menu(M::Campaign))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Campaign => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "the eagle on island I starts mission 1 (UI-MENU-1.7, CAM-4.2)",
            vec![
                button("mission 1's eagle", |_, _, a, _| {
                    matches!(a, Action::Menu(M::StartMission(1)))
                }),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| match v.menu.screen {
                Screen::None => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        step(
            "mission 1 runs: its target, triggers and locks (CAM-3.1, CAM-4.3, CAM-4.4)",
            vec![],
            100,
            Box::new(|v, _| {
                if v.mission.map != "campaign01" || v.mission.kind != 1 {
                    return Err(format!("the map is {} {}", v.mission.map, v.mission.kind));
                }
                let mission = v.world.mission().ok_or("no mission")?;
                if mission.target != s2_sim::mission::target::PORTAL
                    || mission.triggers.len() != 2
                    || mission.locks.len() != 10
                {
                    return Err(format!("the mission is {mission:?}"));
                }
                Ok(())
            }),
        ),
        step(
            "T opens the goal panel (UI-GAME-2.4, UI-GAME-12.1)",
            vec![Act::Key(KeyCode::KeyT, Key::Character("t".into()))],
            30,
            Box::new(|v, _| {
                if v.panels.iter().any(|p| p.id == PanelId::Briefing) {
                    Ok(())
                } else {
                    Err("the goal panel is not on screen".into())
                }
            }),
        ),
        step(
            "the briefing opens in the 26th second (CAM-1.2, CAM-4.4, T1)",
            vec![],
            400,
            Box::new(|v, _| book_is(v, "b01_A_00", false)),
        ),
        step(
            "the book is read and closed, and the game goes on (CAM-1.3)",
            book_through(),
            100,
            Box::new(|v, _| {
                if v.mission.book.is_some() {
                    Err("the book is still open".into())
                } else {
                    Ok(())
                }
            }),
        ),
        step(
            "the mission completed: VICTORY on the end screen, the map state kept (CAM-3.5, CAM-3.6)",
            vec![Act::Prepare(Box::new(|v| {
                Ok(Command::Cheat {
                    player: v.player,
                    cheat: s2_sim::mission::Cheat::INeedSomeHelp,
                })
            }))],
            100,
            Box::new(|v, _| {
                if v.mission.end != Some(EndScreen::Victory(4)) {
                    return Err(format!("the end screen is {:?}", v.mission.end));
                }
                if !v.panels.iter().any(|p| p.id == PanelId::Book) {
                    return Err("its panel is not on screen".into());
                }
                if !v.menu.settings.completed("campaign01") {
                    return Err("the map state is not completed".into());
                }
                Ok(())
            }),
        ),
        menu_step(
            "the victory book shows the debriefing, its next page (CAM-3.6b, CAM-1.3c, CAM-4.4)",
            vec![
                button("Next Page", |_, _, a, _| {
                    matches!(a, Action::Menu(M::BookPage(1)))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| {
                let Some(book) = &v.mission.book else {
                    return Err("no victory book".into());
                };
                if book.end != Some(EndScreen::Victory(4))
                    || book.pages.first().map(String::as_str) != Some("b01_C_00")
                    || book.page != 1
                {
                    return Err(format!("the book is {book:?}"));
                }
                Ok(())
            }),
        ),
        menu_step(
            "EXIT MAP leads to the island map with mission 2 open (CAM-3.6b, CAM-4.2, T3)",
            vec![
                button("EXIT MAP", |_, _, a, _| {
                    matches!(a, Action::Menu(M::EndExit))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| {
                if v.menu.screen != Screen::Campaign {
                    return Err(format!("the screen is {:?}", v.menu.screen));
                }
                if !unlocked(&v.menu.settings, 2) {
                    return Err("mission 2 is not open".into());
                }
                Ok(())
            }),
        ),
        menu_step(
            "the eagle on island II starts mission 2 (UI-MENU-1.7, CAM-4.2)",
            vec![
                button("mission 2's eagle", |_, _, a, _| {
                    matches!(a, Action::Menu(M::StartMission(2)))
                }),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| match v.menu.screen {
                Screen::None => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        step(
            "mission 2 runs with its computer player and its briefing (CAM-4.3, CAM-4.4)",
            vec![],
            400,
            Box::new(|v, _| {
                if v.mission.map != "campaign02" {
                    return Err(format!("the map is {}", v.mission.map));
                }
                if !v.world.is_player(PlayerId(1)) {
                    return Err("no second player".into());
                }
                book_is(v, "b02_A_00", false)
            }),
        ),
    ]
}

/// CAM-3.2, 3.6: the headquarters gone on a prepared world: the defeat
/// screen, EXIT MAP to the main menu.
pub fn mission_defeat() -> Vec<Step> {
    use crate::menus::campaign::EndScreen;
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    vec![
        step(
            "mission 1 runs (CAM-4.3)",
            vec![],
            100,
            Box::new(|v, _| {
                if v.mission.map == "campaign01" {
                    Ok(())
                } else {
                    Err(format!("the map is {}", v.mission.map))
                }
            }),
        ),
        step(
            "the headquarters gone: DEFEAT on the end screen (CAM-3.2, CAM-3.6, T6)",
            vec![Act::Prepare(Box::new(|v| {
                Ok(Command::RemoveBuilding {
                    player: v.player,
                    at: v.headquarters()?,
                })
            }))],
            100,
            Box::new(|v, _| {
                if v.mission.end != Some(EndScreen::Defeat) {
                    return Err(format!("the end screen is {:?}", v.mission.end));
                }
                if !v.panels.iter().any(|p| p.id == PanelId::Book) {
                    return Err("its panel is not on screen".into());
                }
                Ok(())
            }),
        ),
        menu_step(
            "EXIT MAP leads to the main menu (CAM-3.6)",
            vec![
                button("EXIT MAP", |_, _, a, _| {
                    matches!(a, Action::Menu(M::EndExit))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Main if v.mission.book.is_none() => Ok(()),
                s => Err(format!(
                    "the screen is {s:?}, the book {:?}",
                    v.mission.book
                )),
            }),
        ),
    ]
}

/// FMT-SAV-3.12, CAM-1.1, first half: mission 1 with its briefing read, saved
/// from the game menu. The script's end quits the program.
pub fn mission_save() -> Vec<Step> {
    let mut steps = vec![
        step(
            "the briefing of the mission to save opens (CAM-4.4)",
            vec![],
            400,
            Box::new(|v, _| book_is(v, "b01_A_00", false)),
        ),
        step(
            "the book is read and closed before the save (CAM-1.3)",
            book_through(),
            100,
            Box::new(|v, _| {
                if v.mission.book.is_none() && v.world.tick() >= 300 {
                    Ok(())
                } else {
                    Err(format!(
                        "the book {:?} at tick {}",
                        v.mission.book,
                        v.world.tick()
                    ))
                }
            }),
        ),
    ];
    // `save_game` without its wait and its autosave.
    let mut saving = save_game();
    saving.pop();
    steps.extend(saving.into_iter().skip(1));
    steps
}

/// FMT-SAV-3.12, CAM-1.1, second half: from a new start of the program, the
/// save loaded (its state hashes as saved): the script loaded again (its
/// saved variables, FMT-SAV-3.12a: none, mission 1 stores nothing through
/// `sd_setValue`), the goals as before, and the briefing it has read does
/// not come again.
pub fn mission_load() -> Vec<Step> {
    let mut steps = load_game();
    steps.push(step(
        "the loaded mission is as it was: script, goal, triggers, locks (CAM-1.1, FMT-SAV-3.12, T8, FMT-SAV-3.12a, T18)",
        vec![],
        60,
        Box::new(|v, _| {
            if v.mission.map != "campaign01" || v.mission.kind != 1 {
                return Err(format!("the map is {} {}", v.mission.map, v.mission.kind));
            }
            // FMT-SAV-3.12a: a shipped mission's list is empty.
            if !v.mission.script_variables.is_empty() {
                return Err(format!("the variables are {:?}", v.mission.script_variables));
            }
            if v.mission.debriefing != ["b01_C_00", "b01_C_01"] {
                return Err(format!("the debriefing is {:?}", v.mission.debriefing));
            }
            let mission = v.world.mission().ok_or("no mission")?;
            if mission.target != s2_sim::mission::target::PORTAL
                || mission.triggers.len() != 2
                || mission.locks.len() != 10
            {
                return Err(format!("the mission is {mission:?}"));
            }
            Ok(())
        }),
    ));
    steps.push(step(
        "the briefing read before the save does not come again (CAM-1.2, FMT-SAV-3.12)",
        vec![],
        400,
        Box::new(|v, _| {
            if v.mission.book.is_some() {
                return Err("a book opened".into());
            }
            let from = v.menu.last_load.as_ref().map_or(0, |c| c.tick);
            if v.world.tick() >= from + 300 {
                Ok(())
            } else {
                Err(format!("tick {} (loaded at {from})", v.world.tick()))
            }
        }),
    ));
    steps
}

/// CAM-3.5, SET-2.2, first half: mission 1 completed by CAM-3.7's command in a
/// program with a profile folder of its own (`--profile-dir`, never the
/// player's): the program writes the map state to its profile file.
pub fn campaign_state_write() -> Vec<Step> {
    use crate::menus::campaign::EndScreen;
    vec![
        step(
            "mission 1 runs, not yet completed (CAM-4.3, SET-2.2)",
            vec![],
            100,
            Box::new(|v, _| {
                if v.mission.map != "campaign01" {
                    return Err(format!("the map is {}", v.mission.map));
                }
                if v.menu.settings.completed("campaign01") {
                    return Err("the profile folder is not a new one".into());
                }
                Ok(())
            }),
        ),
        step(
            "the mission completed: the map state kept (CAM-3.5, CAM-3.7, SET-2.2)",
            vec![Act::Prepare(Box::new(|v| {
                Ok(Command::Cheat {
                    player: v.player,
                    cheat: s2_sim::mission::Cheat::INeedSomeHelp,
                })
            }))],
            100,
            Box::new(|v, _| {
                if v.mission.end != Some(EndScreen::Victory(4)) {
                    return Err(format!("the end screen is {:?}", v.mission.end));
                }
                if !v.menu.settings.completed("campaign01") {
                    return Err("the map state is not completed".into());
                }
                Ok(())
            }),
        ),
    ]
}

/// CAM-4.2, SET-2.2, second half: a new start of the program reads the profile
/// file the first half wrote: mission 2 is open, mission 3 is not.
pub fn campaign_state_read() -> Vec<Step> {
    use crate::menus::campaign::unlocked;
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    vec![
        menu_step(
            "the profile file is read back: campaign01 completed (SET-2.2, CAM-3.5)",
            vec![],
            120,
            Box::new(|v, _| {
                if v.menu.settings.completed("campaign01") {
                    Ok(())
                } else {
                    Err("the new start does not know the mission was completed".into())
                }
            }),
        ),
        menu_step(
            "START CAMPAIGN opens the island map (UI-MENU-1.5, UI-MENU-1.7)",
            vec![
                button("START CAMPAIGN", |_, _, a, _| {
                    matches!(a, Action::Menu(M::Campaign))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Campaign => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "the eagle on island II is open, the one on III is not (CAM-4.2, T3, T9)",
            vec![
                button("mission 2's eagle", |_, _, a, _| {
                    matches!(a, Action::Menu(M::StartMission(2)))
                }),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| {
                if !unlocked(&v.menu.settings, 2) || unlocked(&v.menu.settings, 3) {
                    return Err("missions 2 and 3 are not as the map state says".into());
                }
                match v.menu.screen {
                    Screen::None => Ok(()),
                    s => Err(format!("the screen is {s:?}")),
                }
            }),
        ),
        step(
            "mission 2 starts (CAM-4.3)",
            vec![],
            100,
            Box::new(|v, _| {
                if v.mission.map == "campaign02" {
                    Ok(())
                } else {
                    Err(format!("the map is {}", v.mission.map))
                }
            }),
        ),
    ]
}

/// The planks in the player's headquarters.
fn headquarters_planks(v: &PlayView) -> Result<u32, String> {
    let plank = v.good_id("plank")?;
    let stock = v
        .world
        .stock(v.headquarters()?)
        .ok_or("the headquarters has no stock")?;
    Ok(stock
        .iter()
        .find(|(good, _)| *good == plank)
        .map_or(0, |(_, n)| *n))
}

/// CAM-4.3, ECO-HQ-2.2: a free game on High (x 4), left for the main menu; then
/// mission 1, whose headquarters holds what setting 0 gives: nothing carries
/// over from the earlier game.
#[expect(clippy::too_many_lines)]
pub fn mission_after_free_game() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    vec![
        step(
            "a free game on High: 88 planks in the headquarters (ECO-HQ-2.2)",
            vec![],
            100,
            Box::new(|v, _| match headquarters_planks(v)? {
                88 => Ok(()),
                n => Err(format!("{n} planks")),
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
            "Exit to Title asks first (UI-MENU-3.3)",
            vec![
                button("Exit to Title", |_, _, a, _| {
                    matches!(a, Action::Menu(M::AskLeave(false)))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Leave { desktop: false, .. } => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "the Autosave... box goes on (UI-MENU-3.3, setting 22, SET-2)",
            vec![
                button("Autosave...", |_, _, a, _| {
                    matches!(a, Action::Menu(M::AutosaveOnLeave))
                }),
                Act::Click,
            ],
            60,
            Box::new(|v, _| {
                if v.menu.settings.autosave_on_leave {
                    Ok(())
                } else {
                    Err("the box is off".to_owned())
                }
            }),
        ),
        menu_step(
            "Yes leaves the game and writes the autosave, the interval off (UI-MENU-3.1, 3.3, FMT-SAV-5.3)",
            vec![
                button("Yes", |_, _, a, _| {
                    matches!(a, Action::Menu(M::ExitToTitle))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Main => {
                    let folder = menu::save_folder().ok_or("no save folder")?;
                    let name = menu::autosave_name(v.menu);
                    let path = save::path_of(&folder, &name);
                    if path.is_file() {
                        Ok(())
                    } else {
                        Err(format!("no {}", path.display()))
                    }
                }
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "SINGLE PLAYER opens its page on CAMPAIGN, the island map (UI-MENU-1.2, UI-MENU-1.5, UI-MENU-1.7)",
            vec![
                button("SINGLE PLAYER", |_, _, a, _| {
                    matches!(a, Action::Menu(M::SinglePlayer))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| match v.menu.screen {
                Screen::Campaign => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        menu_step(
            "the eagle on island I starts mission 1 (UI-MENU-1.7, CAM-4.2)",
            vec![
                button("mission 1's eagle", |_, _, a, _| {
                    matches!(a, Action::Menu(M::StartMission(1)))
                }),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| match v.menu.screen {
                Screen::None => Ok(()),
                s => Err(format!("the screen is {s:?}")),
            }),
        ),
        step(
            "mission 1's headquarters holds 44 planks, not 88 (CAM-4.3, ECO-HQ-2.2)",
            vec![],
            100,
            Box::new(|v, _| {
                if v.mission.map != "campaign01" {
                    return Err(format!("the map is {}", v.mission.map));
                }
                match headquarters_planks(v)? {
                    44 => Ok(()),
                    n => Err(format!("{n} planks")),
                }
            }),
        ),
    ]
}
