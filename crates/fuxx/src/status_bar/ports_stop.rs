//! Stop and Force Stop sent (M11bc): only to the very process the row showed (its start time
//! still the same, checked just before the signal), decided on a process list read at the click
//! (`ports_rows::stop_signal`, `force_targets`). `send` blocks (`ps`, maybe `lsof`, kernel
//! calls): call it off the UI thread.

use fuxx_base::proc::{Signal, signal, signal_group};
use fuxx_term::procs::{descendants, listeners, ps_table};
use fuxx_term::resources::{Usage, read_usage};

use super::ports_rows::{StopSignal, force_targets, stop_signal};

/// Whether `now` (the pid's usage read just now) is still the process that started at
/// `started`: none (gone) or another start (its pid reused) is not.
pub(super) fn same_process(started: u64, now: Option<Usage>) -> bool {
    now.is_some_and(|u| u.started == started)
}

/// Stop (or, `force`, Force Stop) process `pid`, started at `started`, listening on `port`
/// under terminal shell `shell` (none: not a terminal tab's): Ctrl-C to its terminal's
/// foreground group, or `SIGTERM` to it; for Force Stop, `SIGKILL` to it and to those below it
/// holding `port` too (a reloader's worker). True when a signal went.
pub(super) fn send(pid: u32, started: u64, port: u16, shell: Option<u32>, force: bool) -> bool {
    let Some(table) = ps_table() else {
        return false;
    };
    let decided = match force {
        true => {
            let below = descendants(&table, pid);
            let listening = listeners(&below).unwrap_or_default();
            Err(force_targets(&table, &listening, pid, port))
        }
        false => match stop_signal(&table, pid, shell) {
            Some(how) => Ok(how),
            None => return false,
        },
    };
    // Checked last, just before the signal: the pid not reused meanwhile.
    if !same_process(started, read_usage(pid)) {
        return false;
    }
    match decided {
        Ok(StopSignal::Interrupt { pgid }) => signal_group(pgid, Signal::Interrupt),
        Ok(StopSignal::Terminate { pid }) => signal(pid, Signal::Terminate),
        // The row's process first (`force_targets` puts it first), then its holders below, seen
        // on the port just now; whether the first went is the answer.
        Err(targets) => {
            let sent: Vec<bool> = targets
                .into_iter()
                .map(|t| signal(t, Signal::Kill))
                .collect();
            sent.first().copied().unwrap_or(false)
        }
    }
}

#[cfg(test)]
#[path = "ports_stop_tests.rs"]
mod tests;
