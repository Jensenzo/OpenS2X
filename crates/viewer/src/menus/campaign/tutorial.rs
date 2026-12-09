//! The tutorial's step engine, its window and its pointer (CAM-5).

use super::{text, MissionUi};
use crate::game::Viewer;
use crate::menus::menu::dialog_button;
use crate::menus::menu::{MenuState, Screen};
use crate::render::models3d::ModelLibrary;
use crate::render::view3d::{MapCamera3d, View3d};
use crate::ui::render::UiFrame;
use crate::ui::widgets::{self, Align};
use crate::ui::widgets::{Action, Atlas, Font, HudButton, MenuAction, Panel, PanelId, Widget};
use bevy::prelude::*;
use s2_assets::lang::Texts;
use s2_sim::grid::Point;

/// The text key of every step by step index: T04 (0x00..0x0d), T03
/// (0x0e..0x1c), T01 (0x1d..0x34), T02 (0x35..0x50), each in `tutorial.txt`
/// order but T02, whose two Scholar steps come after its Flag steps (CAM-5.2).
pub const STEPS: [&str; 81] = [
    "T04_Introduction",
    "T04_BuildShip_SelectShipYard",
    "T04_BuildShip_ChangeProduction",
    "T04_BuildShip_CloseDialog",
    "T04_StartExpedition_SelectPort",
    "T04_StartExpedition_SelectPage",
    "T04_StartExpedition_SelectIcon",
    "T04_StartExpedition_CloseDialog",
    "T04_StartSailing_SelectShip",
    "T04_StartSailing_SelectArrow",
    "T04_BuildPort_SelectShip",
    "T04_BuildPort_SelectIcon",
    "T04_BuildPort_CloseDialog",
    "T04_EndTutorial",
    "T03_Introduction",
    "T03_Barracks_OpenSelectBuildingDialog",
    "T03_Barracks_SelectBuilding",
    "T03_Barracks_StartStreet",
    "T03_Barracks_SelectCreateStreet",
    "T03_Barracks_EndStreet",
    "T03_Catapult_OpenSelectBuildingDialog",
    "T03_Catapult_SelectPage",
    "T03_Catapult_SelectBuilding",
    "T03_Attack_OpenAttackDialog",
    "T03_Attack_StartAttack",
    "T03_Misc_OpenMilitaryDialog",
    "T03_Misc_SelectPage",
    "T03_Misc_CloseDialog",
    "T03_End",
    "T01_Introduction",
    "T01_ShowConstructionMap",
    "T01_WoodCutter_OpenSelectBuilding",
    "T01_WoodCutter_SelectBuilding",
    "T01_WoodCutter_StartStreet",
    "T01_WoodCutter_SelectCreateStreet",
    "T01_WoodCutter_EndStreet",
    "T01_SawMill_OpenSelectBuilding",
    "T01_SawMill_SelectPage",
    "T01_SawMill_SelectBuilding",
    "T01_Forester_OpenSelectBuilding",
    "T01_Forester_SelectBuilding",
    "T01_Forester_StartStreet",
    "T01_Forester_SelectCreateStreet",
    "T01_Forester_EndStreet",
    "T01_StoneMason_OpenSelectBuilding",
    "T01_StoneMason_SelectBuilding",
    "T01_StoneMason_StartStreet",
    "T01_StoneMason_SelectCreateStreet",
    "T01_StoneMason_EndStreet",
    "T01_StoneMason_OpenFlagDialog",
    "T01_StoneMason_SelectFlag",
    "T01_HideConstructionMap",
    "T01_End",
    "T02_Introduction",
    "T02_Flag_OpenSelectBuilding",
    "T02_Flag_SelectBuilding",
    "T02_Flag_StartStreet",
    "T02_Flag_SelectCreateStreet",
    "T02_Flag_EndStreet",
    "T02_Scholar_OpenFlagDialog",
    "T02_Scholar_CallScholar",
    "T02_Coal_OpenSelectBuildingDialog",
    "T02_Coal_SelectBuilding",
    "T02_Coal_StartStreet",
    "T02_Coal_SelectCreateStreet",
    "T02_Coal_EndStreet",
    "T02_Iron_OpenSelectBuildingDialog",
    "T02_Iron_SelectBuilding",
    "T02_Iron_StartStreet",
    "T02_Iron_SelectCreateStreet",
    "T02_Iron_EndStreet",
    "T02_Smeltery_OpenSelectBuilding",
    "T02_Smeltery_SelectPage",
    "T02_Smeltery_SelectBuilding",
    "T02_Smith_OpenSelectBuildingDialog",
    "T02_Smith_SelectPage",
    "T02_Smith_SelectBuilding",
    "T02_Smith_StartStreet",
    "T02_Smith_SelectCreateStreet",
    "T02_Smith_EndStreet",
    "T02_End",
];

