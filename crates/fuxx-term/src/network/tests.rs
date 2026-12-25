use std::net::{TcpListener, TcpStream};

use fuxx_base::proc::Ran;

use super::*;

const FIXTURE: &str = include_str!("fixtures/nettop.txt");

#[test]
fn read_flows_keeps_the_pids_asked() {
    let flows = read_flows(Ran::Exited(Some(0), FIXTURE.to_string()), &[4200]);
    let pids: Option<Vec<u32>> = flows.map(|f| f.iter().map(|f| f.pid).collect());
    assert_eq!(pids, Some(vec![4200]));
}

#[test]
fn read_flows_failed_is_none() {
    assert_eq!(
        read_flows(Ran::Exited(Some(1), FIXTURE.into()), &[4100]),
        None
    );
    assert_eq!(read_flows(Ran::TimedOut, &[4100]), None);
    assert_eq!(read_flows(Ran::Failed, &[4100]), None);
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
        (1_073_741_824, "1.0 GB"),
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

/// The real tool: it runs without root, and a connection on this Mac itself isn't listed.
#[test]
fn flows_runs_on_this_mac() {
    let server = TcpListener::bind("127.0.0.1:0").expect("bind");
    let _client = TcpStream::connect(server.local_addr().expect("addr")).expect("connect");
    let (_accepted, _) = server.accept().expect("accept");
    let flows = flows(&[std::process::id()]).expect("nettop ran");
    assert!(
        flows.iter().all(|f| !f.remote.ip().is_loopback()),
        "{flows:?}"
    );
}
