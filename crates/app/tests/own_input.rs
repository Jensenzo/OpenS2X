//! The desktop guard's reading of Windows' last-input clock with the shared
//! record of our own input (`scripts/own-input.sh`, `scripts/run-desk.sh`):
//! an input inside a line's interval is that job's, any other input counts
//! as before, and an unreadable record counts as no record. The clock and
//! the record are made up here.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("s2-own-input-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `script` in bash with `scripts/own-input.sh` sourced; stdout.
fn bash(script: &str) -> String {
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "set -e; source '{}'; {script}",
            repo().join("scripts/own-input.sh").display()
        ))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{script}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// 2026-11-27T15:18:24-08:00, a display wake's line time.
const WAKE: i64 = 1_795_821_504;

/// One reading through the tracker: (person idle s, new, ours, words).
fn track(state: &Path, record: &Path, now: f64, idle: f64) -> (f64, bool, bool, String) {
    let line = bash(&format!(
        "own_input_track '{}' {now} {idle} '{}'",
        state.display(),
        record.display()
    ));
    let mut f = line.trim_end().splitn(5, ' ');
    let pidle: f64 = f.next().unwrap().parse().unwrap();
    let new = f.next().unwrap() == "1";
    let ours = f.next().unwrap() == "1";
    let _input = f.next();
    (pidle, new, ours, f.next().unwrap_or("").to_owned())
}

fn record(dir: &Path, lines: &str) -> PathBuf {
    let p = dir.join("own-input.log");
    std::fs::write(&p, lines).unwrap();
    p
}

const ONE_WAKE: &str = "2026-11-27T15:18:24-08:00\ts2-reborn display-hold.ps1\tdisplay wake (a pointer move of 0 px) for a timed run\t1\n";

// spec: none (the desktop guard takes input in a line of the shared record for that job's)
#[test]
fn input_in_a_line_is_that_job_s_and_other_input_a_person_s() {
    let dir = scratch("track");
    let rec = record(&dir, ONE_WAKE);
    let state = dir.join("state");
    let w = WAKE as f64;
    // Read at 15:08:24 with the last input 20 minutes before; then just
    // before the wake (within 2 s of the interval's start, 15:18:22).
    let (p, new, ours, _) = track(&state, &rec, w - 600.0, 600.0);
    assert!((p - 600.0).abs() < 0.2 && new && !ours);
    track(&state, &rec, w - 3.0, 1197.0);
    // The wake: ours, and the person's idle time goes on.
    let (p, new, ours, words) = track(&state, &rec, w + 30.0, 29.8);
    assert!(new && ours, "{words}");
    assert!((p - 1230.0).abs() < 0.2, "{p} {words}");
    assert!(
        words.starts_with("own input at 15:18:24 (s2-reborn display-hold.ps1: display wake"),
        "{words}"
    );
    assert!(!words.contains("human"));
    // Later input outside the line: a person's or unknown, said as such.
    let (p, new, ours, words) = track(&state, &rec, w + 120.0, 5.0);
    assert!(new && !ours && (p - 5.0).abs() < 0.2);
    assert_eq!(words, "input at 15:20:19 from no job of ours");
}

// spec: none (the interval of a line reaches 2 s before its time and 2 s after its end)
#[test]
fn the_interval_s_edges() {
    let dir = scratch("edges");
    let rec = record(&dir, ONE_WAKE);
    // From time - 2 s to time + seconds + 2 s (1 s here: 15:18:22..15:18:27).
    for (at, inside) in [
        (-2.5, false),
        (-2.0, true),
        (0.0, true),
        (3.0, true),
        (3.5, false),
    ] {
        let state = dir.join(format!("state{at}"));
        // A reading just before, so nothing is hidden.
        track(&state, &rec, w(at) - 2.6, 900.0);
        let (_, _, ours, words) = track(&state, &rec, w(at) + 10.0, 10.0);
        assert_eq!(ours, inside, "{at}: {words}");
    }
    fn w(at: f64) -> f64 {
        WAKE as f64 + at
    }
}

