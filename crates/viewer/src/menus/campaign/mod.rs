//! Campaign, missions and tutorial in the interface
//! (`specs/CAM-campaign-missions.md`): the mission script's book dialog
//! and debriefing (CAM-1.3), the end screens (CAM-3.6), the campaign menu
//! and its unlock chain (CAM-4), and the tutorial's step engine with its
//! pointer (CAM-5). The script itself runs in `s2_rules::mission`; its
//! commands go to the simulation like the player's.
//!
//! The book, the victory book, the defeat and end screens and the tutorial
//! window are laid out by CAM-1.3c, 3.6, 3.6a to 3.6c and 5.3 (Q-187 e, f);
//! what is still open is in `docs/stand-ins.md` (Missions).

use bevy::prelude::*;
use s2_assets::lang::Texts;
use s2_rules::mission::{MissionScript, ScriptEvent};
use s2_sim::mission::{LossReason, MissionEvent};
use s2_sim::{PlayerId, World};

use crate::menus::menu::Screen;
use crate::menus::settings::Settings;
use crate::ui::widgets::{Action, Atlas, Font, Hover, MenuAction, Panel, PanelId, Widget, WHITE};

mod book;
mod end_screen;
mod tutorial;

pub use book::*;
pub use end_screen::*;
pub use tutorial::*;

/// CAM-4.1
pub const MISSIONS: u8 = 10;

/// The map name (and settings key) of mission `n` (CAM-4.1, 1 to 10).
pub fn mission_name(n: u8) -> String {
    format!("campaign{n:02}")
}

/// CAM-4.2: mission 1 always; mission n + 1 when missions 1 to n are
/// completed, in order.
pub fn unlocked(settings: &Settings, n: u8) -> bool {
    (1..n).all(|m| settings.completed(&mission_name(m)))
}

/// CAM-4.2: where mission n's button sits on the campaign picture
/// (1024 x 768 space).
const MISSION_BUTTONS: [[f32; 2]; 10] = [
    [300.0, 187.0],
    [465.0, 187.0],
    [594.0, 309.0],
    [551.0, 490.0],
    [455.0, 589.0],
    [200.0, 510.0],
    [150.0, 333.0],
    [322.0, 460.0],
    [345.0, 302.0],
    [457.0, 379.0],
];

/// The script of the game being played: a Lua state, kept on the main
/// thread.
#[derive(Default)]
pub struct MissionScriptRes(pub Option<MissionScript>);

/// The book dialog (CAM-1.3): its pages (text keys), the picture, the page
/// on screen. A debriefing book leads to the campaign menu when closed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Book {
    pub pages: Vec<String>,
    pub picture: Option<String>,
    pub page: usize,
    pub debriefing: bool,
    /// CAM-1.3c: the map's name, the key of the book's title (`book_title`).
    pub title: String,
    /// The victory book or the defeat screen of a campaign mission, made on the
    /// book dialog (CAM-3.6b, 3.6).
    pub end: Option<EndScreen>,
}

/// The end screen (CAM-3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndScreen {
    /// The map completed with this value (1 to 4).
    Victory(u8),
    Defeat,
}

/// What the interface shows of the mission.
#[derive(Resource, Debug, Clone, Default)]
pub struct MissionUi {
    /// The map's name and kind (CAM-1.1: 1 campaign, 2 tutorial).
    pub map: String,
    /// CAM-1.3c: the map's name, the book's title's key (`book_title`).
    pub title: String,
    pub kind: u8,
    pub target: u8,
    pub book: Option<Book>,
    /// CAM-1.3 `addDebriefing`, `addExtro`, `createLetter`.
    pub debriefing: Vec<String>,
    pub extro: Vec<String>,
    pub letters: Vec<String>,
    pub end: Option<EndScreen>,
    /// The map was completed this game, not yet acknowledged (CAM-3.5).
    pub completed: Option<u8>,
    pub tutorial: Option<Tutorial>,
    /// A notice for the player (a defeated computer player, a script
    /// error), shown in the message box.
    pub notice: Option<String>,
    /// The script's variables as of the last tick, which a save keeps
    /// (FMT-SAV-3.12).
    pub script_variables: Vec<(String, u32)>,
}

