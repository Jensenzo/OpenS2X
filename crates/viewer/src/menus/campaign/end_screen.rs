//! The end screens of a mission: the victory's and the defeat's (CAM-3.6).

use super::{book_title, target_text, EndScreen};
use crate::render::models3d;
use crate::ui::widgets::{self, Global};
use crate::ui::widgets::{Action, Atlas, Font, MenuAction, Panel, PanelId, Widget, WHITE};
use bevy::prelude::*;
use s2_assets::lang::Texts;
use s2_sim::mission::LossReason;
use s2_sim::World;

/// The colour of an end screen row's label: the player's colour (GFX-OBJ-2.11)
/// as a text colour (CAM-3.6a).
pub fn label_colour(player: s2_sim::PlayerId) -> [u8; 3] {
    models3d::player_colour(player).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The end screen of a free game (CAM-3.6a).
#[expect(clippy::too_many_lines)]
pub fn end_panel(
    texts: &Texts,
    screen: [f32; 2],
    end: EndScreen,
    world: &World,
    title: &str,
    player_name: &str,
) -> Panel {
    // The book's frame `uiBriefing` (0, 0, 728 x 568) is centred on the screen. On
    // it stand the book's title, which is the text of the map's name (CAM-1.3c),
    // the result `!VICTORY` or `!DEFEAT`, 25 px lower its reason, and one row per
    // player from (140, 190), 25 px apart: `Player #n` in the player's colour, his
    // name, his team and his own result, brighter while he is in the game.
    // `!Statistics` opens the statistics window over the end screen; `!CONTINUE` is
    // disabled on a defeat and after a portal victory (CAM-3.5).
    //
    // The name is the human's profile name, or the interface text `!AI` for every
    // computer player. Only the game's players have a row: a closed slot makes
    // none, and the rows close up and keep their slot's number (CAM-3.6a T20b).
    //
    // The spec gives the points of the result lines only; centring the lines on
    // them is ours.
    const SIZE: [f32; 2] = [728.0, 568.0];
    const TITLE: [u8; 3] = [254, 239, 124];
    const IN_GAME: [u8; 3] = [255, 255, 155];
    const DEFEATED: [u8; 3] = [190, 190, 90];
    let o = [
        ((screen[0] - SIZE[0]) / 2.0).floor(),
        ((screen[1] - SIZE[1]) / 2.0).floor(),
    ];
    let mut p = Panel::new(PanelId::Book, o);
    p.sprite(Atlas::Book, [0, 0, 728, 568], [0.0, 0.0]);
    let centred = |p: &mut Panel, text: String, font: Font, at: [f32; 2], colour: [u8; 3]| {
        let line = match font {
            Font::Heading => 12.0,
            _ => 16.0,
        };
        p.centred_text(text, font, [at[0], at[1] - line / 2.0], colour);
    };
    centred(
        &mut p,
        book_title(texts, title).to_uppercase(),
        Font::Big,
        [374.0, 74.0],
        TITLE,
    );
    let local = world.local_player();
    let (result, reason) = match end {
        EndScreen::Victory(value) => ("!VICTORY", target_text(value)),
        EndScreen::Defeat => (
            "!DEFEAT",
            match world.outcome(local) {
                Some(s2_sim::Outcome::Lost {
                    reason: LossReason::MissionNotCompleted,
                    ..
                }) => "!Mission not completed",
                _ => "!Castle destroyed!",
            },
        ),
    };
    centred(
        &mut p,
        texts.get(result).to_owned(),
        Font::Outlined,
        [374.0, 110.0],
        WHITE,
    );
    centred(
        &mut p,
        texts.get(reason).to_owned(),
        Font::Dark,
        [374.0, 135.0],
        [0, 0, 0],
    );
    for (k, &player) in world.players().iter().take(8).enumerate() {
        let y = 190.0 + 25.0 * k as f32;
        // As the original shows it: "Player #n:", with a colon, in the player's
        // colour.
        p.text(
            format!("Player #{}:", player.0 + 1),
            Font::Outlined,
            [140.0, y],
            label_colour(player),
        );
        let name = if player == local {
            player_name
        } else {
            texts.get("!AI")
        };
        p.text(name.to_owned(), Font::Dark, [230.0, y], [0, 0, 0]);
        if let Some(team) = world.team_of(player) {
            p.text(
                texts
                    .get(&format!("!Team {}", i32::from(team) + 1))
                    .to_owned(),
                Font::Outlined,
                [400.0, y],
                WHITE,
            );
        }
        let (own, colour) = match world.outcome(player) {
            Some(s2_sim::Outcome::Won { .. }) => (Some("!VICTORY"), IN_GAME),
            Some(s2_sim::Outcome::Lost { .. }) => (Some("!DEFEAT"), DEFEATED),
            None => (None, IN_GAME),
        };
        if let Some(own) = own {
            p.text(
                texts.get(own).to_owned(),
                Font::Outlined,
                [500.0, y],
                colour,
            );
        }
    }
    // CAM-3.6a: the end screen's bar; a disabled one keeps its face (darker)
    // and its label's colour.
    let end_button = |p: &mut Panel, text: &str, y: f32, action: Action, enabled: bool| {
        p.widgets.push(Widget::BarButton {
            text: texts.get(text).to_owned(),
            font: Font::Body,
            at: [300.0, y],
            bar: widgets::END_BAR,
            raise: 0.0,
            action,
            enabled,
        });
    };
    end_button(
        &mut p,
        "!EXIT MAP",
        467.0,
        Action::Menu(MenuAction::EndExit),
        true,
    );
    // CAM-3.6a: Statistics opens the ordinary statistics window (UI-GAME-8.5a,
    // on the series kept) over the end screen, which stays behind it; the
    // window's close button returns to the end screen.
    end_button(
        &mut p,
        "!Statistics",
        445.0,
        Action::OpenGlobal(Global::Statistics(0)),
        true,
    );
    // A portal victory has left the game (CAM-3.5); a defeat cannot go on (the
    // button keeps its label's colour, no hover, no click).
    let continues = !matches!(end, EndScreen::Victory(4) | EndScreen::Defeat);
    end_button(
        &mut p,
        "!CONTINUE",
        489.0,
        Action::Menu(MenuAction::EndContinue),
        continues,
    );
    p
}
