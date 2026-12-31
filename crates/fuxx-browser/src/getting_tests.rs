//! What the helper and fuxx say to each other, and the words of it.

use super::*;

#[test]
fn each_line_is_read_as_it_was_written() {
    let ready = Ready {
        path: "/x/Chrome".into(),
        version: "159.0.1.2".into(),
    };
    let lines = [
        (
            Line::At { at: 84, of: 202 },
            r#"{"at":84,"of":202}"#.to_string(),
        ),
        (
            Line::Ready { ready },
            r#"{"ready":{"path":"/x/Chrome","version":"159.0.1.2"}}"#.to_string(),
        ),
        (
            Line::Failed {
                failed: Failed::Lost {
                    at: 84,
                    of: Some(202),
                },
            },
            r#"{"failed":{"lost":{"at":84,"of":202}}}"#.to_string(),
        ),
        (
            Line::Failed {
                failed: Failed::Server(503),
            },
            r#"{"failed":{"server":503}}"#.to_string(),
        ),
        (
            Line::Failed {
                failed: Failed::DiskFull,
            },
            r#"{"failed":"disk_full"}"#.to_string(),
        ),
    ];
    for (line, text) in lines {
        assert_eq!(serde_json::to_string(&line).unwrap(), text);
        assert_eq!(serde_json::from_str::<Line>(&text).unwrap(), line);
    }
}

#[test]
fn every_failure_says_why_in_one_line() {
    let lost = |at, of| Failed::Lost { at, of }.why();
    assert_eq!(
        lost(84_000_000, Some(201_509_367)),
        "the connection was lost at 84 of 202 MB"
    );
    assert_eq!(lost(0, Some(201_509_367)), "the connection was lost");
    assert_eq!(lost(0, None), "the connection was lost");
    let said = |failed: Failed| failed.why();
    assert_eq!(
        said(Failed::Server(503)),
        "the server answered with an error (503)"
    );
    assert_eq!(
        said(Failed::NoRoom { free: 412_000_000 }),
        "it needs about 1 GB free, and there is 0.4 GB"
    );
    assert_eq!(said(Failed::DiskFull), "the disk is full");
    assert_eq!(said(Failed::Damaged), "the download was damaged");
    assert_eq!(said(Failed::WontStart), "Chromium couldn't start");
}

#[test]
fn only_what_can_carry_on_keeps_its_part() {
    let keeps = [Failed::Lost { at: 1, of: None }, Failed::Server(500)];
    assert!(keeps.iter().all(Failed::keeps_part));
    let not = [
        Failed::NoRoom { free: 1 },
        Failed::DiskFull,
        Failed::Damaged,
        Failed::WontStart,
    ];
    assert!(!not.iter().any(Failed::keeps_part));
}

#[test]
fn only_a_newer_major_version_is_due() {
    assert!(is_due("159.0.8154.112", "160.0.1.1"));
    assert!(!is_due("159.0.8154.112", "159.0.9999.1"));
    assert!(!is_due("160.0.1.1", "159.0.1.1"));
    assert!(!is_due("159.0.1.1", ""), "nothing was said");
}