impl MissionUi {
    pub fn new(map: &str, kind: u8, target: u8) -> Self {
        let tutorial = (kind == 2)
            .then(|| lesson_of(map).map(Tutorial::new))
            .flatten();
        Self {
            map: map.to_owned(),
            kind,
            target,
            tutorial,
            ..Self::default()
        }
    }

    /// The script's requests for the interface (CAM-1.3). The book dialog
    /// is modal: an `openBookDialog` while one is open, and the pages and
    /// picture that follow it, are ignored (CAM-1.2: the briefing opens once
    /// though the script asks for it every tick of its second).
    pub fn apply(&mut self, events: Vec<ScriptEvent>) {
        let mut ignoring = false;
        for event in events {
            match event {
                ScriptEvent::OpenBook(key) => {
                    ignoring = self.book.is_some();
                    if !ignoring {
                        self.book = Some(Book {
                            pages: vec![key],
                            title: self.title.clone(),
                            ..Book::default()
                        });
                    }
                }
                ScriptEvent::AddPage(key) if !ignoring => {
                    if let Some(b) = self.book.as_mut() {
                        b.pages.push(key);
                    }
                }
                ScriptEvent::AddPicture(name) if !ignoring => {
                    if let Some(b) = self.book.as_mut() {
                        b.picture = Some(name);
                    }
                }
                ScriptEvent::AddDebriefing(key) => self.debriefing.push(key),
                ScriptEvent::AddExtro(key) => self.extro.push(key),
                ScriptEvent::Letter(key) => self.letters.push(key),
                ScriptEvent::Warning(w) => warn!("mission script: {w}"),
                ScriptEvent::PlayerColor { .. }
                | ScriptEvent::Command(_)
                | ScriptEvent::AddPage(_)
                | ScriptEvent::AddPicture(_) => {}
            }
        }
    }

    /// CAM-3.5: a map completed in this game is recorded in the player's
    /// settings and acknowledged; true when it is new, for the caller to write
    /// the profile file.
    pub fn record_completed(&mut self, settings: &mut Settings) -> bool {
        if self.completed.take().is_none() {
            return false;
        }
        settings.mark_completed(&self.map);
        settings.acknowledge(&self.map);
        true
    }

    /// CAM-3.6: EXIT MAP on the end screen or at a lesson's end: a campaign
    /// victory leads through its debriefing (CAM-1.3, Q-187 f) to the campaign
    /// menu, anything else to the main menu. `None` while the debriefing book
    /// holds the player in the game's screen.
    pub fn exit_map(&mut self) -> Option<Screen> {
        let won = matches!(self.end, Some(EndScreen::Victory(_)));
        // CAM-3.6b: the victory book showed the debriefing already.
        let shown = self.book.as_ref().is_some_and(|b| b.end.is_some());
        self.end = None;
        self.tutorial = None;
        if won && self.kind == 1 && !shown && !self.debriefing.is_empty() {
            self.book = Some(Book {
                pages: std::mem::take(&mut self.debriefing),
                picture: None,
                page: 0,
                debriefing: true,
                title: self.title.clone(),
                end: None,
            });
            return None;
        }
        self.book = None;
        Some(if won && self.kind == 1 {
            Screen::Campaign
        } else {
            Screen::Main
        })
    }

    /// CAM-1.3: the book's CONTINUE: the book closes; closing a debriefing
    /// leads to the campaign menu (Q-187 f).
    pub fn close_book(&mut self) -> Option<Screen> {
        self.book
            .take()
            .filter(|b| b.debriefing)
            .map(|_| Screen::Campaign)
    }