// spec: none (an input of ours hides what came before it, unless the clock was read just before)
#[test]
fn an_input_of_ours_without_a_reading_before_it_counts_the_pc_used_until_it() {
    let dir = scratch("hidden");
    let w = WAKE as f64;
    // No reading before the wake: the PC counts as used up to the
    // interval's start (15:18:22).
    let rec = record(&dir, ONE_WAKE);
    let (p, _, ours, words) = track(&dir.join("s1"), &rec, w + 60.0, 60.0);
    assert!(ours && (p - 62.0).abs() < 0.2, "{p} {words}");
    assert!(words.contains("counts as used up to 15:18:22"), "{words}");
    // A reading long before (10 minutes): the same.
    let s2 = dir.join("s2");
    track(&s2, &rec, w - 600.0, 100.0);
    let (p, _, _, _) = track(&s2, &rec, w + 60.0, 60.0);
    assert!((p - 62.0).abs() < 0.2, "{p}");
    // The writer's own reading in the line tells what the wake hid.
    let rec = record(
        &dir,
        "2026-11-27T15:18:24-08:00\ts2-reborn s2-viewer\tdisplay wake (a pointer move of 0 px) before a timed step, the clock read 1475.9 s idle just before\t1\n",
    );
    let (p, _, ours, words) = track(&dir.join("s3"), &rec, w + 60.0, 60.0);
    assert!(ours && (p - 1535.9).abs() < 0.2, "{p} {words}");
    assert!(words.contains("the writer's reading"), "{words}");
}

// spec: none (a record that cannot be read counts as no record)
#[test]
fn an_unreadable_record_is_no_record() {
    let dir = scratch("unreadable");
    let w = WAKE as f64;
    let check = |rec: &Path, name: &str| {
        let state = dir.join(name);
        track(&state, rec, w - 3.0, 600.0);
        let (p, _, ours, words) = track(&state, rec, w + 30.0, 29.8);
        assert!(!ours && (p - 29.8).abs() < 0.2, "{name}: {words}");
        assert!(words.ends_with("from no job of ours"), "{words}");
    };
    check(&dir.join("missing.log"), "missing");
    // A folder in the record's place.
    std::fs::create_dir_all(dir.join("folder.log")).unwrap();
    check(&dir.join("folder.log"), "folder");
    // Lines that do not read: bad times, seconds, too few fields.
    let rec = record(
        &dir,
        "2026-11-27 15:18:24\tx\ty\t1\n2026-11-27T15:18:24-08:00\tx\ty\tlong\n2026-11-27T15:18:24-08:00\tx\t1\n\n",
    );
    check(&rec, "garbled");
    assert_eq!(bash(&format!("own_input_lines '{}'", rec.display())), "");
    // A file nobody may read (root reads everything: skip then).
    let locked = record(&dir, ONE_WAKE);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_err() {
        check(&locked, "locked");
    }
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
}

