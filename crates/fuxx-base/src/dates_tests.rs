use super::*;

#[test]
fn civil_date_counts_from_1970() {
    assert_eq!(civil_date(20_768), (2026, 11, 11));
    assert_eq!(civil_date(0), (1970, 1, 1));
    assert_eq!(civil_date(-1), (1969, 12, 31));
    assert_eq!(civil_date(11_016), (2000, 2, 29));
}
