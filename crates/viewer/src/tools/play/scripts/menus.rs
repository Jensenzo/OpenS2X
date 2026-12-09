//! The scripts of the menus: `select-map` and `main-exit`.

use super::*;

/// UI-MENU-2.1: Select Map from the single-player page (`--menu-screen
/// single`): the map button opens it, the pointer over a row shows that
/// map, a click takes it and closes the dialog.
pub fn select_map() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction;
    vec![
        menu_step(
            "the map button opens Select Map with its rows (UI-MENU-2.1)",
            vec![
                button("the map button", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::OpenSelectMap)
                }),
                Act::Click,
            ],
            30,
            Box::new(|v, _| {
                if v.menu.screen != Screen::SelectMap {
                    return Err(format!("the screen is {:?}", v.menu.screen));
                }
                let rows = v
                    .panels
                    .iter()
                    .flat_map(|p| p.widgets.iter())
                    .filter(|w| {
                        // UI-MENU-2.1: a row is a bar button with its name
                        // drawn over it (before: a text button).
                        matches!(
                            w,
                            Widget::TextButton {
                                action: Action::Menu(MenuAction::SelectMap(_)),
                                ..
                            } | Widget::Button {
                                action: Action::Menu(MenuAction::SelectMap(_)),
                                ..
                            }
                        )
                    })
                    .count();
                let want = v.menu.maps.len().min(crate::menus::menu::MAP_ROWS);
                if rows != want || want == 0 {
                    return Err(format!("{rows} rows, want {want}"));
                }
                Ok(())
            }),
        ),
        menu_step(
            "the pointer over a row of Select Map shows that map (UI-MENU-2.1)",
            vec![button("the third map", |_, _, a, _| {
                *a == Action::Menu(MenuAction::SelectMap(2))
            })],
            30,
            Box::new(|v, _| match crate::menus::menu::shown_map(v.menu) {
                Some(s) if s.path == v.menu.maps[2] => Ok(()),
                s => Err(format!("shown {:?}", s.map(|s| &s.name))),
            }),
        ),
        menu_step(
            "a click on a row takes its map and closes Select Map (UI-MENU-2.1)",
            vec![
                button("the second map", |_, _, a, _| {
                    *a == Action::Menu(MenuAction::SelectMap(1))
                }),
                Act::Click,
            ],
            30,
            Box::new(|v, _| match &v.menu.summary {
                Some(s)
                    if v.menu.screen == Screen::SinglePlayer
                        && v.menu.map_choice == 1
                        && s.path == v.menu.maps[1] =>
                {
                    Ok(())
                }
                s => Err(format!(
                    "screen {:?}, map {}, summary {:?}",
                    v.menu.screen,
                    v.menu.map_choice,
                    s.as_ref().map(|s| &s.name)
                )),
            }),
        ),
    ]
}

/// UI-MENU T17 (3.3a c): on the main menu without a game, `!EXIT` asks first:
/// the leave dialog in its desktop mode over the main menu, `!No` keeps the main
/// menu, and `!EXIT` while the dialog is open closes it. (`!Yes` would end the
/// program: the harness ends it itself.)
pub fn main_exit() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    let exit = || button("EXIT", |_, _, a, _| matches!(a, Action::Menu(M::ExitAsked)));
    let asking = || -> Check {
        Box::new(|v, _| match v.menu.screen {
            Screen::Leave {
                desktop: true,
                over_main: true,
            } => Ok(()),
            s => Err(format!("the screen is {s:?}")),
        })
    };
    let main = || -> Check {
        Box::new(|v, _| match v.menu.screen {
            Screen::Main => Ok(()),
            s => Err(format!("the screen is {s:?}")),
        })
    };
    vec![
        menu_step(
            "EXIT on the main menu asks first (UI-MENU-3.3a)",
            vec![exit(), Act::Click],
            60,
            asking(),
        ),
        menu_step(
            "No closes the question and the main menu stays (UI-MENU-3.3a)",
            vec![
                button("No", |_, _, a, _| matches!(a, Action::Menu(M::StayInGame))),
                Act::Click,
            ],
            60,
            main(),
        ),
        menu_step(
            "EXIT asks again (UI-MENU-3.3a)",
            vec![exit(), Act::Click],
            60,
            asking(),
        ),
        menu_step(
            "EXIT while the question is open closes it (UI-MENU-3.3a)",
            vec![exit(), Act::Click],
            60,
            main(),
        ),
    ]
}
