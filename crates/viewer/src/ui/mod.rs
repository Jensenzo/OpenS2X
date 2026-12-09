//! The original interface (`specs/UI-ingame.md`, `UI-menus.md`,
//! `UI-game-setup.md`): sprites cut from the game's atlases, its bitmap
//! fonts and text keys. Every game control sends the simulation's existing
//! `Command`. The viewer's keyboard panels stay behind `--debug`.

pub(crate) mod economy;
pub mod game;
pub(crate) mod info;
pub(crate) mod military;
pub mod render;
pub mod widgets;

use bevy::prelude::*;
use std::collections::HashMap;

use game::{Catalog, Context, Ctx, GameUi};
use render::{FontData, UiAssets, UiEvents, UiFrame, UiRoots};
use widgets::{Action, Atlas, Font, Global, HudButton, SliderKind};

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiAssets>()
            .init_resource::<UiFrame>()
            .init_resource::<UiRoots>()
            .init_resource::<UiEvents>()
            .insert_resource(GameUi::at_start())
            .init_resource::<UiCatalog>();
    }
}

/// CAM-5.3c: the cell of the open build menu (UI-GAME-3.2) an action is
/// the button of: 0 the flag button, 1, 2, ... the page's buildings.
fn build_menu_cell(
    ui: &GameUi,
    world: Option<&s2_sim::World>,
    catalog: Option<&Catalog>,
    action: &Action,
) -> Option<usize> {
    let Some(game::Context::Build { field, tab }) = ui.context else {
        return None;
    };
    match action {
        Action::Command(s2_sim::Command::PlaceFlag { at, .. }) if *at == field => Some(0),
        Action::Command(s2_sim::Command::PlaceBuilding { building, at, .. }) if *at == field => {
            let (world, catalog) = (world?, catalog?);
            let class = world.placement_at(field);
            let tabs = game::build_tabs(class);
            let tab = if tabs.contains(&tab) {
                tab
            } else {
                tabs.first().copied().unwrap_or(0)
            };
            game::build_page(catalog, class, tab)
                .iter()
                .position(|b| b.id == *building)
                .map(|i| i + 1)
        }
        _ => None,
    }
}

/// UI-GAME-4.4: the most soldiers of a rank the headquarters keeps (the
/// reserve's slider runs 0 to this).
pub(crate) const CASTLE_MOST: u32 = 15;

/// The catalog of the rules, made once.
#[derive(Resource, Default)]
pub struct UiCatalog(pub Option<Catalog>);

const ATLASES: [Atlas; 32] = [
    Atlas::Frame,
    Atlas::ShipMask,
    Atlas::Game,
    Atlas::Elements0,
    Atlas::Elements1,
    Atlas::Elements2,
    Atlas::Elements3,
    Atlas::Elements4,
    Atlas::Elements5,
    Atlas::Buildings(0),
    Atlas::Buildings(1),
    Atlas::Buildings(2),
    Atlas::SmallDialog,
    Atlas::MediumDialog,
    Atlas::Medium2Dialog,
    Atlas::BigDialog,
    Atlas::XxlDialog,
    Atlas::XxlDialogTabbed,
    Atlas::DepotLong,
    Atlas::Depot,
    Atlas::Desktop0,
    Atlas::Desktop1,
    Atlas::Title,
    Atlas::Loading0,
    Atlas::Back,
    Atlas::Logo,
    Atlas::DetailTransport,
    Atlas::MinimapCursor,
    Atlas::Book,
    Atlas::Campaign,
    Atlas::TutorialPointer,
    Atlas::TutorialCircle,
];

pub(crate) const FONTS: [Font; 5] = [
    Font::Heading,
    Font::Body,
    Font::Outlined,
    Font::Dark,
    Font::Big,
];

/// The language the texts and fonts are read in.
pub const LANGUAGE: &str = "gb";

/// The language files the interface takes its texts from, the first entry
/// of a key winning: CAM-1.3, 5.2 the briefings' and the tutorial's texts,
/// UI-MENU-0.3 the intro's subtitles, UI-GAME-4.4 the soldier settlers'
/// names (`dlg_PrivateSettler` ..., the headquarters' military page).
pub(crate) const TEXT_FILES: [&str; 6] = [
    "controls.txt",
    "dialogs.txt",
    "briefings.txt",
    "tutorial.txt",
    "intro.txt",
    "info.txt",
];

/// Load the atlases, fonts and texts once the install is known.
pub fn load_assets(
    viewer: Res<crate::game::Viewer>,
    mut assets: ResMut<UiAssets>,
    mut library: ResMut<crate::render::models3d::ModelLibrary>,
    mut images: ResMut<Assets<Image>>,
    mut catalog: ResMut<UiCatalog>,
) {
    if catalog.0.is_none() {
        if let Some(rules) = &viewer.rules {
            catalog.0 = Some(Catalog::new(rules, viewer.tool_goods.clone()));
        }
    }
    if !assets.atlases.is_empty() {
        return;
    }
    let pictures = (0..widgets::PICTURES.len() as u8).map(Atlas::Picture);
    for a in ATLASES.into_iter().chain(pictures) {
        let mut h = library.raw_image(a.file(), &mut images);
        if h.is_none() && library.has_root() {
            // A sheet the set does not have: a plain colour, so its buttons
            // keep their size and take clicks (`standin`).
            crate::standin::note(crate::standin::Kind::Sheet, a.file(), "not found");
            h = Some(images.add(stand_in_sheet(a)));
        }
        if h.is_none() {
            eprintln!("interface atlas {} not found", a.file());
        }
        assets.atlases.insert(a, h);
    }
    let Some(root) = viewer.game_root.clone() else {
        return;
    };
    let (texts, fonts) = read_language(&root);
    assets.texts = texts;
    assets.fonts.extend(fonts);
}

/// The texts and fonts of the language below `root` (and the asset
/// folders, `extend::find`): a missing text file leaves its keys as
/// written, a missing font is the stand-in pixel font (`standin`).
pub(crate) fn read_language(
    root: &std::path::Path,
) -> (s2_assets::lang::Texts, HashMap<Font, Option<FontData>>) {
    let read = |rel: &str| -> Option<Vec<u8>> {
        let path = crate::extend::find(root, rel).ok()?;
        crate::game::read_game_file(&path)
            .map_err(|e| eprintln!("{rel}: {e}"))
            .ok()
    };
    let mut texts = s2_assets::lang::Texts::default();
    for file in TEXT_FILES {
        let rel = format!("data/language/{LANGUAGE}/{file}");
        match read(&rel) {
            Some(data) => texts.extend(s2_assets::lang::Texts::parse(&s2_assets::lang::decode(
                &data,
            ))),
            None => {
                crate::standin::note(crate::standin::Kind::Text, &rel, "not found");
            }
        }
    }
    let mut fonts = HashMap::new();
    for f in FONTS {
        let dir = format!("data/language/{LANGUAGE}/fonts");
        let data = read(&format!("{dir}/{}.fnt", f.file())).and_then(|fnt| {
            let font = s2_assets::bmfont::Font::parse(&String::from_utf8_lossy(&fnt));
            // The shipped files name no page: it is `<font>_00.tga`.
            let page_file = font
                .pages
                .first()
                .cloned()
                .unwrap_or_else(|| format!("{}_00.tga", f.file()));
            let page = read(&format!("{dir}/{page_file}"))?;
            let img = s2_assets::tga::read(&page)
                .map_err(|e| eprintln!("{page_file}: {e}"))
                .ok()?;
            Some(FontData {
                font,
                page: img.rgba,
                width: img.width,
                height: img.height,
            })
        });
        let data = data.or_else(|| {
            let rel = format!("{dir}/{}.fnt", f.file());
            crate::standin::note(crate::standin::Kind::Font, &rel, "not found");
            Some(stand_in_font())
        });
        fonts.insert(f, data);
    }
    (texts, fonts)
}

