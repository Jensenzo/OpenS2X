//! The interface's extension points (`docs/extending.md`, "The interface"):
//! which screen the player is on, the parts of the original's interface a
//! project draws itself, the screen boxes it claims from the map, and the
//! interface's actions as commands its own buttons send. Unused (the
//! default), the interface is the original's: every part drawn, no box
//! claimed, no command sent.

use bevy::prelude::*;

use crate::game::{self, Viewer};
use crate::input::Hover;
use crate::menus::menu::MenuState;
use crate::menus::menu::Screen;
use crate::ui::game::{Context, GameUi};
use crate::ui::render::{UiAssets, UiEvents, UiFrame};
use crate::ui::widgets::{Action, Global, HudButton, Panel, PanelId};

/// A part of the original's interface that a project may draw itself
/// ([`Extensions::interface`](super::Extensions::interface)). The engine
/// then neither draws it nor takes clicks on it; what the part does (its
/// keys, its state, what opens and closes it) stays the engine's.
/// Non-exhaustive: more parts may follow without a breaking change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InterfacePart {
    /// The main menu's page: its frame, buttons and captions (UI-MENU-1).
    MainMenu,
    /// The settings pages, from the main menu or the game menu (UI-MENU-4).
    Options,
    /// The save and the load screens (UI-MENU-5).
    SaveLoad,
    /// The bar with its buttons at the foot of the game screen (UI-GAME-2.1).
    Bar,
    /// The game speed's sign beside the bar (UI-GAME-2.7).
    Speed,
    /// The message window (UI-GAME-11.3).
    Messages,
    /// The small map's window, its picture included (UI-GAME-2.5).
    Minimap,
    /// The build menu of a free field (UI-GAME-3.2).
    BuildMenu,
    /// A building's window (UI-GAME-4).
    BuildingWindow,
    /// The stock of wares or settlers in all stores (UI-GAME-7.1).
    Stock,
    /// The distribution of wares (UI-GAME-6).
    Distribution,
    /// The transport order of wares (UI-GAME-6).
    Transport,
    /// The player statistics and the production statistics (UI-GAME-8.5).
    Statistics,
    /// The military settings (UI-GAME-6).
    MilitarySettings,
    /// The build help's icons over the fields (GFX-VIEW-6.1). The
    /// construction view's switch, the labels over the buildings, the
    /// cursor's sprites and a click that opens the build menu stay the
    /// engine's; [`MapFrame::build_places`](super::MapFrame::build_places)
    /// says where the marks go.
    BuildHelp,
    /// The window of an own flag (UI-GAME-3.1); its buttons are
    /// [`InterfaceCommand::StartRoad`] and the game's commands.
    FlagWindow,
    /// The game menu over a running game (UI-MENU-3.1); its entries are
    /// [`MenuCommand`]s.
    GameMenu,
    /// The dialog that asks whether to leave, over the game or the main
    /// menu (UI-MENU-3.3): [`MenuCommand::Leave`] and [`MenuCommand::Stay`].
    Leave,
}

/// The screen the player is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum InterfaceScreen {
    /// A film plays (the intro at start-up).
    Film,
    /// The start screen (UI-MENU-0.2).
    #[default]
    Start,
    /// The main menu (UI-MENU-1).
    MainMenu,
    /// The single-player page, the map list over it, the campaign's and the
    /// tutorial's pages (UI-MENU-2, CAM-4.2, CAM-5.1).
    SinglePlayer,
    /// A settings page (UI-MENU-4): 0 the game's, 1 the sound's; `in_game`
    /// when opened from the game menu.
    Options { page: u8, in_game: bool },
    /// The credits.
    Credits,
    /// The game menu over a running game (UI-MENU-3.1).
    GameMenu,
    /// The save screen (UI-MENU-5.1).
    Save,
    /// The load screen (UI-MENU-5.2); `in_game` when opened from the game menu.
    Load { in_game: bool },
    /// The dialog that asks whether to leave (UI-MENU-3.3).
    Leave,
    /// A project's menu page, by its main menu entry's index.
    ProjectPage(usize),
    /// The game screen: the map and its interface.
    Game,
    /// A game is read behind the loading picture (UI-MENU-0.2); the game
    /// screen follows when its view is ready.
    Loading,
}

impl InterfaceScreen {
    fn of(screen: &Screen, in_game: bool) -> Self {
        match screen {
            Screen::None if in_game => Self::Game,
            Screen::None | Screen::Start => Self::Start,
            Screen::Intro => Self::Film,
            Screen::Main => Self::MainMenu,
            Screen::SinglePlayer | Screen::SelectMap | Screen::Campaign | Screen::Tutorial => {
                Self::SinglePlayer
            }
            Screen::Settings { page, in_game } => Self::Options {
                page: *page,
                in_game: *in_game,
            },
            Screen::Credits => Self::Credits,
            Screen::GameMenu => Self::GameMenu,
            Screen::Save => Self::Save,
            Screen::Load { in_game } => Self::Load { in_game: *in_game },
            Screen::Leave { .. } => Self::Leave,
            Screen::Extension(n) => Self::ProjectPage(*n),
            Screen::Loading => Self::Loading,
        }
    }
}

