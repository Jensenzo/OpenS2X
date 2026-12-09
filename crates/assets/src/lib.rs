//! Loaders for the original game's data files.
//!
//! This is the only crate that knows original file formats. Each loader must
//! cite the `FMT-*` spec it implements.

pub mod anim_tables;
pub mod bmfont;
pub mod bmp;
pub mod cfg;
pub mod color_slots;
pub mod daytimes;
pub mod dds;
pub mod fuzzing;
pub mod glb;
pub mod gr2;
pub mod json;
pub mod landscape;
pub mod lang;
pub mod menu_cfg;
pub mod model_tables;
pub mod pfx;
pub mod pixel_font;
pub mod rc00;
pub mod replace;
pub mod s2m;
pub mod sav;
pub mod skip;
pub mod subtitles;
pub mod terrain_patterns;
pub mod tga;
pub mod wav;
pub mod xml;

use std::path::{Path, PathBuf};

/// Location of the player's own game install, and the overlay folders a
/// project built on this engine adds in front of it (`docs/extending.md`).
#[derive(Debug, Clone)]
pub struct GameDir {
    root: PathBuf,
    overlays: Vec<PathBuf>,
    /// The project's content set, when there is one: the root itself, or
    /// the first overlay over an install ([`GameDir::of`]).
    content: Option<PathBuf>,
}

#[derive(Debug)]
pub enum GameDirError {
    NotSet,
    Missing(PathBuf),
}

impl std::fmt::Display for GameDirError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotSet => write!(f, "S2_GAME_DIR is not set"),
            Self::Missing(p) => write!(f, "game directory not found: {}", p.display()),
        }
    }
}

impl std::error::Error for GameDirError {}

impl GameDir {
    pub fn new(root: impl Into<PathBuf>) -> Result<Self, GameDirError> {
        let root = root.into();
        if root.is_dir() {
            Ok(Self {
                root,
                overlays: Vec::new(),
                content: None,
            })
        } else {
            Err(GameDirError::Missing(root))
        }
    }

