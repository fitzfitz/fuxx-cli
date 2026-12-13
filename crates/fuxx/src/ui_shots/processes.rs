//! A scene's own processes, every one capped through the one runner: its setup commands (git in a
//! scratch repo, `kill`), the child runs of this program a scene starts, and the instant every
//! scene's clock stands at.

use super::*;

/// How long a scene's setup command (git in a scratch repo, `kill`) may take.
const SETUP_CAP: std::time::Duration = std::time::Duration::from_secs(60);
/// How long a child run of scenes may take before it is stopped (and its scene fails).
const CHILD_CAP: std::time::Duration = std::time::Duration::from_secs(300);

/// A scene's setup `command` under `SETUP_CAP`, through the one runner: its stdout when it exits 0,
/// else what went wrong (its stderr, or that it timed out or didn't start).
pub(super) fn run_setup(command: std::process::Command) -> Result<Vec<u8>, String> {
    use fuxx_base::proc::{Ran, RunOptions, run};
    let opts = RunOptions {
        capture_stderr: true,
        ..RunOptions::plain(SETUP_CAP)
    };
    match run(command, None, &opts) {
        Ran::Exited(Some(0), (out, _)) => Ok(out),
        Ran::Exited(code, (_, err)) => Err(format!(
            "exit {code:?}: {}",
            String::from_utf8_lossy(&err).trim()
        )),
        Ran::TimedOut => Err(format!("still running after {SETUP_CAP:?}")),
        Ran::Failed => Err("didn't start".into()),
    }
}

/// A child run (`child_run`) under `CHILD_CAP`, through the one runner; what it printed is passed
/// on. Whether it exited 0.
pub(super) fn run_child(command: std::process::Command) -> bool {
    use fuxx_base::proc::{Ran, RunOptions, run};
    let opts = RunOptions {
        capture_stderr: true,
        ..RunOptions::plain(CHILD_CAP)
    };
    match run(command, None, &opts) {
        Ran::Exited(code, (out, err)) => {
            print!("{}", String::from_utf8_lossy(&out));
            eprint!("{}", String::from_utf8_lossy(&err));
            code == Some(0)
        }
        Ran::TimedOut => {
            eprintln!("ui-shots: a child run was still going after {CHILD_CAP:?}; stopped");
            false
        }
        Ran::Failed => false,
    }
}

/// The instant every scene's clock stands at: 2026-11-11 09:41:00 UTC.
pub(super) const SCENE_CLOCK_MS: u64 = 1_794_390_060_000;

/// This program re-run on the scenes matching `filter`, as a child (`FUXX_SHOTS_CHILD=1`),
/// with this run's `--png` and `--all-themes`. The caller adds its own environment.
pub(super) fn child_run(filter: &str) -> std::process::Command {
    let exe = std::env::current_exe().expect("this program");
    let mut command = std::process::Command::new(exe);
    command.args(["__ui-shots", filter]).env(CHILD_ENV, "1");
    if options().png {
        command.arg("--png");
    }
    if options().all_themes {
        command.arg("--all-themes");
    }
    command
}
