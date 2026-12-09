// UI-MENU-1.7: the pointer on mission 1's eagle shows its `campaign01_dsc`
// text in the box at the map's lower left, (116, 596) from the map's
// corner, 268 wide; nothing without a hovered eagle.
// spec: UI-MENU-1.7
#[test]
fn the_hovered_eagle_shows_its_description() {
    let texts = Texts::parse("campaign01_dsc\tReach the gate.\n");
    let mut menu = crate::menus::menu::MenuState::default();
    let screen = [1024.0, 768.0];
    let o = origin(screen);
    let described = |menu: &crate::menus::menu::MenuState| {
        campaign_menu(menu, &texts, screen)
            .widgets
            .iter()
            .find_map(|w| match w {
                Widget::Paragraph {
                    text, at, width, ..
                } => Some((text.clone(), *at, *width)),
                _ => None,
            })
    };
    assert_eq!(described(&menu), None);
    menu.hovered = Some(Action::Menu(MenuAction::StartMission(1)));
    assert_eq!(
        described(&menu),
        Some((
            "Reach the gate.".to_string(),
            [o[0] + 116.0, o[1] + 596.0],
            268.0
        ))
    );
}

// UI-MENU T16 (1.7): no mission won: one silver eagle, on island I at
// (278, 112); with mission 1 won, a gold one there and a silver one on
// island II.
// spec: CAM-5.3 (CAM T16)
#[test]
fn campaign_markers() {
    let mut settings = Settings::default();
    assert_eq!(mission_markers(&settings), [(1, [278.0, 112.0], false)]);
    settings.mark_completed(&mission_name(1));
    assert_eq!(
        mission_markers(&settings),
        [(1, [278.0, 112.0], true), (2, [443.0, 112.0], false)]
    );
}

use super::*;
use crate::ui::widgets::HudButton;

#[test]
fn steps_match_the_spec_counts() {
    // CAM-5.2: 14 + 15 + 24 + 28 steps; the lessons' first steps.
    assert_eq!(STEPS.len(), 81);
    assert!(STEPS[..14].iter().all(|s| s.starts_with("T04")));
    assert!(STEPS[14..29].iter().all(|s| s.starts_with("T03")));
    assert!(STEPS[29..53].iter().all(|s| s.starts_with("T01")));
    assert!(STEPS[53..].iter().all(|s| s.starts_with("T02")));
    assert_eq!(step_key(lesson_start(1)), "T01_Introduction");
    assert_eq!(step_key(lesson_start(2)), "T02_Introduction");
    assert_eq!(step_key(lesson_start(3)), "T03_Introduction");
    assert_eq!(step_key(lesson_start(4)), "T04_Introduction");
    for last in [0x0d, 0x1c, 0x34, 0x50] {
        assert!(step_key(last).contains("End"));
    }
    // T01's pointer steps are its map clicks (T02's do not all line up
    // with their names, Q-187).
    assert_eq!(pointer(0x1f), Some((42, 35)));
    assert_eq!(step_key(0x1f), "T01_WoodCutter_OpenSelectBuilding");
    // CAM-5.2: lesson 2's own order: its map clicks 0x41, 0x46, 0x4f are
    // the three EndStreet steps (Q-187 j).
    assert_eq!(step_key(0x3a), "T02_Flag_EndStreet");
    assert_eq!(step_key(0x3b), "T02_Scholar_OpenFlagDialog");
    assert_eq!(step_key(0x3c), "T02_Scholar_CallScholar");
    assert_eq!(step_key(0x3d), "T02_Coal_OpenSelectBuildingDialog");
    assert_eq!(step_key(0x41), "T02_Coal_EndStreet");
    assert_eq!(step_key(0x46), "T02_Iron_EndStreet");
    assert_eq!(step_key(0x47), "T02_Smeltery_OpenSelectBuilding");
    assert_eq!(step_key(0x4a), "T02_Smith_OpenSelectBuildingDialog");
    assert_eq!(step_key(0x4f), "T02_Smith_EndStreet");
    assert_eq!(step_key(0x50), "T02_End");
    assert_eq!(step_key(0x23), "T01_WoodCutter_EndStreet");
    assert_eq!(pointer(0x23), Some((45, 37)));
}

