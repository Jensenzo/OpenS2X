//! The scripts of the tutorial's four lessons, played as a person plays them.

use super::*;
use crate::menus::campaign;
use crate::ui::game;
use crate::ui::widgets::HudButton;

/// CAM-5.2: the tutorial is at this step, and its window shows the step's
/// text from the language file (not the key).
fn tutorial_at(v: &PlayView, step: u8) -> Result<(), String> {
    use crate::menus::campaign::step_key;
    let Some(t) = &v.mission.tutorial else {
        return Err("no tutorial is running".into());
    };
    if t.step != step {
        return Err(format!(
            "the tutorial is at {} (0x{:02x}), not {}: {:?}",
            step_key(t.step),
            t.step,
            step_key(step),
            t.error
        ));
    }
    let window = v
        .panels
        .iter()
        .find(|p| p.id == PanelId::Tutorial)
        .ok_or("the tutorial window is not on screen")?;
    let shown = window
        .widgets
        .iter()
        .any(|w| matches!(w, Widget::Paragraph { text, .. } if !text.is_empty() && text != step_key(step)));
    if !shown {
        return Err(format!("the window does not show {}", step_key(step)));
    }
    Ok(())
}

/// The tutorial's next step after one of its button steps: the pointer on
/// the button its text asks for, a click.
fn click_button(
    name: &'static str,
    step: u8,
    what: &'static str,
    wanted: impl Fn(&PlayView, &Named, &Action, Option<&str>) -> bool + Send + Sync + 'static,
) -> Step {
    self::step(
        name,
        vec![button(what, wanted), Act::Click],
        60,
        Box::new(move |v, _| tutorial_at(v, step + 1)),
    )
}

/// A map step of the tutorial: as a person does, the marked field scrolled into
/// view, the pointer on it, a click.
fn click_field(name: &'static str, step: u8) -> Step {
    self::step(
        name,
        vec![
            Act::Reveal(
                "the marked field",
                Box::new(move |_, _| {
                    campaign::pointer(step).ok_or_else(|| "no marked field".to_owned())
                }),
            ),
            field("the marked field", move |_, _| {
                campaign::pointer(step).ok_or_else(|| "no marked field".to_owned())
            }),
            Act::Click,
        ],
        60,
        Box::new(move |v, _| tutorial_at(v, step + 1)),
    )
}

/// The build menu's button that places the building named `name`.
fn places(name: &'static str) -> impl Fn(&PlayView, &Named, &Action, Option<&str>) -> bool {
    move |v, _, a, _| {
        matches!(a, Action::Command(Command::PlaceBuilding { building, .. })
            if v.building_id(name).is_ok_and(|id| id == *building))
    }
}

/// The bar's construction view button.
fn construction_view(_: &PlayView, _: &Named, a: &Action, _: Option<&str>) -> bool {
    matches!(a, Action::Hud(HudButton::ConstructionView))
}

/// The flag menu's "Build road".
fn starts_road(_: &PlayView, _: &Named, a: &Action, _: Option<&str>) -> bool {
    matches!(a, Action::StartRoad(_))
}

