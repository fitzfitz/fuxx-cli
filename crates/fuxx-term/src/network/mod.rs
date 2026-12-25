//! The network monitor's reads (M11bd): which of fuxx's processes talk to which hosts, and how
//! much, from one `/usr/bin/nettop -n -L 1 -x -m tcp -J bytes_in,bytes_out` run (no root, ~60 ms,
//! capped at 2 s, off the UI thread). Each connection's counts are its own since it opened; a
//! process's cover only its open connections (a closed one's bytes are gone from it at once), so
//! the totals are added up read to read by the caller. An address's name: its reverse name
//! (`dscacheutil`), when it has one.
//!
//! `parse_nettop`, `read_flows`, `parse_name` and `bytes_text` are pure; `flows` and
//! `reverse_name` run the tools and block, so they're called on the background executor.

mod ledger;
mod nettop;

use std::net::{IpAddr, SocketAddr};
use std::process::Command;

use fuxx_base::proc::{Ran, run_capped_outcome};
use fuxx_git::run::GIT_CAP;

pub use ledger::{Host, Ledger, RECENT};
pub use nettop::parse_nettop;

/// One TCP connection of process `pid`, and what went each way on it since it opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Flow {
    pub pid: u32,
    pub local: SocketAddr,
    pub remote: SocketAddr,
    pub sent: u64,
    pub received: u64,
}

/// Bytes sent and received.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub sent: u64,
    pub received: u64,
}

/// Processes `pids`' TCP connections now; none when `nettop` fails or takes longer than
/// `GIT_CAP` (2 s). Blocks: call it off the UI thread.
pub fn flows(pids: &[u32]) -> Option<Vec<Flow>> {
    let mut nettop = Command::new("/usr/bin/nettop");
    nettop.args([
        "-n",
        "-L",
        "1",
        "-x",
        "-m",
        "tcp",
        "-J",
        "bytes_in,bytes_out",
    ]);
    read_flows(run_capped_outcome(nettop, None, GIT_CAP), pids)
}

/// What a `nettop` run said, read and kept to `pids`; none unless it ran to its end with 0.
pub(crate) fn read_flows(ran: Ran, pids: &[u32]) -> Option<Vec<Flow>> {
    let out = ran.success()?;
    let mut flows = parse_nettop(&out);
    flows.retain(|f| pids.contains(&f.pid));
    Some(flows)
}

/// `bytes` as the popover writes them: `512 B`, `13 KB`, `2.1 MB`, `1.0 GB` (1024-based, as
/// `resources::memory_text`).
pub fn bytes_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    const GB: u64 = MB * KB;
    let kb = (bytes + KB / 2) / KB;
    match bytes {
        b if b < KB => format!("{b} B"),
        _ if kb < KB => format!("{kb} KB"),
        b if b < GB => format!("{:.1} MB", b as f64 / MB as f64),
        b => format!("{:.1} GB", b as f64 / GB as f64),
    }
}

/// The first `name:` in what `dscacheutil -q host` said; none when it named nothing.
pub fn parse_name(text: &str) -> Option<String> {
    let name = text.lines().find_map(|l| l.strip_prefix("name:"))?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// `ip`'s reverse name, through macOS's own resolver; none when it has none, or the lookup
/// fails or takes longer than `GIT_CAP`. Blocks: call it off the UI thread.
pub fn reverse_name(ip: IpAddr) -> Option<String> {
    let mut ask = Command::new("/usr/bin/dscacheutil");
    ask.args(["-q", "host", "-a", "ip_address"])
        .arg(ip.to_string());
    parse_name(&run_capped_outcome(ask, None, GIT_CAP).success()?)
}

#[cfg(test)]
mod tests;
