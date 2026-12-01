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
    let ran = std::process::Command::new("/usr/bin/sample")
        .arg(std::process::id().to_string())
        .arg("2")
        .arg("-file")
        .arg(&file)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match ran {
        Ok(s) if s.success() => eprintln!("[fuxx] stall: sample in {}", file.display()),
        Ok(s) => eprintln!("[fuxx] stall: sample failed ({s})"),
        Err(e) => eprintln!("[fuxx] stall: sample failed ({e})"),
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
mod tests {
    use super::*;

    #[test]
    fn a_stall_is_said_once_and_its_end_once() {
        let mut w = Watch::default();
        assert_eq!(w.look(1_000, 900, 0), None, "a fresh beat");
        assert_eq!(w.look(4_000, 900, 0), Some(Found::Stalled { ms: 3_100 }));
        assert_eq!(w.look(5_000, 900, 0), None, "said once");
        assert_eq!(w.look(9_000, 900, 0), None, "still once");
        assert_eq!(
            w.look(10_000, 9_800, 0),
            Some(Found::Recovered { ms: 8_900 })
        );
        assert_eq!(w.look(11_000, 10_900, 0), None);
    }

    #[test]
    fn a_late_look_judges_nothing() {
        let mut w = Watch::default();
        // The Mac slept: the watcher woke 20 s late, the beat as old.
        assert_eq!(w.look(21_000, 900, 20_000), None);
        // The next look is on time and the beat came back.
        assert_eq!(w.look(22_000, 21_400, 0), None);
    }

    #[test]
    fn no_beat_yet_is_no_stall() {
        let mut w = Watch::default();
        assert_eq!(w.look(60_000, 0, 0), None);
    }

    #[test]
    fn the_newest_samples_stay() {
        let names: Vec<PathBuf> = (1..=7)
            .rev()
            .map(|i| PathBuf::from(format!("/l/stall-{}.txt", 1_000 + i)))
            .collect();
        let gone = to_prune(names);
        assert_eq!(
            gone,
            vec![
                PathBuf::from("/l/stall-1001.txt"),
                PathBuf::from("/l/stall-1002.txt")
            ]
        );
        assert!(to_prune(vec![PathBuf::from("/l/stall-1.txt")]).is_empty());
        assert!(is_sample(Path::new("/l/stall-9.txt")));
        assert!(!is_sample(Path::new("/l/fuxx.log")));
    }
}