/// The stand-in for a missing interface sheet: one pixel of a plain colour
/// (every cell of the sheet samples it), the backgrounds dark, the dialogs
/// and buttons lighter, half clear for the masks.
pub(crate) fn stand_in_sheet(a: Atlas) -> Image {
    let colour = match a {
        Atlas::Title | Atlas::Desktop0 | Atlas::Desktop1 | Atlas::Back | Atlas::Loading0 => {
            [58, 52, 44, 255]
        }
        Atlas::ShipMask | Atlas::MinimapCursor | Atlas::TutorialCircle => [255, 255, 255, 96],
        Atlas::Game
        | Atlas::Elements0
        | Atlas::Elements1
        | Atlas::Elements2
        | Atlas::Elements3
        | Atlas::Elements4
        | Atlas::Elements5 => [150, 128, 96, 255],
        _ => [112, 96, 74, 255],
    };
    Image::new(
        bevy::render::render_resource::Extent3d {
            width: 1,
            height: 1,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        colour.to_vec(),
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    )
}

/// The stand-in for a missing font: our own pixel font
/// (`s2_assets::pixel_font`).
pub(crate) fn stand_in_font() -> FontData {
    let own = s2_assets::pixel_font::font();
    FontData {
        font: own.font,
        page: own.rgba,
        width: own.width,
        height: own.height,
    }
}

/// UI-GAME-8.5a to 8.5d, each page update of the statistics family: an
/// opening sends `STATS_MENUOPENED` (with the page's name) and makes the
/// production page read its counters; that page reads them again every 601
/// page updates (and on a toggle, `!Unmark all`, a change of span:
/// `apply_actions`).
pub fn statistics_pages(
    viewer: Res<crate::game::Viewer>,
    mut ui: ResMut<GameUi>,
    mut opened: MessageWriter<game::StatsMenuOpened>,
) {
    // UI-GAME-5.2b: the attack dialog's refresh, every update; the UI is
    // changed only when its check is due.
    if let (
        Some(Context::Attack {
            target, checked, ..
        }),
        Some(world),
    ) = (ui.context.as_ref(), viewer.world.as_ref())
    {
        if world.game_seconds() > *checked + 1.0 {
            let target = *target;
            if let Some(Context::Attack { checked, last, .. }) = ui.context.as_mut() {
                game::attack_check(world, crate::game::PLAYER, target, checked, last);
            }
        }
    }
    if let Some(event) = statistics_update(&mut ui, viewer.world.as_ref()) {
        opened.write(event);
    }
}

/// [`statistics_pages`] for one page update: the event an opening sends.
pub(crate) fn statistics_update(
    ui: &mut GameUi,
    world: Option<&s2_sim::World>,
) -> Option<game::StatsMenuOpened> {
    let page = ui.global.and_then(game::StatsPage::of);
    let mut opened = None;
    if page != ui.stats_page {
        ui.stats_page = page;
        ui.production_read = None;
        opened = page.and_then(game::StatsPage::menu_opened);
    }
    // UI-GAME-8.5d: the per-type tallies are recomputed every 22 ticks.
    if page == Some(game::StatsPage::Buildings) {
        if let Some(world) = world {
            let period = world.tick() / game::TALLY_TICKS;
            if ui.building_tally.as_ref().map(|(k, _)| *k) != Some(period) {
                let tally = game::building_counts(world, crate::game::PLAYER);
                ui.building_tally = Some((period, tally));
            }
        }
    } else {
        ui.building_tally = None;
    }
    if page != Some(game::StatsPage::Production) {
        return opened;
    }
    ui.production_updates += 1;
    if ui.production_read.is_none() || ui.production_updates >= 601 {
        let read = world
            .and_then(|w| w.statistics(crate::game::PLAYER))
            .map(|s| s.production.clone())
            .unwrap_or_default();
        ui.production_read = Some(std::sync::Arc::new(read));
        ui.production_updates = 0;
    }
    opened
}

/// The game screen's panels for this frame.
#[expect(clippy::too_many_arguments)]
pub fn game_frame(
    viewer: Res<crate::game::Viewer>,
    ui: Res<GameUi>,
    assets: Res<UiAssets>,
    catalog: Res<UiCatalog>,
    menu: Res<crate::menus::menu::MenuState>,
    mission: Res<crate::menus::campaign::MissionUi>,
    window: Single<&Window>,
    view: Res<crate::render::view3d::View3d>,
    camera: Single<(&Camera, &Transform), With<crate::render::view3d::MapCamera3d>>,
    map_hover: Res<crate::render::view3d::MapHover>,
    mut frame: ResMut<UiFrame>,
    real: Res<Time<Real>>,
    events: Res<UiEvents>,
) {
    frame.panels.clear();
    frame.map_tooltip = None;
    // UI-GAME-12.1 (Y), docs/compare.md: no HUD, dialogs or frame.
    let hidden = viewer.debug
        || (viewer.hide_interface
            && viewer.world.is_some()
            && menu.screen == crate::menus::menu::Screen::None);
    if hidden && !viewer.pause_layer {
        return;
    }
    // UI-MENU-1.1, UI-GAME-1.1: menus and game alike at 1:1 pixels.
    let screen = [window.width(), window.height()];
    if !hidden {
        if let Some(panels) = crate::menus::menu::panels(&menu, &assets.texts, screen, ui.focus()) {
            frame.panels = panels;
            return;
        }
    }
    let (Some(world), Some(catalog)) = (&viewer.world, &catalog.0) else {
        return;
    };
    let player_name = crate::menus::menu::player_name(&menu);
    let ctx = Ctx {
        world,
        player: crate::game::PLAYER,
        screen,
        texts: &assets.texts,
        catalog,
        click: ui.context_click,
        tutorial: mission.tutorial.is_some(),
        speed: viewer.speed,
        real_seconds: real.elapsed_secs_f64(),
        posted_messages: &viewer.autosave.messages,
        ship_names: &ui.ship_names,
        focus: ui.focus(),
        statistics_span: ui.statistics_span,
        statistics_hidden: ui.statistics_hidden,
        production_marks: ui.production_marks,
        production_span: ui.production_span,
        production_read: ui.production_read.as_deref(),
        building_tally: ui.building_tally.as_ref().map(|(_, t)| t),
        stats_list: ui.stats_list,
        player_name: &player_name,
        hovered: events.hovered.as_ref(),
    };
    // `--pause-layer` (the look comparison of a picture the original took
    // paused): the paused view's layer alone (UI-GAME-1.11).
    if hidden {
        frame.panels.push(game::pause_layer(&ctx));
        return;
    }
    // UI-GAME-11: the frame around the game view, under the interface.
    frame.panels.push(game::screen_frame(screen));
    // UI-GAME-9.3: the tooltip of what the pointer is over on the map.
    frame.map_tooltip = map_hover.0.and_then(|pick| game::map_tooltip(&ctx, pick));
    // UI-GAME-9.1: the construction view's labels, under the dialogs.
    if viewer.overlay && view.active {
        let (camera, transform) = *camera;
        let transform = GlobalTransform::from(*transform);
        let on_screen: Vec<_> = world
            .buildings()
            .filter(|b| b.owner == crate::game::PLAYER)
            .filter_map(|b| {
                let p = view.field_on_screen(world, (camera, &transform), b.at)?;
                (p.x >= 0.0 && p.y >= 0.0 && p.x <= screen[0] && p.y <= screen[1])
                    .then_some((b.at, p.to_array()))
            })
            .collect();
        frame
            .panels
            .push(game::construction_labels(&ctx, &on_screen));
    }
    frame.panels.extend(game::panels(&ctx, &ui, viewer.borders));
    frame.panels.extend(crate::menus::campaign::panels(
        &mission,
        &assets.texts,
        screen,
        world,
        &player_name,
    ));
    if mission.end.is_some() && ui.global_over_end {
        over_end_screen(&mut frame.panels);
    }
    // UI-GAME-1.11: paused by the player, a layer over everything.
    if viewer.pause_key && viewer.paused {
        frame.panels.push(game::pause_layer(&ctx));
    }
}

/// A building window stays open while its field holds a building of the local
/// player (UI-GAME-4.3).
pub(crate) fn building_window_stays(world: &s2_sim::World, at: s2_sim::grid::Point) -> bool {
    world
        .building_at(at)
        .is_some_and(|b| b.owner == crate::game::PLAYER)
}

/// The statistics window opened from the end screen lies over it (the end
/// screen behind it, its buttons reachable where the window does not cover
/// them): the global window's panel goes to the layer above the end screen
/// (CAM-3.6a).
pub(crate) fn over_end_screen(panels: &mut [widgets::Panel]) {
    for panel in panels
        .iter_mut()
        .filter(|p| p.id == widgets::PanelId::Global)
    {
        panel.id = widgets::PanelId::OverEnd;
    }
}

/// UI-GAME-1.10: where the smart cursor puts the pointer when a context
/// dialog opens: the centre of its default button: the flag, road and
/// deploy-flag menus' first portrait, the build menu's flag button, the
/// building, military and site windows' destroy button, the attack
/// dialog's attack button; the ship window has none.
pub fn smart_cursor_target(context: &Context, panels: &[widgets::Panel]) -> Option<[f32; 2]> {
    let wanted = |action: &Action| match context {
        Context::Flag(_) | Context::Road(_) | Context::DeployFlag(_) => {
            *action != Action::CloseContext
        }
        Context::Build { field, .. } => matches!(
            action,
            Action::Command(s2_sim::Command::PlaceFlag { at, .. }) if at == field
        ),
        Context::Building { .. } => matches!(
            action,
            Action::Command(s2_sim::Command::RemoveBuilding { .. })
        ),
        Context::Attack { .. } => *action == Action::AttackGo,
        Context::Ship(_) => false,
    };
    let panel = panels.iter().find(|p| p.id == widgets::PanelId::Context)?;
    panel.widgets.iter().find_map(|w| match w {
        widgets::Widget::Button {
            at,
            rect,
            size,
            action,
            ..
        } if wanted(action) => {
            let [w, h] = size.unwrap_or([rect[2] as f32, rect[3] as f32]);
            Some([panel.at[0] + at[0] + w / 2.0, panel.at[1] + at[1] + h / 2.0])
        }
        _ => None,
    })
}

/// UI-GAME-1.10: with the SMART CURSOR option on (SET-2 field 9), a newly
/// opened context dialog takes the pointer to its first button, and road
/// building takes it onto the flag's place on the screen; the pointer stays
/// within 1 % to 99 % of the window. UI-GAME-1.10a, 1.10b, 3.1 (Q-207 h),
/// whatever the option: when the flag menu, the deploy-flag menu, the road
/// menu, the build menu or a building window closes (`closed_on_field`),
/// the pointer goes onto the dialog's field (the flag), if it is on the
/// screen.
#[expect(clippy::too_many_arguments)]
pub fn smart_cursor(
    viewer: Res<crate::game::Viewer>,
    ui: Res<GameUi>,
    frame: Res<UiFrame>,
    menu: Res<crate::menus::menu::MenuState>,
    view: Res<crate::render::view3d::View3d>,
    camera: Single<(&Camera, &Transform), With<crate::render::view3d::MapCamera3d>>,
    mut window: Single<&mut Window>,
    mut last: Local<(Option<Context>, Option<s2_sim::grid::Point>)>,
) {
    let now = (ui.context.clone(), ui.road_from);
    if *last == now {
        return;
    }
    let opened = now.0.is_some() && now.0 != last.0;
    let road = now.1.filter(|_| now.1 != last.1);
    let flag_closed = match (&last.0, &now.0) {
        (Some(Context::Flag(flag)), None) => Some(*flag),
        _ => None,
    };
    let menu_closed = closed_on_field(last.0.as_ref(), now.0.as_ref());
    *last = now;
    let on_screen = |field| {
        let (camera, transform) = *camera;
        viewer.world.as_ref().and_then(|world| {
            view.field_on_screen(world, (camera, &GlobalTransform::from(*transform)), field)
                .map(|p| p.to_array())
        })
    };
    let warp = menu_closed;
    if warp.is_none() && !menu.settings.cfg.user.input_d {
        return;
    }
    let (w, h) = (window.width(), window.height());
    let target = if let Some(field) = warp {
        // Only when the field projects on screen; else the pointer stays.
        on_screen(field).filter(|&[x, y]| (0.0..=w).contains(&x) && (0.0..=h).contains(&y))
    } else if let Some(flag) = road.or(flag_closed) {
        on_screen(flag)
    } else if opened {
        ui.context
            .as_ref()
            .and_then(|c| smart_cursor_target(c, &frame.panels))
    } else {
        None
    };
    if let Some([x, y]) = target {
        let at = Vec2::new(x.clamp(0.01 * w, 0.99 * w), y.clamp(0.01 * h, 0.99 * h));
        window.set_cursor_position(Some(at));
    }
}

/// The in-game keys, read on press (UI-GAME-12.1).
#[expect(clippy::too_many_arguments)]
pub fn game_keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut ui: ResMut<GameUi>,
    mut events: ResMut<UiEvents>,
    mut viewer: ResMut<crate::game::Viewer>,
    menu: Res<crate::menus::menu::MenuState>,
    mission: Res<crate::menus::campaign::MissionUi>,
    mut view: ResMut<crate::render::view3d::View3d>,
    hover: Res<crate::render::view3d::MapHover>,
    windows: Query<&Window>,
) {
    // UI-GAME-12.1: the in-game keys, read on press. A key that duplicates a
    // bar button fires the button's action: SPACE the construction view (3),
    // T the briefing (1), V the speed (2, without SHIFT or CTRL), C the
    // player statistics (4), M the minimap (5), L the tools page (6), N the
    // messages (7); I the inventory, B the buildings overview; S the settings
    // at their last page; P pauses and resumes; Y hides the interface; H or
    // HOME jumps to the headquarters at the start zoom; . and , jump to the
    // next (SHIFT: previous) military building or warehouse; O follows the
    // settler under the pointer. ESC is `map_click`'s; the arrows, INSERT,
    // DELETE and the page keys are the camera's (`view3d::camera_input`).
    // RETURN opens the chat line (UI-GAME-12.1: in a single-player game too;
    // cheats are typed there).
    // UI-GAME-12.2: a text input with the keys takes them all.
    if viewer.debug
        || viewer.world.is_none()
        || menu.screen != crate::menus::menu::Screen::None
        || mission.book.is_some()
        || mission.end.is_some()
        || ui.input.is_some()
    {
        return;
    }
    // UI-GAME-12.1: RETURN opens the chat line whenever the save dialog and
    // the game menu are closed.
    if keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::NumpadEnter) {
        ui.chat = Some(String::new());
        ui.input = Some(widgets::Input::Chat);
        ui.caret = 0;
        ui.chat_opened = true;
        return;
    }
    let modified = [
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ]
    .iter()
    .any(|k| keys.pressed(*k));
    for (key, button) in [
        (KeyCode::KeyT, HudButton::MissionTarget),
        (KeyCode::KeyV, HudButton::Speed),
        (KeyCode::Space, HudButton::ConstructionView),
        (KeyCode::KeyC, HudButton::Statistics),
        (KeyCode::KeyM, HudButton::Minimap),
        (KeyCode::KeyL, HudButton::Configuration),
        (KeyCode::KeyN, HudButton::Messages),
    ] {
        if keys.just_pressed(key) && !(button == HudButton::Speed && modified) {
            events.actions.push(Action::HudKey(button));
        }
    }
    if keys.just_pressed(KeyCode::KeyI) {
        events.actions.push(Action::HudKey(HudButton::Inventory));
    }
    if keys.just_pressed(KeyCode::KeyB) {
        events.actions.push(Action::HudKey(HudButton::Buildings));
    }
    // UI-GAME-12.1, SET-5: S (and CTRL+SHIFT+S) opens the settings dialog
    // at its last page.
    if keys.just_pressed(KeyCode::KeyS) {
        events
            .actions
            .push(Action::Menu(widgets::MenuAction::SettingsLastPage));
    }
    // UI-GAME-12.1: . the next military building, , the next headquarters,
    // storehouse or harbour; SHIFT the previous one.
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    for (key, military) in [(KeyCode::Period, true), (KeyCode::Comma, false)] {
        if !keys.just_pressed(key) {
            continue;
        }
        let Some(world) = &viewer.world else { continue };
        let cursor = &mut ui.jumped[usize::from(military)];
        let next = game::next_jump(world, crate::game::PLAYER, military, *cursor, shift);
        // A press that finds nothing only clears the key's cursor.
        *cursor = next.map(|(_, serial)| serial);
        if let Some((at, _)) = next {
            // UI-GAME-4.4: the `,` key's window is placed as any context window
            // (1.9), at the mouse pointer; a depot window already open keeps
            // its place (medium).
            let open_depot = matches!(ui.context, Some(game::Context::Building { at: open, .. })
                if world.warehouse(open).is_some());
            ui.context = game::context_for(world, crate::game::PLAYER, at);
            if !military && !open_depot {
                if let Some(pointer) = windows.iter().next().and_then(Window::cursor_position) {
                    ui.context_click = Some(pointer.to_array());
                }
            }
            viewer.focus_request = Some(at);
        }
    }
    // UI-GAME-12.1: O with a settler under the pointer: the camera follows
    // it until the next camera input.
    if keys.just_pressed(KeyCode::KeyO) {
        use crate::ui::game::MapPick;
        use s2_sim::view::SettlerRef;
        let follow = match hover.0 {
            Some(MapPick::Settler(i)) => Some(SettlerRef::Settler(i)),
            Some(MapPick::Carrier(i)) => Some(SettlerRef::Carrier(i)),
            _ => None,
        };
        if follow.is_some() {
            view.follow = follow;
        }
    }
    if keys.just_pressed(KeyCode::KeyP) {
        viewer.paused = !viewer.paused;
        viewer.pause_key = viewer.paused;
    }
    // UI-GAME-12.1: Y hides and shows the interface (HUD and frame).
    if keys.just_pressed(KeyCode::KeyY) {
        viewer.hide_interface = !viewer.hide_interface;
    }
    if keys.just_pressed(KeyCode::KeyH) || keys.just_pressed(KeyCode::Home) {
        let hq = viewer
            .world
            .as_ref()
            .and_then(|world| crate::render::view3d::headquarters_of(world, crate::game::PLAYER));
        if let Some(at) = hq {
            view.jump_home(at);
        }
    }
}