/// The rules and a new game on a map of the install, or `None` without
/// `S2_GAME_DIR`.
fn install_game(map_name: &str) -> Option<(s2_rules::RuleSet, World)> {
    let Some(root) = std::env::var_os("S2_GAME_DIR") else {
        s2_assets::skip_test!("S2_GAME_DIR is not set");
        return None;
    };
    let dir = s2_assets::GameDir::new(std::path::Path::new(&root)).expect("the install");
    let (rules, _) = s2_rules::load(&dir).expect("the property scripts");
    let path = crate::game::find_maps(&dir.root().join("data/maps"))
        .into_iter()
        .find(|p| crate::game::map_name(p).eq_ignore_ascii_case(map_name))
        .expect("the map in data/maps");
    let data = crate::game::read_game_file(&path).expect("the map");
    let map = s2_assets::s2m::parse(&data).expect("a map");
    let world = s2_rules::new_game(1, &map, &rules, 0).expect("a game");
    Some((rules, world))
}

/// CAM-5.3c (CAM T19): the cell each SelectBuilding step expects holds, in
/// our build menu pages, the building the step names (cell 0 the flag
/// button), so the exact-cell check never refuses the right click.
// spec: CAM-5.3c (T19), UI-GAME-3.2
#[test]
fn each_select_building_steps_cell_holds_its_building() {
    let Some((rules, _)) = install_game("tutorial01") else {
        return;
    };
    let catalog = crate::ui::game::Catalog::new(&rules, Vec::new());
    let page = |class, tab| crate::ui::game::build_page(&catalog, class, tab);
    use s2_sim::Placement as P;
    for (step, class, tab, name) in [
        (0x10, P::Large, 5, "Barracks"),
        (0x16, P::Large, 6, "Catapult"),
        (0x20, P::Large, 5, "WoodcutterHut"),
        (0x26, P::Large, 6, "Sawmill"),
        (0x28, P::Large, 5, "ForesterHouse"),
        (0x2d, P::Large, 5, "Stone Pit"),
        (0x3e, P::Mine, 5, "Coal Mine"),
        (0x43, P::Mine, 5, "Iron Mine"),
        (0x49, P::Large, 6, "Smeltery"),
        (0x4c, P::Large, 6, "Smithy"),
    ] {
        let cell = super::expected_cell(step).expect("a cell");
        assert_eq!(page(class, tab)[cell - 1].name, name, "step {step:x}");
    }
    assert_eq!(super::expected_cell(0x37), Some(0));
    // A wrong cell at a SelectBuilding step shows the error, the right
    // one advances.
    let mut t = Tutorial::new(1);
    t.step = 0x20;
    t.build_menu_click(&Action::None, 2);
    assert_eq!(
        (t.step, t.error),
        (0x20, Some("T01_ERROR_SelectMarkedButton"))
    );
    t.build_menu_click(&Action::None, 1);
    assert_eq!(t.step, 0x21);
}

/// The building a T01 step's name means, by its rules name.
fn t01_building(step: &str) -> Option<&'static str> {
    let part = step.split('_').nth(1)?;
    Some(match part {
        "WoodCutter" => "WoodcutterHut",
        "SawMill" => "Sawmill",
        "Forester" => "ForesterHouse",
        "StoneMason" => "Stone Pit",
        _ => return None,
    })
}

