use super::*;

fn group(open: bool) -> FoldGroup {
    FoldGroup {
        id: "used",
        title: "In use",
        count: 3,
        open,
        turned: None,
        height: 150.0,
    }
}

#[test]
fn a_folded_group_is_its_header() {
    assert_eq!(group(false).total(), 38.0);
    assert_eq!(group(true).total(), 188.0);
}

#[test]
fn the_top_group_s_header_stays_while_its_rows_scroll() {
    let heights = [188.0, 38.0, 300.0];
    assert_eq!(stuck(0.0, &heights), None, "not scrolled");
    assert_eq!(stuck(40.0, &heights), Some((0, 0.0)));
    // Its last row leaves: the header goes with the group's end.
    assert_eq!(stuck(160.0, &heights), Some((0, -10.0)));
    assert_eq!(stuck(190.0, &heights), None, "between two groups");
    assert_eq!(
        stuck(198.0, &heights),
        None,
        "the next one's own header is there"
    );
    assert_eq!(stuck(300.0, &heights), Some((2, 0.0)));
    assert_eq!(stuck(900.0, &heights), None, "past the end");
}