/// The interface as it is now, read only: a resource the viewer keeps,
/// changed (for Bevy's change detection) only when something in it does.
/// More fields will follow, so a project builds one (in a test) from
/// `InterfaceState::default()`.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct InterfaceState {
    /// The screen the player is on.
    pub screen: InterfaceScreen,
    /// The parts of [`InterfacePart`] that are open, whether the engine
    /// draws them or the project does.
    pub open: Vec<InterfacePart>,
    /// The field of the building whose window is open, and its page.
    pub building_window: Option<((u32, u32), u8)>,
    /// The game speed (UI-GAME-2.7): 1 normal, 2 fast, 3 fastest.
    pub speed: u32,
    /// The game is paused (UI-GAME-1.11).
    pub paused: bool,
    /// The construction view is on (UI-GAME-2.2): the build help is shown.
    pub construction_view: bool,
    /// The field under the pointer; none off the map and over the
    /// interface (the engine's panels and the project's claimed boxes).
    pub hovered: Option<(u32, u32)>,
    /// The field whose build menu is open; what fits there is
    /// [`MapFrame::build_class`](super::MapFrame::build_class).
    pub build_menu: Option<(u32, u32)>,
    /// The flag whose window is open.
    pub flag_window: Option<(u32, u32)>,
    /// The rows of the save or the load screen's list while one is open,
    /// by their names (UI-MENU-5): what [`MenuCommand::Choose`] counts in.
    pub saves: Vec<String>,
    /// The row chosen in that list.
    pub save_choice: Option<usize>,
}

/// Screen boxes a project's panels cover, written by the project: a click,
/// a press or the wheel over one of them does not reach the map, as over
/// the original's own windows. Boxes are `[x, y, width, height]` in the
/// interface's pixels from the window's top-left. Default none.
///
/// A later field is no breaking change, so a project cannot write the
/// struct out:
///
/// ```compile_fail,E0639
/// let claims = s2_viewer::extend::InterfaceClaims { boxes: Vec::new() };
/// ```
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct InterfaceClaims {
    /// The claimed boxes, `[x, y, width, height]` each; the project
    /// replaces them whenever its panels move.
    pub boxes: Vec<[f32; 4]>,
}

impl InterfaceClaims {
    /// Whether the screen point `p` lies in a claimed box.
    pub fn contains(&self, p: Vec2) -> bool {
        self.boxes
            .iter()
            .any(|[x, y, w, h]| p.x >= *x && p.y >= *y && p.x < x + w && p.y < y + h)
    }
}

/// A button of the bar (UI-GAME-2.2), pressed by a
/// [`InterfaceCommand::Bar`] as by a click on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BarButton {
    /// Opens or closes the mission's target.
    MissionTarget,
    /// The next game speed: 1, 2, 3, then 1 again.
    Speed,
    /// The construction view on or off.
    ConstructionView,
    /// Opens or closes the player statistics.
    Statistics,
    /// The small map on or off.
    Minimap,
    /// Opens or closes the configuration dialogs.
    Configuration,
    /// The message window on or off.
    Messages,
    /// Opens the game menu.
    GameMenu,
}

/// An action of the original's interface, sent by a project's buttons as a
/// Bevy message (`MessageWriter<InterfaceCommand>`): the engine does it in
/// the same frame as the click of the original's button would be, with its
/// sound, its checks and its refusal box. Non-exhaustive: more actions may
/// follow without a breaking change.
#[derive(Message, Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum InterfaceCommand {
    /// A game command, as the interface's buttons send it: build, a road,
    /// tear down, stop work, a store's wares in and out, an expedition,
    /// coins and soldiers, the distribution, the transport order, the
    /// military settings. A refused one shows the original's refusal box.
    /// Only the player's own: a command for another player, or the
    /// mission's, does nothing.
    Game(s2_sim::Command),
    /// A bar button.
    Bar(BarButton),
    /// Opens one of the dialogs [`InterfacePart::Stock`],
    /// [`Distribution`](InterfacePart::Distribution),
    /// [`Transport`](InterfacePart::Transport),
    /// [`Statistics`](InterfacePart::Statistics) or
    /// [`MilitarySettings`](InterfacePart::MilitarySettings); any other part
    /// does nothing.
    Open(InterfacePart),
    /// Closes the open window on the map (a build menu, a building's window).
    CloseWindow,
    /// Closes the open dialog (stock, distribution and the others).
    CloseDialog,
    /// Moves the camera over a field, as a click on the small map or a
    /// message's jump does.
    Focus { x: u32, y: u32 },
    /// Starts a road from the flag whose window is open, as the window's
    /// first button; a waterway as its second, only at a flag on the coast
    /// (TRN-ROAD-7.1). Without a flag window it does nothing.
    StartRoad { waterway: bool },
    /// An entry of the menus, done only on the screen that has it.
    Menu(MenuCommand),
}

/// An entry of the main menu, the game menu, the leave dialog and the save
/// and load screens, sent as [`InterfaceCommand::Menu`]. Each does what the
/// original's button does, and only on the screen that has that button
/// ([`InterfaceState::screen`]); elsewhere it does nothing. Non-exhaustive:
/// more entries may follow without a breaking change.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum MenuCommand {
    /// The main menu's `!SINGLE PLAYER` (UI-MENU-1).
    SinglePlayer,
    /// The main menu's `!CREDITS`.
    Credits,
    /// The main menu's `!EXIT`: the leave dialog in its desktop mode
    /// (UI-MENU-3.3a).
    Exit,
    /// The settings pages, from the main menu or the game menu (UI-MENU-4).
    Settings,
    /// The game menu's `!Save Game` and `!Load Game`: their screens
    /// (UI-MENU-5).
    SaveGame,
    LoadGame,
    /// The game menu's `!Exit to Title` (false) or `!Exit to Desktop`
    /// (true): the leave dialog (UI-MENU-3.3).
    AskLeave {
        desktop: bool,
    },
    /// The game menu's close button: back to the game (UI-MENU-3.1a).
    CloseGameMenu,
    /// The leave dialog's `!Yes`: to the title or to the desktop, as it
    /// asked, with the autosave its box asks for (UI-MENU-3.3).
    Leave,
    /// The leave dialog's `!No`.
    Stay,
    /// Back from the settings, the save or the load screen.
    Back,
    /// Takes row n of the save or the load screen's list
    /// ([`InterfaceState::saves`]); on the save screen the name becomes
    /// that save's (UI-MENU-5.1).
    Choose(usize),
    /// The save screen's `!Save` under this name: a save of the same name
    /// is written over, characters a save's name cannot hold are left out
    /// (UI-MENU-5.1, 5.3); an empty name saves nothing.
    Save {
        name: String,
    },
    /// The load screen's `!Load`: the chosen save in place of the game.
    Load,
    /// The chosen save deleted, as `!Delete` and then `!Yes` (UI-MENU-5.1).
    Delete,
}

