use super::*;

#[test]
fn civil_date_counts_from_1970() {
    assert_eq!(civil_date(20_768), (2026, 11, 11));
    assert_eq!(civil_date(0), (1970, 1, 1));
    assert_eq!(civil_date(-1), (1969, 12, 31));
    assert_eq!(civil_date(11_016), (2000, 2, 29));
}

#[test]
fn days_from_civil_undoes_civil_date() {
    assert_eq!(days_from_civil(1970, 1, 1), 0);
    assert_eq!(days_from_civil(2026, 12, 14), 20_801);
    for day in [-800_000, -1, 0, 59, 60, 11_016, 20_801, 2_000_000] {
        let (y, m, d) = civil_date(day);
        assert_eq!(days_from_civil(y, m, d), day, "{day}");
    }
}

/// The day an instant falls on, where you are: 2026-11-11 00:30 UTC is still the 10th an hour west.
#[test]
fn a_local_day_moves_with_the_offset() {
    let secs = 20_768 * 86_400 + 30 * 60;
    assert_eq!(local_day(secs, 0), 20_768);
    assert_eq!(local_day(secs, -3600), 20_767);
    assert_eq!(local_day(secs - 3600, 3600), 20_768);
}

#[test]
fn rfc3339_reads_offsets_and_fractions() {
    for t in [
        "2026-11-22T14:59:00Z",
        "2026-11-22T21:59:00+07:00",
        "2026-11-22T14:59:00.123456+00:00",
    ] {
        assert_eq!(rfc3339_unix(t), Some(1795359540), "{t}");
    }
    assert_eq!(rfc3339_unix("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(rfc3339_unix("2026-11-22T09:59:00-05:00"), Some(1795359540));
    for t in [
        "nonsense",
        "",
        "2026-13-22T14:59:00Z",
        "2026-11-22T14:59:00",
    ] {
        assert_eq!(rfc3339_unix(t), None, "{t}");
    }
}