/// SND-4.1, UI-GAME-12.2, UI-MENU-5.3: the text input with the keys takes
/// the typed keys (`widgets::edit`); each inserted or removed character
/// plays `uiKey0`. RETURN or ESC, or its dialog going away, ends the input.
/// The caret's look alternates every frame. It runs after the systems that
/// read keys for the game, which leave the keys alone while an input has
/// them.
pub fn type_text(
    mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut ui: ResMut<GameUi>,
    mut menu: ResMut<crate::menus::menu::MenuState>,
    mut events: ResMut<UiEvents>,
) {
    use widgets::{Edit, Input};
    let open = match ui.input {
        Some(Input::SaveName) => menu.screen == crate::menus::menu::Screen::Save,
        Some(Input::ShipName(i)) => {
            ui.context == Some(Context::Ship(i)) && menu.screen == crate::menus::menu::Screen::None
        }
        Some(Input::Chat) => menu.screen == crate::menus::menu::Screen::None,
        None => false,
    };
    if !open {
        // UI-MENU-5.3: closing the dialog gives the text back.
        if ui.input.take() == Some(Input::Chat) {
            ui.chat = None;
        }
        keys.clear();
        return;
    }
    // UI-GAME-12.1: the RETURN that opened the chat line is not typed into it.
    if std::mem::take(&mut ui.chat_opened) {
        keys.clear();
        return;
    }
    ui.caret_dot = !ui.caret_dot;
    for key in keys.read() {
        if key.state != bevy::input::ButtonState::Pressed {
            continue;
        }
        let Some(input) = ui.input else { break };
        let mut caret = ui.caret;
        // UI-MENU-5.1, 5.3: the save name is in the restricted character mode,
        // with no length limit of its own. A ship's name: neither is given
        // (Q-256 e).
        let result = match input {
            Input::SaveName => widgets::edit(
                &mut menu.save_name,
                &mut caret,
                &key.logical_key,
                None,
                true,
            ),
            Input::ShipName(i) => {
                let mut name = ui.ship_names.get(&i).cloned().unwrap_or_default();
                let result = widgets::edit(&mut name, &mut caret, &key.logical_key, None, false);
                ui.ship_names.insert(i, name);
                result
            }
            Input::Chat => {
                let mut line = ui.chat.clone().unwrap_or_default();
                let result = widgets::edit(&mut line, &mut caret, &key.logical_key, None, false);
                ui.chat = Some(line);
                result
            }
        };
        ui.caret = caret;
        match result {
            Edit::Typed | Edit::Deleted => events.sounds.push("uiKey0"),
            // UI-MENU-5.3: RETURN gives the text back, ESC clears the result (a
            // ship keeps its name; what clearing means is not given, Q-256 e).
            // UI-GAME-4.5 c: a ship's typed name is never kept: the window
            // never reads its input back, and the text stays only until the
            // window refreshes.
            Edit::Done => {
                ui.input = None;
                // UI-GAME-12.1, CAM-3.7: RETURN on the chat line: in a game
                // that is not a network client the line is compared with
                // the cheat words and a match applied; the line closes.
                if input == Input::Chat {
                    let line = ui.chat.take().unwrap_or_default();
                    if let Some(cheat) = game::cheat_of(&line) {
                        events.actions.push(Action::Command(s2_sim::Command::Cheat {
                            player: crate::game::PLAYER,
                            cheat,
                        }));
                    }
                }
                // UI-MENU-5.1: RETURN saves, as `!Save` does, under a name.
                if input == Input::SaveName && !menu.save_name.is_empty() {
                    events
                        .actions
                        .push(Action::Menu(widgets::MenuAction::WriteSave));
                }
            }
            Edit::Cancel => {
                ui.input = None;
                match input {
                    Input::ShipName(i) => {
                        ui.ship_names.remove(&i);
                    }
                    Input::Chat => ui.chat = None,
                    Input::SaveName => {}
                }
            }
            Edit::Moved | Edit::Ignored => {}
        }
    }
}

/// UI-MENU-1.7: the menus learn which button the pointer is over;
/// UI-MENU-2.1: Select Map reads the header of the map under it.
pub fn menu_hover(events: Res<UiEvents>, mut menu: ResMut<crate::menus::menu::MenuState>) {
    use crate::menus::menu::{hover_map, Screen};
    if menu.hovered != events.hovered {
        menu.hovered = events.hovered.clone();
    }
    if menu.screen == Screen::SelectMap {
        let row = match &events.hovered {
            Some(Action::Menu(widgets::MenuAction::SelectMap(i))) if !menu.invalid_map => Some(*i),
            _ => None,
        };
        if menu.map_hover.as_ref().map(|h| h.0) != row {
            hover_map(&mut menu, row);
        }
    }
}

/// A new message plays `uiMessage1` when it is military, else `uiMessage0`,
/// while the messages window is shown (UI-GAME-11.4).
pub fn message_sounds(
    viewer: Res<crate::game::Viewer>,
    ui: Res<GameUi>,
    mut events: ResMut<UiEvents>,
    mut seen: Local<Option<std::collections::HashSet<game::MessageKey>>>,
) {
    let Some(world) = &viewer.world else {
        *seen = None;
        return;
    };
    let now: std::collections::HashSet<game::MessageKey> = world
        .messages()
        .iter()
        .chain(&viewer.autosave.messages)
        .filter(|m| m.player == crate::game::PLAYER)
        .map(|m| (m.tick, m.at, m.text))
        .collect();
    if let Some(old) = seen.as_ref() {
        if ui.messages {
            for key in now.difference(old) {
                events.sounds.push(if game::message_kind(key.2) == 1 {
                    "uiMessage1"
                } else {
                    "uiMessage0"
                });
            }
        }
    }
    *seen = Some(now);
}

/// UI-GAME-11.4: a left click on a message row's icon marks the message read
/// and gives its field, where the camera then jumps (GFX-VIEW-3.3, the zoom
/// kept); a message without a field (the autosave's) moves no camera.
fn message_icon_clicked(
    read: &mut std::collections::HashSet<game::MessageKey>,
    key: game::MessageKey,
) -> Option<s2_sim::grid::Point> {
    read.insert(key);
    (key.1 != game::NO_FIELD).then_some(key.1)
}

/// A bar button's key as the button's action, and whether it came by key
/// (CAM-5.3c: a tutorial step never looks at a key).
pub(crate) fn by_key(action: Action) -> (Action, bool) {
    match action {
        Action::HudKey(button) => (Action::Hud(button), true),
        action => (action, false),
    }
}