/// Lesson n's first step (CAM-5.2).
pub fn lesson_start(lesson: u8) -> u8 {
    match lesson {
        1 => 0x1d,
        2 => 0x35,
        3 => 0x0e,
        _ => 0x00,
    }
}

/// CAM-5.3: a lesson's last step (the window offers Play and EXIT MAP).
pub fn is_last_step(step: u8) -> bool {
    matches!(step, 0x0d | 0x1c | 0x34 | 0x50)
}

/// The lesson of a tutorial map (`tutorial0N`).
pub fn lesson_of(map: &str) -> Option<u8> {
    let n: u8 = map
        .to_ascii_lowercase()
        .strip_prefix("tutorial")?
        .parse()
        .ok()?;
    (1..=4).contains(&n).then_some(n)
}

/// CAM-5.3: the field the pointer shows at a step, if it expects a map
/// click there. The table's (127, 35) of step 0x0a is never shown: that step
/// expects the ship window's right fleet arrow (CAM-5.3a 3).
pub fn pointer(step: u8) -> Option<Point> {
    Some(match step {
        0x01 => (104, 56),
        0x04 => (103, 60),
        0x08 => (101, 63),
        0x0f => (43, 31),
        0x11 => (44, 30),
        0x13 | 0x23 | 0x2b | 0x3a | 0x4f => (45, 37),
        0x14 => (44, 33),
        0x17 => (55, 29),
        0x1f => (42, 35),
        0x21 => (43, 34),
        0x24 => (43, 37),
        0x27 => (46, 35),
        0x29 => (47, 34),
        0x2c => (40, 42),
        0x2e => (40, 41),
        0x30 | 0x4a => (44, 36),
        0x31 => (42, 38),
        0x36 | 0x38 | 0x3b | 0x41 => (48, 41),
        0x3d => (46, 43),
        0x3f | 0x46 => (47, 42),
        0x42 => (46, 45),
        0x44 => (47, 44),
        0x47 => (47, 40),
        0x4d => (44, 35),
        _ => return None,
    })
}

/// CAM-5.3a 1: lesson 4's step 0x08 selects the ship standing on the marked
/// field by that field, not by its model (UI-GAME-9.4).
pub fn ship_by_field(step: u8) -> bool {
    step == 0x08
}

/// CAM-5.3a 3: lesson 4's step 0x0a expects the ship window's right fleet
/// arrow; a map click then does nothing and shows no message.
const SHIP_ARROW_STEP: u8 = 0x0a;

/// Lesson 1's `T01_StoneMason_SelectFlag`, the step of the place-flag menu
/// (CAM-5.3c, UI-GAME-3.6).
pub const PLACE_FLAG_STEP: u8 = 0x32;

/// The map click of step 0x31 (`T01_StoneMason_OpenFlagDialog`) opens the
/// place-flag menu (UI-GAME-3.6) at its field, whatever lies there (CAM-5.3c).
pub fn opens_place_flag_menu(step_before_click: u8) -> bool {
    step_before_click == PLACE_FLAG_STEP - 1
}

/// A step's text key.
pub fn step_key(step: u8) -> &'static str {
    STEPS.get(usize::from(step)).copied().unwrap_or("T01_End")
}

