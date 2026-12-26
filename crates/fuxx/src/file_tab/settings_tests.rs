use super::*;
use crate::file_tab::FileSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `wrap`, as read.
fn read_wrap(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = FileSettings::from_entries(entries);
    (read.wrap, warnings)
}

/// M11x part 2: `file-wrap`, off by default.
#[test]
fn file_wrap_setting() {
    assert_eq!(read_wrap(&[]), (false, vec![]));
    assert_eq!(read_wrap(&[entry("file-wrap", "on")]), (true, vec![]));
    assert_eq!(
        read_wrap(&[entry("file-wrap", "on"), entry("file-wrap", "off")]),
        (false, vec![])
    );
}