    /// The mission's results of the last step (CAM-3.2 to 3.5).
    pub fn results(&mut self, events: &[MissionEvent], player: PlayerId) {
        for e in events {
            match *e {
                MissionEvent::Completed { value } => {
                    self.completed = Some(value);
                    self.end = Some(EndScreen::Victory(value));
                    // CAM-3.6b: a campaign mission shows the victory book:
                    // its debriefing pages, the won picture.
                    if self.kind == 1 {
                        self.book = Some(Book {
                            pages: self.debriefing.clone(),
                            picture: Some("ui_briefing_screen_won".into()),
                            title: self.title.clone(),
                            end: self.end,
                            ..Book::default()
                        });
                    }
                }
                MissionEvent::Lost { player: p, reason } if p == player => {
                    if self.end.is_none() {
                        self.end = Some(EndScreen::Defeat);
                        // CAM-3.6, 1.3c: a campaign mission's defeat screen
                        // is made on the book dialog.
                        if self.kind == 1 {
                            self.book = Some(Book {
                                picture: Some("ui_briefing_screen_lost".into()),
                                title: self.title.clone(),
                                end: self.end,
                                ..Book::default()
                            });
                        }
                    }
                    let _ = reason;
                }
                // CAM-3.2: the human hears of a defeated computer player.
                MissionEvent::Lost {
                    player: p,
                    reason: LossReason::CastleDestroyed,
                } => self.notice = Some(format!("DEFEAT Player {} (#{})", p.0 + 1, p.0)),
                MissionEvent::Lost { .. } | MissionEvent::Won { .. } => {}
            }
        }
    }
}

/// One tick's script calls and results, after `world` stepped: the
/// commands are submitted for the next tick.
pub fn after_step(world: &mut World, script: &MissionScriptRes, ui: &mut MissionUi) {
    if let Some(s) = &script.0 {
        match s.after_step(world) {
            Ok(events) => {
                let rest = s2_rules::mission::submit(world, events);
                ui.apply(rest);
            }
            Err(e) => ui.notice = Some(format!("mission script: {e}")),
        }
    }
    ui.results(world.mission_events(), crate::game::PLAYER);
}

/// A text key of the briefings or tutorial files, `\n` kept for wrapping.
fn text<'a>(texts: &'a Texts, key: &'a str) -> &'a str {
    texts.entry(key).unwrap_or(key)
}

/// The 1024 x 768 reference space centred on the screen.
fn origin(screen: [f32; 2]) -> [f32; 2] {
    [
        ((screen[0] - 1024.0) / 2.0).floor(),
        ((screen[1] - 768.0) / 2.0).floor(),
    ]
}

/// A menu text button: the 208 x 32 bar with its label centred, raised by 0.003
/// of the 768 px menu height (UI-MENU-1.4).
fn text_button(p: &mut Panel, text: String, at: [f32; 2], action: MenuAction, enabled: bool) {
    p.widgets.push(Widget::BarButton {
        text,
        font: Font::Big,
        at,
        bar: crate::ui::widgets::MENU_BAR,
        raise: 0.003 * 768.0,
        action: Action::Menu(action),
        enabled,
    });
}

/// UI-MENU-1.7: the markers of the missions that may be played (CAM-4.2:
/// mission 1, and n + 1 once n is won): mission, top-left (the island
/// point minus (22, 75), panel space) and whether it is won (a gold eagle;
/// the one still to win is silver).
pub fn mission_markers(settings: &Settings) -> Vec<(u8, [f32; 2], bool)> {
    (1..=MISSIONS)
        .filter(|&n| unlocked(settings, n))
        .map(|n| {
            let [x, y] = MISSION_BUTTONS[usize::from(n - 1)];
            (
                n,
                [x - 22.0, y - 75.0],
                settings.completed(&mission_name(n)),
            )
        })
        .collect()
}