/// CAM-5.3c, CAM-5.3a: the one control each step expects, per dialog: whether
/// `action` is it. `None` for the steps that only explain (advanced with the
/// window's button) and the map-click steps (CAM-5.3, [`pointer`]). The build
/// menu's SelectBuilding steps are checked by their cell first
/// ([`expected_cell`]).
pub(crate) fn expects(step: u8, action: &Action) -> Option<bool> {
    use s2_sim::Command as C;
    use widgets::Global;
    Some(match step {
        // Building window, lesson 4: the shipyard's boat / ship switch,
        // then the window's close button.
        0x02 => matches!(action, Action::Command(C::ProductionSwitch { .. })),
        // The building, harbour and ship windows' close button.
        0x03 | 0x07 | 0x0c => matches!(action, Action::CloseContext),
        // Harbour window: the expedition tab, then its start button.
        0x05 => matches!(action, Action::BuildingTab(12)),
        0x06 => matches!(action, Action::Command(C::ExpeditionStart { .. })),
        // CAM-5.3a 2: the compass button of direction 2 (`!SouthWest`).
        0x09 => matches!(
            action,
            Action::Command(C::ExpeditionGo { direction: 2, .. })
        ),
        // CAM-5.3a 3: the ship window's right fleet arrow.
        0x0a => matches!(action, Action::ShipArrow { right: true, .. }),
        // CAM-5.3a 4: `!Construct harbor.`
        0x0b => matches!(action, Action::Command(C::ExpeditionBuildHarbor { .. })),
        // Build menu, SelectBuilding steps (the cell decides first).
        0x10 | 0x16 | 0x20 | 0x26 | 0x28 | 0x2d | 0x3e | 0x43 | 0x49 | 0x4c => {
            matches!(action, Action::Command(C::PlaceBuilding { .. }))
        }
        // 0x37: the build menu's flag button (cell 0). 0x32
        // (`T01_StoneMason_SelectFlag`): the place-flag menu's Create Flag
        // (CAM-5.3c), checked by [`Tutorial::place_flag_menu_click`]; a flag
        // placed any other way does not advance it.
        0x37 | 0x32 => matches!(action, Action::Command(C::PlaceFlag { .. })),
        // Build menu, SelectPage steps: only the medium buildings tab.
        0x15 | 0x25 | 0x48 | 0x4b => matches!(action, Action::BuildTab(6)),
        // Flag menu: its build-road button.
        0x12 | 0x22 | 0x2a | 0x2f | 0x39 | 0x40 | 0x45 | 0x4e => {
            matches!(action, Action::StartRoad(_))
        }
        // Flag menu: its call-geologist button (the call is sent).
        0x3c => matches!(action, Action::Command(C::OrderGeologist { .. })),
        // Main bar: the construction-view button (its click, not SPACE).
        0x1e | 0x33 => matches!(action, Action::Hud(HudButton::ConstructionView)),
        // Main bar: its own button for the economy dialog (the tools page).
        0x19 => matches!(action, Action::Hud(HudButton::Configuration)),
        // Attack dialog: the attack button.
        0x18 => matches!(action, Action::AttackGo),
        // Economy dialog: the tools page's military tab, then the military
        // page's close button.
        0x1a => matches!(action, Action::OpenGlobal(Global::Military)),
        0x1b => matches!(action, Action::CloseGlobal),
        _ => return None,
    })
}

/// CAM-5.3c: the build menu cell each SelectBuilding step expects (cell 0 the
/// flag button, then the page's buildings in order).
pub(crate) fn expected_cell(step: u8) -> Option<usize> {
    Some(match step {
        0x10 => 8,
        0x16 => 12,
        0x20 | 0x26 | 0x43 => 1,
        0x28 => 2,
        0x2d | 0x3e => 3,
        0x37 => 0,
        0x49 => 5,
        0x4c => 7,
        _ => return None,
    })
}

/// The error of a click on the wrong control: the page-choice steps (the build
/// menu's 0x15, 0x25, 0x48, 0x4b, the harbour window's 5, the economy dialog's
/// 0x1a) show `T01_ERROR_SelectStreetIcon` (the original's own choice of key),
/// every other step `T01_ERROR_SelectMarkedButton` (CAM-5.3c).
pub(crate) fn wrong_click_error(step: u8) -> &'static str {
    let name = step_key(step);
    if name.ends_with("_SelectPage") {
        "T01_ERROR_SelectStreetIcon"
    } else {
        "T01_ERROR_SelectMarkedButton"
    }
}