/// The actions fired this frame, applied.
#[expect(clippy::too_many_arguments)]
pub fn apply_actions(
    mut events: ResMut<UiEvents>,
    mut viewer: ResMut<crate::game::Viewer>,
    mut ui: ResMut<GameUi>,
    mut menu: ResMut<crate::menus::menu::MenuState>,
    mut mission: ResMut<crate::menus::campaign::MissionUi>,
    mut exit: MessageWriter<bevy::app::AppExit>,
    time: Res<Time>,
    assets: Res<UiAssets>,
    catalog: Res<UiCatalog>,
) {
    // UI-MENU-5.1: the save asked for in the last update, while that
    // update drew `!Saving...`.
    crate::menus::menu::finish_save(&mut menu, &mut viewer, &mission);
    // `--free-game`, `--mission`: the menu steps given at start.
    for m in std::mem::take(&mut menu.pending) {
        crate::menus::menu::apply(&m, &mut menu, &mut viewer, &mut ui, &mut mission, &mut exit);
    }
    open_at_start(&mut viewer, &mut ui, &mut menu);
    // UI-GAME-4.5 c: a typed ship name lasts only while that ship's window
    // shows it; reopened, the window shows the default name.
    let shown = ui.context.clone();
    ui.ship_names
        .retain(|i, _| shown == Some(Context::Ship(*i)));
    open_building_at_start(&mut viewer, &mut ui);
    // UI-GAME-4.3 (seen): a building's window closes by itself when the
    // building is taken by an enemy (or is gone).
    if let (Some(Context::Building { at, .. }), Some(world)) = (&ui.context, &viewer.world) {
        if !building_window_stays(world, *at) {
            ui.context = None;
        }
    }
    let actions = std::mem::take(&mut events.actions);
    for action in actions {
        // A bar button's key does what the button does; CAM-5.3c: no
        // tutorial step looks at it.
        let (action, by_key) = by_key(action);
        let opens_dialog = matches!(
            action,
            Action::OpenGlobal(_)
                | Action::Hud(
                    HudButton::Statistics
                        | HudButton::Minimap
                        | HudButton::Configuration
                        | HudButton::Messages
                        | HudButton::Inventory
                        | HudButton::Buildings
                )
        );
        if opens_dialog {
            events.sounds.push("uiDialog0");
        }
        if let Some(t) = mission.tutorial.as_mut().filter(|_| !by_key) {
            if !tutorial_sees(t, &ui, &viewer, catalog.0.as_ref(), &action) {
                continue;
            }
        }
        if let Action::FocusInput(input, text_x) = &action {
            let pointer = events.pointer;
            focus_input(&mut ui, &viewer, &menu, &assets, (*input, *text_x, pointer));
        }
        apply(
            &action,
            &mut viewer,
            &mut ui,
            &mut menu,
            &mut mission,
            &mut exit,
        );
    }
    expire_texts(
        &mut events,
        &mut ui,
        &mut viewer,
        &mut mission,
        time.elapsed_secs_f64(),
    );
}

/// `--open`, `--open-global`: the building window and the global windows
/// asked for at the start, once the world is there.
fn open_at_start(
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
    menu: &mut crate::menus::menu::MenuState,
) {
    // `--open`, `--open-global`, once the world is there.
    if let Some(world) = &viewer.world {
        if let Some(field) = viewer.open {
            ui.context = game::context_for(world, crate::game::PLAYER, field);
            if let (Some(Context::Building { tab, .. }), Some(wanted)) =
                (ui.context.as_mut(), viewer.open_tab)
            {
                *tab = wanted;
            }
        }
        for name in std::mem::take(&mut viewer.open_global) {
            match name.as_str() {
                "tools" => ui.global = Some(Global::Tools),
                "military" => ui.global = Some(Global::Military),
                "distribution" => ui.global = Some(Global::Distribution(0)),
                "transport" => ui.global = Some(Global::Transport),
                "statistics" => ui.global = Some(Global::Statistics(ui.statistics_series)),
                "production" => ui.global = Some(Global::Production),
                "inventory" => ui.global = Some(Global::Inventory(false)),
                "buildings" => ui.global = Some(Global::Buildings),
                "settlers" => ui.global = Some(Global::Inventory(true)),
                "fleet" => ui.global = Some(Global::Fleet),
                "minimap" => ui.minimap = true,
                "messages" => ui.messages = true,
                "game-menu" => menu.open_game_menu(),
                _ => {}
            }
        }
        viewer.open = None;
    }
}

/// `--open-building`: the window of the player's first finished building of
/// the named type (or the first production building), once there is one.
fn open_building_at_start(viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    if viewer.open_building {
        let found = viewer.world.as_ref().and_then(|world| {
            world
                .buildings()
                .filter(|b| b.owner == crate::game::PLAYER && !b.under_construction)
                .find(|b| {
                    let named = viewer.building_type.as_ref().is_none_or(|wanted| {
                        viewer
                            .building_names
                            .get(&b.building_type)
                            .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
                    });
                    // A type named outright may be any kind (a barracks).
                    let production = world.warehouse(b.at).is_none()
                        && world.military_at(b.at).is_none()
                        && world
                            .building_type(b.building_type)
                            .is_some_and(|k| k.worker.is_some());
                    named && (production || viewer.building_type.is_some())
                })
                .map(|b| b.at)
        });
        if let Some(at) = found {
            info!("--open-building: the building at {at:?}");
            ui.context = Some(Context::Building { at, tab: 9 });
            // UI-GAME-1.9: `--context-at` as the click it opens at.
            ui.context_click = viewer.context_at;
            viewer.focus_request = Some(at);
            viewer.open_building = false;
        }
    }
}

/// The tutorial step that expects this widget advances; a build menu click
/// counts by the cell it is in (CAM-5.3, CAM-5.3c). False when the action is
/// not carried out: the place-flag menu at step 0x32 carries out only its
/// Create Flag (CAM-5.3c).
fn tutorial_sees(
    t: &mut crate::menus::campaign::Tutorial,
    ui: &GameUi,
    viewer: &crate::game::Viewer,
    catalog: Option<&Catalog>,
    action: &Action,
) -> bool {
    let place_flag_menu = matches!(ui.context, Some(Context::DeployFlag(_)))
        && matches!(
            action,
            Action::CloseContext
                | Action::Command(
                    s2_sim::Command::PlaceFlag { .. } | s2_sim::Command::CancelRoute { .. }
                )
        );
    if place_flag_menu {
        if !t.place_flag_menu_click(action) {
            return false;
        }
    } else {
        match build_menu_cell(ui, viewer.world.as_ref(), catalog, action) {
            Some(cell) => t.build_menu_click(action, cell),
            None => t.action(action),
        }
    }
    true
}

/// A click on a text input puts the caret by the character it is on; a
/// ship's input starts from the name it shows (UI-MENU-5.3, UI-GAME-4.5 c;
/// the window never reads it back). `click` is the input, the left edge of
/// its text and the pointer.
fn focus_input(
    ui: &mut GameUi,
    viewer: &crate::game::Viewer,
    menu: &crate::menus::menu::MenuState,
    assets: &UiAssets,
    (input, text_x, pointer): (widgets::Input, f32, Option<[f32; 2]>),
) {
    if let (widgets::Input::ShipName(i), Some(world)) = (&input, &viewer.world) {
        if ui.input != Some(input) && !ui.ship_names.contains_key(i) {
            let shown = game::ship_name_in(world, &assets.texts, *i);
            ui.ship_names.insert(*i, shown);
        }
    }
    let text = match &input {
        widgets::Input::SaveName => menu.save_name.clone(),
        widgets::Input::ShipName(i) => ui.ship_names.get(i).cloned().unwrap_or_default(),
        widgets::Input::Chat => ui.chat.clone().unwrap_or_default(),
    };
    let font = assets.fonts.get(&Font::Body).and_then(Option::as_ref);
    ui.caret = match (font, pointer) {
        (Some(f), Some(p)) => widgets::caret_at(&f.font, &text, p[0] - text_x),
        _ => text.chars().count(),
    };
}

/// A refused command plays `uiCancel` (UI-GAME-1.4); free games and missions
/// show no red text (its reason is kept 5 s for the harness, not drawn). A
/// notice (CAM-3.2) shows for 5 seconds; the tutorial's red text plays
/// `uiCancel` as it is set and is gone 5.0 s later (UI-GAME-1.4).
fn expire_texts(
    events: &mut UiEvents,
    ui: &mut GameUi,
    viewer: &mut crate::game::Viewer,
    mission: &mut crate::menus::campaign::MissionUi,
    now: f64,
) {
    if let Some(text) = viewer.refusal.take() {
        events.sounds.push("uiCancel");
        ui.error = Some((text, now + 5.0));
    }
    if ui.error.as_ref().is_some_and(|(_, until)| *until < now) {
        ui.error = None;
    }
    if let Some(text) = viewer.notice.take() {
        ui.notice = Some((text, now + 5.0));
    }
    if ui.notice.as_ref().is_some_and(|(_, until)| *until < now) {
        ui.notice = None;
    }
    if let Some(t) = mission.tutorial.as_mut() {
        if t.error_timer((now * 1000.0) as u64) {
            events.sounds.push("uiCancel");
        }
    }
}

fn submit(viewer: &mut crate::game::Viewer, command: s2_sim::Command) {
    if let Some(world) = viewer.world.as_mut() {
        world.submit(command);
    }
}

/// UI-GAME-1.10a, 1.10b: the field the pointer goes onto when a dialog closes:
/// the deploy-flag menu's on every exit; the road menu's (every exit, `!Deploy
/// flag.` among them), the build menu's (its flag or a type clicked, or a close
/// request; its tabs keep it open) and a building window's when they close by a
/// button, the right button or ESC. Here a click on another field opens that
/// field's menu at once, and its own jump comes first.
fn closed_on_field(last: Option<&Context>, now: Option<&Context>) -> Option<s2_sim::grid::Point> {
    match (last?, now) {
        // UI-GAME-3.1 (Q-207 h): every exit of the flag menu (its buttons,
        // a close request, the flag gone; the destroy button before its
        // confirmation) puts the pointer back on the flag.
        (Context::DeployFlag(field) | Context::Flag(field), now) if now != last => Some(*field),
        (Context::Road(field) | Context::Build { field, .. }, None) => Some(*field),
        (Context::Building { at, .. }, None) => Some(*at),
        _ => None,
    }
}

