//! The viewer's lines in the shared record of our own input
//! (`scripts/own-input.sh`): Windows keeps one clock for the time since the
//! last keyboard or mouse input, and the viewer resets it itself twice: a
//! display wake (a pointer move of 0, `play::display`) and its window
//! opening (on 27 Nov 2026 the last input a guard read lay within 3 s of a
//! play test's "Creating new window", and the board took it for a person's).
//! The line is written before the input, so the guards and the task board
//! take that input for a job's.
//!
//! Only a viewer started by one of our scripts writes: they pass the record
//! as `S2_OWN_INPUT_LOG` (through WSLENV, `own_input_export`). A viewer
//! started by hand finds no variable and writes nothing.

use std::io::Write;

/// The record's variable.
pub const VAR: &str = "S2_OWN_INPUT_LOG";

/// Appends `<time>\t<source>\t<what>\t<seconds>`, timed now, when the record
/// is named; a record that cannot be written is said on stderr and changes
/// nothing else.
pub fn note(what: &str, seconds: u32) {
    let Some(path) = std::env::var_os(VAR).filter(|p| !p.is_empty()) else {
        return;
    };
    let line = line(unix_ms(), what, seconds);
    let written = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
    if written.is_err() {
        eprintln!(
            "own-input: could not write the record {}: {}",
            std::path::Path::new(&path).display(),
            line.trim_end()
        );
    }
}

fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

/// One line of the record (with its newline), the time in UTC.
fn line(unix_ms: u128, what: &str, seconds: u32) -> String {
    // A tab or a newline in `what` would break the line's fields.
    let what: String = what
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!(
        "{}\ts2-reborn s2-viewer\t{what}\t{seconds}\n",
        iso_utc(unix_ms)
    )
}

/// `2026-11-28T11:42:05+00:00`.
fn iso_utc(unix_ms: u128) -> String {
    let secs = (unix_ms / 1000) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days to the civil date (proleptic Gregorian).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+00:00",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// Windows' idle time now, seconds (the clock the guards read); `None`
/// elsewhere.
#[cfg(windows)]
pub fn idle_seconds() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: a well-formed structure with its size set.
    let ok = unsafe { GetLastInputInfo(&mut info) } != 0;
    // SAFETY: no arguments.
    let now = unsafe { GetTickCount() };
    ok.then(|| f64::from(now.wrapping_sub(info.dwTime)) / 1000.0)
}

#[cfg(not(windows))]
#[allow(dead_code)]
pub fn idle_seconds() -> Option<f64> {
    None
}

/// The words for a wake's line, with the clock read just before it.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn wake_words(why: &str, idle: Option<f64>) -> String {
    match idle {
        Some(s) => format!(
            "display wake (a pointer move of 0 px) {why}, the clock read {s:.1} s idle just before"
        ),
        None => format!("display wake (a pointer move of 0 px) {why}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: none (our harness writes its own input to the shared record before making it)
    #[test]
    fn a_line_has_the_record_s_four_fields() {
        // 2026-11-13 08:26:18.029 UTC
        assert_eq!(
            line(1_794_558_378_029, "the viewer's window opens", 10),
            "2026-11-13T08:26:18+00:00\ts2-reborn s2-viewer\tthe viewer's window opens\t10\n"
        );
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00+00:00");
        // A leap day and the year's last second.
        assert_eq!(iso_utc(951_782_400_000), "2000-02-29T00:00:00+00:00");
        assert_eq!(iso_utc(1_798_761_599_999), "2026-12-31T23:59:59+00:00");
        // Tabs and newlines in the words do not break the fields.
        let l = line(0, "a\tb\nc", 1);
        assert_eq!(l.matches('\t').count(), 3);
        assert_eq!(l.matches('\n').count(), 1);
        assert_eq!(
            wake_words("for a timed step", Some(1475.94)),
            "display wake (a pointer move of 0 px) for a timed step, the clock read 1475.9 s idle just before"
        );
    }
}
