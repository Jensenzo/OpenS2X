//! What the workspace's seeded fuzzers share (`docs/test-coverage.md`,
//! "Damaged files"): how long a run lasts, and a watchdog that turns a hang
//! into a failure with the input that caused it.
//!
//! A fuzzer feeds each damaged input to [`Watchdog::feed`] before it hands
//! it on. When no new input comes for the watchdog's limit, the input that
//! is still running is written to `target/fuzz-failures/<name>-hang.bin`
//! and the process ends with a message: a hang cannot be caught like a
//! panic.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a fuzzer runs: `FUZZ_SECONDS` (until that much time has passed,
/// going round its seeds as often as it takes), else `FUZZ_ROUNDS` damaged
/// copies per seed, else the fuzzer's own number.
#[derive(Debug, Clone, Copy)]
pub struct Budget {
    pub rounds: u64,
    deadline: Option<Instant>,
}

impl Budget {
    /// The budget the environment sets, `default_rounds` without one.
    pub fn from_env(default_rounds: u64) -> Self {
        let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
        match number("FUZZ_SECONDS") {
            Some(s) => Self {
                rounds: u64::MAX,
                deadline: Some(Instant::now() + Duration::from_secs(s)),
            },
            None => Self {
                rounds: number("FUZZ_ROUNDS").unwrap_or(default_rounds),
                deadline: None,
            },
        }
    }

    /// Whether the run's time is up (never, for a budget of rounds).
    pub fn over(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
    }

    /// Whether the run goes by time: the fuzzer goes round its seeds again
    /// until [`Budget::over`].
    pub fn timed(&self) -> bool {
        self.deadline.is_some()
    }
}

struct Shared {
    input: Mutex<(String, Vec<u8>)>,
    fed: AtomicU64,
    done: AtomicBool,
}

/// The hang watchdog of one fuzzer (see the module).
pub struct Watchdog {
    shared: Arc<Shared>,
}

/// The folder the fuzzers write their failing inputs to.
pub fn failures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/fuzz-failures")
}

impl Watchdog {
    /// A watchdog that ends the process when one input runs longer than
    /// `limit`; `FUZZ_HANG_SECONDS` sets another limit.
    pub fn start(limit: Duration) -> Self {
        let limit = std::env::var("FUZZ_HANG_SECONDS")
            .ok()
            .and_then(|v| v.parse().ok())
            .map_or(limit, Duration::from_secs);
        let shared = Arc::new(Shared {
            input: Mutex::new((String::new(), Vec::new())),
            fed: AtomicU64::new(0),
            done: AtomicBool::new(false),
        });
        let watched = Arc::clone(&shared);
        std::thread::spawn(move || {
            let (mut seen, mut since) = (u64::MAX, Instant::now());
            while !watched.done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(250));
                let fed = watched.fed.load(Ordering::Relaxed);
                if fed != seen {
                    (seen, since) = (fed, Instant::now());
                } else if since.elapsed() > limit {
                    let (name, input) = watched.input.lock().map(|i| i.clone()).unwrap_or_default();
                    let dir = failures_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let file = dir.join(format!("{name}-hang.bin"));
                    let _ = std::fs::write(&file, &input);
                    eprintln!(
                        "fuzz: {name}: one input ran longer than {} s, written to {}",
                        limit.as_secs(),
                        file.display()
                    );
                    std::process::abort();
                }
            }
        });
        Self { shared }
    }

    /// The input about to run, named for the file a hang writes.
    pub fn feed(&self, name: &str, input: &[u8]) {
        if let Ok(mut i) = self.shared.input.lock() {
            i.0.clear();
            i.0.push_str(name);
            i.1.clear();
            i.1.extend_from_slice(input);
        }
        self.shared.fed.fetch_add(1, Ordering::Relaxed);
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        self.shared.done.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: none (the fuzzers' budget)
    #[test]
    fn a_budget_of_rounds_never_runs_out_of_time() {
        let b = Budget {
            rounds: 3,
            deadline: None,
        };
        assert!(!b.over() && !b.timed());
        let t = Budget {
            rounds: u64::MAX,
            deadline: Some(Instant::now()),
        };
        assert!(t.over() && t.timed());
    }
}