// CAM T19c: step 0x31's click opens the place-flag menu; at 0x32 only its
// Create Flag advances (to 0x33, whose control is the construction-view
// button); a click elsewhere shows the error and changes nothing; a flag
// from the build menu does not advance 0x32.
// spec: CAM-5.3c
#[test]
fn the_place_flag_menu_takes_only_its_create_flag() {
    use s2_sim::Command as C;
    let mut t = Tutorial::new(1);
    t.step = 0x31;
    assert!(opens_place_flag_menu(t.step));
    assert_eq!(t.field_click((42, 38)), FieldClick::Allow);
    assert_eq!(t.step, PLACE_FLAG_STEP);
    assert_eq!(step_key(t.step), "T01_StoneMason_SelectFlag");
    assert_eq!(pointer(t.step), None, "no map pointer");
    // A click beside the menu's controls reaches the map: refused.
    assert_eq!(t.field_click((40, 40)), FieldClick::Refuse);
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedButton"));
    assert_eq!(t.step, PLACE_FLAG_STEP);
    // Its close button: the error, not carried out.
    t.error = None;
    assert!(!t.place_flag_menu_click(&Action::CloseContext));
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedButton"));
    assert_eq!(t.step, PLACE_FLAG_STEP);
    // The build menu's flag cell: no advance.
    let flag = Action::Command(C::PlaceFlag {
        player: crate::game::PLAYER,
        at: (42, 38),
    });
    t.error = None;
    t.build_menu_click(&flag, 0);
    assert_eq!(t.step, PLACE_FLAG_STEP);
    t.action(&flag);
    assert_eq!(t.step, PLACE_FLAG_STEP);
    // Create Flag: carried out, 0x33, the construction-view button next.
    assert!(t.place_flag_menu_click(&flag));
    assert_eq!(t.step, 0x33);
    assert_eq!(step_key(t.step), "T01_HideConstructionMap");
    assert_eq!(t.error, None);
    assert_eq!(
        expects(t.step, &Action::Hud(HudButton::ConstructionView)),
        Some(true)
    );
    // At any other step the menu's clicks are carried out as before.
    assert!(!opens_place_flag_menu(0x30) && !opens_place_flag_menu(0x32));
}