fn apply(
    action: &Action,
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
    menu: &mut crate::menus::menu::MenuState,
    mission: &mut crate::menus::campaign::MissionUi,
    exit: &mut MessageWriter<bevy::app::AppExit>,
) {
    // UI-GAME-8.5g: a drop-down's button opens its list or closes it; any
    // other click (a choice included) closes it.
    if let Action::StatsList(k) = action {
        ui.stats_list = (ui.stats_list != Some(*k)).then_some(*k);
        return;
    }
    ui.stats_list = None;
    match action {
        Action::Command(c) => apply_command(c, viewer, ui),
        Action::Hud(button) => apply_hud(*button, viewer, ui, menu, mission),
        Action::FocusInput(input, _) => ui.input = Some(*input),
        Action::ShipArrow { ship: i, .. } => ship_arrow(*i, viewer, ui),
        Action::FleetShip(i) => {
            ui.context = Some(Context::Ship(*i));
            if let Some(ship) = viewer.world.as_ref().and_then(|w| w.ships().get(*i)) {
                viewer.focus_request = Some(ship.position());
            }
            ui.global = None;
        }
        Action::CloseContext => ui.context = None,
        Action::StatisticsSpan(span) => ui.statistics_span = *span,
        // UI-GAME-8.5a: the chosen series is kept by the interface.
        Action::StatisticsSeries(series) => {
            ui.statistics_series = *series;
            ui.global = Some(Global::Statistics(*series));
        }
        // UI-GAME-8.5b: a toggle, `!Unmark all` and a change of span re-read
        // the counters.
        Action::ProductionSpan(span) => {
            ui.production_span = *span;
            ui.production_read = None;
        }
        // UI-GAME-8.5f: a click on an enabled portrait toggles its curve.
        Action::StatisticsPlayer(player) => {
            toggle(&mut ui.statistics_hidden, usize::from(*player));
        }
        Action::ProductionMark(counter) => {
            toggle(&mut ui.production_marks, usize::from(*counter));
            ui.production_read = None;
        }
        Action::ProductionUnmarkAll => {
            ui.production_marks = Default::default();
            ui.production_read = None;
        }
        Action::CloseGlobal => {
            ui.global = None;
            ui.global_over_end = false;
        }
        // UI-GAME-8.5a: the statistics page opens on the series kept.
        Action::OpenGlobal(Global::Statistics(_)) => {
            ui.global = Some(Global::Statistics(ui.statistics_series));
            ui.global_over_end = mission.end.is_some();
        }
        Action::OpenGlobal(g) => {
            ui.global = Some(*g);
            ui.global_over_end = mission.end.is_some();
        }
        Action::BuildTab(t) => {
            if let Some(Context::Build { tab, .. }) = ui.context.as_mut() {
                *tab = *t;
            }
        }
        Action::BuildingTab(t) => {
            if let Some(Context::Building { tab, .. }) = ui.context.as_mut() {
                *tab = *t;
            }
        }
        Action::StartRoad(flag) => start_route(*flag, false, viewer, ui),
        Action::StartWaterway(flag) => start_route(*flag, true, viewer, ui),
        Action::Slider(kind, v) => apply_slider(*kind, *v, viewer, ui, menu),
        Action::AttackPreset(i) => {
            // UI-GAME-5.2, MIL-ATK-1.4: the four count buttons set the
            // slider's value to 0.25, 0.5, 0.75, 1.
            if let Some(Context::Attack { share, .. }) = ui.context.as_mut() {
                *share = game::ATTACK_PRESETS[(*i).min(3)];
            }
        }
        Action::AttackStrong(s) => {
            if let Some(Context::Attack { strong, .. }) = ui.context.as_mut() {
                *strong = *s;
            }
        }
        Action::AttackGo => attack_go(viewer, ui),
        Action::MessagesScroll(d) => {
            ui.message_scroll = (ui.message_scroll as i64 + i64::from(*d)).max(0) as usize;
        }
        Action::Focus(field) => viewer.focus_request = Some(*field),
        // UI-GAME-8.1a (c): the camera moves to the ship, which is selected
        // and its window opens.
        Action::JumpToShip(i) => {
            if let Some(ship) = viewer.world.as_ref().and_then(|w| w.ships().get(*i)) {
                viewer.jump_request = Some(ship.position());
                ui.context = Some(Context::Ship(*i));
            }
        }
        Action::MessageFilter(k) => toggle(&mut ui.message_hidden, *k),
        // UI-GAME-11.4: a row's field: the camera jumps there (zoom kept).
        // A message without a field (the autosave's) moves no camera.
        Action::MessageRow(key) => {
            if let Some(field) = message_icon_clicked(&mut ui.read_messages, *key) {
                viewer.jump_request = Some(field);
            }
        }
        // UI-GAME-11.4: a left click on the text does nothing.
        Action::MessageText(_) => {}
        Action::DeleteMessage(key) => {
            ui.deleted_messages.insert(*key);
        }
        Action::DepotAll { at, settlers } => depot_all(*at, *settlers, viewer, ui),
        Action::Menu(m) => crate::menus::menu::apply(m, menu, viewer, ui, mission, exit),
        // Turned into `Hud` before this (`apply_actions`).
        Action::None | Action::StatsList(_) | Action::HudKey(_) => {}
    }
}

/// A fleet arrow selects the ship, its window opens and the camera jumps to
/// it (UI-GAME-4.5 d, CAM-5.3a 3, GFX-VIEW-3.6 d).
fn ship_arrow(i: usize, viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    // UI-GAME-4.5 c: the window refreshes: the default name returns.
    ui.ship_names.clear();
    ui.context = Some(Context::Ship(i));
    if let Some(ship) = viewer.world.as_ref().and_then(|w| w.ships().get(i)) {
        viewer.jump_request = Some(ship.position());
    }
}

/// Turns the flag `i` of a row of checkboxes on or off; none past its end.
fn toggle(flags: &mut [bool], i: usize) {
    if let Some(flag) = flags.get_mut(i) {
        *flag = !*flag;
    }
}

/// A game command from a button: sent to the game; one that places or
/// removes a thing, attacks or orders a specialist closes its dialog.
fn apply_command(c: &s2_sim::Command, viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    submit(viewer, c.clone());
    // A placed or removed thing ends its context dialog, and so
    // does a specialist's order (whether the original's flag menu
    // closes then is not in the spec, Q-199 b).
    if matches!(
        c,
        s2_sim::Command::PlaceFlag { .. }
            | s2_sim::Command::PlaceBuilding { .. }
            | s2_sim::Command::RemoveFlag { .. }
            | s2_sim::Command::RemoveRoad { .. }
            | s2_sim::Command::RemoveBuilding { .. }
            | s2_sim::Command::Attack { .. }
            | s2_sim::Command::OrderGeologist { .. }
            | s2_sim::Command::OrderScout { .. }
    ) {
        ui.context = None;
    }
}

/// The first flag of a road or waterway chosen (UI-GAME-3.4 step 1,
/// `start-road`).
fn start_route(
    flag: s2_sim::grid::Point,
    waterway: bool,
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
) {
    let player = crate::game::PLAYER;
    submit(
        viewer,
        s2_sim::Command::StartRoute {
            player,
            at: flag,
            waterway,
        },
    );
    ui.road_from = Some(flag);
    ui.road_since = viewer.world.as_ref().map(|w| w.tick());
    ui.waterway = waterway;
    ui.context = None;
    viewer.road_start = Some(flag);
}

/// The attack dialog's go button: the soldiers its share and choice of
/// strong ones give are sent, and the dialog closes.
fn attack_go(viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    let player = crate::game::PLAYER;
    if let (
        Some(Context::Attack {
            target,
            share,
            strong,
            ..
        }),
        Some(world),
    ) = (ui.context.clone(), viewer.world.as_ref())
    {
        let count = game::attack_count(world.attack_available(player, target), share);
        submit(
            viewer,
            s2_sim::Command::Attack {
                player,
                target,
                count,
                strong_first: strong,
            },
        );
        ui.context = None;
    }
}

/// A warehouse's button for all its goods or settlers: the next of its three
/// modes.
fn depot_all(
    at: s2_sim::grid::Point,
    settlers: bool,
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
) {
    let player = crate::game::PLAYER;
    let mode = &mut ui.depot_modes[usize::from(settlers)];
    *mode = (*mode + 1) % 3;
    submit(
        viewer,
        s2_sim::Command::WarehouseAll {
            player,
            at,
            mode: *mode,
            settlers,
        },
    );
}

/// A button of the in-game bar, or its key (UI-GAME-2.2, 12.1).
fn apply_hud(
    button: HudButton,
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
    menu: &mut crate::menus::menu::MenuState,
    mission: &crate::menus::campaign::MissionUi,
) {
    match button {
        HudButton::MissionTarget => ui.briefing = !ui.briefing,
        // UI-GAME-2.2, 2.7: the speed button (`set-game-speed`) cycles
        // 1 -> 2 -> 3 -> 1.
        HudButton::Speed => viewer.speed = crate::game::next_speed(viewer.speed),
        HudButton::ConstructionView => viewer.overlay = !viewer.overlay,
        // UI-GAME-2.2, 8.5, 12.1: the statistics button (and C) toggles
        // window 25, the player statistics page.
        HudButton::Statistics => {
            ui.global = match ui.global {
                Some(Global::Statistics(_)) => None,
                _ => Some(Global::Statistics(ui.statistics_series)),
            }
        }
        // UI-GAME-12.1: I toggles the inventory; opening it closes the
        // other dialogs.
        HudButton::Inventory => {
            if matches!(ui.global, Some(Global::Inventory(_))) {
                ui.global = None;
            } else {
                ui.global = Some(Global::Inventory(false));
                ui.context = None;
                ui.minimap = false;
                ui.messages = false;
            }
        }
        // UI-GAME-12.1: B toggles the buildings overview (7.1).
        HudButton::Buildings => {
            ui.global = match ui.global {
                Some(Global::Buildings) => None,
                _ => Some(Global::Buildings),
            };
        }
        // UI-GAME-2.5 (seen): during a tutorial lesson M and the bar's
        // minimap button do nothing; after its end (Play) they toggle the
        // minimap.
        HudButton::Minimap if minimap_toggles(mission) => ui.minimap = !ui.minimap,
        HudButton::Minimap => {}
        HudButton::Configuration => {
            ui.global = match ui.global {
                Some(_) => None,
                None => Some(Global::Tools),
            }
        }
        HudButton::Messages => ui.messages = !ui.messages,
        HudButton::GameMenu => menu.open_game_menu(),
        HudButton::Borders => {
            viewer.borders = !viewer.borders;
            viewer.world_changed = true;
        }
        HudButton::Chat => {}
    }
}

/// A slider moved to `v`: a command for the game's settings, or a value the
/// interface or the menu keeps.
fn apply_slider(
    kind: SliderKind,
    v: f32,
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
    menu: &mut crate::menus::menu::MenuState,
) {
    let player = crate::game::PLAYER;
    let thousandths = slider_thousandths(v);
    let command = match kind {
        SliderKind::Tool(slot) => Some(s2_sim::Command::ToolWeight {
            player,
            slot,
            per_mille: thousandths,
        }),
        SliderKind::Distribution { table, entry } => Some(s2_sim::Command::DistributionWeight {
            player,
            table,
            entry,
            thousandths,
        }),
        SliderKind::Allocation(class) => Some(s2_sim::Command::MilitaryAllocation {
            player,
            class,
            thousandths,
        }),
        SliderKind::AttackStrength => Some(s2_sim::Command::MilitaryAttackStrength {
            player,
            thousandths,
        }),
        SliderKind::Defenders => Some(s2_sim::Command::MilitaryDefenders {
            player,
            thousandths,
        }),
        SliderKind::Volume(kind) => {
            menu.set_volume(kind, v);
            None
        }
        SliderKind::Scene(field) => {
            menu.set_scene_slider(field, v);
            None
        }
        SliderKind::ScrollSpeed => {
            menu.set_scroll_speed(v);
            None
        }
        SliderKind::AttackShare => {
            if let Some(Context::Attack { share, .. }) = ui.context.as_mut() {
                *share = v;
            }
            None
        }
        // UI-GAME-4.4: the reserve of a rank, 0 to 15, in the
        // headquarters whose window is open.
        SliderKind::Castle(rank) => match ui.context {
            Some(Context::Building { at, .. }) => Some(s2_sim::Command::SetCastleSoldiers {
                player,
                at,
                rank,
                amount: (v.clamp(0.0, 1.0) * CASTLE_MOST as f32).round() as u32,
            }),
            _ => None,
        },
    };
    if let Some(c) = command {
        submit(viewer, c);
    }
}

/// UI-GAME-2.5 (seen): whether M and the bar's minimap button toggle the
/// minimap: not while a tutorial lesson runs.
fn minimap_toggles(mission: &crate::menus::campaign::MissionUi) -> bool {
    mission.tutorial.is_none()
}

/// What Escape does in the game's screen (without a text input).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EscapeDoes {
    CloseMenu,
    CloseBook,
    OpenGameMenu,
    CloseDialog,
    Nothing,
}

/// UI-MENU-3.1: Escape closes an open menu screen, and opens the game menu
/// when nothing else is open; with a dialog open it closes the dialog
/// (UI-GAME-3). CAM-3.1b: with the briefing book open it closes the book, as
/// the book's CONTINUE does (the mission panel stays). The loading picture
/// stays until the game's view is ready (UI-MENU-0.2).
fn escape_does(
    screen: &crate::menus::menu::Screen,
    book_open: bool,
    dialog_open: bool,
) -> EscapeDoes {
    if *screen == crate::menus::menu::Screen::Loading {
        EscapeDoes::Nothing
    } else if *screen != crate::menus::menu::Screen::None {
        EscapeDoes::CloseMenu
    } else if book_open {
        EscapeDoes::CloseBook
    } else if dialog_open {
        EscapeDoes::CloseDialog
    } else {
        EscapeDoes::OpenGameMenu
    }
}

