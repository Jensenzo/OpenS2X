//! `specs/FMT-install-layout.md` on the player's own install: which file
//! types are wrapped, the wrapper's header, and the folders of the rule
//! scripts, settings, info scripts and languages. Skipped (passes) when
//! `S2_GAME_DIR` is not set.

mod common;

use std::path::{Path, PathBuf};

use s2_assets::rc00;

fn files_under(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

const WRAPPED: [&str; 10] = [
    "lua", "cfg", "xml", "txt", "s2m", "gr2", "dds", "tga", "fx", "inc",
];
const PLAIN: [&str; 11] = [
    "ini", "fnt", "pfx", "bin", "lep", "dat", "bmp", "png", "wav", "mp3", "bik",
];

// FMT-2.1, 2.2, 2.4: every file of a wrapped type starts with the 8-byte
// prefix, every file of a plain type does not; a wrapped file's bytes 16..19
// hold its decoded size (checked by decoding the small ones).
// spec: FMT-2.1, FMT-2.2, FMT-2.4, FMT-2.3
#[test]
fn each_file_type_is_wrapped_or_plain() {
    let Some(dir) = common::game_dir() else {
        return;
    };
    let mut seen = 0;
    let mut decoded = 0;
    for path in files_under(&dir.root().join("data")) {
        let ext = extension(&path);
        let wrapped = WRAPPED.contains(&ext.as_str());
        if !wrapped && !PLAIN.contains(&ext.as_str()) {
            continue;
        }
        let data = std::fs::read(&path).unwrap();
        let name = path.display();
        assert_eq!(rc00::is_wrapped(&data), wrapped, "{name}");
        assert_eq!(
            data.starts_with(&[0x12, 0x18, 0x09, 0x06, b'r', b'c', b'0', b'0']),
            wrapped
        );
        seen += 1;
        if wrapped && data.len() < 20_000 {
            let size = u32::from_le_bytes(data[16..20].try_into().unwrap()) as usize;
            let rel = path
                .strip_prefix(dir.root())
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let plain = rc00::decode(&rel, &data).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(plain.len(), size, "{name}");
            decoded += 1;
        }
    }
    assert!(seen > 1900, "{seen}");
    assert!(decoded > 100, "{decoded}");
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// FMT-1.4: one language folder, gb. FMT-3.1: the 16 rule scripts. FMT-3.5:
// three plain INI files and the wrapped XML files of the settings.
// spec: FMT-1.4, FMT-3.1, FMT-3.5
#[test]
fn the_folders_of_the_install() {
    let Some(dir) = common::game_dir() else {
        return;
    };
    let data = dir.root().join("data");
    assert_eq!(names_in(&data.join("language")), ["gb"]);
    let mut scripts: Vec<String> = names_in(&data.join("scripts/properties"))
        .into_iter()
        .filter(|n| n.ends_with(".lua"))
        .map(|n| n.trim_end_matches(".lua").to_string())
        .collect();
    scripts.sort_by_key(|n| n.to_lowercase());
    assert_eq!(
        scripts,
        [
            "ai",
            "animals",
            "buildings",
            "config",
            "data",
            "deposits",
            "doodads",
            "Goods",
            "Jobs",
            "military",
            "patterns",
            "remains",
            "ship",
            "signs",
            "sounds",
            "streets"
        ]
    );
    let settings = names_in(&data.join("settings"));
    let ini: Vec<&String> = settings.iter().filter(|n| n.ends_with(".ini")).collect();
    assert_eq!(
        ini,
        ["engine.ini", "network.ini", "properties_filterlist.ini"]
    );
    let xml = settings.iter().filter(|n| n.ends_with(".xml")).count();
    assert_eq!(xml, 10);
}

// FMT-3.7: 124 info scripts, 41 for buildings and 83 for goods. The install
// holds 124, but 29 b_ and 95 i_ files.
// spec: FMT-3.7
#[test]
#[ignore = "FMT-3.7: the install has 29 b_ and 95 i_ info scripts, the spec 41 and 83"]
fn the_info_scripts() {
    let Some(dir) = common::game_dir() else {
        return;
    };
    let info = names_in(&dir.root().join("data/scripts/info"));
    let count = |p: &str| {
        info.iter()
            .filter(|n| n.starts_with(p) && n.ends_with(".lua"))
            .count()
    };
    assert_eq!(count("b_") + count("i_"), 124);
    assert_eq!((count("b_"), count("i_")), (41, 83));
}

// FMT-RC-6.2: the 156 Lua files are all plain source text with CRLF line
// ends, none precompiled.
// spec: FMT-RC-6.2
#[test]
fn every_lua_file_is_source_text_with_crlf() {
    let Some(dir) = common::game_dir() else {
        return;
    };
    let mut lua = 0;
    for path in files_under(&dir.root().join("data")) {
        if extension(&path) != "lua" {
            continue;
        }
        let data = std::fs::read(&path).unwrap();
        let rel = path
            .strip_prefix(dir.root())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = rc00::decode(&rel, &data).unwrap_or_else(|e| panic!("{rel}: {e}"));
        assert!(!text.starts_with(b"\x1bLua"), "{rel}: bytecode");
        assert!(!text.contains(&0), "{rel}: a NUL byte");
        for (i, _) in text.iter().enumerate().filter(|&(_, &b)| b == b'\n') {
            assert!(i > 0 && text[i - 1] == b'\r', "{rel}: a bare LF at {i}");
        }
        lua += 1;
    }
    assert_eq!(lua, 156);
}

/// The format tag, channels and bits per sample of a RIFF WAVE file.
fn wave_format(file: &[u8]) -> (u16, u16, u16) {
    assert!(&file[0..4] == b"RIFF" && &file[8..12] == b"WAVE");
    let mut at = 12;
    while at + 8 <= file.len() {
        let len = u32::from_le_bytes(file[at + 4..at + 8].try_into().unwrap()) as usize;
        if &file[at..at + 4] == b"fmt " {
            let u16_at = |i: usize| u16::from_le_bytes([file[at + 8 + i], file[at + 9 + i]]);
            return (u16_at(0), u16_at(2), u16_at(14));
        }
        at += 8 + len + (len & 1);
    }
    panic!("no fmt chunk");
}

// SND-1.4: the 214 WAVE files are 198 of 16-bit PCM (196 mono, two stereo
// loops) and 16 of IMA ADPCM (12 stereo ambients, 4 mono effects); our
// reader turns each ADPCM file into 16-bit PCM of the same channels.
// spec: SND-1.4
#[test]
fn the_wave_files_are_pcm_or_ima_adpcm() {
    let Some(dir) = common::game_dir() else {
        return;
    };
    let mut pcm = (0, Vec::new());
    let mut adpcm = (Vec::new(), Vec::new());
    for path in files_under(&dir.root().join("data")) {
        if extension(&path) != "wav" {
            continue;
        }
        let file = std::fs::read(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        match wave_format(&file) {
            (1, 1, 16) => pcm.0 += 1,
            (1, 2, 16) => pcm.1.push(name),
            (0x11, channels, _) => {
                let played = s2_assets::wav::playable(&file);
                assert_eq!(wave_format(&played), (1, channels, 16), "{name}");
                if channels == 2 {
                    adpcm.0.push(name);
                } else {
                    adpcm.1.push(name);
                }
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    pcm.1.sort();
    adpcm.1.sort();
    assert_eq!(pcm.0, 196);
    assert_eq!(pcm.1, ["Battle_loop.wav", "Lava_Atmo_Loop.wav"]);
    assert_eq!(adpcm.0.len(), 12);
    assert_eq!(
        adpcm.1,
        [
            "Fire.wav",
            "HouseCrash01.wav",
            "HouseCrash02.wav",
            "Impact.wav"
        ]
    );
}
