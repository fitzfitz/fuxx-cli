//! The stall watchdog (chore 55, your pick "Log + stall watchdog", 2026-12-01): fuxx froze once
//! after a click on its banner and couldn't be reproduced, so the window now notices when its main
//! thread stops answering. The main thread beats every `BEAT`; a watcher thread looks every
//! `LOOK`, and once the beat is `STALL_MS` old it writes a line to `fuxx.log` and a `sample` of
//! the process next to it (`stall-<unix seconds>.txt`, the newest `KEEP` kept), once per stall; a
//! line again when the beat comes back. A look that itself came late (the Mac asleep, App Nap)
//! says nothing: the beat was held up with it. From the app bundle only (`fuxx.log` is there).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// How long `sample` (2 s of samples, then symbols) may take before it is stopped.
const SAMPLE_CAP: std::time::Duration = std::time::Duration::from_secs(30);

/// How often the main thread beats.
pub const BEAT: Duration = Duration::from_millis(500);
/// How often the watcher looks.
const LOOK: Duration = Duration::from_secs(1);
/// A beat this old is a stall.
const STALL_MS: u64 = 3_000;
/// A look this much later than asked was held up itself: it judges nothing.
const LATE_MS: u64 = 1_500;
/// The newest samples kept.
const KEEP: usize = 5;

/// The last beat, in ms since the watch started (0: none yet).
static LAST_BEAT: AtomicU64 = AtomicU64::new(0);

/// What a look found.
#[derive(Debug, PartialEq, Eq)]
pub enum Found {
    /// The beat is `ms` old: a stall begins (said once).
    Stalled { ms: u64 },
    /// The beat came back after a stall of about `ms`.
    Recovered { ms: u64 },
}

/// The watcher's memory between looks: the last beat when a stall was said, while it lasts.
#[derive(Debug, Default)]
pub struct Watch {
    stalled_since: Option<u64>,
}

impl Watch {
    /// A look at `now` (ms), the last beat at `beat` (ms, 0 = none yet), this look `late` ms
    /// after it was due.
    pub fn look(&mut self, now: u64, beat: u64, late: u64) -> Option<Found> {
        if beat == 0 {
            return None;
        }
        let age = now.saturating_sub(beat);
        match self.stalled_since {
            None if age >= STALL_MS && late < LATE_MS => {
                self.stalled_since = Some(beat);
                Some(Found::Stalled { ms: age })
            }
            Some(since) if beat > since => {
                self.stalled_since = None;
                Some(Found::Recovered {
                    ms: beat.saturating_sub(since),
                })
            }
            _ => None,
        }
    }
}

/// Of `samples` (`stall-<unix seconds>.txt`), the ones to delete so the newest `KEEP` stay.
pub fn to_prune(mut samples: Vec<PathBuf>) -> Vec<PathBuf> {
    samples.sort();
    let extra = samples.len().saturating_sub(KEEP);
    samples.truncate(extra);
    samples
}

fn is_sample(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("stall-") && n.ends_with(".txt"))
}

/// The main thread's beat (`main` calls it every `BEAT` from a foreground task).
pub fn beat(start: Instant) {
    let ms = start.elapsed().as_millis() as u64;
    LAST_BEAT.store(ms.max(1), Ordering::Relaxed);
}

/// Start the watcher thread, writing its samples into `dir`.
pub fn start(start: Instant, dir: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("fuxx-stall-watch".into())
        .spawn(move || {
            let mut watch = Watch::default();
            loop {
                let asked = Instant::now();
                std::thread::sleep(LOOK);
                let late = asked.elapsed().saturating_sub(LOOK).as_millis() as u64;
                let now = start.elapsed().as_millis() as u64;
                match watch.look(now, LAST_BEAT.load(Ordering::Relaxed), late) {
                    Some(Found::Stalled { ms }) => {
                        eprintln!(
                            "[fuxx] stall: the window hasn't answered for {:.1} s; sampling it",
                            ms as f64 / 1000.0
                        );
                        sample(&dir);
                    }
                    Some(Found::Recovered { ms }) => {
                        eprintln!("[fuxx] stall over after about {:.1} s", ms as f64 / 1000.0);
                    }
                    None => {}
                }
            }
        });
}

/// `sample` this process for 2 s into `dir/stall-<unix seconds>.txt`, then prune old ones.
fn sample(dir: &Path) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let file = dir.join(format!("stall-{secs}.txt"));
    let mut sample = std::process::Command::new("/usr/bin/sample");
    sample
        .arg(std::process::id().to_string())
        .arg("2")
        .arg("-file")
        .arg(&file);
    if fuxx_base::proc::run_ok(sample, SAMPLE_CAP) {
        eprintln!("[fuxx] stall: sample in {}", file.display());
    } else {
        eprintln!("[fuxx] stall: sample failed");
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        let samples = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| is_sample(p))
            .collect();
        for old in to_prune(samples) {
            let _ = std::fs::remove_file(old);
        }
    }
}

#[cfg(test)]
#[path = "stall_watch_tests.rs"]
mod tests;