// CAM-5, UI-GAME-3: tutorial 1 played to its end on the real map: every
// map click on the step's pointer field opens what the click opens
// (the build menu, the flag menu, the road menu, the road's end), and
// every button step finds its button, enabled, in the panels on the
// screen (the flag menu's "Build road", the road menu's "Erect flag").
#[test]
#[expect(clippy::too_many_lines)]
fn tutorial_one_runs_to_its_end() {
    use crate::ui::game::{self, Catalog, Context, Ctx, GameUi};
    use s2_sim::Command as C;
    let Some((rules, mut world)) = install_game("tutorial01") else {
        return;
    };
    let tools = s2_rules::TOOL_SLOTS
        .iter()
        .filter_map(|n| rules.id_named(n))
        .collect();
    let catalog = Catalog::new(&rules, tools);
    let texts = Texts::default();
    let player = crate::game::PLAYER;
    let mut ui = GameUi::default();
    let mut t = Tutorial::new(1);
    let mut overlay = false;
    let mut steps = Vec::new();
    while !is_last_step(t.step) {
        let step = t.step;
        let name = step_key(step);
        steps.push(name);
        assert!(steps.len() < 60, "stuck at {name}");
        if let Some(field) = pointer(step) {
            assert_eq!(t.field_click(field), FieldClick::Allow, "{name}");
            match ui.road_from.take() {
                Some(from) => {
                    if world.flag_at(field) != Some(player) {
                        world.submit(C::PlaceFlag { player, at: field });
                    }
                    world.submit(C::BuildRoad {
                        player,
                        from,
                        to: field,
                    });
                }
                // CAM-5.3c: 0x31's click opens the place-flag menu.
                None if opens_place_flag_menu(step) => {
                    ui.context = Some(Context::DeployFlag(field));
                }
                None => {
                    ui.context = game::context_for(&world, player, field);
                    assert!(
                        ui.context.is_some(),
                        "{name}: the click at {field:?} opens nothing"
                    );
                }
            }
        } else if t.explains() {
            t.advance();
        } else {
            let ctx = Ctx {
                world: &world,
                player,
                screen: [1024.0, 768.0],
                texts: &texts,
                catalog: &catalog,
                click: None,
                tutorial: true,
                speed: 1,
                real_seconds: 0.0,
                posted_messages: &[],
                ship_names: &ui.ship_names,
                focus: None,
                statistics_span: 0,
                statistics_hidden: [false; 8],
                production_marks: [false; 14],
                production_span: 0,
                production_read: None,
                building_tally: None,
                stats_list: None,
                player_name: "default",
                hovered: None,
            };
            let panels = game::panels(&ctx, &ui, false);
            let building = t01_building(name).and_then(|n| rules.building_named(n));
            let wanted = building.map(|b| b.id);
            // UI-GAME-3.2: the tab of the building's size.
            let tab = building.and_then(|b| b.size).map(|size| {
                use s2_rules::model::BuildingSize as S;
                match size {
                    S::Medium => 6,
                    S::Large | S::Harbor => 7,
                    _ => 5,
                }
            });
            let action = panels
                .iter()
                .flat_map(|p| p.buttons())
                .filter(|b| b.2 && expects(step, b.0) == Some(true))
                .map(|b| b.0.clone())
                .find(|a| match (a, wanted) {
                    (Action::Command(C::PlaceBuilding { building, .. }), Some(w)) => *building == w,
                    (Action::BuildTab(t), _) => tab.is_none_or(|wanted| *t == wanted),
                    _ => true,
                })
                .unwrap_or_else(|| panic!("{name}: no button for it in {:?}", ui.context));
            if let Some(Context::DeployFlag(_)) = ui.context {
                // CAM-5.3c: outside road building the menu has Create Flag
                // alone.
                assert_eq!(
                    panels
                        .iter()
                        .find(|p| p.id == PanelId::Context)
                        .map(|p| p.buttons().filter(|b| *b.0 != Action::CloseContext).count()),
                    Some(1),
                    "{name}"
                );
                assert!(t.place_flag_menu_click(&action), "{name}");
            } else {
                t.action(&action);
            }
            match action {
                Action::Command(c) => {
                    if matches!(c, C::PlaceFlag { .. } | C::PlaceBuilding { .. }) {
                        ui.context = None;
                    }
                    world.submit(c);
                }
                Action::Hud(HudButton::ConstructionView) => overlay = !overlay,
                Action::BuildTab(tab) => {
                    if let Some(Context::Build { tab: open, .. }) = ui.context.as_mut() {
                        *open = tab;
                    }
                }
                Action::StartRoad(flag) => {
                    ui.road_from = Some(flag);
                    ui.context = None;
                }
                Action::CloseContext => ui.context = None,
                other => panic!("{name}: {other:?} not played by this test"),
            }
        }
        assert_ne!(t.step, step, "{name} did not advance: {:?}", t.error);
        // The commands take effect at the next tick; let the carriers
        // and builders work a little between the steps.
        for _ in 0..40 {
            world.step();
        }
    }
    assert_eq!(step_key(t.step), "T01_End");
    assert!(!overlay, "the construction view is closed again");
    // The woodcutter's road (43, 34) - (45, 37) runs over (44, 36)
    // (TRN-ROAD-2.3, 2.4), so the stonemason's road ending there splits
    // it (TRN-ROAD-4.2): five roads.
    assert_eq!(world.roads().count(), 5, "{steps:?}");
    // UI-GAME T3: the headquarters' flag (the roads' end, (45, 37))
    // cannot be destroyed.
    let ctx = Ctx {
        world: &world,
        player,
        screen: [1024.0, 768.0],
        texts: &texts,
        catalog: &catalog,
        click: None,
        tutorial: false,
        speed: 1,
        real_seconds: 0.0,
        posted_messages: &[],
        ship_names: &std::collections::BTreeMap::new(),
        focus: None,
        statistics_span: 0,
        statistics_hidden: [false; 8],
        production_marks: [false; 14],
        production_span: 0,
        production_read: None,
        building_tally: None,
        stats_list: None,
        player_name: "default",
        hovered: None,
    };
    let menu = game::flag_menu(&ctx, (45, 37));
    let destroy = menu
        .buttons()
        .find(|b| matches!(b.0, Action::Command(C::RemoveFlag { .. })))
        .expect("the destroy button");
    assert!(!destroy.2);
}

/// Keys the specs name that have no entry in the shipped language files;
/// the game shows them as they are (UI-GAME-8.5).
/// (`!Disk Full!`, UI-MENU-5.1: no text in the shipped files.)
const SHOWN_AS_KEYS: &[&str] = &["!INVALID_MAP", "!INVALID_FILE", "!Disk Full!"];

