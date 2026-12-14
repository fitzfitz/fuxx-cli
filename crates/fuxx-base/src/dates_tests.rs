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
