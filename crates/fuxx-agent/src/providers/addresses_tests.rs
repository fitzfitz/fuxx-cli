use super::*;

fn name(ip: &str) -> Option<&'static str> {
    address_name(ip.parse().expect("an address"))
}

/// The first and the last address of each range Anthropic publishes, and the ones just outside.
#[test]
fn anthropics_addresses_have_its_name() {
    for inside in [
        "160.79.104.0",
        "160.79.105.255",
        "153.61.224.0",
        "153.61.227.255",
        "2607:6bc0::",
        "2607:6bc0:0:ffff:ffff:ffff:ffff:ffff",
        "::ffff:160.79.104.10",
    ] {
        assert_eq!(name(inside), Some("Anthropic"), "{inside}");
    }
    for outside in [
        "160.79.103.255",
        "160.79.106.0",
        "153.61.223.255",
        "153.61.228.0",
        "2607:6bbf:ffff:ffff:ffff:ffff:ffff:ffff",
        "2607:6bc0:1::",
        "203.0.113.7",
    ] {
        assert_eq!(name(outside), None, "{outside}");
    }
}

#[test]
fn a_range_of_everything_and_of_one() {
    let ip = |s: &str| s.parse::<IpAddr>().expect("an address");
    let range = |base, bits| AddressRange {
        base: ip(base),
        bits,
    };
    assert!(range("0.0.0.0", 0).has(ip("255.255.255.255")));
    assert!(range("::", 0).has(ip("2607:6bc0::1")));
    assert!(range("192.0.2.1", 32).has(ip("192.0.2.1")));
    assert!(!range("192.0.2.1", 32).has(ip("192.0.2.2")));
    assert!(
        !range("0.0.0.0", 0).has(ip("2607:6bc0::1")),
        "the other family"
    );
}