impl MenuCommand {
    /// The menu's own actions for the entry on the screen the menus show;
    /// a save's name is put in as if typed.
    fn actions(&self, menu: &mut MenuState) -> Vec<Action> {
        use crate::ui::widgets::MenuAction as M;
        let screen = menu.screen;
        let main = screen == Screen::Main;
        let game_menu = screen == Screen::GameMenu;
        let lists = matches!(screen, Screen::Save | Screen::Load { .. });
        let chosen = menu.save_choice < menu.saves.len();
        let action = match self {
            Self::SinglePlayer if main => M::SinglePlayer,
            Self::Credits if main => M::Credits,
            Self::Exit if main => M::ExitAsked,
            Self::Settings if main || game_menu => M::Settings,
            Self::SaveGame if game_menu => M::SaveGame,
            Self::LoadGame if game_menu => M::LoadGame,
            Self::AskLeave { desktop } if game_menu => M::AskLeave(*desktop),
            Self::CloseGameMenu if game_menu => M::CloseGameMenu,
            Self::Leave => match screen {
                Screen::Leave { desktop: true, .. } => M::Exit,
                Screen::Leave { .. } => M::ExitToTitle,
                _ => return Vec::new(),
            },
            Self::Stay if matches!(screen, Screen::Leave { .. }) => M::StayInGame,
            Self::Back if lists || matches!(screen, Screen::Settings { .. }) => M::Back,
            Self::Choose(row) if lists && *row < menu.saves.len() => M::SelectSave(*row),
            Self::Save { name } if screen == Screen::Save => {
                let name: String = name
                    .chars()
                    .filter(|c| crate::ui::widgets::restricted_char(*c))
                    .collect();
                if name.is_empty() {
                    return Vec::new();
                }
                menu.save_name = name;
                M::WriteSave
            }
            Self::Load if chosen && matches!(screen, Screen::Load { .. }) => M::LoadSave,
            Self::Delete if chosen && lists => M::Delete(true),
            _ => return Vec::new(),
        };
        vec![Action::Menu(action)]
    }
}

impl InterfaceCommand {
    /// The interface's own action for the command, if it has one.
    pub(crate) fn action(&self) -> Option<Action> {
        Some(match self {
            // The interface commands the player's own people only.
            Self::Game(command) if command.player() == Some(game::PLAYER) => {
                Action::Command(command.clone())
            }
            Self::Game(_) => return None,
            Self::Bar(button) => Action::Hud(match button {
                BarButton::MissionTarget => HudButton::MissionTarget,
                BarButton::Speed => HudButton::Speed,
                BarButton::ConstructionView => HudButton::ConstructionView,
                BarButton::Statistics => HudButton::Statistics,
                BarButton::Minimap => HudButton::Minimap,
                BarButton::Configuration => HudButton::Configuration,
                BarButton::Messages => HudButton::Messages,
                BarButton::GameMenu => HudButton::GameMenu,
            }),
            Self::Open(part) => match part {
                InterfacePart::Stock => Action::Hud(HudButton::Inventory),
                InterfacePart::Statistics => Action::Hud(HudButton::Statistics),
                InterfacePart::Distribution => Action::OpenGlobal(Global::Distribution(0)),
                InterfacePart::Transport => Action::OpenGlobal(Global::Transport),
                InterfacePart::MilitarySettings => Action::OpenGlobal(Global::Military),
                _ => return None,
            },
            Self::CloseWindow => Action::CloseContext,
            Self::CloseDialog => Action::CloseGlobal,
            Self::Focus { x, y } => Action::Focus((*x, *y)),
            Self::StartRoad { .. } | Self::Menu(_) => return None,
        })
    }

    /// The command's action with the open window and the world at hand:
    /// a road starts only from the flag whose window is open.
    fn action_in(
        &self,
        context: Option<&Context>,
        world: Option<&s2_sim::World>,
    ) -> Option<Action> {
        match self {
            Self::StartRoad { waterway } => {
                let Some(Context::Flag(flag)) = context else {
                    return None;
                };
                if !waterway {
                    return Some(Action::StartRoad(*flag));
                }
                world
                    .is_some_and(|w| w.terrain().has(*flag, s2_sim::map::state::COAST))
                    .then_some(Action::StartWaterway(*flag))
            }
            _ => self.action(),
        }
    }
}

/// The parts the project draws itself, from
/// [`Extensions::interface`](super::Extensions::interface).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub(crate) struct ProjectParts(pub(crate) Vec<InterfacePart>);

