//! `nettop`'s log lines, read (pure): a `name.pid,in,out,` line per process (its name cut short,
//! its pid after the last `.`), and under it a line per TCP connection, `tcp4 L:port<->R:port,in,out,`
//! or `tcp6 L.port<->R.port,in,out,` (IPv6 puts a `.` before the port).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use super::Flow;

/// The connections in `text`, each under the process line above it. Skipped: listening sockets
/// (`*`), a remote on this Mac (loopback), lines that don't read. IPv4-mapped IPv6 reads as IPv4.
pub fn parse_nettop(text: &str) -> Vec<Flow> {
    let mut pid: Option<u32> = None;
    let mut flows = Vec::new();
    for line in text.lines() {
        // `<first>,in,out,`: split from the right, as a process's name may have a comma in it.
        let fields: Vec<&str> = line.rsplitn(4, ',').collect();
        let [_, out, received, first] = fields[..] else {
            continue;
        };
        match first
            .strip_prefix("tcp4 ")
            .or_else(|| first.strip_prefix("tcp6 "))
        {
            Some(pair) => {
                flows.extend(pid.and_then(|pid| connection(pid, pair, received, out)));
            }
            // A process line (the header's first field is empty).
            None if !first.is_empty() => {
                pid = first.rsplit_once('.').and_then(|(_, p)| p.parse().ok());
            }
            None => {}
        }
    }
    flows
}

/// One connection line's flow: `pair` is `local<->remote`, then its bytes in and out (empty
/// before any moved: 0).
fn connection(pid: u32, pair: &str, received: &str, out: &str) -> Option<Flow> {
    let (local, remote) = pair.split_once("<->")?;
    let (local, remote) = (address(local)?, address(remote)?);
    if remote.ip().is_loopback() {
        return None;
    }
    Some(Flow {
        pid,
        local,
        remote,
        received: count(received)?,
        sent: count(out)?,
    })
}

/// A byte count; an empty one is 0.
fn count(s: &str) -> Option<u64> {
    if s.is_empty() {
        Some(0)
    } else {
        s.parse().ok()
    }
}

/// `a.b.c.d:port` or `v6addr.port` (a link-local one's `%en0` scope dropped); none for `*`
/// (listening) or what doesn't read.
fn address(s: &str) -> Option<SocketAddr> {
    if s.starts_with('*') {
        return None;
    }
    if let Some((ip, port)) = s.rsplit_once(':')
        && let Ok(ip) = ip.parse::<Ipv4Addr>()
    {
        return Some(SocketAddr::new(IpAddr::V4(ip), port.parse().ok()?));
    }
    let (ip, port) = s.rsplit_once('.')?;
    let ip = ip.split_once('%').map_or(ip, |(ip, _scope)| ip);
    let ip: Ipv6Addr = ip.parse().ok()?;
    let ip = ip.to_ipv4_mapped().map_or(IpAddr::V6(ip), IpAddr::V4);
    Some(SocketAddr::new(ip, port.parse().ok()?))
}

#[cfg(test)]
#[path = "nettop_tests.rs"]
mod tests;
