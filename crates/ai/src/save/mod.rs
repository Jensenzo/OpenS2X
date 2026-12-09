//! The game's own save files, the format (UI-MENU-5, FMT-SAV-5;
//! `docs/snapshot.md`). The program's use of them, when and under which
//! name, is the viewer's (`s2_viewer::game::save`).
//!
//! FMT-SAV describes the original's `.sav`, which `s2_assets::sav` reads
//! and nothing here writes. A game of ours is saved as our snapshot with a
//! header the program needs to show it again: the map, the computer
//! players' slots, the mission's interface.
//!
//! ```text
//! "s2-save\0", save format (VERSION), world format (s2_sim::snap::VERSION)
//! map, tick, world hash, AI hash, slots, mission (with the script's
//! variables, FMT-SAV-3.12), mark (from save format 2: the project and its
//! rules overlays, empty for s2-reborn)
//! the world (World::snapshot), then whether there is an AI and its state
//! (from save format 3) a CRC-32 of every byte before it, 4 bytes, little end first
//! ```
//!
//! **A save loads in every later version**: the first supported are save
//! format 1 with world format 65, and `tests/saves` holds a fixture of every
//! supported format, which must load and play on (`docs/snapshot.md`,
//! "Changing the format"). A later header field is read only from the save
//! format it came with (`if save >= 2 { .. }` in [`read_header`]).

use std::fmt;
use std::path::{Path, PathBuf};

use s2_sim::snap::{Reader, Writer};
use s2_sim::{PlayerId, World};

/// The first bytes of a save file of ours.
pub const MAGIC: &[u8; 8] = b"s2-save\0";
/// The save format this build writes (of the header; the world and the
/// computer players have [`s2_sim::snap::VERSION`]). This build reads every
/// one from 1 on. 2: the header's [`SaveMark`]. 3: the file ends with a
/// CRC-32 of every byte before it ([`crc32`]).
pub const VERSION: u64 = 3;