    /// Resolve from the `S2_GAME_DIR` environment variable; with
    /// `S2_CONTENT_DIR` set too, a project's content set ([`GameDir::of`]):
    /// laid over the install, or alone without `S2_GAME_DIR`.
    pub fn from_env() -> Result<Self, GameDirError> {
        let install = std::env::var_os("S2_GAME_DIR").map(Self::new).transpose();
        match std::env::var_os("S2_CONTENT_DIR") {
            None => install?.ok_or(GameDirError::NotSet),
            Some(set) => {
                let set = PathBuf::from(set);
                if !set.is_dir() {
                    return Err(GameDirError::Missing(set));
                }
                Self::of(install?, Some(&set)).ok_or(GameDirError::Missing(set))
            }
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Add an overlay folder: laid out like the install (`data/...`), its
    /// files take the place of the install's files of the same path. Not
    /// part of the original game; the later an overlay is added, the more
    /// it wins.
    pub fn with_overlay(mut self, folder: impl Into<PathBuf>) -> Self {
        self.overlays.push(folder.into());
        self
    }

    /// The overlay folders, in the order they were added.
    pub fn overlays(&self) -> &[PathBuf] {
        &self.overlays
    }

    /// [`resolve`] `path` in the overlays (the last added first), then in
    /// the install. Without overlays, the install's file.
    pub fn find(&self, path: &str) -> Result<PathBuf, String> {
        find_in(&self.overlays, &self.root, path)
    }
}

/// [`resolve`] `path` in `overlays` (the last first), then below `root`.
pub fn find_in(overlays: &[PathBuf], root: &Path, path: &str) -> Result<PathBuf, String> {
    for overlay in overlays.iter().rev() {
        if let Ok(found) = resolve(overlay, path) {
            if found.is_file() {
                return Ok(found);
            }
        }
    }
    resolve(root, path)
}

/// Find `path` (components separated by `\` or `/`) below `root`, matching
/// each component without regard to ASCII case. An exact match wins.
pub fn resolve(root: &Path, path: &str) -> Result<PathBuf, String> {
    let mut found = root.to_path_buf();
    for part in path.split(['\\', '/']).filter(|p| !p.is_empty()) {
        let exact = found.join(part);
        if exact.exists() {
            found = exact;
            continue;
        }
        let entries = std::fs::read_dir(&found).map_err(|e| format!("{path}: {e}"))?;
        let mut matches = entries
            .flatten()
            .map(|entry| entry.file_name())
            .filter(|name| name.to_string_lossy().eq_ignore_ascii_case(part));
        let name = matches
            .next()
            .ok_or_else(|| format!("{path}: no file or folder matching {part}"))?;
        if matches.next().is_some() {
            return Err(format!("{path}: more than one name matches {part}"));
        }
        found.push(name);
    }
    Ok(found)
}

/// The folder of a project's content set beside the program: a folder
/// named so, laid out like the install (`data/...`), is the set the program
/// starts from when no other is given (`docs/extending.md`, "A set of the
/// project's own"). Not part of the original game.
pub const CONTENT_FOLDER: &str = "content";

/// The content set beside the program at `program` (its executable): the
/// folder [`CONTENT_FOLDER`] next to it, when that holds a `data` folder.
pub fn content_beside(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?.join(CONTENT_FOLDER);
    resolve(&folder, "data")
        .ok()
        .filter(|data| data.is_dir())
        .map(|_| folder)
}

impl GameDir {
    /// The folders a game reads from: with a content set and an install,
    /// the install with the set laid over it (the set's files win, the
    /// install's fill in); with a set alone, the set as the root; with an
    /// install alone, the install as before. `None` with neither.
    pub fn of(install: Option<GameDir>, content: Option<&Path>) -> Option<GameDir> {
        match (install, content) {
            (Some(install), Some(set)) => Some(install.with_content(set)),
            (None, Some(set)) => GameDir::new(set).ok().map(|mut dir| {
                dir.content = Some(set.to_path_buf());
                dir
            }),
            (install, None) => install,
        }
    }

    /// The install with a content set laid over it, below every overlay
    /// added before (the set is the first overlay).
    fn with_content(mut self, set: &Path) -> Self {
        self.overlays.insert(0, set.to_path_buf());
        self.content = Some(set.to_path_buf());
        self
    }

    /// The project's content set, if the game reads from one.
    pub fn content(&self) -> Option<&Path> {
        self.content.as_deref()
    }

    /// Whether the root is an install of the original (not a content set
    /// alone).
    pub fn has_install(&self) -> bool {
        self.content.as_deref() != Some(self.root.as_path())
    }

    /// The folders a project's maps are looked for in, the most winning
    /// first: the overlays (the last added first), and the root when it is
    /// the content set.
    pub fn project_folders(&self) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = self.overlays.iter().rev().cloned().collect();
        if !self.has_install() {
            folders.push(self.root.clone());
        }
        folders
    }
}

/// The map folders of the install searched by name, in order (FMT-3.3).
pub const MAP_FOLDERS: [&str; 3] = ["freeGameMaps", "campaignMaps", "tutorialMaps"];

/// FMT-3.3: the map file of a map's name (`MP_2P_Storm_Coast`,
/// `campaign01`, `tutorial01`): `name` itself when it is the path of an
/// existing `.s2m` file; else the first of the project's folders
/// ([`GameDir::project_folders`]) that has `<name>.s2m` in any folder
/// below its `data/maps` (a project's maps, `docs/extending.md`); else the first of the install's
/// free game, campaign and tutorial map folders that has it.
pub fn find_map(dir: &GameDir, name: &str) -> Option<PathBuf> {
    let direct = PathBuf::from(name);
    if name.ends_with(".s2m") && direct.exists() {
        return Some(direct);
    }
    let file = format!("{name}.s2m");
    let projects = dir.project_folders().into_iter().filter_map(|folder| {
        let maps = resolve(&folder, "data/maps").ok()?;
        maps_below(&maps)
            .into_iter()
            .find(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(&file)))
    });
    projects
        .chain(
            MAP_FOLDERS
                .iter()
                .map(|folder| dir.root().join(format!("data/maps/{folder}/{file}")))
                .filter(|p| p.exists()),
        )
        .next()
}

/// Every `.s2m` file below `dir` (any depth), sorted by path.
pub fn maps_below(dir: &Path) -> Vec<PathBuf> {
    files_below(dir, "s2m")
}

