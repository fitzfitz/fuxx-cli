use std::net::{TcpListener, TcpStream};

use fuxx_base::proc::Ran;

use super::*;

const FIXTURE: &str = include_str!("fixtures/nettop.txt");

/// Every process's flows (the ledger needs each connection's counts even while its pid
/// isn't one of fuxx's for a read).
#[test]
fn read_flows_reads_every_process() {
    let flows = read_flows(Ran::Exited(Some(0), FIXTURE.to_string())).expect("read");
    let mut pids: Vec<u32> = flows.iter().map(|f| f.pid).collect();
    pids.dedup();
    assert_eq!(pids, [4100, 4200, 4300]);
}

#[test]
fn read_flows_failed_is_none() {
    assert_eq!(read_flows(Ran::Exited(Some(1), FIXTURE.into())), None);
    assert_eq!(read_flows(Ran::TimedOut), None);
    assert_eq!(read_flows(Ran::Failed), None);
}

#[test]
fn bytes_text_units() {
    let cases = [
        (0, "0 B"),
        (1023, "1023 B"),
        (1024, "1 KB"),
        (12_800, "13 KB"),
        (1_048_576, "1.0 MB"),
        (2_202_009, "2.1 MB"),
        (104_752_742, "99.9 MB"),
        (104_857_600, "100 MB"),
        (995_518_054, "949 MB"),
        (1_073_741_824, "1.0 GB"),
        (1_073_700_000, "1.0 GB"),
    ];
    for (bytes, text) in cases {
        assert_eq!(bytes_text(bytes), text, "{bytes}");
    }
}

#[test]
fn parse_name_first_name() {
    let said = "name: sm-in-f95.1e100.net\nip_address: 192.0.2.1\n\n";
    assert_eq!(parse_name(said).as_deref(), Some("sm-in-f95.1e100.net"));
    assert_eq!(parse_name(""), None);
}

/// A name, no name, or no answer (asked again later).
#[test]
fn read_name_tells_none_from_failed() {
    let named = Ran::Exited(Some(0), "name: a.example\n".to_string());
    assert_eq!(read_name(named), Some(Some("a.example".into())));
    assert_eq!(read_name(Ran::Exited(Some(0), String::new())), Some(None));
    assert_eq!(read_name(Ran::TimedOut), None);
    assert_eq!(read_name(Ran::Exited(Some(1), String::new())), None);
}

/// The real tool: it runs without root, and a connection on this Mac itself isn't listed.
#[test]
fn flows_runs_on_this_mac() {
    let server = TcpListener::bind("127.0.0.1:0").expect("bind");
    let _client = TcpStream::connect(server.local_addr().expect("addr")).expect("connect");
    let (_accepted, _) = server.accept().expect("accept");
    let flows = flows().expect("nettop ran");
    assert!(
        flows.iter().all(|f| !f.remote.ip().is_loopback()),
        "{flows:?}"
    );
}
