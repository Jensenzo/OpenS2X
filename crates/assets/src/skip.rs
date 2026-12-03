//! Tests that cannot run here say so (docs/test-coverage.md, "Skipped
//! tests").
//!
//! A test that needs the game's files (`S2_GAME_DIR`), the player's saves,
//! the films or a program to drive returns early without them. The test
//! harness then counts it as passed. So such a test calls [`skip_test!`](crate::skip_test)
//! before it returns: the line `skipped: <reason>` goes to its output and,
//! when `S2_SKIP_LOG` names a file, one line `<test binary>\t<test>\t<reason>`
//! is appended to that file. CI sets it and reports the tests it lists as
//! skipped, not passed (`scripts/test-report.py`).

use std::io::Write;

/// Report the running test as skipped for `reason` (see the module).
pub fn skipped(reason: &str) {
    eprintln!("skipped: {reason}");
    let Some(log) = std::env::var_os("S2_SKIP_LOG") else {
        return;
    };
    let line = skip_line(
        std::env::args().next().as_deref(),
        std::thread::current().name(),
        reason,
    );
    append(std::path::Path::new(&log), &line);
}

/// One write of one line in append mode: lines of tests running at the same
/// time (threads or test binaries) do not mix.
fn append(log: &std::path::Path, line: &str) {
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

/// The skip log's line: the test binary's crate name (without cargo's
/// hash), the test's name and the reason, tab-separated.
fn skip_line(binary: Option<&str>, test: Option<&str>, reason: &str) -> String {
    let binary = binary
        .map(|b| {
            let file = b.rsplit(['/', '\\']).next().unwrap_or(b);
            let file = file.strip_suffix(".exe").unwrap_or(file);
            match file.rsplit_once('-') {
                Some((name, hash)) if hash.chars().all(|c| c.is_ascii_hexdigit()) => name,
                _ => file,
            }
            .to_string()
        })
        .unwrap_or_default();
    let test = test.unwrap_or("?");
    let reason = reason.replace(['\t', '\n', '\r'], " ");
    format!("{binary}\t{test}\t{reason}\n")
}

/// Report the running test as skipped: `skip_test!("S2_GAME_DIR is not
/// set")`, with `format!` arguments; the caller returns after it.
#[macro_export]
macro_rules! skip_test {
    ($($arg:tt)*) => {
        $crate::skip::skipped(&format!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: none (our test tooling: the skip log's line)
    #[test]
    fn a_skip_line_names_the_binary_the_test_and_the_reason() {
        assert_eq!(
            skip_line(
                Some("/w/target/debug/deps/real_game-0123abcd4567ef89"),
                Some("start_positions"),
                "S2_GAME_DIR is not set"
            ),
            "real_game\tstart_positions\tS2_GAME_DIR is not set\n"
        );
        assert_eq!(
            skip_line(Some(r"C:\t\deps\s2_rules-00ff.exe"), None, "a\tb\nc"),
            "s2_rules\t?\ta b c\n"
        );
        // A binary name whose last part is no hash keeps it.
        assert_eq!(skip_line(Some("s2-app"), Some("x"), "r"), "s2-app\tx\tr\n");
    }

    // spec: none (our test tooling: S2_SKIP_LOG)
    #[test]
    fn skips_are_appended_to_the_log() {
        let log = std::env::temp_dir().join(format!("s2-skip-log-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&log);
        append(&log, "a\tb\tone\n");
        append(&log, "a\tc\ttwo\n");
        let written = std::fs::read_to_string(&log).unwrap();
        let _ = std::fs::remove_file(&log);
        assert_eq!(written, "a\tb\tone\na\tc\ttwo\n");
    }
}