/// UI-MENU-1.7: the campaign page: `uicampaign` (the sea map with the islands I
/// to X and the empty scroll), the single-player scroll of 1.5 with CAMPAIGN
/// pressed, an SPQR eagle (64 x 90, `uiElements0`) on each island whose mission
/// may be played, silver for the one to win and gold for those won; the hovered
/// marker's `campaign<nn>_dsc` in the box at the map's lower left; a click
/// starts the mission.
pub fn campaign_menu(
    menu: &crate::menus::menu::MenuState,
    texts: &Texts,
    screen: [f32; 2],
) -> Panel {
    let o = origin(screen);
    let mut p = Panel::new(PanelId::Menu, [0.0, 0.0]);
    crate::menus::menu::background(&mut p, screen);
    p.sized(Atlas::Campaign, [0, 0, 1024, 768], o, [1024.0, 768.0]);
    crate::menus::menu::single_player_scroll(
        &mut p,
        texts,
        o,
        MenuAction::Campaign,
        crate::menus::menu::continue_save(menu).is_some(),
    );
    for (n, [x, y], won) in mission_markers(&menu.settings) {
        let sx = if won { 798 } else { 678 };
        p.widgets.push(Widget::Button {
            atlas: Atlas::Elements0,
            rect: [sx, 20, 64, 90],
            hover: Hover::Swap([sx, 156]),
            pressed: Hover::None,
            at: [o[0] + x, o[1] + y],
            size: None,
            tooltip: None,
            action: Action::Menu(MenuAction::StartMission(n)),
            enabled: true,
            selected: false,
        });
    }
    if let Some(Action::Menu(MenuAction::StartMission(n))) = &menu.hovered {
        if let Some(dsc) = texts.entry(&format!("{}_dsc", mission_name(*n))) {
            p.widgets.push(Widget::Paragraph {
                text: dsc.to_owned(),
                font: Font::Dark,
                at: [o[0] + 116.0, o[1] + 596.0],
                width: 268.0,
                colour: WHITE,
                align: crate::ui::widgets::Align::TopLeft,
            });
        }
    }
    p
}

/// UI-MENU-1.6: the tutorial page: the single-player scroll with TUTORIAL
/// pressed; the left sheet on `uiDesktop1` with the strip of four lesson
/// medallions at (210, 215) and, right of each, `!Lesson k` at (290, 240 + 70
/// (k - 1)) under its `!Info k` caption (15 px above). The language files spell
/// the keys without a space (`!Lesson1`, `!Info1`).
pub fn tutorial_menu(texts: &Texts, screen: [f32; 2], can_continue: bool) -> Panel {
    let mut p = Panel::new(crate::ui::widgets::PanelId::Menu, [0.0, 0.0]);
    crate::menus::menu::background(&mut p, screen);
    let o = origin(screen);
    p.sized(Atlas::Desktop1, [0, 0, 1024, 768], o, [1024.0, 768.0]);
    crate::menus::menu::single_player_scroll(&mut p, texts, o, MenuAction::Tutorial, can_continue);
    p.sprite(
        Atlas::Elements0,
        [936, 520, 80, 280],
        [o[0] + 210.0, o[1] + 215.0],
    );
    for k in 1..=4u8 {
        let y = o[1] + 240.0 + 70.0 * f32::from(k - 1);
        p.text(
            texts.get(&format!("!Info{k}")),
            Font::Dark,
            [o[0] + 290.0, y - 15.0],
            [255, 255, 255],
        );
        text_button(
            &mut p,
            texts.get(&format!("!Lesson{k}")).to_owned(),
            [o[0] + 290.0, y],
            MenuAction::StartLesson(k),
            true,
        );
    }
    p
}

/// The mission panels of the frame (book, end screen, tutorial window).
pub fn panels(
    mission: &MissionUi,
    texts: &Texts,
    screen: [f32; 2],
    world: &World,
    player_name: &str,
) -> Vec<Panel> {
    let mut out = Vec::new();
    if let Some(t) = &mission.tutorial {
        out.push(tutorial_panel(texts, screen, t));
    }
    // CAM-3.6b: a campaign mission's victory and defeat are books.
    if let Some(book) = mission.book.as_ref().filter(|b| b.end.is_some()) {
        out.push(book_panel(texts, screen, book));
    } else if let Some(end) = mission.end {
        out.push(end_panel(
            texts,
            screen,
            end,
            world,
            &mission.title,
            player_name,
        ));
    } else if let Some(book) = &mission.book {
        out.push(book_panel(texts, screen, book));
    }
    out
}

#[cfg(test)]
mod tests;
