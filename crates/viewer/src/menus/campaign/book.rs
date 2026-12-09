//! The mission's book: the briefing and the victory book with its
//! debriefing (CAM-1.3, CAM-3.6).

use super::{text, Book, EndScreen};
use crate::menus::menu::dialog_button;
use crate::ui::widgets;
use crate::ui::widgets::{Action, Atlas, Font, Hover, MenuAction, Panel, PanelId, Widget, WHITE};
use bevy::prelude::*;
use s2_assets::lang::Texts;

/// CAM-1.3c: the book's title is the map's name used as a key of the interface
/// texts (`campaign01` gives `Mission 1`, shown in capitals); the key is the
/// map's name as written, else in small letters (the file's); a map without a
/// key shows its name (medium, CAM-1.3c).
pub(crate) fn book_title(texts: &Texts, name: &str) -> String {
    texts
        .entry(name)
        .or_else(|| texts.entry(&name.to_ascii_lowercase()))
        .unwrap_or(name)
        .to_owned()
}

/// The book dialog of a mission's briefing, and the victory and defeat books
/// (CAM-1.3c, CAM-3.6, CAM-3.6b).
#[expect(clippy::too_many_lines)]
pub fn book_panel(texts: &Texts, screen: [f32; 2], book: &Book) -> Panel {
    // CAM-1.3c: the book dialog: the frame `uiBriefing` (0, 0, 728 x 568) drawn 1:1,
    // centred, no close button; the title (the map's name's text, `font_big_white`
    // in (254, 239, 124)) centred on (264, 74); the strips `uiBriefing` (8, 568) 248
    // x 8 at (142, 100) and (142, 405); the page picture (201, 30) 512 x 512; the
    // page text from (150, 120), 230 wide, `dark_system` black; the page arrows at
    // (210, 430) and (300, 430) with the label `<page>/<pages>` centred on (267,
    // 442); CONTINUE (190, 465). CAM-3.6b: the victory book has the title VICTORY,
    // the target's text centred under it on (264, 91), the debriefing pages,
    // CONTINUE (play goes on) and EXIT MAP (190, 487); CAM-3.6: the defeat screen
    // has no CONTINUE, arrows or label, its text centred on (260, 90) in
    // `light_system_outlined` and EXIT MAP.
    const SIZE: [f32; 2] = [728.0, 568.0];
    const TITLE: [u8; 3] = [254, 239, 124];
    let o = [
        ((screen[0] - SIZE[0]) / 2.0).floor(),
        ((screen[1] - SIZE[1]) / 2.0).floor(),
    ];
    let mut p = Panel::new(PanelId::Book, o);
    p.sprite(Atlas::Book, [0, 0, 728, 568], [0.0, 0.0]);
    let picture = book.picture.as_deref().and_then(widgets::picture);
    if let Some(atlas) = picture {
        p.sized(atlas, [0, 0, 512, 512], [201.0, 30.0], [512.0, 512.0]);
    }
    for y in [100.0, 405.0] {
        p.sprite(Atlas::Book, [8, 568, 248, 8], [142.0, y]);
    }
    let centred = |p: &mut Panel, text: String, font: Font, at: [f32; 2], colour: [u8; 3]| {
        let line = match font {
            Font::Heading => 12.0,
            _ => 16.0,
        };
        p.centred_text(text, font, [at[0], at[1] - line / 2.0], colour);
    };
    let defeat = book.end == Some(EndScreen::Defeat);
    match book.end {
        Some(EndScreen::Victory(value)) => {
            centred(
                &mut p,
                texts.get("!VICTORY").to_uppercase(),
                Font::Big,
                [264.0, 74.0],
                TITLE,
            );
            centred(
                &mut p,
                texts.get(target_text(value)).to_owned(),
                Font::Body,
                [264.0, 91.0],
                WHITE,
            );
        }
        Some(EndScreen::Defeat) => {
            // CAM-3.6c: the book's own title, the `!DEFEAT` label at (260, 90)
            // in `light_system_outlined` (centred on it, as the title is; the
            // spec gives the point only), and the lost text in the book's text
            // box.
            centred(
                &mut p,
                book_title(texts, &book.title).to_uppercase(),
                Font::Big,
                [264.0, 74.0],
                TITLE,
            );
            centred(
                &mut p,
                texts.get("!DEFEAT").to_owned(),
                Font::Outlined,
                [260.0, 90.0],
                WHITE,
            );
            p.paragraph(
                texts.get("!You have lost the Map!").to_owned(),
                Font::Dark,
                [150.0, 120.0],
                230.0,
            );
        }
        None => centred(
            &mut p,
            book_title(texts, &book.title).to_uppercase(),
            Font::Big,
            [264.0, 74.0],
            TITLE,
        ),
    }
    if let Some(key) = book.pages.get(book.page) {
        p.paragraph(text(texts, key), Font::Dark, [150.0, 120.0], 230.0);
    }
    if !defeat {
        let pages = book.pages.len();
        let arrow = |p: &mut Panel, x: u32, at: f32, d: i32, enabled: bool, tip: &str| {
            p.widgets.push(Widget::Button {
                atlas: Atlas::Elements0,
                rect: [x, 376, 24, 24],
                hover: Hover::Swap([x + 64, 376]),
                pressed: Hover::Swap([x + 64, 376]),
                at: [at, 430.0],
                size: None,
                tooltip: Some(texts.get(tip).to_owned()),
                action: Action::Menu(MenuAction::BookPage(d)),
                enabled,
                selected: false,
            });
        };
        arrow(&mut p, 8, 210.0, -1, book.page > 0, "!Previous Page.");
        arrow(&mut p, 40, 300.0, 1, book.page + 1 < pages, "!Next Page.");
        let label = if pages == 0 {
            "-/-".to_owned()
        } else {
            format!("{}/{}", book.page + 1, pages)
        };
        centred(&mut p, label, Font::Dark, [267.0, 442.0], [0, 0, 0]);
        let close = if book.end.is_some() {
            MenuAction::EndContinue
        } else {
            MenuAction::CloseBook
        };
        dialog_button(
            &mut p,
            texts.get("!CONTINUE").to_owned(),
            [190.0, 465.0],
            close,
            true,
        );
    }
    if book.end.is_some() {
        // CAM-3.6c: on the defeat screen EXIT MAP is moved to CONTINUE's
        // place (190, 465); the victory book keeps it at (190, 487).
        let y = if defeat { 465.0 } else { 487.0 };
        dialog_button(
            &mut p,
            texts.get("!EXIT MAP").to_owned(),
            [190.0, y],
            MenuAction::EndExit,
            true,
        );
    }
    p
}

/// The target's text of a victory with map value `value` (CAM-3.6).
pub(super) fn target_text(value: u8) -> &'static str {
    match value {
        1 => "!You have destroyed all enemies!",
        2 => "!You have conquered the map!",
        3 => "!You have enough Coins in your depots!",
        _ => "!You have reached the magic gate!",
    }
}
