use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use super::*;

const FIXTURE: &str = include_str!("fixtures/nettop.txt");

fn at(s: &str) -> SocketAddr {
    s.parse().expect("a socket address")
}

#[test]
fn parses_connections_under_their_process() {
    let flows = parse_nettop(FIXTURE);
    assert_eq!(flows.len(), 4, "{flows:?}");
    assert_eq!(
        flows[0],
        Flow {
            pid: 4100,
            local: at("192.168.0.5:50000"),
            remote: at("203.0.113.7:443"),
            sent: 3400,
            received: 1200,
        }
    );
}

#[test]
fn ipv6_port_after_the_last_dot() {
    let flows = parse_nettop(FIXTURE);
    assert!(flows.iter().any(|f| f.remote == at("[2001:db8::9]:443")));
}

#[test]
fn skips_listening_loopback_and_junk() {
    let flows = parse_nettop(FIXTURE);
    let ports: Vec<u16> = flows.iter().map(|f| f.remote.port()).collect();
    for skipped in [3000, 8080, 9000] {
        assert!(!ports.contains(&skipped), "{skipped} in {ports:?}");
    }
    assert!(flows.iter().all(|f| !f.remote.ip().is_loopback()));
    assert_eq!(flows.len(), 4);
}

#[test]
fn mapped_ipv6_reads_as_ipv4() {
    let flows = parse_nettop(FIXTURE);
    let ip = IpAddr::V4(Ipv4Addr::new(198, 51, 100, 3));
    assert!(flows.iter().any(|f| f.remote == SocketAddr::new(ip, 443)));
}

#[test]
fn cut_short_name_pid_after_last_dot() {
    let flows = parse_nettop(FIXTURE);
    assert_eq!(flows.last().map(|f| f.pid), Some(4200));
}