/// The part a panel of this frame belongs to, if it is one of
/// [`InterfacePart`]'s.
pub(crate) fn part_of(id: PanelId, screen: &Screen, ui: &GameUi) -> Option<InterfacePart> {
    match id {
        PanelId::Menu => match screen {
            Screen::Main => Some(InterfacePart::MainMenu),
            Screen::Settings { .. } => Some(InterfacePart::Options),
            Screen::Save | Screen::Load { .. } => Some(InterfacePart::SaveLoad),
            Screen::GameMenu => Some(InterfacePart::GameMenu),
            Screen::Leave { .. } => Some(InterfacePart::Leave),
            _ => None,
        },
        PanelId::Hud => Some(InterfacePart::Bar),
        PanelId::Hud2 => Some(InterfacePart::Speed),
        PanelId::Messages => Some(InterfacePart::Messages),
        PanelId::Minimap => Some(InterfacePart::Minimap),
        PanelId::Context => match ui.context {
            Some(Context::Build { .. }) => Some(InterfacePart::BuildMenu),
            Some(Context::Building { .. }) => Some(InterfacePart::BuildingWindow),
            Some(Context::Flag(_)) => Some(InterfacePart::FlagWindow),
            _ => None,
        },
        PanelId::Global => ui.global.and_then(global_part),
        _ => None,
    }
}

fn global_part(global: Global) -> Option<InterfacePart> {
    match global {
        Global::Inventory(_) => Some(InterfacePart::Stock),
        Global::Distribution(_) => Some(InterfacePart::Distribution),
        Global::Transport => Some(InterfacePart::Transport),
        Global::Statistics(_) | Global::Production => Some(InterfacePart::Statistics),
        Global::Military => Some(InterfacePart::MilitarySettings),
        _ => None,
    }
}

/// Leave out the panels of the parts the project draws.
pub(crate) fn leave_out(
    panels: &mut Vec<Panel>,
    parts: &[InterfacePart],
    screen: &Screen,
    ui: &GameUi,
) {
    if parts.is_empty() {
        return;
    }
    panels.retain(|p| part_of(p.id, screen, ui).is_none_or(|part| !parts.contains(&part)));
}

/// What the interface's state reads of the game beside its interface.
#[derive(Debug, Clone, Copy, Default)]
struct GameNow {
    speed: u32,
    paused: bool,
    construction_view: bool,
    hovered: Option<(u32, u32)>,
}

/// The interface's state from the screen, the game's interface and the
/// game's speed, pause, construction view and pointer.
fn state_of(screen: &Screen, in_game: bool, ui: &GameUi, game: GameNow) -> InterfaceState {
    let GameNow {
        speed,
        paused,
        construction_view,
        hovered,
    } = game;
    let screen_now = InterfaceScreen::of(screen, in_game);
    let mut open = Vec::new();
    match screen {
        Screen::Main => open.push(InterfacePart::MainMenu),
        Screen::Settings { .. } => open.push(InterfacePart::Options),
        Screen::Save | Screen::Load { .. } => open.push(InterfacePart::SaveLoad),
        Screen::GameMenu => open.push(InterfacePart::GameMenu),
        Screen::Leave { .. } => open.push(InterfacePart::Leave),
        _ => {}
    }
    let mut building_window = None;
    let (mut build_menu, mut flag_window) = (None, None);
    let in_game_screen = screen_now == InterfaceScreen::Game;
    if in_game_screen {
        open.push(InterfacePart::Bar);
        if speed > 1 {
            open.push(InterfacePart::Speed);
        }
        if ui.messages {
            open.push(InterfacePart::Messages);
        }
        if ui.minimap {
            open.push(InterfacePart::Minimap);
        }
        match ui.context {
            Some(Context::Build { field, .. }) => {
                open.push(InterfacePart::BuildMenu);
                build_menu = Some(field);
            }
            Some(Context::Building { at, tab }) => {
                open.push(InterfacePart::BuildingWindow);
                building_window = Some((at, tab));
            }
            Some(Context::Flag(at)) => {
                open.push(InterfacePart::FlagWindow);
                flag_window = Some(at);
            }
            _ => {}
        }
        open.extend(ui.global.and_then(global_part));
        if construction_view {
            open.push(InterfacePart::BuildHelp);
        }
    }
    InterfaceState {
        screen: screen_now,
        open,
        building_window,
        speed,
        paused,
        construction_view: in_game_screen && construction_view,
        hovered: hovered.filter(|_| in_game_screen),
        build_menu,
        flag_window,
        saves: Vec::new(),
        save_choice: None,
    }
}

/// The save or the load screen's rows and the chosen one, while one is
/// open.
fn saves_of(menu: &MenuState) -> (Vec<String>, Option<usize>) {
    if !matches!(menu.screen, Screen::Save | Screen::Load { .. }) {
        return (Vec::new(), None);
    }
    let rows = menu.saves.iter().map(|s| s.name.clone()).collect();
    (
        rows,
        Some(menu.save_choice).filter(|&i| i < menu.saves.len()),
    )
}

/// Where the pointer is: the field under it and what covers the map.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Pointer<'w, 's> {
    hover: Res<'w, Hover>,
    events: Res<'w, UiEvents>,
    claims: Res<'w, InterfaceClaims>,
    windows: Query<'w, 's, &'static Window>,
}