/// What a map click does in a tutorial step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldClick {
    /// Carried out (and the step advanced if it expected it).
    Allow,
    /// Not carried out; the error is shown.
    Refuse,
}

/// CAM-5.3b: the steps whose start moves the camera to their field (a
/// scripted move, GFX-VIEW-3.6 e), each right after the step before was
/// done. Every other step leaves the camera where it is.
pub fn moves_camera(step: u8) -> bool {
    matches!(
        step,
        // Lesson 1.
        0x1f | 0x24 | 0x2c | 0x2e | 0x31
        // Lesson 2.
        | 0x36 | 0x38 | 0x3b | 0x3d | 0x42 | 0x47
        // Lesson 3.
        | 0x0f | 0x13 | 0x14
        // Lesson 4.
        | 0x04 | 0x08
    )
}

/// How long the tutorial's red text stays (UI-GAME-1.4).
pub const ERROR_MS: u64 = 5_000;

/// The tutorial's state: one step index and the error shown (CAM-5.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tutorial {
    pub lesson: u8,
    pub step: u8,
    pub error: Option<&'static str>,
    /// UI-GAME-1.4: an error set since the interface last looked (it plays
    /// `uiCancel` and starts the 5 s), and when the shown one goes
    /// (milliseconds of the interface's clock).
    pub error_fresh: bool,
    pub error_until: Option<u64>,
    /// The field a scripted camera move is to go to, until the view takes it
    /// (CAM-5.3b).
    pub camera_move: Option<Point>,
}

impl Tutorial {
    pub fn new(lesson: u8) -> Self {
        Self {
            lesson,
            step: lesson_start(lesson),
            error: None,
            error_fresh: false,
            error_until: None,
            camera_move: None,
        }
    }

    /// Show the tutorial text `key` in red (UI-GAME-1.4).
    fn refuse(&mut self, key: &'static str) {
        self.error = Some(key);
        self.error_fresh = true;
    }

    /// UI-GAME-1.4: at the interface's clock `now_ms`: a newly set error starts
    /// its 5.0 s (true: play `uiCancel`); when they run out the text is
    /// cleared.
    pub fn error_timer(&mut self, now_ms: u64) -> bool {
        if std::mem::take(&mut self.error_fresh) {
            self.error_until = Some(now_ms + ERROR_MS);
            return true;
        }
        if self.error.is_none() {
            self.error_until = None;
        } else if self.error_until.is_some_and(|until| now_ms >= until) {
            self.error = None;
            self.error_until = None;
        }
        false
    }

    /// CAM-5.2: the next step; CAM-5.3b: its start may move the camera.
    pub fn advance(&mut self) {
        if !is_last_step(self.step) {
            self.step += 1;
            if moves_camera(self.step) {
                self.camera_move = pointer(self.step);
            }
        }
        self.error = None;
    }

    /// A click on the map at `field` (CAM-5.3).
    pub fn field_click(&mut self, field: Point) -> FieldClick {
        if is_last_step(self.step) {
            return FieldClick::Allow;
        }
        if self.step == SHIP_ARROW_STEP {
            return FieldClick::Refuse;
        }
        match pointer(self.step) {
            Some(p) if p == field => {
                self.advance();
                FieldClick::Allow
            }
            Some(_) => {
                self.refuse("T01_ERROR_SelectMarkedPosition");
                FieldClick::Refuse
            }
            None => {
                self.refuse("T01_ERROR_SelectMarkedButton");
                FieldClick::Refuse
            }
        }
    }

    /// CAM-5.3: an interface action; the step advances when it is the one
    /// the step expects. Actions are never held back.
    pub fn action(&mut self, action: &Action) {
        if matches!(
            action,
            Action::Menu(_) | Action::None | Action::Focus(_) | Action::MessagesScroll(_)
        ) {
            return;
        }
        if pointer(self.step).is_some() {
            return;
        }
        match expects(self.step, action) {
            // CAM-5.3c: a flag placed other than by the place-flag menu (the
            // build menu's flag cell) does not advance 0x32.
            Some(true) if self.step == PLACE_FLAG_STEP => {}
            Some(true) => self.advance(),
            Some(false) => self.refuse(wrong_click_error(self.step)),
            None => {}
        }
    }

