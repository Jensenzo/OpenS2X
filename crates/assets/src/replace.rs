//! Writing a file the player keeps (the profile shared with the original,
//! the program's settings, a save) so that neither a crash nor a power cut
//! in the middle can leave it cut short: the bytes go to a file beside it,
//! are flushed to the disk (`sync_all`) and only then renamed over it.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The file beside `path` that is written first: its name with `.part`.
pub fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

/// Replace `path` with `bytes`: written to [`part_path`], flushed to the disk,
/// then renamed over `path`. When anything fails, `path` is as it was and the
/// part file is removed. The folder must exist.
pub fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = part_path(path);
    let written = (|| {
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    if let Err(e) = std::fs::rename(&part, path) {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // The rename itself on the disk: the folder's entry (not on Windows,
    // where a folder cannot be opened as a file; NTFS logs the rename).
    #[cfg(unix)]
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("s2-replace-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // spec: none (a player's file is replaced whole or not at all: written beside it, flushed, renamed)
    #[test]
    fn a_file_is_replaced_whole_and_leaves_no_part_file() {
        let dir = scratch("whole");
        let file = dir.join("default01.cfg");
        std::fs::write(&file, b"old").unwrap();
        write_replacing(&file, b"new bytes").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"new bytes");
        assert!(!part_path(&file).exists());
        assert_eq!(part_path(&file), dir.join("default01.cfg.part"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    // spec: none (a write that cannot finish leaves the player's file as it was)
    #[test]
    fn a_write_that_fails_leaves_the_old_file() {
        let dir = scratch("fails");
        let file = dir.join("default01.cfg");
        std::fs::write(&file, b"campaign").unwrap();
        // The part file's place is taken by a folder: the write cannot begin.
        std::fs::create_dir(part_path(&file)).unwrap();
        assert!(write_replacing(&file, b"defaults").is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"campaign");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