impl Pointer<'_, '_> {
    /// The field under the pointer, none over the frame's panels or a
    /// claimed box: there the pointer is not on the map (UI-GAME-1.10c).
    fn field(&self, frame: &UiFrame) -> Option<(u32, u32)> {
        let cursor = self.windows.iter().next().and_then(Window::cursor_position);
        let over_interface = self.events.over_ui
            || cursor.is_some_and(|p| frame.covers(p.to_array()) || self.claims.contains(p));
        self.hover.0.filter(|_| !over_interface).map(|f| (f.x, f.y))
    }
}

/// After the frame's panels are made: leave out the project's parts and
/// bring [`InterfaceState`] up to date.
pub(crate) fn after_frame(
    (parts, menu, ui): (Res<ProjectParts>, Res<MenuState>, Res<GameUi>),
    viewer: Res<Viewer>,
    pointer: Pointer,
    mut frame: ResMut<UiFrame>,
    mut state: ResMut<InterfaceState>,
) {
    leave_out(&mut frame.panels, &parts.0, &menu.screen, &ui);
    let now = state_of(
        &menu.screen,
        viewer.world.is_some(),
        &ui,
        GameNow {
            speed: viewer.speed,
            paused: viewer.paused,
            construction_view: viewer.overlay,
            hovered: pointer.field(&frame),
        },
    );
    let mut now = now;
    (now.saves, now.save_choice) = saves_of(&menu);
    if *state != now {
        *state = now;
    }
}

/// The project's commands of this frame, as the actions of the interface's
/// own buttons.
pub(crate) fn take_commands(
    mut commands: MessageReader<InterfaceCommand>,
    ui: Res<GameUi>,
    viewer: Option<Res<Viewer>>,
    mut menu: Option<ResMut<MenuState>>,
    mut events: ResMut<UiEvents>,
) {
    let world = viewer.as_ref().and_then(|v| v.world.as_ref());
    for command in commands.read() {
        if let (InterfaceCommand::Menu(entry), Some(menu)) = (command, menu.as_deref_mut()) {
            events.actions.extend(entry.actions(menu));
            continue;
        }
        events
            .actions
            .extend(command.action_in(ui.context.as_ref(), world));
    }
}

/// Whether the engine draws the build help's icons (GFX-VIEW-6.1): while
/// the construction view is on, unless the project draws them.
pub(crate) fn engine_build_help(parts: Option<&ProjectParts>, construction_view: bool) -> bool {
    construction_view && parts.is_none_or(|p| !p.0.contains(&InterfacePart::BuildHelp))
}

/// The small map's picture, read only: the engine's image of the map
/// (one pixel a field, `fields` wide and high), kept up to date while the
/// small map is open whether the engine draws its window or the project
/// does. A project shows it in its own window and turns a click on it into
/// [`InterfaceCommand::Focus`].
#[derive(Resource, Debug, Clone, Default, PartialEq)]
#[non_exhaustive]
pub struct MinimapPicture {
    /// The picture, `None` before the small map is first drawn.
    pub image: Option<Handle<Image>>,
    /// The map's width and height in fields (one pixel each), `[0, 0]`
    /// without a map.
    pub fields: [u32; 2],
}

/// Keep [`MinimapPicture`] the image the small map's window shows.
pub(crate) fn sync_minimap(
    assets: Res<UiAssets>,
    viewer: Res<Viewer>,
    mut picture: ResMut<MinimapPicture>,
) {
    let fields = viewer
        .world
        .as_ref()
        .map_or([0, 0], |w| [w.terrain().width, w.terrain().height]);
    let now = MinimapPicture {
        image: assets.minimap.clone(),
        fields,
    };
    if *picture != now {
        *picture = now;
    }
}