/// UI-GAME-3: a click on the map opens the context dialog of what was
/// clicked; in road building (3.4) a click on an own flag or a field that
/// takes a flag ends the road there. The right mouse button cancels.
#[expect(clippy::too_many_arguments)]
pub fn map_click(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut events: ResMut<UiEvents>,
    hover: Res<crate::input::Hover>,
    mut viewer: ResMut<crate::game::Viewer>,
    mut ui: ResMut<GameUi>,
    window: Single<&Window>,
    mut view: ResMut<crate::render::view3d::View3d>,
    mut menu: ResMut<crate::menus::menu::MenuState>,
    mut mission: ResMut<crate::menus::campaign::MissionUi>,
    ship: Res<crate::render::view3d::ShipHover>,
    claims: Res<crate::extend::InterfaceClaims>,
) {
    if viewer.debug || viewer.world.is_none() {
        return;
    }
    if let Some(field) = viewer.focus_request.take() {
        view.focus_field(field);
    }
    if let Some(field) = viewer.jump_request.take() {
        view.jump_to_field(field);
    }
    // CAM-5.3b: a tutorial step's start moves the camera to its field.
    if let Some(field) = mission.tutorial.as_mut().and_then(|t| t.camera_move.take()) {
        view.move_to_field(field);
    }
    follow_route(&mut viewer, &mut ui);
    // UI-MENU-3.1: Escape opens the game menu when nothing else is open,
    // and closes it; it does not cancel road building (UI-GAME-3.4). With
    // a text input it ends the input (`type_text`).
    if keys.just_pressed(KeyCode::Escape) && ui.input.is_none() {
        match escape_does(&menu.screen, mission.book.is_some(), ui.context.is_some()) {
            EscapeDoes::CloseMenu => {
                menu.screen = crate::menus::menu::Screen::None;
                return;
            }
            EscapeDoes::CloseBook => {
                if let Some(screen) = mission.close_book() {
                    viewer.paused = true;
                    menu.in_game = false;
                    menu.screen = screen;
                }
                return;
            }
            EscapeDoes::OpenGameMenu => {
                menu.open_game_menu();
                return;
            }
            EscapeDoes::CloseDialog | EscapeDoes::Nothing => {}
        }
    }
    if menu.screen != crate::menus::menu::Screen::None {
        return;
    }
    // The book dialog and the end screen are modal.
    if mission.book.is_some() || mission.end.is_some() {
        return;
    }
    // The minimap moves the camera.
    if let Some(p) = render::minimap_press(&events, window.cursor_position()) {
        if let Some(world) = &viewer.world {
            let t = world.terrain();
            let field = (
                (p.x * t.width as f32).clamp(0.0, t.width as f32 - 1.0) as u32,
                (p.y * t.height as f32).clamp(0.0, t.height as f32 - 1.0) as u32,
            );
            view.focus_field(field);
        }
    }
    let cursor = window.cursor_position();
    // A project's panel takes the right button as well as the left.
    let claimed = cursor.is_some_and(|c| claims.contains(c));
    if claimed && !keys.just_pressed(KeyCode::Escape) {
        return;
    }
    // UI-GAME-3.4 step 5: the right button cancels road building.
    if buttons.just_released(MouseButton::Right) && ui.road_from.is_some() {
        cancel_route(&mut viewer, &mut ui, &mut events);
    } else if buttons.just_released(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
        ui.context = None;
    }
    // Over a dialog the press is the dialog's.
    if map_takes_press(&buttons) && !events.over_ui {
        debug!("map press at {cursor:?}");
        map_press(
            &mut events,
            (&hover, ship.0),
            &mut viewer,
            &mut ui,
            &mut mission,
            cursor,
        );
    }
}

/// UI-GAME-1.10c: the map takes the left button's press as the frame reads
/// it: pressed since the last frame and still down. A press released again
/// within the same frame has cleared its own mark and is not seen (UI-GAME T45).
fn map_takes_press(buttons: &ButtonInput<MouseButton>) -> bool {
    buttons.just_pressed(MouseButton::Left) && buttons.pressed(MouseButton::Left)
}

/// A left press on the map at the screen point `at` opens the dialog of what is
/// under it (the field, and the ship whose model is there), or in road building
/// (3.4) takes the route there (UI-GAME-3, 1.10c, 9.4).
fn map_press(
    events: &mut UiEvents,
    (hover, ship): (&crate::input::Hover, Option<usize>),
    viewer: &mut crate::game::Viewer,
    ui: &mut GameUi,
    mission: &mut crate::menus::campaign::MissionUi,
    at: Option<Vec2>,
) {
    let Some(end) = at else { return };
    // UI-GAME-8.5g: a click anywhere else closes an open drop-down list.
    ui.stats_list = None;
    let Some(field) = hover.0.map(|f| (f.x, f.y)) else {
        return;
    };
    // CAM-5.3a 1: the tutorial's ship step finds the ship by its field.
    let by_field = mission
        .tutorial
        .as_ref()
        .is_some_and(|t| crate::menus::campaign::ship_by_field(t.step));
    // CAM-5.3: in a tutorial only the marked field takes a click.
    let step_before = mission.tutorial.as_ref().map(|t| t.step);
    if let Some(t) = mission.tutorial.as_mut() {
        if t.field_click(field) == crate::menus::campaign::FieldClick::Refuse {
            return;
        }
    }
    let world = viewer.world.as_ref().expect("checked");
    let player = crate::game::PLAYER;
    if let Some(from) = ui.road_from {
        // UI-GAME-3.4: a click on the start flag cancels (5), on the
        // route's end opens the deploy-flag menu (4), elsewhere extends the
        // route there or cuts it back (2, 3).
        let route = world.route(player);
        let first = route.map_or(from, |r| r.fields[0]);
        let route_end = route.filter(|r| r.fields.len() > 1).map(|r| r.end());
        if field == first {
            cancel_route(viewer, ui, events);
        } else if Some(field) == route_end {
            ui.context = Some(Context::DeployFlag(field));
            ui.context_click = Some(end.to_array());
        } else {
            events.sounds.push("uiClick0");
            submit(viewer, s2_sim::Command::ExtendRoute { player, to: field });
        }
        return;
    }
    // CAM-5.3c: step 0x31's click opens the place-flag menu.
    if step_before.is_some_and(crate::menus::campaign::opens_place_flag_menu) {
        ui.context = Some(Context::DeployFlag(field));
        ui.context_click = Some(end.to_array());
        return;
    }
    ui.context = if by_field {
        game::context_for(world, player, field)
    } else {
        game::context_for_click(world, player, field, ship)
    };
    ui.context_click = Some(end.to_array());
}

/// UI-GAME-3.4 step 5: road building is cancelled: `uiCancel`,
/// `cancel-road`, the mode ends.
fn cancel_route(viewer: &mut crate::game::Viewer, ui: &mut GameUi, events: &mut UiEvents) {
    events.sounds.push("uiCancel");
    submit(
        viewer,
        s2_sim::Command::CancelRoute {
            player: crate::game::PLAYER,
        },
    );
    end_road_mode(viewer, ui);
}

fn end_road_mode(viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    ui.road_from = None;
    ui.road_since = None;
    viewer.road_start = None;
    if matches!(ui.context, Some(Context::DeployFlag(_))) {
        ui.context = None;
    }
}

/// MIL-ATK-7.3: a slider's value in 0..1 (lower is 0, higher 1) as the
/// thousandths its command carries; the sliders that send commands have no
/// step count, so nothing coarser than the thousandth is snapped.
pub(crate) fn slider_thousandths(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 1000.0).round() as u32
}

/// UI-GAME-3.4: road building follows the player's route: its end is
/// where the cursor's route search starts (GFX-VIEW-6.2); the mode ends
/// when the route is gone (built, cancelled or dropped by the logic, 8.3),
/// or when it never came (the start was refused).
fn follow_route(viewer: &mut crate::game::Viewer, ui: &mut GameUi) {
    if ui.road_from.is_none() {
        return;
    }
    let Some(world) = viewer.world.as_ref() else {
        return;
    };
    let tick = world.tick();
    match world.route(crate::game::PLAYER) {
        Some(route) => {
            ui.road_since = None;
            viewer.road_start = Some(route.end());
        }
        // The start is applied at the next tick boundary.
        None if ui.road_since.is_some_and(|t| tick <= t + 1) => {}
        None => end_road_mode(viewer, ui),
    }
}

/// The shown map's preview (UI-MENU-2.1): the `.bmp` beside the map file;
/// none while Select Map has no readable map under the pointer.
pub fn update_preview(
    menu: Res<crate::menus::menu::MenuState>,
    mut assets: ResMut<UiAssets>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(summary) = crate::menus::menu::shown_map(&menu) else {
        if assets.preview.is_some() {
            assets.preview = None;
        }
        return;
    };
    if assets
        .preview
        .as_ref()
        .is_some_and(|(p, _)| *p == summary.path)
    {
        return;
    }
    let bmp = summary.path.with_extension("bmp");
    let Some(img) = std::fs::read(&bmp)
        .ok()
        .and_then(|d| s2_assets::bmp::read(&d))
    else {
        assets.preview = None;
        return;
    };
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: img.width,
            height: img.height,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        img.rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    assets.preview = Some((summary.path.clone(), images.add(image)));
}

