//! Stand-ins for missing files (`docs/extending.md`, "A set of the
//! project's own"; not part of the original game): a file a set does not
//! have gives a plain stand-in and one line in the log, never a stop, and
//! the start ends with the list of what was stood in for, by kind and
//! count.
//!
//! What a stand-in is, by kind: an interface sheet a plain colour (its
//! buttons keep their size and take clicks), a font our own pixel font
//! (`s2_assets::pixel_font`), a model nothing drawn in its place, a
//! texture a flat colour, a sound silence, a text file its keys shown as
//! written, a table its entries left out (the drawing's defaults), the
//! rules' property scripts no rules (the map is shown, no game).

use bevy::prelude::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

/// What was missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// An interface sheet or picture (`gfx/*.dds`).
    Sheet,
    Font,
    /// A language file.
    Text,
    /// A model or motion (`.gr2`).
    Model,
    /// A texture or picture of the 3D view.
    Texture,
    Sound,
    /// A table (`.xml`, `.bin`) the drawing reads.
    Table,
    /// The rules' property scripts.
    Rules,
}

impl Kind {
    /// The kind's name in the log and the list.
    pub fn name(self) -> &'static str {
        match self {
            Self::Sheet => "interface sheets",
            Self::Font => "fonts",
            Self::Text => "text files",
            Self::Model => "models",
            Self::Texture => "textures",
            Self::Sound => "sounds",
            Self::Table => "tables",
            Self::Rules => "rules",
        }
    }

    /// The stand-in, in a player's words.
    fn stand_in(self) -> &'static str {
        match self {
            Self::Sheet => "a plain colour, its buttons still take clicks",
            Self::Font => "the pixel font",
            Self::Text => "the keys as written",
            Self::Model => "nothing drawn in its place, or its other version where there is one",
            Self::Texture => "a flat colour",
            Self::Sound => "silence",
            Self::Table => "its entries left out",
            Self::Rules => "no rules: the map is shown, no game",
        }
    }
}

/// The files stood in for, by kind, each once.
static NOTES: Mutex<BTreeMap<Kind, Vec<String>>> = Mutex::new(BTreeMap::new());

/// Note that `name` (a file or what was looked for) is missing: one line
/// in the log the first time, with why (`why`) and what stands in. Returns
/// whether it was new.
pub fn note(kind: Kind, name: &str, why: &str) -> bool {
    let mut notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    let list = notes.entry(kind).or_default();
    if list.iter().any(|n| n.eq_ignore_ascii_case(name)) {
        return false;
    }
    list.push(name.to_owned());
    drop(notes);
    if why.is_empty() {
        eprintln!("stand-in ({}): {name}: {}", kind.name(), kind.stand_in());
    } else {
        eprintln!(
            "stand-in ({}): {name}: {why}; {}",
            kind.name(),
            kind.stand_in()
        );
    }
    true
}

/// Whether `name` was noted as a missing file of `kind`.
#[cfg(test)]
pub fn noted(kind: Kind, name: &str) -> bool {
    let notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    notes
        .get(&kind)
        .is_some_and(|names| names.iter().any(|n| n.eq_ignore_ascii_case(name)))
}

/// The count of notes so far.
pub fn count() -> usize {
    let notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    notes.values().map(Vec::len).sum()
}

/// The list: one line per kind, its count and its first names.
pub fn list() -> Vec<String> {
    let notes = NOTES.lock().unwrap_or_else(|e| e.into_inner());
    list_of(&notes)
}

fn list_of(notes: &BTreeMap<Kind, Vec<String>>) -> Vec<String> {
    notes
        .iter()
        .filter(|(_, names)| !names.is_empty())
        .map(|(kind, names)| {
            let shown: Vec<&str> = names.iter().take(4).map(String::as_str).collect();
            let more = if names.len() > shown.len() {
                format!(", {} more", names.len() - shown.len())
            } else {
                String::new()
            };
            format!(
                "  {} {} ({}): {}{more}",
                names.len(),
                kind.name(),
                kind.stand_in(),
                shown.join(", ")
            )
        })
        .collect()
}

/// The count of stand-ins the list was last printed with.
static LISTED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// After a start or a map's load: once no new stand-in came for 60
/// frames, the list of every stand-in so far, when it grew since it was
/// last printed. The state: the count last seen, the quiet frames.
pub fn report(mut seen: Local<(usize, u32)>) {
    let now = count();
    if now != seen.0 {
        seen.0 = now;
        seen.1 = 0;
        return;
    }
    seen.1 += 1;
    if seen.1 >= 60 {
        print_list(now);
    }
}

/// The list once more when the program quits and it grew since it was
/// last printed (a run that quits early, a screenshot's).
pub fn report_at_exit(exit: MessageReader<AppExit>) {
    if !exit.is_empty() {
        print_list(count());
    }
}

fn print_list(now: usize) {
    use std::sync::atomic::Ordering;
    if LISTED.swap(now, Ordering::Relaxed) == now {
        return;
    }
    eprintln!("stand-ins so far ({now}):");
    for line in list() {
        eprintln!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: none (the stand-ins' list, docs/extending.md "A set of the project's own")
    #[test]
    fn each_file_is_noted_once_and_listed_by_kind() {
        let mut notes = BTreeMap::new();
        notes.insert(Kind::Sheet, vec!["a.dds".to_owned(), "b.dds".to_owned()]);
        notes.insert(
            Kind::Sound,
            ["1", "2", "3", "4", "5", "6"].map(String::from).to_vec(),
        );
        let list = list_of(&notes);
        assert_eq!(
            list[0],
            "  2 interface sheets (a plain colour, its buttons still take clicks): a.dds, b.dds"
        );
        assert_eq!(list[1], "  6 sounds (silence): 1, 2, 3, 4, 2 more");
        assert!(note(Kind::Table, "standin-test.xml", "not found"));
        assert!(!note(Kind::Table, "STANDIN-TEST.xml", "not found"));
    }
}
