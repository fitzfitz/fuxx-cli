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
        let fields: Vec<&str> = line.split(',').collect();
        let first = fields.first().copied().unwrap_or_default();
        match first
            .strip_prefix("tcp4 ")
            .or_else(|| first.strip_prefix("tcp6 "))
        {
            Some(pair) => flows.extend(pid.and_then(|pid| connection(pid, pair, &fields))),
            // A process line (the header's first field is empty).
            None if !first.is_empty() => {
                pid = first.rsplit_once('.').and_then(|(_, p)| p.parse().ok());
            }
            None => {}
        }
    }
    flows
}

/// One connection line's flow: `pair` is `local<->remote`, `fields[1]` bytes in, `fields[2]` out.
fn connection(pid: u32, pair: &str, fields: &[&str]) -> Option<Flow> {
    let (local, remote) = pair.split_once("<->")?;
    let (local, remote) = (address(local)?, address(remote)?);
    if remote.ip().is_loopback() {
        return None;
    }
    Some(Flow {
        pid,
        local,
        remote,
        received: fields.get(1)?.parse().ok()?,
        sent: fields.get(2)?.parse().ok()?,
    })
}

/// `a.b.c.d:port` or `v6addr.port`; none for `*` (listening) or what doesn't read.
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
    let ip: Ipv6Addr = ip.parse().ok()?;
    let ip = ip.to_ipv4_mapped().map_or(IpAddr::V6(ip), IpAddr::V4);
    Some(SocketAddr::new(ip, port.parse().ok()?))
}

#[cfg(test)]
#[path = "nettop_tests.rs"]
mod tests;