    /// CAM-5.3c: a click on cell `cell` of the build menu (0 the flag button):
    /// a SelectBuilding step advances on its one cell only and shows
    /// `T01_ERROR_SelectMarkedButton` for any other; other steps take the click
    /// as [`Tutorial::action`].
    pub fn build_menu_click(&mut self, action: &Action, cell: usize) {
        if pointer(self.step).is_some() {
            return;
        }
        match expected_cell(self.step) {
            Some(wanted) if wanted == cell => self.advance(),
            Some(_) => self.refuse("T01_ERROR_SelectMarkedButton"),
            None => self.action(action),
        }
    }

    /// CAM-5.3c: a click on a control of the place-flag menu (UI-GAME-3.6). At
    /// step 0x32 its Create Flag advances to 0x33 and is carried out; any other
    /// of its controls shows `T01_ERROR_SelectMarkedButton` and is not carried
    /// out (`false`: the menu stays as it is). At other steps the click is
    /// [`Tutorial::action`]'s and carried out.
    pub fn place_flag_menu_click(&mut self, action: &Action) -> bool {
        if self.step != PLACE_FLAG_STEP {
            self.action(action);
            return true;
        }
        if matches!(action, Action::Command(s2_sim::Command::PlaceFlag { .. })) {
            self.advance();
            true
        } else {
            self.refuse("T01_ERROR_SelectMarkedButton");
            false
        }
    }

    /// Whether the window's own button moves on (explaining steps).
    pub fn explains(&self) -> bool {
        !is_last_step(self.step)
            && pointer(self.step).is_none()
            && expects(self.step, &Action::None).is_none()
    }
}

/// CAM-5.2a: the tutorial window, titled TUTORIAL (the title font's capitals,
/// centred in the header bar), the step's text in white from the frame's (20,
/// 66). An explaining step (and a lesson's last) on `uiBigDialog` (8, 8, 360 x
/// 448) at ((W - 360) / 2, 22), with Cancel (190, 376) and Continue (190, 401)
/// (the last step: Play and EXIT MAP there); a step that waits for a click on
/// the production window's frame `uiMediumDialog` (8, 8, 480 x 224) at the top
/// right, its right edge 5 px from the screen's, with Cancel (289, 167). A
/// wrong click's error in red under the text.
pub fn tutorial_panel(texts: &Texts, screen: [f32; 2], t: &Tutorial) -> Panel {
    let last = is_last_step(t.step);
    let tall = last || t.explains();
    let (size, at) = if tall {
        // `uiBigDialog` (8, 8, 360 x 448) at ((W - 360) / 2, 22).
        ([360.0, 448.0], [((screen[0] - 360.0) / 2.0).floor(), 22.0])
    } else {
        ([480.0, 224.0], [screen[0] - 480.0 - 5.0, 22.0])
    };
    let mut p = Panel::new(PanelId::Tutorial, at);
    if tall {
        p.sprite(Atlas::BigDialog, [8, 8, 360, 448], [0.0, 0.0]);
    } else {
        p.sprite(Atlas::MediumDialog, [8, 8, 480, 224], [0.0, 0.0]);
    }
    p.centred_text(
        texts.get("!TUTORIAL").to_uppercase(),
        Font::Big,
        [size[0] / 2.0, 14.0],
        widgets::TITLE,
    );
    p.paragraph(
        text(texts, step_key(t.step)),
        Font::Body,
        [20.0, 66.0],
        size[0] - 40.0,
    );
    if let Some(e) = t.error {
        let y = if tall { 330.0 } else { 142.0 };
        p.widgets.push(Widget::Paragraph {
            text: text(texts, e).to_owned(),
            font: Font::Body,
            at: [30.0, y],
            width: size[0] - 60.0,
            colour: [255, 0, 0],
            align: Align::TopLeft,
        });
    }
    if last {
        dialog_button(
            &mut p,
            texts.get("!Play").to_owned(),
            [190.0, 376.0],
            MenuAction::TutorialPlay,
            true,
        );
        dialog_button(
            &mut p,
            texts.get("!EXIT MAP").to_owned(),
            [190.0, 401.0],
            MenuAction::EndExit,
            true,
        );
    } else if tall {
        dialog_button(
            &mut p,
            texts.get("!Cancel Tutorial").to_owned(),
            [190.0, 376.0],
            MenuAction::TutorialCancel,
            true,
        );
        dialog_button(
            &mut p,
            texts.get("!Continue Tutorial").to_owned(),
            [190.0, 401.0],
            MenuAction::TutorialNext,
            true,
        );
    } else {
        dialog_button(
            &mut p,
            texts.get("!Cancel Tutorial").to_owned(),
            [289.0, 167.0],
            MenuAction::TutorialCancel,
            true,
        );
    }
    p
}