/// The minimap picture (UI-GAME-2.5, 8.4): under the `regions` layer
/// (each owned field in its owner's colour, alpha 0x99 on border fields and
/// 0x55 inside) and the `cities` layer (buildings as 2 x 2 blocks, 0xAAAAAA,
/// military 0xFF8888) lies the terrain's colour (what the game draws beneath is
/// not said); unexplored land is black.
pub fn update_minimap(
    viewer: Res<crate::game::Viewer>,
    ui: Res<GameUi>,
    mut assets: ResMut<UiAssets>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Option<(u64, u64)>>,
) {
    if !ui.minimap {
        return;
    }
    let Some(world) = &viewer.world else { return };
    let key = (viewer.loads, world.tick() / 50);
    if *last == Some(key) && assets.minimap.is_some() {
        return;
    }
    *last = Some(key);
    let t = world.terrain();
    let (w, h) = (t.width, t.height);
    let map = viewer.map.as_ref();
    let mut colours: Vec<[f32; 3]> = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let field = (x, y);
            let pattern = map.map(|m| m.patterns[(y * w + x) as usize]);
            let mut c = pattern
                .and_then(|p| viewer.terrain_colors.get(&p).copied())
                .unwrap_or([0.3, 0.5, 0.2]);
            if let Some(owner) = world.field_owner(field) {
                let p = crate::render::models3d::player_colour(owner);
                let a = if t.has(field, s2_sim::map::state::BORDER) {
                    0x99 as f32 / 255.0
                } else {
                    0x55 as f32 / 255.0
                };
                c = [0, 1, 2].map(|k| c[k] + (p[k] - c[k]) * a);
            }
            colours.push(c);
        }
    }
    for b in world.buildings() {
        let c = if world.military_at(b.at).is_some() {
            [1.0, 0x88 as f32 / 255.0, 0x88 as f32 / 255.0]
        } else {
            [0xAA as f32 / 255.0; 3]
        };
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (x, y) = (b.at.0 + dx, b.at.1 + dy);
            if x < w && y < h {
                colours[(y * w + x) as usize] = c;
            }
        }
    }
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut c = colours[(y * w + x) as usize];
            if viewer.fogged(world, (x, y)) {
                c = [0.0; 3];
            }
            let [r, g, b] = c.map(|v| (v.clamp(0.0, 1.0) * 255.0) as u8);
            rgba.extend([r, g, b, 255]);
        }
    }
    let image = Image::new(
        bevy::render::render_resource::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        bevy::render::render_resource::TextureDimension::D2,
        rgba,
        bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    match &assets.minimap {
        Some(handle) => {
            if let Some(mut img) = images.get_mut(handle) {
                *img = image;
            }
        }
        None => assets.minimap = Some(images.add(image)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::input::keyboard::{Key, KeyboardInput};

    /// The test set of our own: its texts and fonts are read through its
    /// root; a folder without them gives the keys as written and the pixel
    /// font for every font (`standin`).
    // spec: UI-GAME-1.3 (a key without an entry is shown unchanged); stand-ins: docs/extending.md "A set of the project's own"
    #[test]
    fn the_test_sets_texts_and_fonts_and_their_stand_ins() {
        let set = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/content-test");
        let (texts, fonts) = read_language(&set);
        assert_eq!(texts.get("!SINGLE PLAYER"), "SINGLE PLAYER");
        assert_eq!(fonts.len(), FONTS.len());
        let own = stand_in_font();
        for f in FONTS {
            let font = fonts[&f].as_ref().expect("a font");
            assert_eq!(font.font.glyphs, own.font.glyphs, "{f:?}");
            assert_eq!((font.width, font.height), (own.width, own.height));
        }
        let empty = std::env::temp_dir().join(format!("s2-empty-set-{}", std::process::id()));
        std::fs::create_dir_all(&empty).unwrap();
        let (texts, fonts) = read_language(&empty);
        assert_eq!(texts.get("!SINGLE PLAYER"), "!SINGLE PLAYER");
        assert!(fonts.values().all(Option::is_some));
        use crate::standin::{noted, Kind};
        for file in TEXT_FILES {
            assert!(noted(
                Kind::Text,
                &format!("data/language/{LANGUAGE}/{file}")
            ));
        }
        for f in FONTS {
            let fnt = format!("data/language/{LANGUAGE}/fonts/{}.fnt", f.file());
            assert!(noted(Kind::Font, &fnt), "{fnt}");
        }
        std::fs::remove_dir_all(&empty).unwrap();
    }
    use bevy::input::ButtonState;
    use widgets::{Edit, Input};

    /// UI-MENU-5.3: a printable key or SPACE is inserted at the caret,
    /// BACKSPACE removes the character left of it and DELETE the one right
    /// of it (only when there is one), LEFT / RIGHT / HOME / END move it,
    /// RETURN and ESC end the input; a key refused at the input's limit
    /// does nothing.
    // spec: UI-MENU-5.3, SND-4.1
    #[test]
    fn text_input_keys() {
        let mut text = String::new();
        let mut caret = 0;
        let key = |text: &mut String, caret: &mut usize, k: Key| {
            widgets::edit(text, caret, &k, None, false)
        };
        assert_eq!(
            key(&mut text, &mut caret, Key::Character("S".into())),
            Edit::Typed
        );
        assert_eq!(key(&mut text, &mut caret, Key::Space), Edit::Typed);
        assert_eq!(
            key(&mut text, &mut caret, Key::Character("y".into())),
            Edit::Typed
        );
        assert_eq!((text.as_str(), caret), ("S y", 3));
        assert_eq!(key(&mut text, &mut caret, Key::ArrowLeft), Edit::Moved);
        assert_eq!(key(&mut text, &mut caret, Key::ArrowLeft), Edit::Moved);
        assert_eq!(
            key(&mut text, &mut caret, Key::Character("k".into())),
            Edit::Typed
        );
        assert_eq!((text.as_str(), caret), ("Sk y", 2));
        assert_eq!(key(&mut text, &mut caret, Key::Delete), Edit::Deleted);
        assert_eq!((text.as_str(), caret), ("Sky", 2));
        assert_eq!(key(&mut text, &mut caret, Key::Backspace), Edit::Deleted);
        assert_eq!((text.as_str(), caret), ("Sy", 1));
        assert_eq!(key(&mut text, &mut caret, Key::Home), Edit::Moved);
        assert_eq!(key(&mut text, &mut caret, Key::Backspace), Edit::Ignored);
        assert_eq!(key(&mut text, &mut caret, Key::End), Edit::Moved);
        assert_eq!(key(&mut text, &mut caret, Key::Delete), Edit::Ignored);
        assert_eq!(key(&mut text, &mut caret, Key::ArrowRight), Edit::Moved);
        assert_eq!(caret, 2);
        assert_eq!(key(&mut text, &mut caret, Key::Enter), Edit::Done);
        assert_eq!(key(&mut text, &mut caret, Key::Escape), Edit::Cancel);
        assert_eq!(key(&mut text, &mut caret, Key::F1), Edit::Ignored);
        // The call sign input's limit of 15.
        let mut full = "x".repeat(15);
        let mut end = 15;
        assert_eq!(
            widgets::edit(
                &mut full,
                &mut end,
                &Key::Character("z".into()),
                Some(15),
                false
            ),
            Edit::Ignored
        );
        assert_eq!(full.len(), 15);
    }

    /// UI-MENU T21: `a<b` reads `ab` (the `<` refused, no `uiKey0`); `Grüße`
    /// and the euro key hold the Windows-1252 bytes 47 72 FC DF 65 80; a
    /// character the code page lacks is `?`; the restricted mode (the save
    /// name) compares the bytes, so the euro is refused there and ü and ß are
    /// not.
    // spec: UI-MENU-5.3a, UI-MENU-5.3
    #[test]
    fn a_typed_key_is_its_code_page_byte_and_lt_is_refused() {
        let typed = |keys: &str, restricted: bool| {
            let mut text = String::new();
            let mut caret = 0;
            let edits: Vec<Edit> = keys
                .chars()
                .map(|c| {
                    widgets::edit(
                        &mut text,
                        &mut caret,
                        &Key::Character(c.to_string().into()),
                        None,
                        restricted,
                    )
                })
                .collect();
            (text, edits)
        };
        let (name, edits) = typed("a<b", true);
        assert_eq!(name, "ab");
        assert_eq!(edits[1], Edit::Ignored, "no uiKey0 for <");
        let (call, _) = typed("a<b", false);
        assert_eq!(call, "ab", "refused in every input");
        let (call, _) = typed("Grüße€", false);
        let bytes: Vec<u8> = call
            .chars()
            .map(|c| s2_assets::lang::cp1252_byte(c).expect("a code page byte"))
            .collect();
        assert_eq!(bytes, [0x47, 0x72, 0xFC, 0xDF, 0x65, 0x80]);
        let (save, _) = typed("Grüße€", true);
        assert_eq!(save, "Grüße", "the euro is not in the restricted set");
        assert_eq!(typed("a\u{3a9}", false).0, "a?", "Windows' replacement");
        assert_eq!(typed("\u{93}x\u{201c}", false).0, "x\u{201c}");
    }

    /// UI-MENU-5.3: a click puts the caret before the character that ends
    /// the first prefix wider than the click's x minus 3 px.
    // spec: UI-MENU-5.3
    #[test]
    fn caret_by_click() {
        let font = s2_assets::bmfont::Font::parse(
            "common lineHeight=16 base=13\nchar id=65 x=0 y=0 width=8 height=16 xoffset=0 yoffset=0 xadvance=10 page=0\n",
        );
        assert_eq!(widgets::caret_at(&font, "AAA", 0.0), 0);
        assert_eq!(widgets::caret_at(&font, "AAA", 12.9), 0);
        assert_eq!(widgets::caret_at(&font, "AAA", 13.0), 1);
        assert_eq!(widgets::caret_at(&font, "AAA", 33.0), 3);
    }

    fn press(app: &mut App, key: Key) {
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: key,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
    }

    /// UI-GAME-12.1, CAM-3.7: the chat line takes the keys; RETURN compares the
    /// line with the cheat words and applies a match; the line closes. Another
    /// line is no cheat; the RETURN that opened the line is not typed into it.
    // spec: UI-GAME-12.1, CAM-3.7
    #[test]
    fn the_chat_line_takes_the_cheats() {
        use crate::ui::game::cheat_of;
        assert_eq!(
            cheat_of("INeedSomeHelp"),
            Some(s2_sim::mission::Cheat::INeedSomeHelp)
        );
        assert_eq!(cheat_of("ineedsomehelp"), None);
        assert_eq!(cheat_of("TooFast"), None);
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .insert_resource(GameUi {
                input: Some(Input::Chat),
                chat: Some(String::new()),
                chat_opened: true,
                ..GameUi::default()
            })
            .init_resource::<crate::menus::menu::MenuState>()
            .init_resource::<UiEvents>()
            .add_systems(Update, type_text);
        // The opening RETURN's frame: nothing typed.
        press(&mut app, Key::Enter);
        assert_eq!(app.world().resource::<GameUi>().input, Some(Input::Chat));
        for c in "ShowMeTheWorld".chars() {
            press(&mut app, Key::Character(c.to_string().into()));
        }
        assert_eq!(
            app.world().resource::<GameUi>().chat.as_deref(),
            Some("ShowMeTheWorld")
        );
        press(&mut app, Key::Enter);
        let ui = app.world().resource::<GameUi>();
        assert_eq!((ui.input, ui.chat.as_ref()), (None, None));
        assert_eq!(
            app.world().resource::<UiEvents>().actions,
            [Action::Command(s2_sim::Command::Cheat {
                player: crate::game::PLAYER,
                cheat: s2_sim::mission::Cheat::ShowMeTheWorld
            })]
        );
    }

    /// SND-4.1: with the ship's name input open, each typed key adds to the
    /// name and plays `uiKey0`; RETURN gives the keys back without a sound;
    /// the ship is not named (UI-GAME-4.5 c: a typed name is never kept, the
    /// text stays in the input until the window refreshes); keys typed after
    /// that change nothing.
    // spec: SND-4.1, UI-MENU-5.3, UI-GAME-4.5
    #[test]
    fn typing_a_ship_name_plays_ui_key0() {
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .insert_resource(GameUi {
                context: Some(Context::Ship(2)),
                input: Some(Input::ShipName(2)),
                ..GameUi::default()
            })
            .init_resource::<crate::menus::menu::MenuState>()
            .init_resource::<UiEvents>()
            .add_systems(Update, type_text);
        press(&mut app, Key::Character("A".into()));
        press(&mut app, Key::Character("b".into()));
        assert_eq!(app.world().resource::<UiEvents>().sounds, ["uiKey0"; 2]);
        press(&mut app, Key::Enter);
        press(&mut app, Key::Character("c".into()));
        let ui = app.world().resource::<GameUi>();
        assert_eq!(ui.ship_names.get(&2).map(String::as_str), Some("Ab"));
        assert_eq!(ui.input, None);
        let events = app.world().resource::<UiEvents>();
        assert_eq!(events.sounds.len(), 2);
        assert!(events.actions.is_empty(), "no name is sent");
    }

    /// UI-GAME-1.10c (UI-GAME T45): the map sees a left press that is still
    /// down when the frame reads it; a press released within the same frame is
    /// not seen, a press released and pressed again is.
    // spec: UI-GAME-1.10c (UI-GAME T45)
    #[test]
    fn the_map_sees_a_press_once_a_frame() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        buttons.press(MouseButton::Left);
        assert!(map_takes_press(&buttons));
        buttons.clear();
        // Held into the next frame: no new press.
        assert!(!map_takes_press(&buttons));
        buttons.release(MouseButton::Left);
        buttons.clear();
        // Pressed and released between two frames.
        buttons.press(MouseButton::Left);
        buttons.release(MouseButton::Left);
        assert!(!map_takes_press(&buttons));
        // Released and pressed again.
        buttons.press(MouseButton::Left);
        assert!(map_takes_press(&buttons));
    }

    /// UI-GAME-1.10b: the road menu and the build menu warp onto their field on
    /// every exit that closes them (the build menu's flag and types close it),
    /// not when a tab changes; the deploy-flag menu on every exit; a building
    /// window when it closes; the flag menu on every exit too, whatever the
    /// smart cursor option (UI-GAME-3.1, Q-207 h).
    // spec: UI-GAME-1.10a, UI-GAME-1.10b, UI-GAME-3.1
    #[test]
    fn the_map_menus_and_building_windows_warp_when_they_close() {
        let (field, other) = ((12, 20), (30, 31));
        let road = Context::Road(field);
        let deploy = Context::DeployFlag(field);
        let window = |tab| Context::Building { at: field, tab };
        let build = Context::Build {
            field: other,
            tab: 0,
        };
        let build_tab = Context::Build {
            field: other,
            tab: 2,
        };
        assert_eq!(closed_on_field(Some(&build), None), Some(other));
        assert_eq!(closed_on_field(Some(&build), Some(&build_tab)), None);
        assert_eq!(closed_on_field(Some(&build), Some(&road)), None);
        assert_eq!(closed_on_field(Some(&road), None), Some(field));
        assert_eq!(closed_on_field(Some(&road), Some(&build)), None);
        assert_eq!(closed_on_field(Some(&road), Some(&road)), None);
        assert_eq!(closed_on_field(Some(&deploy), None), Some(field));
        assert_eq!(closed_on_field(Some(&deploy), Some(&build)), Some(field));
        assert_eq!(closed_on_field(Some(&deploy), Some(&deploy)), None);
        assert_eq!(closed_on_field(Some(&window(0)), None), Some(field));
        assert_eq!(closed_on_field(Some(&window(0)), Some(&window(2))), None);
        assert_eq!(
            closed_on_field(Some(&Context::Flag(field)), None),
            Some(field)
        );
        assert_eq!(
            closed_on_field(Some(&Context::Flag(field)), Some(&road)),
            Some(field)
        );
        assert_eq!(
            closed_on_field(Some(&Context::Flag(field)), Some(&Context::Flag(field))),
            None
        );
        assert_eq!(closed_on_field(None, Some(&road)), None);
    }

    /// UI-GAME-2.5 (seen): M and the bar's minimap button do nothing during a
    /// tutorial lesson, and toggle the minimap in any other game (and after a
    /// lesson's end).
    // spec: UI-GAME-2.5
    #[test]
    fn the_minimap_does_not_open_during_a_lesson() {
        let lesson = crate::menus::campaign::MissionUi::new("tutorial01", 2, 0);
        assert!(lesson.tutorial.is_some());
        assert!(!minimap_toggles(&lesson));
        let mut ended = lesson;
        ended.tutorial = None;
        assert!(minimap_toggles(&ended));
        let free = crate::menus::campaign::MissionUi::new("MP_2P_Storm_Coast", 0, 0);
        assert!(minimap_toggles(&free));
    }

    /// CAM-3.1b: Escape closes the briefing book (not the game menu over it);
    /// with the book closed it opens the game menu, with a dialog open it
    /// closes the dialog, with a menu screen open it closes that. UI-MENU-3.1.
    // spec: CAM-3.1b, UI-MENU-3.1
    #[test]
    fn escape_closes_the_briefing_book() {
        use crate::menus::menu::Screen;
        assert_eq!(
            escape_does(&Screen::None, true, false),
            EscapeDoes::CloseBook
        );
        assert_eq!(
            escape_does(&Screen::None, true, true),
            EscapeDoes::CloseBook
        );
        assert_eq!(
            escape_does(&Screen::None, false, false),
            EscapeDoes::OpenGameMenu
        );
        assert_eq!(
            escape_does(&Screen::None, false, true),
            EscapeDoes::CloseDialog
        );
        assert_eq!(
            escape_does(&Screen::Main, true, false),
            EscapeDoes::CloseMenu
        );
    }

    /// Escape does nothing while a game is read behind the loading picture:
    /// the picture stays until the game's view is ready.
    // spec: UI-MENU-0.2 (the loading line until loading is done), UI-MENU-3.1
    #[test]
    fn escape_leaves_the_loading_picture() {
        use crate::menus::menu::Screen;
        assert_eq!(
            escape_does(&Screen::Loading, false, false),
            EscapeDoes::Nothing
        );
        assert_eq!(
            escape_does(&Screen::Loading, true, true),
            EscapeDoes::Nothing
        );
    }

    /// UI-GAME-11.4: a left click on a message row's icon marks it read and
    /// asks the camera to jump to its field; a message without a field marks it
    /// read and moves nothing. The jump itself keeps the zoom (GFX-VIEW-3.3,
    /// the camera rig's tests).
    // spec: UI-GAME-11.4, GFX-VIEW-3.3
    #[test]
    fn a_message_icon_click_jumps_to_its_field() {
        let mut read = std::collections::HashSet::new();
        let key = (120, (31, 47), "Building constructed");
        assert_eq!(message_icon_clicked(&mut read, key), Some((31, 47)));
        assert!(read.contains(&key));
        let autosave = (130, game::NO_FIELD, "Autosave...");
        assert_eq!(message_icon_clicked(&mut read, autosave), None);
        assert!(read.contains(&autosave));
    }

    /// UI-GAME-12.2: the input gives the keys back when its dialog closes.
    #[test]
    fn closing_the_ship_window_ends_the_input() {
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .insert_resource(GameUi {
                context: None,
                input: Some(Input::ShipName(0)),
                ..GameUi::default()
            })
            .init_resource::<crate::menus::menu::MenuState>()
            .init_resource::<UiEvents>()
            .add_systems(Update, type_text);
        press(&mut app, Key::Character("A".into()));
        assert_eq!(app.world().resource::<GameUi>().input, None);
        assert!(app.world().resource::<UiEvents>().sounds.is_empty());
    }

    /// MIL-ATK-7.3: a slider value below 0 is 0 and above 1 is 1; the
    /// military sliders are continuous, so 0.3337 is kept to the thousandth
    /// (334) and not snapped to a step.
    // spec: MIL-ATK-7.3
    #[test]
    fn sliders_clamp_to_zero_and_one_and_do_not_snap() {
        assert_eq!(slider_thousandths(-0.5), 0);
        assert_eq!(slider_thousandths(1.7), 1000);
        assert_eq!(slider_thousandths(0.3337), 334);
        assert_eq!(slider_thousandths(0.999), 999);
        let mut world = s2_ai::fixture::world(&[0]);
        world.submit(s2_sim::Command::MilitaryAttackStrength {
            player: s2_sim::PlayerId(0),
            thousandths: slider_thousandths(0.3337),
        });
        world.step();
        assert_eq!(world.last_results()[0].outcome, Ok(()));
        let attack = world
            .military_settings(s2_sim::PlayerId(0))
            .attack_strength();
        assert!((attack - 0.334).abs() < 1e-6, "{attack}");
    }

    /// The minimap of a 40 x 40 map whose headquarters on (20, 20) claims
    /// a range of 3, as RGB bytes per field.
    fn minimap_of_a_headquarters() -> impl Fn((u32, u32)) -> [u8; 3] {
        use s2_sim::map::{state, Terrain};
        use s2_sim::{BuildingSize, BuildingType, PlayerId};
        let n = 40 * 40;
        let terrain = Terrain {
            width: 40,
            height: 40,
            heights: vec![0; n],
            height_floor: -100,
            states: vec![state::FOR_BUILDING; n],
            samples: Vec::new(),
        };
        let mut castle = BuildingType::new(9, BuildingSize::Large);
        castle.territory_range = 3;
        let rules = s2_sim::Rules {
            building_types: vec![castle],
            headquarters: Some(9),
            ..s2_sim::Rules::empty()
        };
        let setup = s2_sim::GameSetup {
            players: vec![(PlayerId(0), (20, 20))],
            local_player: PlayerId(0),
            ..Default::default()
        };
        let world = s2_sim::World::new_game(1, terrain, rules, &setup);
        assert!(world.terrain().has((23, 20), state::BORDER));
        assert!(!world.terrain().has((18, 20), state::BORDER));
        assert_eq!(world.field_owner((18, 20)), Some(PlayerId(0)));
        let mut app = App::new();
        let viewer = crate::game::Viewer {
            world: Some(world),
            ..Default::default()
        };
        let ui = GameUi {
            minimap: true,
            ..Default::default()
        };
        app.insert_resource(viewer)
            .insert_resource(ui)
            .init_resource::<UiAssets>()
            .init_resource::<Assets<Image>>()
            .add_systems(Update, update_minimap);
        app.update();
        let handle = app
            .world()
            .resource::<UiAssets>()
            .minimap
            .clone()
            .expect("drawn");
        let images = app.world().resource::<Assets<Image>>();
        let data = images
            .get(&handle)
            .and_then(|i| i.data.clone())
            .expect("pixels");
        move |(x, y)| {
            let at = ((y * 40 + x) * 4) as usize;
            [data[at], data[at + 1], data[at + 2]]
        }
    }

    /// UI-GAME-8.4: on the minimap every owned field takes its owner's colour
    /// over the ground at alpha 0x99 on a Border field and 0x55 inside, an
    /// unowned field shows the ground, and a building is a 2 x 2 block.
    // spec: UI-GAME-8.4, UI-GAME-2.5
    #[test]
    fn the_minimap_shows_land_in_the_owners_colour() {
        let pixel = minimap_of_a_headquarters();
        let ground = [0.3f32, 0.5, 0.2];
        let player = crate::render::models3d::player_colour(s2_sim::PlayerId(0));
        let blend = |a: u8| {
            let a = f32::from(a) / 255.0;
            [0, 1, 2].map(|k| ((ground[k] + (player[k] - ground[k]) * a) * 255.0) as u8)
        };
        assert_eq!(pixel((23, 20)), blend(0x99));
        assert_eq!(pixel((18, 20)), blend(0x55));
        assert_eq!(pixel((2, 2)), ground.map(|v| (v * 255.0) as u8));
        let block = pixel((20, 20));
        for at in [(21, 20), (20, 21), (21, 21)] {
            assert_eq!(pixel(at), block, "{at:?}");
        }
        assert_eq!(block[0], 0xFF);
    }

    /// UI-GAME-8.4: a military building's block is 0xFF8888.
    // spec: UI-GAME-8.4
    #[test]
    fn a_military_building_is_ff8888_on_the_minimap() {
        let pixel = minimap_of_a_headquarters();
        assert_eq!(pixel((20, 20)), [0xFF, 0x88, 0x88]);
    }
}
