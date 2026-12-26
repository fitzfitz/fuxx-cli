use super::*;
use crate::scripting_state::ScriptingSettings;

fn s(value: &str) -> Entry {
    Entry {
        key: "scripting".into(),
        value: value.into(),
    }
}

/// `on`, as read.
fn read_on(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = ScriptingSettings::from_entries(entries);
    (read.on, warnings)
}

#[test]
fn scripting_setting_defaults_on_and_warns_on_junk() {
    assert_eq!(read_on(&[]), (true, vec![]));
    assert_eq!(read_on(&[s(" OFF ")]), (false, vec![]));
    let (on, warnings) = read_on(&[s("off"), s("maybe")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("maybe"));
    assert_eq!(read_on(&[s("off"), s("")]), (true, vec![]));
}
