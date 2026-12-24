//! Energy Impact, as macOS figures it: `top`'s `POWER` column, from its second sample (the
//! first has nothing to compare with). One `top` run costs about 0.9 s of system CPU whatever
//! its filter (measured 2026-12-24), so it runs only while the popover is open.

use std::collections::HashMap;
use std::process::Command;
use std::time::Duration;

use fuxx_base::proc::{Ran, run_capped_outcome};

/// `top -l 2 -s 1` takes about 2 s; past this it's given up.
pub const TOP_CAP: Duration = Duration::from_secs(4);

/// Each process's Energy Impact (`pids`'), now; none when `top` fails or runs past `TOP_CAP`.
/// No pids: nothing is run. Blocks: call it off the UI thread.
pub fn energy(pids: &[u32]) -> Option<HashMap<u32, f32>> {
    if pids.is_empty() {
        return Some(HashMap::new());
    }
    let mut top = Command::new("/usr/bin/top");
    top.args(["-l", "2", "-s", "1", "-stats", "pid,power"]);
    for pid in pids {
        top.arg("-pid").arg(pid.to_string());
    }
    match run_capped_outcome(top, None, TOP_CAP) {
        Ran::Exited(Some(0), out) => Some(parse_top(&out)),
        _ => None,
    }
}

/// `top -l 2 -stats pid,power`'s output read: the rows after the last `PID` header (the
/// second sample), each a pid and its power. A row that doesn't read so is skipped.
pub fn parse_top(out: &str) -> HashMap<u32, f32> {
    let lines: Vec<&str> = out.lines().collect();
    let Some(header) = lines
        .iter()
        .rposition(|l| l.trim_start().starts_with("PID"))
    else {
        return HashMap::new();
    };
    lines[header + 1..]
        .iter()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let pid = words.next()?.parse().ok()?;
            let power = words.next()?.parse().ok()?;
            Some((pid, power))
        })
        .collect()
}