/// CRC-32 (IEEE 802.3, the zlib one: polynomial 0xEDB88320 reflected,
/// starting and ending with all bits flipped) of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut table = [0u32; 256];
        let mut i = 0;
        while i < 256 {
            let mut c = i as u32;
            let mut k = 0;
            while k < 8 {
                c = if c & 1 != 0 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
                k += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    };
    let mut c = !0u32;
    for &b in bytes {
        c = TABLE[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

/// The bytes a save's reader reads: from save format 3 on, all but the
/// checksum at the end, which must match them.
fn checked_body(bytes: &[u8]) -> Result<&[u8], LoadError> {
    let mut r = Reader::new(bytes);
    if r.raw(MAGIC.len()).ok() != Some(&MAGIC[..]) {
        return Err(LoadError::NotOurs);
    }
    let save = r.u64()?;
    let world = r.u64()?;
    // Another version (or format 1 and 2, which have no checksum): the
    // header's check names it.
    let formats = u64::from(s2_sim::snap::OLDEST)..=u64::from(s2_sim::snap::VERSION);
    if !(3..=VERSION).contains(&save) || !formats.contains(&world) {
        return Ok(bytes);
    }
    let Some(split) = bytes.len().checked_sub(4) else {
        return Err(LoadError::Broken("cut short before its checksum".into()));
    };
    let (body, sum) = bytes.split_at(split);
    let sum = u32::from_le_bytes(sum.try_into().expect("4 bytes"));
    if crc32(body) != sum {
        return Err(LoadError::Broken(
            "its checksum does not match its bytes (changed on the disk or cut short)".into(),
        ));
    }
    Ok(body)
}
/// The extension of our save files, beside the original's `.sav`.
pub const EXTENSION: &str = "s2save";

/// What the program keeps of a game besides the world and the computer
/// players.
#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    /// The file the game's map came from (an `.s2m`, or the original's
    /// save it was continued from); found again by its name without the
    /// extension among the install's maps when it is not there.
    pub map: String,
    pub tick: u64,
    /// `World::state_hash` and `AiSystem::state_hash` when saved: a load
    /// that gives other hashes is not the game that was saved.
    pub world_hash: u64,
    pub ai_hash: Option<u64>,
    /// The computer players, `(slot, profile)`.
    pub slots: Vec<(PlayerId, u8)>,
    pub mission: SavedMission,
    /// Who wrote the game: the project and its rules overlays (empty for
    /// s2-reborn, and for a save of format 1, which had none).
    pub mark: SaveMark,
}

/// The program a save was written by, beyond its version
/// (`docs/extending.md`, "Saves"): a project built on
/// s2-reborn and the rules overlays it played with, each by its name and
/// [`text_hash`] of its code, in the order they ran. A game is only loaded
/// by a program of the same mark ([`read_as`]): with other overlays it would
/// play on with other rules. Empty (the default) for s2-reborn.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveMark {
    /// The project's name; empty for s2-reborn.
    pub project: String,
    /// The rules overlays: (name, [`text_hash`] of the code); then the
    /// scripts of the project's folders ([`with_scripts`](Self::with_scripts)).
    pub overlays: Vec<(String, u64)>,
}

impl SaveMark {
    /// The mark of a program named `project` (none: s2-reborn) running
    /// with `overlays`.
    pub fn of(project: Option<&str>, overlays: &[s2_rules::Overlay]) -> Self {
        Self {
            project: project.unwrap_or_default().to_owned(),
            overlays: overlays
                .iter()
                .map(|o| (o.name.clone(), text_hash(&o.code)))
                .collect(),
        }
    }

    /// The mark with the scripts of `dir`'s folders of a project
    /// ([`s2_assets::GameDir::project_folders`]: the content set and the
    /// asset folders): every `.lua` file there takes the place of the
    /// install's of the same path, so it is part of the rules a game is
    /// played with. Each as `script <path>` (below its folder, `/`, small
    /// letters) and [`text_hash`] of the file, the folders in the order they
    /// are laid, the files by path. An install alone adds nothing.
    pub fn with_scripts(mut self, dir: &s2_assets::GameDir) -> Self {
        for folder in dir.project_folders().iter().rev() {
            let mut scripts: Vec<(String, u64)> = s2_assets::files_below(folder, "lua")
                .iter()
                .filter_map(|file| {
                    let below = file.strip_prefix(folder).ok()?;
                    let parts: Vec<_> = below.iter().map(|p| p.to_string_lossy()).collect();
                    let name = format!("script {}", parts.join("/").to_ascii_lowercase());
                    // One that cannot be read is not the one that could.
                    let hash = std::fs::read(file).map_or(0, |text| text_hash(&text));
                    Some((name, hash))
                })
                .collect();
            scripts.sort();
            self.overlays.extend(scripts);
        }
        self
    }

    /// s2-reborn's own mark: no project, no overlays.
    pub fn is_empty(&self) -> bool {
        self.project.is_empty() && self.overlays.is_empty()
    }

    /// The program's name: the project's, or s2-reborn.
    pub fn program(&self) -> &str {
        if self.project.is_empty() {
            "s2-reborn"
        } else {
            &self.project
        }
    }
}

impl fmt::Display for SaveMark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.program())?;
        for (n, (name, hash)) in self.overlays.iter().enumerate() {
            let lead = if n == 0 {
                " with the rules overlays "
            } else {
                ", "
            };
            write!(f, "{lead}{name} ({hash:016x})")?;
        }
        Ok(())
    }
}

/// The hash of an overlay's text in a [`SaveMark`]: 64-bit FNV-1a of its
/// bytes, the same on every platform and in every version.
pub fn text_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// The mission's interface state (CAM-1.3) that is not in the world.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavedMission {
    pub target: u8,
    pub tutorial_step: Option<u8>,
    pub debriefing: Vec<String>,
    pub extro: Vec<String>,
    pub letters: Vec<String>,
    /// The script's variables (FMT-SAV-3.12).
    pub script_variables: Vec<(String, u32)>,
}