/// The pointer sprite on screen.
#[derive(Component)]
pub struct PointerSprite;

/// The pointer over the step's field in the 3D view (CAM-5.3).
#[expect(clippy::too_many_arguments)]
pub fn pointer_sprite(
    mut commands: Commands,
    viewer: Res<Viewer>,
    view: Res<View3d>,
    mission: Res<MissionUi>,
    menu: Res<MenuState>,
    mut library: ResMut<ModelLibrary>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(&Camera, &GlobalTransform), With<MapCamera3d>>,
    old: Query<Entity, With<PointerSprite>>,
    frame: Res<UiFrame>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    if menu.screen != Screen::None || mission.book.is_some() {
        return;
    }
    let (Some(world), Some(t)) = (&viewer.world, &mission.tutorial) else {
        return;
    };
    // CAM-5.3: the step's field; CAM-5.2a: else the widget the step expects,
    // the arrow's tip on its top-left corner, over the dialogs.
    let (tip, z) = match pointer(t.step) {
        Some(field) => {
            let Some(p) = view.field_on_screen(world, *camera, field) else {
                return;
            };
            ([p.x, p.y], 9)
        }
        None => match expected_widget_corner(&frame.panels, t.step) {
            Some(corner) => (corner, 24),
            None => return,
        },
    };
    let Some(image) = library.raw_image(Atlas::TutorialPointer.file(), &mut images) else {
        return;
    };
    commands.spawn((
        PointerSprite,
        ImageNode { image, ..default() },
        Node {
            position_type: PositionType::Absolute,
            // The arrow's tip is the picture's lower right corner.
            left: Val::Px(tip[0] - 58.0),
            top: Val::Px(tip[1] - 58.0),
            width: Val::Px(64.0),
            height: Val::Px(64.0),
            ..default()
        },
        GlobalZIndex(z),
    ));
}

/// CAM-5.2a, 5.3c: the screen point of the top-left corner of the widget a
/// tutorial step expects in the panels on screen: a SelectBuilding step's
/// build menu cell (0 the flag button, then the page's buildings in order),
/// else the first enabled button whose action the step takes. None when it
/// is not on screen (or the step expects no widget).
pub(crate) fn expected_widget_corner(panels: &[Panel], step: u8) -> Option<[f32; 2]> {
    use s2_sim::Command as C;
    let corner = |p: &Panel, at: [f32; 2]| {
        [
            p.at[0].round() + at[0].round(),
            p.at[1].round() + at[1].round(),
        ]
    };
    if let Some(cell) = expected_cell(step) {
        let menu = panels.iter().find(|p| p.id == PanelId::Context)?;
        let at = menu
            .widgets
            .iter()
            .filter_map(|w| match w {
                Widget::Button {
                    action: Action::Command(C::PlaceFlag { .. } | C::PlaceBuilding { .. }),
                    at,
                    ..
                } => Some(*at),
                _ => None,
            })
            .nth(cell)?;
        return Some(corner(menu, at));
    }
    panels.iter().find_map(|p| {
        p.widgets.iter().find_map(|w| match w {
            Widget::Button {
                action,
                at,
                enabled: true,
                ..
            }
            | Widget::BarButton {
                action,
                at,
                enabled: true,
                ..
            } if *action != Action::None && expects(step, action) == Some(true) => {
                Some(corner(p, *at))
            }
            _ => None,
        })
    })
}
