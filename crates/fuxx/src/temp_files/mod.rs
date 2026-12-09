//! Temp files (the temp-files chore after M11aw, 2026-12-05): each local terminal tab and agent tab gets its own temp
//! folder under fuxx's folder, through `TMPDIR`, so what agents and their tools leave behind is in one place you can
//! see and clean. A folder belongs to the process it was made for (whoever spawns it claims it); Clean deletes the
//! folders whose process has ended, the sweep those closed longer than the setting. This file is the door. Must not:
//! delete anything but a folder of ours, or one whose process still runs.

mod row;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

pub(crate) use model::{Keep, size_label};
pub(crate) use row::{TempFilesRow, keep_switch};
pub(crate) use store::{Tidied, size_of};

use fuxx_base::temp_files::{model, store};
use model::Why;

/// Given to agents that take extra instructions (Claude, Codex).
pub(crate) const INSTRUCTION: &str = "For scratch files, use $TMPDIR, not /tmp.";

/// This build's root: none in unit tests (they never touch your folders), a scene's own folder in the screenshots.
pub(crate) fn root() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    #[cfg(feature = "ui-shots")]
    return Some(fuxx_base::test_temp::dir("temp-files"));
    #[cfg(not(feature = "ui-shots"))]
    crate::workspace::home_dir().map(|home| store::root_for(&home, cfg!(debug_assertions)))
}

/// A new folder for a tab of `kind` (`terminal`, or the agent's program); none (logged) if it can't be made.
pub(crate) fn dir_for(kind: &str) -> Option<PathBuf> {
    dir_for_tab(None, kind)
}

/// A tab's folder: `prev` (the one its agent had before restarting) while it is still there, else a new one.
pub(crate) fn dir_for_tab(prev: Option<&std::path::Path>, kind: &str) -> Option<PathBuf> {
    let root = root()?;
    store::reuse_or_new(&root, prev, &model::kind_of(kind), SystemTime::now())
        .inspect_err(|e| eprintln!("[fuxx] temp files: {}: {e}", root.display()))
        .ok()
}

/// `TMPDIR`'s value for `dir`: with the trailing `/`, as macOS's own.
pub(crate) fn tmpdir_value(dir: &std::path::Path) -> String {
    format!("{}/", dir.display())
}

/// The process `pid` was started with `tmpdir` as its `TMPDIR`: when that is one of our folders, it is now `pid`'s.
pub(crate) fn claim(tmpdir: Option<&OsStr>, pid: u32) {
    let Some(root) = root() else {
        return;
    };
    if let Err(e) = store::claim_under(&root, tmpdir, pid) {
        eprintln!("[fuxx] temp files: claim: {e}");
    }
}

/// The running processes (zombies aside); none when `ps` fails, so nothing is deleted.
fn alive() -> Option<HashSet<u32>> {
    crate::procs::ps_table().map(|table| {
        table
            .iter()
            .filter(|p| !p.is_zombie())
            .map(|p| p.pid)
            .collect()
    })
}

fn tidy(why: Why) -> Tidied {
    let Some(root) = root() else {
        return Tidied::default();
    };
    store::tidy(&root, alive, SystemTime::now(), why)
}

/// Deletes every closed tab's folder. Blocking.
pub(crate) fn clean() -> Tidied {
    tidy(Why::Clean)
}

/// Deletes the folders closed longer than `keep`. Blocking.
pub(crate) fn sweep(keep: Keep) -> Tidied {
    tidy(Why::Sweep(keep))
}

/// The bytes in every folder. Blocking.
pub(crate) fn size() -> u64 {
    root().map(|root| store::size_of(&root)).unwrap_or(0)
}

/// How often the sweep runs while fuxx is open.
const SWEEP_EVERY: Duration = Duration::from_secs(60 * 60);

/// Sweeps now and every hour, with the setting as it is each time, off the UI thread.
pub(crate) fn start_sweeping(cx: &mut gpui::App) {
    cx.spawn(async move |cx| {
        loop {
            let keep = cx.update(|cx| {
                cx.try_global::<crate::appearance::Appearance>()
                    .map(|a| a.temp_files_keep)
                    .unwrap_or_default()
            });
            let tidied = cx
                .background_executor()
                .spawn(async move { sweep(keep) })
                .await;
            if tidied.removed > 0 {
                let freed = size_label(tidied.freed);
                eprintln!(
                    "[fuxx] temp files: {} closed tabs' folders deleted ({freed})",
                    tidied.removed
                );
            }
            cx.background_executor().timer(SWEEP_EVERY).await;
        }
    })
    .detach();
}