/// A save read back.
pub struct Loaded {
    pub header: Header,
    pub world: World,
    pub ai: Option<crate::AiSystem>,
    /// The world format it was written in. Older than this build's, the
    /// game was brought up to date and its hashes are not those saved (a
    /// new field is part of the state hash); played on, it is a game of this
    /// version from there.
    pub format: u32,
}

impl Loaded {
    /// Written in this build's format: the state hashes must be those saved.
    pub fn current_format(&self) -> bool {
        self.format == s2_sim::snap::VERSION
    }
}

/// Why a save does not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// Not a save of s2-reborn.
    NotOurs,
    /// Written by another version: its save and world formats.
    Version { save: u64, world: u64 },
    /// Cut short or damaged, or no rules for its computer players.
    Broken(String),
    /// Written by another program or with other rules overlays than the
    /// program reading it (`running`): another version too.
    OtherMark { saved: SaveMark, running: SaveMark },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotOurs => write!(f, "not a save of s2-reborn"),
            Self::Version { save, world } => write!(
                f,
                "saved by another version of s2-reborn (save format {save}, game state {world}; \
                 this version reads save formats 1 to {VERSION}, game states {} to {})",
                s2_sim::snap::OLDEST,
                s2_sim::snap::VERSION
            ),
            Self::Broken(e) => write!(f, "the file is damaged: {e}"),
            Self::OtherMark { saved, running } => write!(
                f,
                "saved by {}, another version: {saved}; this is {running}",
                saved.program()
            ),
        }
    }
}

impl From<s2_sim::snap::SnapError> for LoadError {
    fn from(e: s2_sim::snap::SnapError) -> Self {
        Self::Broken(e.to_string())
    }
}

/// The save named `name` in `folder`.
pub fn path_of(folder: &Path, name: &str) -> PathBuf {
    folder.join(format!("{name}.{EXTENSION}"))
}

/// The bytes of a save of `world` and its computer players.
pub fn write(header: &Header, world: &World, ai: Option<&crate::AiSystem>) -> Vec<u8> {
    let mut w = Writer::new();
    w.raw(MAGIC);
    w.u64(VERSION);
    w.u64(u64::from(s2_sim::snap::VERSION));
    w.put(&header.map);
    w.put(&header.tick);
    w.put(&header.world_hash);
    w.put(&header.ai_hash);
    w.put(&header.slots);
    let m = &header.mission;
    w.put(&m.target);
    w.put(&m.tutorial_step);
    w.put(&m.debriefing);
    w.put(&m.extro);
    w.put(&m.letters);
    w.put(&m.script_variables);
    w.put(&header.mark.project);
    w.put(&header.mark.overlays);
    w.raw(&world.snapshot());
    w.put(&ai.is_some());
    if let Some(ai) = ai {
        ai.put_state(&mut w);
    }
    let sum = crc32(&w.bytes);
    w.raw(&sum.to_le_bytes());
    w.bytes
}

/// Write a save to `path`: first to a file beside it, flushed to the disk,
/// then renamed over it, so a save cut short (a crash, a power cut) never
/// replaces a good one.
pub fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    s2_assets::replace::write_replacing(path, bytes)
}

/// The ticks [`read_tried`] plays a copy of a loaded game.
pub const TRIAL_TICKS: u64 = 50;

/// [`read_as`], then a second copy of the game read from the same bytes
/// played `ticks` ticks (with its computer players) inside `catch_unwind`:
/// a save that decodes and passes the world's checks but stops the game in
/// those ticks is refused as damaged instead of closing the program. The
/// game returned is the first copy, unplayed. The program's loads use it;
/// tools and tests that want the plain read use [`read_as`].
pub fn read_tried(
    bytes: &[u8],
    running: &SaveMark,
    rules: &s2_sim::Rules,
    new_ai: impl Fn(&World) -> Option<crate::AiSystem>,
    ticks: u64,
) -> Result<Loaded, LoadError> {
    let loaded = read_as(bytes, running, rules, &new_ai)?;
    let trial = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Ok(copy) = read_as(bytes, running, rules, &new_ai) else {
            return;
        };
        let (mut world, mut ai) = (copy.world, copy.ai);
        for _ in 0..ticks {
            match ai.as_mut() {
                Some(ai) => ai.step(&mut world),
                None => world.step(),
            }
        }
    }));
    match trial {
        Ok(()) => Ok(loaded),
        Err(_) => Err(LoadError::Broken(format!(
            "the game stops within {ticks} ticks of the load"
        ))),
    }
}