/// Every file below `dir` (any depth) with the extension `extension`
/// (without regard to case), sorted by path.
pub fn files_below(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(extension))
            {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: FMT-3.3 (the map folders, searched in order)
    #[test]
    fn maps_by_name() {
        let root = std::env::temp_dir().join(format!("s2-find-map-{}", std::process::id()));
        for folder in ["freeGameMaps", "tutorialMaps"] {
            std::fs::create_dir_all(root.join("data/maps").join(folder)).unwrap();
        }
        let free = root.join("data/maps/freeGameMaps/MP_2P_Test.s2m");
        let lesson = root.join("data/maps/tutorialMaps/tutorial01.s2m");
        std::fs::write(&free, b"").unwrap();
        std::fs::write(&lesson, b"").unwrap();
        let dir = GameDir::new(&root).unwrap();
        assert_eq!(find_map(&dir, "MP_2P_Test"), Some(free.clone()));
        assert_eq!(find_map(&dir, "tutorial01"), Some(lesson));
        assert_eq!(find_map(&dir, "campaign01"), None);
        let path = free.to_string_lossy().into_owned();
        assert_eq!(find_map(&dir, &path), Some(free));
        std::fs::remove_dir_all(&root).unwrap();
    }

    // spec: FMT-3.3 (the install's folders); a project's maps in any folder of its own are ours (docs/extending.md)
    #[test]
    fn a_projects_maps_are_found_in_any_folder_first() {
        let install = folder("maps-install", &["data/maps/freeGameMaps/Both.s2m"]);
        let set = folder(
            "maps-set",
            &["Data/Maps/own/Both.s2m", "Data/Maps/x/y/Deep.s2m"],
        );
        let dir = GameDir::of(GameDir::new(&install).ok(), Some(&set)).unwrap();
        assert_eq!(dir.root(), install.as_path());
        assert_eq!(
            find_map(&dir, "both"),
            Some(set.join("Data/Maps/own/Both.s2m"))
        );
        assert_eq!(
            find_map(&dir, "Deep"),
            Some(set.join("Data/Maps/x/y/Deep.s2m"))
        );
        let alone = GameDir::of(None, Some(&set)).unwrap();
        assert_eq!(alone.root(), set.as_path());
        assert!(alone.overlays().is_empty());
        assert!(!alone.has_install());
        assert_eq!(alone.content(), Some(set.as_path()));
        assert_eq!(
            find_map(&alone, "Deep"),
            Some(set.join("Data/Maps/x/y/Deep.s2m"))
        );
        assert!(dir.has_install());
        let plain = GameDir::of(GameDir::new(&install).ok(), None).unwrap();
        assert_eq!(
            find_map(&plain, "Both"),
            Some(install.join("data/maps/freeGameMaps/Both.s2m"))
        );
        assert!(plain.has_install());
        assert_eq!(plain.content(), None);
        assert!(GameDir::of(None, None).is_none());
        std::fs::remove_dir_all(&install).unwrap();
        std::fs::remove_dir_all(&set).unwrap();
    }

    // spec: none (the content set beside the program, docs/extending.md "A set of the project's own")
    #[test]
    fn the_content_folder_beside_the_program() {
        let dir = folder("beside", &["content/data/maps/a.s2m", "program.exe"]);
        assert_eq!(
            content_beside(&dir.join("program.exe")),
            Some(dir.join("content"))
        );
        let none = folder("beside-none", &["content/readme.txt", "program.exe"]);
        assert_eq!(content_beside(&none.join("program.exe")), None);
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::remove_dir_all(&none).unwrap();
    }

    // spec: FMT-1.1
    #[test]
    fn rejects_missing_dir() {
        assert!(GameDir::new("/definitely/not/here").is_err());
    }

    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("s2-gamedir-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, name).unwrap();
        }
        dir
    }

    /// FMT-1.2: an asset is found by its path under `data/` whatever the
    /// case of each component and whichever separator is written: `Data\`
    /// and `data/`, `.GR2` and `.gr2` name the same file; an exact match wins
    /// and a path that names nothing is an error.
    // spec: FMT-1.2
    #[test]
    fn paths_are_found_whatever_their_case() {
        let root = folder(
            "case",
            &["data/Map/Objects/flag.GR2", "data/scripts/menu.cfg"],
        );
        let want = root.join("data/Map/Objects/flag.GR2");
        for asked in [
            r"Data\map\objects\FLAG.gr2",
            "data/MAP/objects/flag.gr2",
            r"DATA\Map\Objects\flag.GR2",
            "data/Map/Objects/flag.GR2",
        ] {
            assert_eq!(resolve(&root, asked), Ok(want.clone()), "{asked}");
        }
        assert_eq!(
            resolve(&root, r"data\Scripts\MENU.CFG"),
            Ok(root.join("data/scripts/menu.cfg"))
        );
        assert!(resolve(&root, "data/map/objects/nope.gr2").is_err());
        std::fs::remove_dir_all(&root).unwrap();
    }

    // spec: FMT-1.1 (the lookup ignores case); the overlays are ours
    // (docs/extending.md)
    #[test]
    fn overlays_win_over_the_install_the_last_most() {
        let install = folder("install", &["DATA/Sound/a.wav", "DATA/gfx/b.dds"]);
        let first = folder("first", &["data/sound/a.wav", "data/gfx/b.dds"]);
        let second = folder("second", &["Data/GFX/B.dds"]);
        let plain = GameDir::new(&install).unwrap();
        let read = |dir: &GameDir, path| std::fs::read_to_string(dir.find(path).unwrap()).unwrap();
        assert_eq!(read(&plain, "data\\sound\\A.WAV"), "install");
        let dir = plain.clone().with_overlay(&first).with_overlay(&second);
        assert_eq!(dir.overlays().len(), 2);
        assert_eq!(read(&dir, "data/sound/a.wav"), "first");
        assert_eq!(read(&dir, "data/gfx/b.dds"), "second");
        assert!(dir.find("data/none.txt").is_err());
        for d in [install, first, second] {
            std::fs::remove_dir_all(d).unwrap();
        }
    }
}
