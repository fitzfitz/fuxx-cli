use super::*;
use crate::session_settings::SessionSettings;

fn s(value: &str) -> Entry {
    Entry {
        key: "scripting".into(),
        value: value.into(),
    }
}

fn p(value: &str) -> Entry {
    Entry {
        key: "persistent-sessions".into(),
        value: value.into(),
    }
}

/// `persistent`, as read.
fn read_persistent(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = SessionSettings::from_entries(entries);
    (read.persistent, warnings)
}

#[test]
fn persistent_setting_defaults_off_and_warns_on_junk() {
    assert_eq!(read_persistent(&[]), (false, vec![]));
    assert_eq!(read_persistent(&[p(" ON ")]), (true, vec![]));
    assert_eq!(read_persistent(&[p("on"), p("off")]), (false, vec![]));
    let (on, warnings) = read_persistent(&[p("on"), p("yes")]);
    assert!(on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("yes") && warnings[0].contains("persistent-sessions"));
    assert_eq!(read_persistent(&[p("on"), p("")]), (false, vec![]));
    // Other keys are ignored.
    assert_eq!(read_persistent(&[s("on")]), (false, vec![]));
}