// UI-GAME-1.3: every `!` key the interface shows has an entry in the
// language files, so no key is shown as itself, except those the specs
// name without one.
// spec: UI-GAME-1.3, UI-GAME-8.5, UI-MENU-2.1
#[test]
fn every_text_key_is_in_the_language_files() {
    let Some(root) = std::env::var_os("S2_GAME_DIR") else {
        s2_assets::skip_test!("S2_GAME_DIR is not set");
        return;
    };
    let root = std::path::Path::new(&root);
    let mut texts = Texts::default();
    for file in [
        "controls.txt",
        "dialogs.txt",
        "briefings.txt",
        "tutorial.txt",
    ] {
        let rel = format!("data/language/{}/{file}", crate::ui::LANGUAGE);
        let path = s2_rules::resolve(root, &rel).expect("the language file");
        let data = crate::game::read_game_file(&path).expect("readable");
        texts.extend(Texts::parse(&s2_assets::lang::decode(&data)));
    }
    let sources = [
        include_str!("../../ui/game/mod.rs"),
        include_str!("../../ui/game/context.rs"),
        include_str!("../../ui/game/globals.rs"),
        include_str!("../../ui/game/hud.rs"),
        include_str!("../../ui/game/windows.rs"),
        include_str!("../../ui/mod.rs"),
        include_str!("../menu/mod.rs"),
        include_str!("../menu/dialogs.rs"),
        include_str!("../menu/pages.rs"),
        include_str!("mod.rs"),
        include_str!("book.rs"),
        include_str!("end_screen.rs"),
        include_str!("tutorial.rs"),
        include_str!("tests.rs"),
        include_str!("../../ui/economy.rs"),
    ];
    let mut missing = Vec::new();
    for source in sources {
        for piece in source.split("\"!").skip(1) {
            let Some(end) = piece.find('"').filter(|&end| end > 0) else {
                continue;
            };
            let key = format!("!{}", &piece[..end]);
            // Formatted keys ("!Lesson{n}") and the language file
            // lines of this test.
            if key.contains('{') || key.contains('\\') || key.starts_with("!!") {
                continue;
            }
            if texts.entry(&key).is_none()
                && !missing.contains(&key)
                && !SHOWN_AS_KEYS.contains(&key.as_str())
            {
                missing.push(key);
            }
        }
    }
    // The formatted keys of the tutorial page (UI-MENU-1.6).
    for k in 1..=4 {
        for key in [format!("!Lesson{k}"), format!("!Info{k}")] {
            if texts.entry(&key).is_none() {
                missing.push(key);
            }
        }
    }
    assert!(missing.is_empty(), "keys without text: {missing:?}");
}

// spec: CAM-5.2 (CAM T8)
#[test]
fn lesson_one_steps() {
    // CAM T8
    let mut t = Tutorial::new(1);
    assert_eq!(step_key(t.step), "T01_Introduction");
    assert!(t.explains());
    t.advance();
    assert_eq!(step_key(t.step), "T01_ShowConstructionMap");
    t.action(&Action::Hud(HudButton::Minimap));
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedButton"));
    t.action(&Action::Hud(HudButton::ConstructionView));
    assert_eq!(t.step, 0x1f);
    // A wrong map click keeps the step.
    assert_eq!(t.field_click((10, 10)), FieldClick::Refuse);
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedPosition"));
    assert_eq!(t.step, 0x1f);
    assert_eq!(t.field_click((42, 35)), FieldClick::Allow);
    assert_eq!(step_key(t.step), "T01_WoodCutter_SelectBuilding");
    assert_eq!(t.error, None);
    // Map clicks wait while a button is expected.
    assert_eq!(t.field_click((42, 35)), FieldClick::Refuse);
}

// spec: CAM-5.3a (T13), UI-GAME-4.5
#[test]
fn lesson_four_voyage_steps() {
    use s2_sim::Command as C;
    let go = |direction| {
        Action::Command(C::ExpeditionGo {
            player: s2_sim::PlayerId(0),
            ship: 0,
            direction,
        })
    };
    let mut t = Tutorial::new(4);
    t.step = 0x08;
    // Step 0x08 finds the ship by its field; the ship steps after it
    // place no pointer.
    assert!(ship_by_field(0x08));
    assert_eq!(t.field_click((101, 63)), FieldClick::Allow);
    assert_eq!(t.step, 0x09);
    for step in 0x09..=0x0d {
        assert_eq!(pointer(step), None, "step {step:#x}");
    }
    // 0x09: only the compass button of direction 2.
    t.action(&go(0));
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedButton"));
    assert_eq!(t.step, 0x09);
    t.action(&go(2));
    assert_eq!(step_key(t.step), "T04_BuildPort_SelectShip");
    // 0x0a: a map click does nothing and says nothing, the left arrow is
    // wrong, the right fleet arrow goes on.
    assert_eq!(t.field_click((127, 35)), FieldClick::Refuse);
    assert_eq!((t.step, t.error), (0x0a, None));
    t.action(&Action::ShipArrow {
        ship: 1,
        right: false,
    });
    assert_eq!(t.error, Some("T01_ERROR_SelectMarkedButton"));
    t.action(&Action::ShipArrow {
        ship: 1,
        right: true,
    });
    assert_eq!(step_key(t.step), "T04_BuildPort_SelectIcon");
    // 0x0b: Construct harbor, whether or not the ship can found one.
    t.action(&Action::Command(C::ExpeditionBuildHarbor {
        player: s2_sim::PlayerId(0),
        ship: 1,
    }));
    assert_eq!(step_key(t.step), "T04_BuildPort_CloseDialog");
    t.action(&Action::CloseContext);
    assert_eq!(t.step, 0x0d);
}