/// The header of a save, after its formats are checked.
pub fn read_header(r: &mut Reader) -> Result<Header, LoadError> {
    if r.raw(MAGIC.len()).map_err(|_| LoadError::NotOurs)? != MAGIC {
        return Err(LoadError::NotOurs);
    }
    let save = r.u64()?;
    let world = r.u64()?;
    let formats = u64::from(s2_sim::snap::OLDEST)..=u64::from(s2_sim::snap::VERSION);
    if !(1..=VERSION).contains(&save) || !formats.contains(&world) {
        return Err(LoadError::Version { save, world });
    }
    Ok(Header {
        map: r.get()?,
        tick: r.get()?,
        world_hash: r.get()?,
        ai_hash: r.get()?,
        slots: r.get()?,
        mission: SavedMission {
            target: r.get()?,
            tutorial_step: r.get()?,
            debriefing: r.get()?,
            extro: r.get()?,
            letters: r.get()?,
            script_variables: r.get()?,
        },
        // Format 1 had no mark: s2-reborn's game.
        mark: if save >= 2 {
            SaveMark {
                project: r.get()?,
                overlays: r.get()?,
            }
        } else {
            SaveMark::default()
        },
    })
}

/// Read a save as s2-reborn: [`read_as`] with the empty mark, so a save of a
/// project or of a game with rules overlays is refused.
pub fn read(
    bytes: &[u8],
    rules: &s2_sim::Rules,
    new_ai: impl FnOnce(&World) -> Option<crate::AiSystem>,
) -> Result<Loaded, LoadError> {
    read_as(bytes, &SaveMark::default(), rules, new_ai)
}

/// Read a save as the program marked `running`: a save with another mark
/// is refused ([`LoadError::OtherMark`]) before its game is read. `rules`
/// are this build's rules of the save's game: an older format's world takes
/// from them what later formats added to the rules
/// (`World::take_later_rules`, `docs/snapshot.md`). `new_ai` makes the
/// computer players' system for the loaded world (from the rules), whose
/// state the save then replaces.
pub fn read_as(
    bytes: &[u8],
    running: &SaveMark,
    rules: &s2_sim::Rules,
    new_ai: impl FnOnce(&World) -> Option<crate::AiSystem>,
) -> Result<Loaded, LoadError> {
    let bytes = checked_body(bytes)?;
    let mut r = Reader::new(bytes);
    let header = read_header(&mut r)?;
    if header.mark != *running {
        return Err(LoadError::OtherMark {
            saved: header.mark,
            running: running.clone(),
        });
    }
    let mut world = World::read_snapshot(&mut r)?;
    // Both formats are the save's: the computer players are read in it too.
    let format = r.format();
    world.take_later_rules(format, rules);
    let ai = if r.get::<bool>()? {
        let mut ai = new_ai(&world)
            .ok_or_else(|| LoadError::Broken("no rules for its computer players".into()))?;
        ai.get_state(&mut r)?;
        Some(ai)
    } else {
        None
    };
    if !r.at_end() {
        return Err(LoadError::Broken("bytes after the game".into()));
    }
    Ok(Loaded {
        header,
        world,
        ai,
        format,
    })
}

/// The format of a save written out as text (`s2_sim::snap::Shape`), which
/// `tests/saves/format.txt` records.
pub fn format_text() -> String {
    let mut s = s2_sim::snap::Shape::new();
    s.add::<World>();
    crate::AiSystem::state_shape(&mut s);
    format!(
        "save format {VERSION}, world format {}\n{}",
        s2_sim::snap::VERSION,
        s.text()
    )
}

#[cfg(test)]
mod tests;
