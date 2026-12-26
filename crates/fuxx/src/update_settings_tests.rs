use super::*;
use crate::update_settings::UpdateSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `check`, as read.
fn read_check(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = UpdateSettings::from_entries(entries);
    (read.check, warnings)
}

#[test]
fn check_updates_setting_defaults_on_and_warns_on_junk() {
    let check = |v: &str| entry("check-updates", v);
    assert_eq!(read_check(&[]), (true, vec![]));
    assert_eq!(read_check(&[check("off")]), (false, vec![]));
    let (on, warnings) = read_check(&[check("daily")]);
    assert!(on); // the bad value leaves the default in place
    assert_eq!(
        warnings,
        vec!["check-updates \"daily\": expected on or off".to_string()]
    );
    // An empty value resets to the default (on).
    assert_eq!(read_check(&[check("off"), check("")]), (true, vec![]));
    // Other keys are ignored.
    assert_eq!(read_check(&[entry("animations", "off")]), (true, vec![]));
}