/// CAM-5, CAM T8: lesson 1 as a person plays it: from the single-player page's
/// TUTORIAL and the lesson's button, each instruction followed with the click
/// it asks for, to the lesson's end; then Play, and the village gets built.
#[expect(clippy::too_many_lines)]
pub fn tutorial_one() -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    let medium_tab = |_: &PlayView, _: &Named, a: &Action, _: Option<&str>| {
        // UI-GAME-3.2: the tabs small, medium, large.
        matches!(a, Action::BuildTab(6))
    };
    vec![
        menu_step(
            "TUTORIAL opens the lesson page (UI-MENU-1.6)",
            vec![
                button("TUTORIAL", |_, _, a, _| {
                    matches!(a, Action::Menu(M::Tutorial))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| {
                if v.menu.screen == Screen::Tutorial {
                    Ok(())
                } else {
                    Err(format!("the menu is on {:?}", v.menu.screen))
                }
            }),
        ),
        menu_step(
            "the first lesson's button starts map tutorial01 (UI-MENU-1.6, CAM-5.1)",
            vec![
                button("Lesson 1", |_, _, a, _| {
                    matches!(a, Action::Menu(M::StartLesson(1)))
                }),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| {
                if v.menu.screen == Screen::None {
                    Ok(())
                } else {
                    Err(format!("the menu is on {:?}", v.menu.screen))
                }
            }),
        ),
        step(
            "the lesson starts at T01_Introduction with its window (CAM-5.2, T8)",
            vec![],
            60,
            Box::new(|v, _| {
                if v.mission.map != "tutorial01" || v.mission.kind != 2 {
                    return Err(format!("the map is {} {}", v.mission.map, v.mission.kind));
                }
                tutorial_at(v, 0x1d)
            }),
        ),
        click_button(
            "T01_Introduction: the window's button goes on (CAM-5.2)",
            0x1d,
            "the window's button",
            |_, _, a, _| matches!(a, Action::Menu(M::TutorialNext)),
        ),
        click_button(
            "T01_ShowConstructionMap: the bar's construction view (CAM-5.3)",
            0x1e,
            "the construction view button",
            construction_view,
        ),
        step(
            "a click off the marked field is refused and keeps the step (CAM-5.3, T8)",
            vec![field("a field not marked", |_, _| Ok((41, 38))), Act::Click],
            60,
            Box::new(|v, _| {
                tutorial_at(v, 0x1f)?;
                let t = v.mission.tutorial.as_ref().expect("checked");
                if t.error != Some("T01_ERROR_SelectMarkedPosition") {
                    return Err(format!("the error is {:?}", t.error));
                }
                if v.ui.context.is_some() {
                    return Err("the click opened a dialog".into());
                }
                Ok(())
            }),
        ),
        click_field(
            "T01_WoodCutter_OpenSelectBuilding: the marked field opens the build menu (CAM-5.3)",
            0x1f,
        ),
        step(
            "the build menu opens at (20, 20) during the tutorial (UI-GAME-1.9, T15)",
            vec![],
            5,
            Box::new(|v, _| {
                let open = matches!(v.ui.context, Some(Context::Build { .. }));
                let at = v.panels.iter().find(|p| p.id == PanelId::Context);
                match at {
                    Some(p) if open && p.at == [20.0, 20.0] => Ok(()),
                    Some(p) => Err(format!("{:?} at {:?}", v.ui.context, p.at)),
                    None => Err("no context dialog".into()),
                }
            }),
        ),
        click_button(
            "T01_WoodCutter_SelectBuilding: the woodcutter's button (CAM-5.3)",
            0x20,
            "the woodcutter's button",
            places("WoodcutterHut"),
        ),
        click_field(
            "T01_WoodCutter_StartStreet: the site's flag opens the flag menu (CAM-5.3)",
            0x21,
        ),
        click_button(
            "T01_WoodCutter_SelectCreateStreet: Build road (CAM-5.3)",
            0x22,
            "Build road",
            starts_road,
        ),
        click_field(
            "T01_WoodCutter_EndStreet: the headquarters' flag ends the road (CAM-5.3, UI-GAME-3.4)",
            0x23,
        ),
        step(
            "the woodcutter's road stands (TRN-ROAD-2)",
            vec![],
            60,
            Box::new(|v, _| {
                let n = v.world.roads().count();
                if n == 1 {
                    Ok(())
                } else {
                    Err(format!("{n} roads"))
                }
            }),
        ),
        click_field(
            "T01_SawMill_OpenSelectBuilding: the marked field (CAM-5.3)",
            0x24,
        ),
        click_button(
            "T01_SawMill_SelectPage: the medium buildings' tab (CAM-5.3, UI-GAME-3.2)",
            0x25,
            "the medium tab",
            medium_tab,
        ),
        click_button(
            "T01_SawMill_SelectBuilding: the sawmill's button (CAM-5.3)",
            0x26,
            "the sawmill's button",
            places("Sawmill"),
        ),
        click_field(
            "T01_Forester_OpenSelectBuilding: the marked field (CAM-5.3)",
            0x27,
        ),
        click_button(
            "T01_Forester_SelectBuilding: the forester's button (CAM-5.3)",
            0x28,
            "the forester's button",
            places("ForesterHouse"),
        ),
        click_field("T01_Forester_StartStreet: the site's flag (CAM-5.3)", 0x29),
        click_button(
            "T01_Forester_SelectCreateStreet: Build road (CAM-5.3)",
            0x2a,
            "Build road",
            starts_road,
        ),
        click_field(
            "T01_Forester_EndStreet: the headquarters' flag (CAM-5.3)",
            0x2b,
        ),
        click_field(
            "T01_StoneMason_OpenSelectBuilding: the marked field (CAM-5.3)",
            0x2c,
        ),
        click_button(
            "T01_StoneMason_SelectBuilding: the stonemason's button (CAM-5.3)",
            0x2d,
            "the stonemason's button",
            places("Stone Pit"),
        ),
        click_field(
            "T01_StoneMason_StartStreet: the site's flag (CAM-5.3)",
            0x2e,
        ),
        click_button(
            "T01_StoneMason_SelectCreateStreet: Build road (CAM-5.3)",
            0x2f,
            "Build road",
            starts_road,
        ),
        click_field(
            "T01_StoneMason_EndStreet: the marked field on the road (CAM-5.3)",
            0x30,
        ),
        click_field(
            "T01_StoneMason_OpenFlagDialog: the marked field on the road (CAM-5.3)",
            0x31,
        ),
        click_button(
            "T01_StoneMason_SelectFlag: the place-flag menu's Create Flag (CAM-5.3c, TRN-ROAD-4)",
            0x32,
            "the flag button",
            |_, _, a, _| matches!(a, Action::Command(Command::PlaceFlag { .. })),
        ),
        click_button(
            "T01_HideConstructionMap: the bar's construction view (CAM-5.3)",
            0x33,
            "the construction view button",
            construction_view,
        ),
        step(
            "T01_End offers Play and EXIT MAP; the village is laid out (CAM-5.3)",
            vec![],
            60,
            Box::new(|v, _| {
                tutorial_at(v, 0x34)?;
                let offers = |wanted: fn(&Action) -> bool| v.button(&|a, _| wanted(a)).is_some();
                if !offers(|a| matches!(a, Action::Menu(M::TutorialPlay)))
                    || !offers(|a| matches!(a, Action::Menu(M::EndExit)))
                {
                    return Err("Play or EXIT MAP is not offered".into());
                }
                let sites = [(42, 35), (43, 37), (46, 35), (40, 42)];
                if let Some(missing) = sites.iter().find(|&&f| v.world.building_at(f).is_none()) {
                    return Err(format!("no building on {missing:?}"));
                }
                if v.overlay {
                    return Err("the construction view is still on".into());
                }
                Ok(())
            }),
        ),
        click_play(),
        step(
            "the village gets built: the woodcutter's hut stands (ECO-HQ-4, CAM-5.3)",
            vec![],
            4000,
            Box::new(|v, _| match v.world.building_at((42, 35)) {
                Some(b) if !b.under_construction => Ok(()),
                Some(_) => Err("the hut is still a site".into()),
                None => Err("no hut".into()),
            }),
        ),
    ]
}

/// CAM-5: the steps from the single-player page to a lesson's first instruction.
fn start_lesson(
    open: &'static str,
    press: &'static str,
    window: &'static str,
    lesson: u8,
    map: &'static str,
    first: u8,
) -> Vec<Step> {
    use crate::menus::menu::Screen;
    use crate::ui::widgets::MenuAction as M;
    vec![
        menu_step(
            open,
            vec![
                button("TUTORIAL", |_, _, a, _| {
                    matches!(a, Action::Menu(M::Tutorial))
                }),
                Act::Click,
            ],
            120,
            Box::new(|v, _| {
                if v.menu.screen == Screen::Tutorial {
                    Ok(())
                } else {
                    Err(format!("the menu is on {:?}", v.menu.screen))
                }
            }),
        ),
        menu_step(
            press,
            vec![
                button(
                    "the lesson's button",
                    move |_, _, a, _| matches!(a, Action::Menu(M::StartLesson(n)) if *n == lesson),
                ),
                Act::Click,
            ],
            // The game runs once the loading picture has gone.
            600,
            Box::new(|v, _| {
                if v.menu.screen == Screen::None {
                    Ok(())
                } else {
                    Err(format!("the menu is on {:?}", v.menu.screen))
                }
            }),
        ),
        step(
            window,
            vec![],
            60,
            Box::new(move |v, _| {
                if v.mission.map != map || v.mission.kind != 2 {
                    return Err(format!("the map is {} {}", v.mission.map, v.mission.kind));
                }
                tutorial_at(v, first)
            }),
        ),
    ]
}

/// A hand on the wheel: the camera a step further out, so that a lesson's marked
/// fields are on screen in the harness's small window (GFX-VIEW-3.1).
fn zoom_out_over(name: &'static str, at: Point) -> Step {
    step(
        name,
        vec![
            // CAM-5.3b: the step just begun may move the camera; no camera
            // input is read until the move is over (GFX-VIEW-3.6 e), so the
            // hand waits for it, then finds the flag.
            Act::Reveal("the headquarters' flag", Box::new(move |_, _| Ok(at))),
            field("the headquarters' flag", move |_, _| Ok(at)),
            Act::Wheel(-1.0),
        ],
        30,
        Box::new(|v, _| zoom_is(v, 4)),
    )
}

/// A step that only explains: the window's button goes on (CAM-5.2).
fn explain(name: &'static str, step: u8) -> Step {
    use crate::ui::widgets::MenuAction as M;
    click_button(name, step, "the window's button", |_, _, a, _| {
        matches!(a, Action::Menu(M::TutorialNext))
    })
}

/// The tab of the build menu that lists the building `name`, by its size
/// (UI-GAME-3.2, 3.5: 5 small, 6 medium, 7 large).
fn tab_holding(name: &'static str) -> impl Fn(&PlayView, &Named, &Action, Option<&str>) -> bool {
    use s2_sim::BuildingSize as Size;
    move |v, _, a, _| {
        let size = v
            .building_id(name)
            .ok()
            .and_then(|id| v.world.building_type(id))
            .map(|kind| kind.size);
        let tab = match size {
            Some(Size::Small) => 5,
            Some(Size::Medium) => 6,
            Some(Size::Large | Size::Harbor) => 7,
            _ => return false,
        };
        *a == Action::BuildTab(tab)
    }
}

/// CAM-5, CAM T8: lesson 2 as a person plays it: each instruction followed with
/// the click it asks for, in the order of CAM-5.2's table, to the lesson's end.
#[expect(clippy::too_many_lines)]
pub fn tutorial_two() -> Vec<Step> {
    let mut steps = start_lesson(
        "TUTORIAL opens the lesson page for lesson 2 (UI-MENU-1.6)",
        "the second lesson's button starts map tutorial02 (UI-MENU-1.6, CAM-5.1)",
        "lesson 2 starts at T02_Introduction with its window (CAM-5.2)",
        2,
        "tutorial02",
        0x35,
    );
    steps.extend([
        explain(
            "T02_Introduction: the window's button goes on (CAM-5.2)",
            0x35,
        ),
        zoom_out_over(
            "lesson 2: the wheel takes the camera a step out (GFX-VIEW-3.1)",
            (45, 37),
        ),
        click_field(
            "T02_Flag_OpenSelectBuilding: the marked field opens its menu (CAM-5.3)",
            0x36,
        ),
        click_button(
            "T02_Flag_SelectBuilding: the menu's flag (CAM-5.3, TRN-ROAD-4)",
            0x37,
            "the flag button",
            |_, _, a, _| matches!(a, Action::Command(Command::PlaceFlag { .. })),
        ),
        click_field("T02_Flag_StartStreet: the new flag (CAM-5.3)", 0x38),
        click_button(
            "T02_Flag_SelectCreateStreet: Build road (CAM-5.3)",
            0x39,
            "Build road",
            starts_road,
        ),
        click_field(
            "T02_Flag_EndStreet: the headquarters' flag ends the road (CAM-5.3, UI-GAME-3.4)",
            0x3a,
        ),
        click_field(
            "T02_Scholar_OpenFlagDialog: the flag again (CAM-5.2, CAM-5.3)",
            0x3b,
        ),
        click_button(
            "T02_Scholar_CallScholar: the flag menu's geologist (CAM-5.2, ECO-SPC-3)",
            0x3c,
            "the geologist's button",
            |_, _, a, _| matches!(a, Action::Command(Command::OrderGeologist { .. })),
        ),
        click_field(
            "T02_Coal_OpenSelectBuildingDialog: the marked field (CAM-5.3)",
            0x3d,
        ),
        click_button(
            "T02_Coal_SelectBuilding: the coal mine's button (CAM-5.3)",
            0x3e,
            "the coal mine's button",
            places("Coal Mine"),
        ),
        click_field("T02_Coal_StartStreet: the mine's flag (CAM-5.3)", 0x3f),
        click_button(
            "T02_Coal_SelectCreateStreet: Build road (CAM-5.3)",
            0x40,
            "Build road",
            starts_road,
        ),
        click_field(
            "T02_Coal_EndStreet: the flag on the road (CAM-5.2, CAM-5.3)",
            0x41,
        ),
        click_field(
            "T02_Iron_OpenSelectBuildingDialog: the marked field (CAM-5.3)",
            0x42,
        ),
        click_button(
            "T02_Iron_SelectBuilding: the iron mine's button (CAM-5.3)",
            0x43,
            "the iron mine's button",
            places("Iron Mine"),
        ),
        click_field("T02_Iron_StartStreet: the mine's flag (CAM-5.3)", 0x44),
        click_button(
            "T02_Iron_SelectCreateStreet: Build road (CAM-5.3)",
            0x45,
            "Build road",
            starts_road,
        ),
        click_field(
            "T02_Iron_EndStreet: the coal mine's flag (CAM-5.2, CAM-5.3)",
            0x46,
        ),
        click_field(
            "T02_Smeltery_OpenSelectBuilding: the marked field (CAM-5.3)",
            0x47,
        ),
        click_button(
            "T02_Smeltery_SelectPage: a tab of the build menu (CAM-5.3, UI-GAME-3.2)",
            0x48,
            "the smeltery's tab",
            tab_holding("Smeltery"),
        ),
        click_button(
            "T02_Smeltery_SelectBuilding: the smeltery's button (CAM-5.3)",
            0x49,
            "the smeltery's button",
            places("Smeltery"),
        ),
        click_field(
            "T02_Smith_OpenSelectBuildingDialog: the marked field (CAM-5.3)",
            0x4a,
        ),
        click_button(
            "T02_Smith_SelectPage: a tab of the build menu (CAM-5.3, UI-GAME-3.2)",
            0x4b,
            "the smithy's tab",
            tab_holding("Smithy"),
        ),
        click_button(
            "T02_Smith_SelectBuilding: the smithy's button (CAM-5.3)",
            0x4c,
            "the smithy's button",
            places("Smithy"),
        ),
        click_field("T02_Smith_StartStreet: the smithy's flag (CAM-5.3)", 0x4d),
        click_button(
            "T02_Smith_SelectCreateStreet: Build road (CAM-5.3)",
            0x4e,
            "Build road",
            starts_road,
        ),
        click_field(
            "T02_Smith_EndStreet: the headquarters' flag (CAM-5.2, CAM-5.3)",
            0x4f,
        ),
        step(
            "T02_End: the lesson's last step (CAM-5.3)",
            vec![],
            60,
            Box::new(|v, _| tutorial_at(v, 0x50)),
        ),
        click_play(),
    ]);
    steps
}

/// CAM-5, CAM T8: lesson 3 as a person plays it, to its attack and the military
/// dialog (CAM-5.1: the script's guard house, watchtower and enemy barracks).
#[expect(clippy::too_many_lines)]
pub fn tutorial_three() -> Vec<Step> {
    use crate::ui::widgets::Global;
    let mut steps = start_lesson(
        "TUTORIAL opens the lesson page for lesson 3 (UI-MENU-1.6)",
        "the third lesson's button starts map tutorial03 (UI-MENU-1.6, CAM-5.1)",
        "lesson 3 starts at T03_Introduction with its window (CAM-5.2)",
        3,
        "tutorial03",
        0x0e,
    );
    steps.extend([
        explain(
            "T03_Introduction: the window's button goes on (CAM-5.2)",
            0x0e,
        ),
        zoom_out_over(
            "lesson 3: the wheel takes the camera a step out (GFX-VIEW-3.1)",
            (45, 37),
        ),
        click_field(
            "T03_Barracks_OpenSelectBuildingDialog: the marked field (CAM-5.3)",
            0x0f,
        ),
        click_button(
            "T03_Barracks_SelectBuilding: the barracks' button (CAM-5.3)",
            0x10,
            "the barracks' button",
            places("Barracks"),
        ),
        click_field("T03_Barracks_StartStreet: the site's flag (CAM-5.3)", 0x11),
        click_button(
            "T03_Barracks_SelectCreateStreet: Build road (CAM-5.3)",
            0x12,
            "Build road",
            starts_road,
        ),
        click_field("T03_Barracks_EndStreet: the marked flag (CAM-5.3)", 0x13),
        click_field(
            "T03_Catapult_OpenSelectBuildingDialog: the marked field (CAM-5.3)",
            0x14,
        ),
        click_button(
            "T03_Catapult_SelectPage: a tab of the build menu (CAM-5.3, UI-GAME-3.2)",
            0x15,
            "the catapult's tab",
            tab_holding("Catapult"),
        ),
        click_button(
            "T03_Catapult_SelectBuilding: the catapult's button (CAM-5.3)",
            0x16,
            "the catapult's button",
            places("Catapult"),
        ),
        click_field(
            "T03_Attack_OpenAttackDialog: the enemy's barracks (CAM-5.1, CAM-5.3)",
            0x17,
        ),
        // A person waits: until a building of the player's has a soldier to spare,
        // the dialog says 0 and its order is off. UI-GAME-5.2b: the dialog looks
        // for its order once a game second, so it may come up to a second after
        // the soldier; the step waits for the dialog, not for the soldier.
        step(
            "soldiers can be sent at the enemy's barracks (MIL-ATK-1.4, CAM-5.1, UI-GAME-5.2b)",
            vec![],
            20000,
            Box::new(|v, _| {
                let target = campaign::pointer(0x17).expect("a marked field");
                match v.world.attack_available(v.player, target) {
                    0 => Err("no soldier to spare".to_owned()),
                    _ if v.button(&|a, _| matches!(a, Action::AttackGo)).is_none() => {
                        Err("the dialog does not offer the attack yet".to_owned())
                    }
                    _ => Ok(()),
                }
            }),
        ),
        click_button(
            "T03_Attack_StartAttack: the attack dialog's order (CAM-5.3, MIL-ATK-1.5)",
            0x18,
            "the attack button",
            |_, _, a, _| matches!(a, Action::AttackGo),
        ),
        click_button(
            "T03_Misc_OpenMilitaryDialog: the bar's tools (CAM-5.3)",
            0x19,
            "the bar's button",
            |_, _, a, _| matches!(a, Action::Hud(HudButton::Configuration)),
        ),
        click_button(
            "T03_Misc_SelectPage: the military page (CAM-5.3)",
            0x1a,
            "the military page",
            |_, _, a, _| matches!(a, Action::OpenGlobal(Global::Military)),
        ),
        click_button(
            "T03_Misc_CloseDialog: its close button (CAM-5.3)",
            0x1b,
            "the close button",
            // CAM-5.3c: the economy dialog's close.
            |_, _, a, _| matches!(a, Action::CloseGlobal),
        ),
        step(
            "T03_End: the lesson's last step (CAM-5.3)",
            vec![],
            60,
            Box::new(|v, _| tutorial_at(v, 0x1c)),
        ),
        click_play(),
    ]);
    steps
}

/// CAM-5, CAM T8: lesson 4 as a person plays it: a ship, an expedition, a
/// harbour on the far shore (CAM-5.1: the script's harbour, shipyard and two
/// ships).
#[expect(clippy::too_many_lines)]
pub fn tutorial_four() -> Vec<Step> {
    // CAM-5.3c: the building, harbour or ship window's close.
    let close =
        |_: &PlayView, _: &Named, a: &Action, _: Option<&str>| matches!(a, Action::CloseContext);
    let mut steps = start_lesson(
        "TUTORIAL opens the lesson page for lesson 4 (UI-MENU-1.6)",
        "the fourth lesson's button starts map tutorial04 (UI-MENU-1.6, CAM-5.1)",
        "lesson 4 starts at T04_Introduction with its window (CAM-5.2)",
        4,
        "tutorial04",
        0x00,
    );
    steps.extend([
        explain(
            "T04_Introduction: the window's button goes on (CAM-5.2)",
            0x00,
        ),
        click_field("T04_BuildShip_SelectShipYard: the shipyard (CAM-5.3)", 0x01),
        click_button(
            "T04_BuildShip_ChangeProduction: its boat / ship switch (CAM-5.3c)",
            0x02,
            "the boat / ship switch",
            |_, _, a, _| matches!(a, Action::Command(Command::ProductionSwitch { .. })),
        ),
        click_button(
            "T04_BuildShip_CloseDialog: its close button (CAM-5.3)",
            0x03,
            "the close button",
            close,
        ),
        click_field(
            "T04_StartExpedition_SelectPort: the harbour (CAM-5.3)",
            0x04,
        ),
        click_button(
            "T04_StartExpedition_SelectPage: the dialog's tab (CAM-5.3)",
            0x05,
            "the expedition tab",
            |_, _, a, _| matches!(a, Action::BuildingTab(12)),
        ),
        click_button(
            "T04_StartExpedition_SelectIcon: the expedition's button (CAM-5.3, SHIP-7)",
            0x06,
            "the expedition's button",
            |_, _, a, _| matches!(a, Action::Command(Command::ExpeditionStart { .. })),
        ),
        click_button(
            "T04_StartExpedition_CloseDialog: its close button (CAM-5.3)",
            0x07,
            "the close button",
            close,
        ),
        step(
            "the expedition is ready at the harbour (SHIP-7, CAM-5.1)",
            vec![],
            6000,
            Box::new(|v, _| {
                let at = campaign::pointer(0x08).expect("a marked field");
                match game::context_for(v.world, crate::game::PLAYER, at) {
                    Some(Context::Ship(_)) => Ok(()),
                    other => Err(format!("the marked field gives {other:?}")),
                }
            }),
        ),
        click_field(
            "T04_StartSailing_SelectShip: the ship on the marked field (CAM-5.3a)",
            0x08,
        ),
        click_button(
            "T04_StartSailing_SelectArrow: the SouthWest compass button (CAM-5.3a, SHIP-6.2)",
            0x09,
            "the compass button of direction 2",
            |_, _, a, _| {
                matches!(
                    a,
                    Action::Command(Command::ExpeditionGo { direction: 2, .. })
                )
            },
        ),
        step(
            "T04_BuildPort_SelectShip: the right fleet arrow shows the second ship and jumps there (CAM-5.3a, UI-GAME-4.5)",
            vec![
                button("the right fleet arrow", |_, _, a, _| {
                    matches!(a, Action::ShipArrow { right: true, .. })
                }),
                Act::Click,
            ],
            60,
            Box::new(|v, _| {
                tutorial_at(v, 0x0b)?;
                let Some(Context::Ship(i)) = v.ui.context else {
                    return Err(format!("the window shows {:?}", v.ui.context));
                };
                let at = v.world.ships()[i].position();
                if at != (127, 36) {
                    return Err(format!("the window shows the ship at {at:?}, not (127, 36)"));
                }
                // The jump: the ship's field is on screen.
                if !v.in_view(at) {
                    return Err(format!("the camera did not jump to the ship at {at:?}"));
                }
                Ok(())
            }),
        ),
        click_button(
            "T04_BuildPort_SelectIcon: the harbour's button (CAM-5.3, SHIP-7.2)",
            0x0b,
            "the harbour's button",
            |_, _, a, _| matches!(a, Action::Command(Command::ExpeditionBuildHarbor { .. })),
        ),
        click_button(
            "T04_BuildPort_CloseDialog: its close button (CAM-5.3)",
            0x0c,
            "the close button",
            close,
        ),
        step(
            "T04_EndTutorial: the lesson's last step (CAM-5.3)",
            vec![],
            60,
            Box::new(|v, _| tutorial_at(v, 0x0d)),
        ),
        click_play(),
    ]);
    steps
}

/// CAM-5.3: Play ends the guidance and the game goes on.
fn click_play() -> Step {
    use crate::ui::widgets::MenuAction as M;
    step(
        "Play ends the guidance and the game goes on (CAM-5.3)",
        vec![
            button("Play", |_, _, a, _| {
                matches!(a, Action::Menu(M::TutorialPlay))
            }),
            Act::Click,
        ],
        60,
        Box::new(|v, _| {
            if v.mission.tutorial.is_some() {
                return Err("the tutorial is still running".into());
            }
            if v.panels.iter().any(|p| p.id == PanelId::Tutorial) {
                return Err("its window is still on screen".into());
            }
            Ok(())
        }),
    )
}
