//! The players' messages.

use super::{Message, MESSAGE_TICKS};
use crate::grid::Point;
use crate::{PlayerId, World};

/// UI-GAME-11.1: the messages not added again while one of the same text
/// is shown for the same field (the found messages start with "Found").
fn kept_single(text: &str) -> bool {
    text == "Lost Territory." || refreshed(text)
}

/// UI-GAME-11.1: the kept-single messages whose timer is reset to 600 when
/// they come again ("Lost Territory." is not).
fn refreshed(text: &str) -> bool {
    text.starts_with("Found ") || matches!(text, "No resources found." | "Building without worker.")
}

impl World {
    /// ECO-REQ-3.8, UI-GAME-11.1: a message; for the kinds kept single,
    /// not while the player has one with the same text for the same field
    /// shown still: that one's timer is reset to 600 units instead (not
    /// for "Lost Territory.", which stays as it is; UI-GAME T36b).
    pub(crate) fn message(&mut self, player: PlayerId, at: Point, text: &'static str) {
        let now = self.tick;
        let building = self.building_at(at).map(|b| b.building_type);
        let shown = self.messages.iter_mut().find(|m| {
            kept_single(text) && m.player == player && m.at == at && m.text == text && m.until > now
        });
        match shown {
            Some(message) => {
                if refreshed(text) {
                    message.until = now + MESSAGE_TICKS;
                }
            }
            None => self.messages.push(Message {
                tick: now,
                player,
                at,
                text,
                until: now + MESSAGE_TICKS,
                building,
                ship: None,
            }),
        }
    }

    /// UI-GAME-11.1, 4.5 c: a message naming ship `ship` (its name follows
    /// the text in the row).
    pub(crate) fn ship_message(
        &mut self,
        player: PlayerId,
        at: Point,
        text: &'static str,
        ship: usize,
    ) {
        let now = self.tick;
        self.messages.push(Message {
            tick: now,
            player,
            at,
            text,
            until: now + MESSAGE_TICKS,
            building: self.building_at(at).map(|b| b.building_type),
            ship: u32::try_from(ship).ok(),
        });
    }
}