/// Every interface point's resource and message, and the parts the
/// project draws: present whether a project uses them or not.
pub(crate) fn add(app: &mut App, parts: Vec<InterfacePart>) {
    app.insert_resource(ProjectParts(parts))
        .init_resource::<InterfaceState>()
        .init_resource::<InterfaceClaims>()
        .init_resource::<MinimapPicture>()
        .add_message::<InterfaceCommand>();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(id: PanelId) -> Panel {
        Panel::new(id, [0.0, 0.0])
    }

    fn game_panels() -> Vec<Panel> {
        [
            PanelId::Frame,
            PanelId::Hud,
            PanelId::Hud2,
            PanelId::Minimap,
            PanelId::Messages,
            PanelId::Context,
            PanelId::Global,
            PanelId::Tooltip,
        ]
        .map(panel)
        .to_vec()
    }

    fn now(speed: u32, paused: bool) -> GameNow {
        GameNow {
            speed,
            paused,
            ..GameNow::default()
        }
    }

    fn game_ui() -> GameUi {
        GameUi {
            context: Some(Context::Building {
                at: (10, 12),
                tab: 1,
            }),
            global: Some(Global::Inventory(false)),
            minimap: true,
            messages: true,
            ..GameUi::at_start()
        }
    }

    /// Unused, the points change nothing: every panel of the game screen
    /// and of the menus stays, so the original's interface is drawn as
    /// before.
    // spec: UI-GAME-2.1, UI-MENU-1.1 (the original's interface, every part drawn)
    #[test]
    fn without_parts_every_panel_stays() {
        let ui = game_ui();
        let mut panels = game_panels();
        leave_out(&mut panels, &[], &Screen::None, &ui);
        assert_eq!(panels, game_panels());
        let mut menu = vec![panel(PanelId::Menu), panel(PanelId::Tooltip)];
        leave_out(&mut menu, &[], &Screen::Main, &ui);
        assert_eq!(menu.len(), 2);
        assert!(ProjectParts::default().0.is_empty());
        assert!(InterfaceClaims::default().boxes.is_empty());
    }

    // spec: UI-GAME-2.1, UI-GAME-4 (a project's parts are left out, the rest drawn)
    #[test]
    fn a_projects_parts_are_left_out() {
        let ui = game_ui();
        let mut panels = game_panels();
        leave_out(
            &mut panels,
            &[
                InterfacePart::Bar,
                InterfacePart::BuildingWindow,
                InterfacePart::Stock,
            ],
            &Screen::None,
            &ui,
        );
        let ids: Vec<_> = panels.iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                PanelId::Frame,
                PanelId::Hud2,
                PanelId::Minimap,
                PanelId::Messages,
                PanelId::Tooltip
            ]
        );
        // A build menu is not a building's window: it stays.
        let build = GameUi {
            context: Some(Context::Build {
                field: (3, 4),
                tab: 0,
            }),
            ..game_ui()
        };
        let mut panels = vec![panel(PanelId::Context)];
        leave_out(
            &mut panels,
            &[InterfacePart::BuildingWindow],
            &Screen::None,
            &build,
        );
        assert_eq!(panels.len(), 1);
        // The main menu's page goes, its tooltip stays; another screen's
        // page stays.
        let mut menu = vec![panel(PanelId::Menu), panel(PanelId::Tooltip)];
        leave_out(&mut menu, &[InterfacePart::MainMenu], &Screen::Main, &ui);
        assert_eq!(menu, [panel(PanelId::Tooltip)]);
        let mut menu = vec![panel(PanelId::Menu)];
        leave_out(&mut menu, &[InterfacePart::MainMenu], &Screen::Credits, &ui);
        assert_eq!(menu.len(), 1);
        let mut save = vec![panel(PanelId::Menu)];
        leave_out(&mut save, &[InterfacePart::SaveLoad], &Screen::Save, &ui);
        assert!(save.is_empty());
    }

    // spec: UI-MENU-1.1, UI-MENU-0.2, UI-GAME-4, UI-GAME-2.7 (the screen and the open parts, read only)
    #[test]
    fn the_state_names_the_screen_and_the_open_parts() {
        let ui = game_ui();
        let state = state_of(&Screen::None, true, &ui, now(2, false));
        assert_eq!(state.screen, InterfaceScreen::Game);
        assert_eq!(
            state.open,
            [
                InterfacePart::Bar,
                InterfacePart::Speed,
                InterfacePart::Messages,
                InterfacePart::Minimap,
                InterfacePart::BuildingWindow,
                InterfacePart::Stock,
            ]
        );
        assert_eq!(state.building_window, Some(((10, 12), 1)));
        assert_eq!((state.speed, state.paused), (2, false));
        let menu = state_of(&Screen::Main, false, &ui, now(1, false));
        assert_eq!(menu.screen, InterfaceScreen::MainMenu);
        assert_eq!(menu.open, [InterfacePart::MainMenu]);
        assert_eq!(menu.building_window, None);
        let options = state_of(
            &Screen::Settings {
                page: 1,
                in_game: true,
            },
            true,
            &ui,
            now(1, true),
        );
        assert_eq!(
            options.screen,
            InterfaceScreen::Options {
                page: 1,
                in_game: true
            }
        );
        assert_eq!(options.open, [InterfacePart::Options]);
        assert_eq!(
            state_of(&Screen::None, false, &ui, now(1, false)).screen,
            InterfaceScreen::Start
        );
        assert_eq!(
            state_of(&Screen::Extension(1), false, &ui, now(1, false)).screen,
            InterfaceScreen::ProjectPage(1)
        );
        // A game read behind the loading picture is not the game screen yet.
        assert_eq!(
            state_of(&Screen::Loading, true, &ui, now(1, false)).screen,
            InterfaceScreen::Loading
        );
    }

    // spec: UI-GAME-2.2, UI-GAME-6 (a project's buttons do what the original's do)
    #[test]
    fn a_command_is_the_interfaces_own_action() {
        let speed = InterfaceCommand::Bar(BarButton::Speed);
        assert_eq!(speed.action(), Some(Action::Hud(HudButton::Speed)));
        assert_eq!(
            InterfaceCommand::Bar(BarButton::GameMenu).action(),
            Some(Action::Hud(HudButton::GameMenu))
        );
        assert_eq!(
            InterfaceCommand::Open(InterfacePart::Stock).action(),
            Some(Action::Hud(HudButton::Inventory))
        );
        assert_eq!(
            InterfaceCommand::Open(InterfacePart::MilitarySettings).action(),
            Some(Action::OpenGlobal(Global::Military))
        );
        assert_eq!(InterfaceCommand::Open(InterfacePart::Bar).action(), None);
        assert_eq!(
            InterfaceCommand::Focus { x: 4, y: 5 }.action(),
            Some(Action::Focus((4, 5)))
        );
        let flag = s2_sim::Command::PlaceFlag {
            player: game::PLAYER,
            at: (8, 8),
        };
        assert_eq!(
            InterfaceCommand::Game(flag.clone()).action(),
            Some(Action::Command(flag))
        );
        let theirs = s2_sim::Command::PlaceFlag {
            player: s2_sim::PlayerId(1),
            at: (8, 8),
        };
        assert_eq!(InterfaceCommand::Game(theirs).action(), None);
        // Sent as a message, the command reaches the frame's actions.
        let mut app = App::new();
        app.add_message::<InterfaceCommand>()
            .init_resource::<UiEvents>()
            .insert_resource(GameUi::at_start())
            .add_systems(Update, take_commands);
        app.world_mut().write_message(speed);
        app.update();
        assert_eq!(
            app.world().resource::<UiEvents>().actions,
            [Action::Hud(HudButton::Speed)]
        );
    }

    // spec: UI-GAME-1.10c (a claimed box is the project's, not the map's)
    #[test]
    fn a_claimed_box_holds_the_pointer() {
        let claims = InterfaceClaims {
            boxes: vec![[100.0, 50.0, 200.0, 40.0]],
        };
        assert!(claims.contains(Vec2::new(100.0, 50.0)));
        assert!(claims.contains(Vec2::new(299.0, 89.0)));
        assert!(!claims.contains(Vec2::new(300.0, 60.0)));
        assert!(!claims.contains(Vec2::new(150.0, 49.0)));
        assert!(!InterfaceClaims::default().contains(Vec2::new(150.0, 60.0)));
    }

    // spec: GFX-VIEW-6.1, UI-GAME-2.2 (the build help: the engine's unless a project draws it)
    #[test]
    fn the_build_help_is_the_engines_without_a_project() {
        assert!(engine_build_help(None, true));
        assert!(engine_build_help(Some(&ProjectParts::default()), true));
        assert!(!engine_build_help(Some(&ProjectParts::default()), false));
        let other = ProjectParts(vec![InterfacePart::Bar, InterfacePart::BuildMenu]);
        assert!(engine_build_help(Some(&other), true));
        let help = ProjectParts(vec![InterfacePart::BuildHelp]);
        assert!(!engine_build_help(Some(&help), true));
        // The build help is no panel: no panel is left out for it.
        let mut panels = game_panels();
        leave_out(&mut panels, &help.0, &Screen::None, &game_ui());
        assert_eq!(panels, game_panels());
    }

    // spec: UI-GAME-2.2, UI-GAME-3.1, UI-GAME-3.2 (the construction view, the pointer, the build menu's and the flag window's fields)
    #[test]
    fn the_state_names_the_construction_view_and_the_fields() {
        let game = GameNow {
            speed: 1,
            paused: false,
            construction_view: true,
            hovered: Some((7, 9)),
        };
        let build = GameUi {
            context: Some(Context::Build {
                field: (3, 4),
                tab: 5,
            }),
            global: None,
            ..game_ui()
        };
        let state = state_of(&Screen::None, true, &build, game);
        assert!(state.construction_view);
        assert_eq!(state.hovered, Some((7, 9)));
        assert_eq!(state.build_menu, Some((3, 4)));
        assert_eq!(state.flag_window, None);
        assert!(state.open.contains(&InterfacePart::BuildMenu));
        assert!(state.open.contains(&InterfacePart::BuildHelp));
        let flag = GameUi {
            context: Some(Context::Flag((5, 6))),
            ..build.clone()
        };
        let state = state_of(&Screen::None, true, &flag, GameNow::default());
        assert!(!state.construction_view);
        assert_eq!(state.hovered, None);
        assert_eq!((state.build_menu, state.flag_window), (None, Some((5, 6))));
        assert!(state.open.contains(&InterfacePart::FlagWindow));
        assert!(!state.open.contains(&InterfacePart::BuildHelp));
        // Off the game screen there is no map: no construction view, no
        // field under the pointer.
        let menu = state_of(&Screen::GameMenu, true, &build, game);
        assert!(!menu.construction_view);
        assert_eq!((menu.hovered, menu.build_menu), (None, None));
        // A project drawing the flag window takes its panel only.
        let mut panels = vec![panel(PanelId::Context), panel(PanelId::Hud)];
        leave_out(
            &mut panels,
            &[InterfacePart::FlagWindow],
            &Screen::None,
            &flag,
        );
        assert_eq!(panels, [panel(PanelId::Hud)]);
    }

    // spec: UI-GAME-3.1, TRN-ROAD-7.1 (the flag window's road buttons as commands)
    #[test]
    fn a_road_starts_from_the_open_flag_window_only() {
        let road = InterfaceCommand::StartRoad { waterway: false };
        let water = InterfaceCommand::StartRoad { waterway: true };
        let flag = Context::Flag((4, 4));
        assert_eq!(
            road.action_in(Some(&flag), None),
            Some(Action::StartRoad((4, 4)))
        );
        assert_eq!(road.action_in(None, None), None);
        let build = Context::Build {
            field: (4, 4),
            tab: 5,
        };
        assert_eq!(road.action_in(Some(&build), None), None);
        // A waterway only from a flag on the coast; the fixture's flags
        // stand inland.
        let world = s2_ai::fixture::world(&[0]);
        let inland = world
            .terrain()
            .fields()
            .find(|&f| !world.terrain().has(f, s2_sim::map::state::COAST))
            .expect("an inland field");
        assert_eq!(
            water.action_in(Some(&Context::Flag(inland)), Some(&world)),
            None
        );
        assert_eq!(water.action_in(Some(&flag), None), None);
        assert_eq!(road.action(), None);
    }

    fn menu_on(screen: Screen) -> MenuState {
        let mut menu = MenuState::default();
        menu.screen = screen;
        menu.saves = ["first", "second"]
            .map(|name| crate::menus::menu::SaveEntry {
                name: name.to_owned(),
                ours: true,
            })
            .to_vec();
        menu.save_choice = usize::MAX;
        menu
    }

    fn menu_action(m: crate::ui::widgets::MenuAction) -> Vec<Action> {
        vec![Action::Menu(m)]
    }

    // spec: UI-MENU-1, UI-MENU-3.1, UI-MENU-3.3 (a project's menu entries do what the original's buttons do, on their screen only)
    #[test]
    fn a_menu_entry_works_on_its_screen_only() {
        use crate::ui::widgets::MenuAction as M;
        let mut game_menu = menu_on(Screen::GameMenu);
        assert_eq!(
            MenuCommand::SaveGame.actions(&mut game_menu),
            menu_action(M::SaveGame)
        );
        assert_eq!(
            MenuCommand::LoadGame.actions(&mut game_menu),
            menu_action(M::LoadGame)
        );
        assert_eq!(
            MenuCommand::Settings.actions(&mut game_menu),
            menu_action(M::Settings)
        );
        assert_eq!(
            MenuCommand::AskLeave { desktop: true }.actions(&mut game_menu),
            menu_action(M::AskLeave(true))
        );
        assert_eq!(
            MenuCommand::CloseGameMenu.actions(&mut game_menu),
            menu_action(M::CloseGameMenu)
        );
        assert!(MenuCommand::SinglePlayer.actions(&mut game_menu).is_empty());
        assert!(MenuCommand::Leave.actions(&mut game_menu).is_empty());
        let mut main = menu_on(Screen::Main);
        assert_eq!(
            MenuCommand::SinglePlayer.actions(&mut main),
            menu_action(M::SinglePlayer)
        );
        assert_eq!(
            MenuCommand::Credits.actions(&mut main),
            menu_action(M::Credits)
        );
        assert_eq!(
            MenuCommand::Exit.actions(&mut main),
            menu_action(M::ExitAsked)
        );
        assert_eq!(
            MenuCommand::Settings.actions(&mut main),
            menu_action(M::Settings)
        );
        assert!(MenuCommand::SaveGame.actions(&mut main).is_empty());
        // The leave dialog's Yes goes where it asked.
        let desktop = Screen::Leave {
            desktop: true,
            over_main: false,
        };
        let title = Screen::Leave {
            desktop: false,
            over_main: false,
        };
        assert_eq!(
            MenuCommand::Leave.actions(&mut menu_on(desktop)),
            menu_action(M::Exit)
        );
        assert_eq!(
            MenuCommand::Leave.actions(&mut menu_on(title)),
            menu_action(M::ExitToTitle)
        );
        assert_eq!(
            MenuCommand::Stay.actions(&mut menu_on(title)),
            menu_action(M::StayInGame)
        );
        // In the game nothing of the menus is done.
        let mut none = menu_on(Screen::None);
        for entry in [MenuCommand::Settings, MenuCommand::Stay, MenuCommand::Back] {
            assert!(entry.actions(&mut none).is_empty());
        }
    }

    // spec: UI-MENU-5.1, UI-MENU-5.3 (save under a name, choose, load and delete from a project's screen)
    #[test]
    fn save_and_load_from_a_projects_screen() {
        use crate::ui::widgets::MenuAction as M;
        let mut save = menu_on(Screen::Save);
        assert_eq!(
            MenuCommand::Choose(1).actions(&mut save),
            menu_action(M::SelectSave(1))
        );
        assert!(MenuCommand::Choose(2).actions(&mut save).is_empty());
        assert!(
            MenuCommand::Delete.actions(&mut save).is_empty(),
            "none chosen"
        );
        assert_eq!(
            MenuCommand::Save {
                name: "My/Town: 2*".into()
            }
            .actions(&mut save),
            menu_action(M::WriteSave)
        );
        assert_eq!(save.save_name, "MyTown 2", "a name's restricted characters");
        assert!(MenuCommand::Save { name: "/:*".into() }
            .actions(&mut save)
            .is_empty());
        assert!(MenuCommand::Load.actions(&mut save).is_empty());
        assert_eq!(MenuCommand::Back.actions(&mut save), menu_action(M::Back));
        let mut load = menu_on(Screen::Load { in_game: true });
        assert!(
            MenuCommand::Load.actions(&mut load).is_empty(),
            "none chosen"
        );
        load.save_choice = 0;
        assert_eq!(
            MenuCommand::Load.actions(&mut load),
            menu_action(M::LoadSave)
        );
        assert_eq!(
            MenuCommand::Delete.actions(&mut load),
            menu_action(M::Delete(true))
        );
        assert!(MenuCommand::Save { name: "x".into() }
            .actions(&mut load)
            .is_empty());
        // The state lists the rows while a save or a load screen is open.
        assert_eq!(
            saves_of(&load),
            (vec!["first".to_owned(), "second".to_owned()], Some(0))
        );
        assert_eq!(
            saves_of(&save),
            (vec!["first".to_owned(), "second".to_owned()], None)
        );
        assert_eq!(saves_of(&menu_on(Screen::GameMenu)), (Vec::new(), None));
        // The game menu and the leave dialog are parts of their own.
        let ui = game_ui();
        let state = state_of(&Screen::GameMenu, true, &ui, now(1, false));
        assert_eq!(state.open, [InterfacePart::GameMenu]);
        let mut panels = vec![panel(PanelId::Menu)];
        leave_out(
            &mut panels,
            &[InterfacePart::GameMenu],
            &Screen::GameMenu,
            &ui,
        );
        assert!(panels.is_empty());
        let mut panels = vec![panel(PanelId::Menu)];
        let leave = Screen::Leave {
            desktop: false,
            over_main: true,
        };
        leave_out(&mut panels, &[InterfacePart::GameMenu], &leave, &ui);
        assert_eq!(panels.len(), 1);
        leave_out(&mut panels, &[InterfacePart::Leave], &leave, &ui);
        assert!(panels.is_empty());
    }
}