// spec: CAM-5.3b (CAM T14)
#[test]
fn step_starts_move_the_camera() {
    // Lesson 3: finishing the introduction moves the camera to (43, 31);
    // finishing step 0x10 moves nothing.
    let mut t = Tutorial::new(3);
    assert_eq!(t.camera_move, None, "the first step keeps the start camera");
    t.advance();
    assert_eq!((t.step, t.camera_move.take()), (0x0f, Some((43, 31))));
    t.step = 0x10;
    t.advance();
    assert_eq!(t.camera_move, None);
    // Lesson 4: after the harbour window's close, (101, 63).
    let mut t = Tutorial::new(4);
    t.step = 0x07;
    t.advance();
    assert_eq!(t.camera_move, Some((101, 63)));
    // 17 step starts, each a pointer step.
    let moving: Vec<u8> = (0..=0x50).filter(|&s| moves_camera(s)).collect();
    assert_eq!(moving.len(), 16);
    assert!(moving.iter().all(|&s| pointer(s).is_some()));
}

// spec: CAM-4.2 (CAM T9)
#[test]
fn campaign_unlock_chain() {
    let mut s = Settings::default();
    assert!(unlocked(&s, 1));
    assert!(!unlocked(&s, 2));
    s.mark_completed("campaign01");
    assert!(unlocked(&s, 2));
    assert!(!unlocked(&s, 3));
    // The first incomplete mission stops the chain.
    s.mark_completed("campaign03");
    assert!(!unlocked(&s, 4));
    assert_eq!(mission_name(10), "campaign10");
}

// spec: CAM-1.3
#[test]
fn modal_book_opens_once() {
    let mut ui = MissionUi::new("campaign01", 1, 4);
    let briefing = || {
        vec![
            ScriptEvent::OpenBook("b01_A_00".into()),
            ScriptEvent::AddPage("b01_A_01".into()),
            ScriptEvent::AddPicture("ui_briefing_screen_1".into()),
        ]
    };
    ui.apply(briefing());
    ui.apply(briefing());
    let book = ui.book.clone().unwrap();
    assert_eq!(book.pages, ["b01_A_00", "b01_A_01"]);
    assert_eq!(book.picture.as_deref(), Some("ui_briefing_screen_1"));
    ui.apply(vec![ScriptEvent::AddDebriefing("b01_C_00".into())]);
    assert_eq!(ui.debriefing, ["b01_C_00"]);
}

// spec: CAM-3.6
#[test]
fn results_open_the_end_screen() {
    let mut ui = MissionUi::new("campaign01", 1, 4);
    ui.results(&[MissionEvent::Completed { value: 4 }], PlayerId(0));
    assert_eq!(ui.end, Some(EndScreen::Victory(4)));
    let mut ui = MissionUi::new("x", 0, 1);
    ui.results(
        &[MissionEvent::Lost {
            player: PlayerId(1),
            reason: LossReason::CastleDestroyed,
        }],
        PlayerId(0),
    );
    assert_eq!(ui.end, None);
    assert!(ui.notice.is_some());
    ui.results(
        &[MissionEvent::Lost {
            player: PlayerId(0),
            reason: LossReason::CastleDestroyed,
        }],
        PlayerId(0),
    );
    assert_eq!(ui.end, Some(EndScreen::Defeat));
    assert_eq!(lesson_of("Tutorial03"), Some(3));
    assert_eq!(
        MissionUi::new("tutorial02", 2, 0).tutorial.unwrap().step,
        0x35
    );
}
