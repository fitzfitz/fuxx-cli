//! A button's data round-trips; anything else isn't fuxx's.

use super::*;

#[test]
fn tap_data_round_trips() {
    assert_eq!(tap_data(CardId(12), 3), "12:3");
    assert_eq!(read_tap_data("12:3"), Some((CardId(12), 3)));
}

#[test]
fn foreign_tap_data_is_none() {
    for data in ["", "12", "a:1", "1:b", "1:300"] {
        assert_eq!(read_tap_data(data), None, "{data}");
    }
}
