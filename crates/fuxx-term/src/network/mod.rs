//! The network monitor's reads (M11bd): which of fuxx's processes talk to which hosts, and how
//! much, from one `/usr/bin/nettop -n -L 1 -x -m tcp -J bytes_in,bytes_out` run (no root, ~60 ms,
//! capped at 2 s, off the UI thread). Each connection's counts are its own since it opened; a
//! process's cover only its open connections (a closed one's bytes are gone from it at once), so
//! the totals are added up read to read by the caller. An address's name: its reverse name
//! (`dscacheutil`), when it has one.
//!
//! `parse_nettop`, `read_flows`, `parse_name`, `read_name` and `bytes_text` are pure; `flows` and
//! `reverse_name` run the tools and block, so they're called on the background executor.

mod history;
mod ledger;
mod nettop;

use std::net::{IpAddr, SocketAddr};
use std::process::Command;

use fuxx_base::proc::{Ran, run_capped_outcome};
use fuxx_git::run::GIT_CAP;

pub use history::{READS, Read, rate_text};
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

impl Traffic {
    /// Both together, saturating.
    pub fn plus(self, other: Self) -> Self {
        Self {
            sent: self.sent.saturating_add(other.sent),
            received: self.received.saturating_add(other.received),
        }
    }
}

/// Every process's TCP connections now (the ledger keeps each one's counts, whoever owns it);
/// none when `nettop` fails or takes longer than `GIT_CAP` (2 s). Blocks: call it off the UI
/// thread.
pub fn flows() -> Option<Vec<Flow>> {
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
    read_flows(run_capped_outcome(nettop, None, GIT_CAP))
}

/// What a `nettop` run said, read; none unless it ran to its end with 0.
pub(crate) fn read_flows(ran: Ran) -> Option<Vec<Flow>> {
    Some(parse_nettop(&ran.success()?))
}

/// `bytes` as the popover writes them: `512 B`, `13 KB`, `2.1 MB`, `949 MB`, `1.0 GB` (1024-based,
/// as `resources::memory_text`).
pub fn bytes_text(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * KB;
    const GB: u64 = MB * KB;
    // The unit is chosen after rounding: 1023.96 MB is `1.0 GB`, not `1024 MB`.
    let kb = (bytes + KB / 2) / KB;
    let mb = bytes.saturating_add(MB / 2) / MB;
    let mb_tenths = bytes.saturating_mul(10).saturating_add(MB / 2) / MB;
    match bytes {
        b if b < KB => format!("{b} B"),
        _ if kb < KB => format!("{kb} KB"),
        _ if mb_tenths < 1000 => format!("{:.1} MB", mb_tenths as f64 / 10.0),
        _ if mb < KB => format!("{mb} MB"),
        b => format!("{:.1} GB", b as f64 / GB as f64),
    }
}

/// The first `name:` in what `dscacheutil -q host` said; none when it named nothing.
pub fn parse_name(text: &str) -> Option<String> {
    let name = text.lines().find_map(|l| l.strip_prefix("name:"))?.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// What a `dscacheutil -q host` run said: `Some(name)` or `Some(None)` (it has none), or none
/// when the lookup failed (asked again later).
pub(crate) fn read_name(ran: Ran) -> Option<Option<String>> {
    Some(parse_name(&ran.success()?))
}

/// `ip`'s reverse name, through macOS's own resolver: as `read_name`, none when the lookup
/// fails or takes longer than `GIT_CAP`. Blocks: call it off the UI thread.
pub fn reverse_name(ip: IpAddr) -> Option<Option<String>> {
    let mut ask = Command::new("/usr/bin/dscacheutil");
    ask.args(["-q", "host", "-a", "ip_address"])
        .arg(ip.to_string());
    read_name(run_capped_outcome(ask, None, GIT_CAP))
}

#[cfg(test)]
mod tests;