// spec: none (the record's writer appends one line of four fields, and the offsets read right)
#[test]
fn a_note_is_appended_and_read_back() {
    let dir = scratch("note");
    let rec = dir.join("own-input.log");
    std::fs::write(&rec, ONE_WAKE).unwrap();
    let r = rec.display();
    bash(&format!(
        "S2_OWN_INPUT_LOG='{r}' own_input_note 's2-reborn test' 'a stand-in wake' 4"
    ));
    let text = std::fs::read_to_string(&rec).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], ONE_WAKE.trim_end());
    let f: Vec<&str> = lines[1].split('\t').collect();
    assert_eq!(&f[1..], ["s2-reborn test", "a stand-in wake", "4"]);
    // The same moment in three offsets.
    let rec = record(
        &dir,
        "2026-11-27T15:18:24-08:00\ta\tx\t1\n2026-11-27T23:18:24Z\tb\tx\t1\n2026-11-28T00:48:24+01:30\tc\tx\t1\n",
    );
    let read = bash(&format!("own_input_lines '{}'", rec.display()));
    for l in read.lines() {
        assert!(
            l.starts_with(&format!("{} {} -1 ", WAKE - 2, WAKE + 3)),
            "{l}"
        );
    }
    // No folder for the record: said, and the job goes on.
    let out = Command::new("bash")
        .arg("-c")
        .arg(format!(
            "source '{}'; S2_OWN_INPUT_LOG=/nonexistent/x/own.log own_input_note a b 1; echo goes-on",
            repo().join("scripts/own-input.sh").display()
        ))
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "goes-on\n");
    assert!(String::from_utf8_lossy(&out.stderr).contains("could not write the record"));
}

/// A made-up clock for `run-desk.sh`: readings every 0.2 s of the time
/// since the epoch second in the file `LASTIN`.
const WATCH: &str = r#"#!/usr/bin/env bash
end=$(( $(date +%s) + ${1%.*} ))
while :; do
  now=$(date +%s.%N); li=$(cat "$LASTIN")
  awk -v n="$now" -v l="$li" 'BEGIN { printf "%.1f %.1f\n", n, n - l }'
  [ -n "$2" ] && [ -e "$2" ] && break
  [ "$(date +%s)" -ge "$end" ] && break
  sleep 0.2
done
"#;

// spec: none (a run is not thrown away for its own input and is for input of no job of ours)
#[test]
fn the_guard_keeps_a_run_with_its_own_input_and_throws_away_one_with_other_input() {
    let dir = scratch("desk");
    let watch = dir.join("watch.sh");
    std::fs::write(&watch, WATCH).unwrap();
    std::fs::set_permissions(&watch, std::fs::Permissions::from_mode(0o755)).unwrap();
    let lastin = dir.join("lastin");
    let rec = dir.join("own-input.log");
    std::fs::write(&rec, "").unwrap();
    // The run: with a line first or not, then "input" (the clock's last
    // input set to now), then a second.
    let run = |name: &str, with_line: bool| -> (i32, String) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        std::fs::write(&lastin, format!("{}\n", now - 700)).unwrap();
        let note = if with_line {
            "source scripts/own-input.sh; own_input_note 's2-reborn test' 'a stand-in wake' 1; "
        } else {
            ""
        };
        let cmd = format!(
            "{note}sleep 0.5; date +%s > '{}'; sleep 1",
            lastin.display()
        );
        let out = dir.join(name);
        let status = Command::new("bash")
            .arg(repo().join("scripts/run-desk.sh"))
            .args([out.to_str().unwrap(), "job", "24:00", "bash", "-c", &cmd])
            .env("S2_IDLE_WATCH", &watch)
            .env("LASTIN", &lastin)
            .env("S2_DESK_BUSY", "true")
            .env("S2_OWN_INPUT_LOG", &rec)
            .env("WATCH_S", "1")
            .env("LICENCE_GAP", "0")
            .env("TRIES", "1")
            .status()
            .unwrap();
        let log = std::fs::read_to_string(out.join("guard.log")).unwrap_or_default();
        (status.code().unwrap_or(-1), log)
    };
    let (rc, log) = run("own", true);
    assert_eq!(rc, 0, "{log}");
    assert!(log.contains("job kept (rc 0"), "{log}");
    assert!(
        log.contains("clock: own input at") && log.contains("s2-reborn test: a stand-in wake"),
        "{log}"
    );
    let (rc, log) = run("other", false);
    assert_eq!(rc, 3, "{log}");
    assert!(log.contains("job try 1 THROWN AWAY"), "{log}");
    assert!(log.contains("from no job of ours"), "{log}");
    assert!(!log.to_lowercase().contains("human"), "{log}");
}
