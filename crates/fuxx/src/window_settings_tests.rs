use super::*;
use crate::window_settings::WindowSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `status_bar`, as read.
fn read_status_bar(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = WindowSettings::from_entries(entries);
    (read.status_bar, warnings)
}

/// M11v part 3.
#[test]
fn status_bar_setting_defaults_on_and_warns_on_junk() {
    let bar = |v: &str| entry("status-bar", v);
    assert_eq!(read_status_bar(&[]), (true, vec![]));
    assert_eq!(read_status_bar(&[bar("off")]), (false, vec![]));
    let (on, warnings) = read_status_bar(&[bar("hide")]);
    assert!(on);
    assert_eq!(
        warnings,
        vec!["status-bar \"hide\": expected on or off".to_string()]
    );
}
