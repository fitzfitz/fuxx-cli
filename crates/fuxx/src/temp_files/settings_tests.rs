use super::*;
use crate::temp_files::TempFilesSettings;

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// `keep`, as read.
fn read_keep(entries: &[Entry]) -> (Keep, Vec<String>) {
    let (read, warnings) = TempFilesSettings::from_entries(entries);
    (read.keep, warnings)
}

#[test]
fn temp_files_keep_reads_and_defaults() {
    let keep = |v: &str| read_keep(&[entry("temp-files-keep", v)]);
    assert_eq!(read_keep(&[]), (Keep::Day7, vec![]));
    assert_eq!(keep("off").0, Keep::Off);
    assert_eq!(keep("1d").0, Keep::Day1);
    assert_eq!(keep("30d").0, Keep::Day30);
    assert_eq!(
        keep("2d"),
        (
            Keep::Day7,
            vec!["temp-files-keep \"2d\": expected off, 1d, 7d or 30d".to_string()]
        )
    );
}
