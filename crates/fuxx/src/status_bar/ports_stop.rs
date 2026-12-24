//! Stop and Force Stop sent (M11bc): only to the very process the row showed (its start time
//! still the same), decided on a process list read at the click (`ports_rows::stop_signal`).
//! `send` blocks (`ps`, one kernel call): call it off the UI thread.

use fuxx_base::proc::{Signal, signal, signal_group};
use fuxx_term::procs::ps_table;
use fuxx_term::resources::{Usage, read_usage};

use super::ports_rows::{StopSignal, stop_signal};

/// Whether `now` (the pid's usage read just now) is still the process that started at
/// `started`: none (gone) or another start (its pid reused) is not.
pub(super) fn same_process(started: u64, now: Option<Usage>) -> bool {
    now.is_some_and(|u| u.started == started)
}

/// Stop (or, `force`, Force Stop) process `pid`, started at `started`, under terminal shell
/// `shell` (none: not a terminal tab's): Ctrl-C to its terminal's foreground group, or `SIGTERM`
/// to it; `SIGKILL` to it for Force Stop. True when a signal went.
pub(super) fn send(pid: u32, started: u64, shell: Option<u32>, force: bool) -> bool {
    if !same_process(started, read_usage(pid)) {
        return false;
    }
    if force {
        return signal(pid, Signal::Kill);
    }
    let Some(table) = ps_table() else {
        return false;
    };
    match stop_signal(&table, pid, shell) {
        Some(StopSignal::Interrupt { pgid }) => signal_group(pgid, Signal::Interrupt),
        Some(StopSignal::Terminate { pid }) => signal(pid, Signal::Terminate),
        None => false,
    }
}

#[cfg(test)]
#[path = "ports_stop_tests.rs"]
mod tests;
