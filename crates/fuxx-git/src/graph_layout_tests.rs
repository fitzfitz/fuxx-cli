use super::*;

fn c(id: &str, parents: &[&str]) -> (String, Vec<String>) {
    (
        id.to_string(),
        parents.iter().map(|p| p.to_string()).collect(),
    )
}

fn row(lane: usize, into: &[usize], out: &[usize], through: &[usize], merge: bool) -> Row {
    Row {
        lane,
        into: into.to_vec(),
        out: out.to_vec(),
        through: through.to_vec(),
        merge,
    }
}

#[test]
fn a_straight_history_is_one_lane() {
    let rows = layout(&[c("a", &["b"]), c("b", &["c"]), c("c", &[])], 8);
    assert_eq!(
        rows,
        vec![
            row(0, &[], &[0], &[], false),
            row(0, &[0], &[0], &[], false),
            row(0, &[0], &[], &[], false),
        ]
    );
}

/// M merges B into A; both come from C.
#[test]
fn a_fork_and_a_merge() {
    let rows = layout(
        &[
            c("m", &["a", "b"]),
            c("a", &["c"]),
            c("b", &["c"]),
            c("c", &[]),
        ],
        8,
    );
    assert_eq!(
        rows,
        vec![
            row(0, &[], &[0, 1], &[], true),
            row(0, &[0], &[0], &[1], false),
            // b's line curves back into c's lane.
            row(1, &[1], &[0], &[0], false),
            row(0, &[0], &[], &[], false),
        ]
    );
}

/// Two branch tips on one parent: the second joins the first's lane.
#[test]
fn two_tips_on_one_parent_meet() {
    let rows = layout(&[c("a", &["p"]), c("b", &["p"]), c("p", &[])], 8);
    assert_eq!(rows[1], row(1, &[], &[0], &[0], false));
    assert_eq!(rows[2], row(0, &[0], &[], &[], false));
}

#[test]
fn an_octopus_merge_opens_a_lane_per_parent() {
    let rows = layout(
        &[
            c("m", &["a", "b", "x"]),
            c("a", &[]),
            c("b", &[]),
            c("x", &[]),
        ],
        8,
    );
    assert_eq!(rows[0], row(0, &[], &[0, 1, 2], &[], true));
    assert_eq!(rows[3].lane, 2);
}

/// The page ends before the parents: their lanes run off the bottom.
#[test]
fn parents_past_the_page_leave_their_lanes_open() {
    let rows = layout(&[c("a", &["b", "z"])], 8);
    assert_eq!(rows, vec![row(0, &[], &[0, 1], &[], true)]);
}

#[test]
fn lanes_past_the_cap_share_the_last_column() {
    let rows = layout(
        &[
            c("m", &["a", "b", "x"]),
            c("a", &[]),
            c("b", &[]),
            c("x", &[]),
        ],
        2,
    );
    assert_eq!(rows[0].out, vec![0, 1, 1]);
    assert!(rows.iter().all(|r| r.lane < 2));
}
