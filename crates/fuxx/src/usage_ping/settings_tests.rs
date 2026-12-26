use super::*;
use crate::usage_ping::UsagePingSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `on`, as read.
fn read_on(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = UsagePingSettings::from_entries(entries);
    (read.on, warnings)
}

/// M11bg: `usage-ping`, on by default; only `off` turns it off.
#[test]
fn usage_ping_is_on_by_default() {
    let ping = |v: &str| entry("usage-ping", v);
    assert_eq!(read_on(&[]), (true, vec![]));
    assert_eq!(read_on(&[ping("off")]), (false, vec![]));
    let (on, warnings) = read_on(&[ping("sometimes")]);
    assert!(on);
    assert_eq!(
        warnings,
        vec!["usage-ping \"sometimes\": expected on or off".to_string()]
    );
}
