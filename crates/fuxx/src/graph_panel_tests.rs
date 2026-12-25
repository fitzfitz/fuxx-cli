use super::*;

fn commit_at(i: usize, head: bool) -> Commit {
    Commit {
        hash: format!("{i:040}"),
        parents: Vec::new(),
        author: "a".into(),
        time: 0,
        refs: Vec::new(),
        subject: format!("c{i}"),
        head,
    }
}

/// Chore 2026-11-20: the GRAPH's own list: its commits, then "Load more" when a full page
/// came; nothing while it's closed.
#[test]
fn the_graph_rows_are_its_commits_then_load_more() {
    let mut g = GraphState {
        commits: vec![commit_at(0, false), commit_at(1, false)],
        ..GraphState::default()
    };
    assert!(g.rows_shown().is_empty(), "closed");
    g.open = true;
    g.limit = 2;
    assert_eq!(
        g.rows_shown(),
        vec![GraphRow::Commit(0), GraphRow::Commit(1), GraphRow::LoadMore]
    );
    g.commits.pop();
    assert_eq!(g.rows_shown(), vec![GraphRow::Commit(0)]);
}

#[test]
fn head_is_found_in_the_graph_rows() {
    let mut g = GraphState {
        open: true,
        commits: vec![commit_at(0, false), commit_at(1, false), commit_at(2, true)],
        ..GraphState::default()
    };
    assert_eq!(g.graph_head_row(), Some(2));
    g.commits[2].head = false;
    assert_eq!(g.graph_head_row(), None);
}

/// Chore 2026-11-20 (your ask: "can be dragged the height with min height of 1/4 of
/// container and max height of half the container"): the divider at window y, in a room 0..400.
#[test]
fn the_graph_takes_a_quarter_to_a_half_of_the_room() {
    let at = |y: f32| graph_fraction(0.0, 400.0, y);
    assert_eq!(at(300.0), 0.25);
    assert_eq!(at(250.0), 0.375);
    assert_eq!(at(100.0), 0.5);
    assert_eq!(at(390.0), 0.25, "held at a quarter");
    assert_eq!(at(-50.0), 0.5, "held at half");
    assert_eq!(
        graph_fraction(100.0, 40.0, 120.0),
        0.5,
        "a tiny room still clamps"
    );
    assert_eq!(
        graph_fraction(0.0, 0.0, 10.0),
        GRAPH_DEFAULT,
        "no room: the default"
    );
    assert_eq!(GRAPH_DEFAULT, 1.0 / 3.0);
}

#[test]
fn a_saved_fraction_is_clamped() {
    assert_eq!(saved_fraction(None), GRAPH_DEFAULT);
    assert_eq!(saved_fraction(Some(0.1)), GRAPH_MIN);
    assert_eq!(saved_fraction(Some(0.9)), GRAPH_MAX);
    assert_eq!(saved_fraction(Some(f32::NAN)), GRAPH_DEFAULT);
    assert_eq!(saved_fraction(Some(0.4)), 0.4);
    assert_eq!((GRAPH_MIN, GRAPH_MAX), (0.25, 0.5));
}

/// Your call (2026-11-12, "make "Graph" by default collapsed"): GRAPH starts closed.
#[test]
fn the_graph_starts_closed() {
    assert!(!GraphState::default().open);
}

/// M11al Task 10: the lanes are drawn on the panel's `side` and a hovered row's
/// `side_hover`; every lane ink reaches `MARK_MIN` on both, in every built-in theme.
#[test]
fn lane_inks_read_on_side_and_side_hover() {
    use fuxx_ui::theme::tokens::contrast;
    let mut failures = vec![];
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        for (i, ink) in lane_inks(&theme).into_iter().enumerate() {
            for (fill_name, fill) in [("side", ui.side), ("side_hover", ui.side_hover)] {
                let ratio = contrast(ink, fill);
                if ratio < MARK_MIN {
                    failures.push(format!("{name}: lane {i} on {fill_name} is {ratio:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

fn row(lane: usize, into: &[usize], out: &[usize], through: &[usize]) -> Row {
    Row {
        lane,
        into: into.to_vec(),
        out: out.to_vec(),
        through: through.to_vec(),
        merge: false,
    }
}

#[test]
fn columns_cover_every_lane_drawn() {
    assert_eq!(columns_of(&[]), 1);
    assert_eq!(columns_of(&[row(0, &[], &[0], &[])]), 1);
    assert_eq!(
        columns_of(&[row(0, &[], &[0, 1], &[]), row(1, &[1], &[0], &[0, 2])]),
        3
    );
}

#[test]
fn the_scope_button_cycles() {
    assert_eq!(next_scope(Scope::Auto), Scope::All);
    assert_eq!(next_scope(Scope::All), Scope::Current);
    assert_eq!(next_scope(Scope::Current), Scope::Auto);
    assert_eq!(
        [Scope::Auto, Scope::All, Scope::Current].map(scope_label),
        ["Auto", "All", "Current"]
    );
}

#[test]
fn at_most_two_pills_the_checked_out_branch_first() {
    let refs = vec![
        Ref::Remote("origin/x".into()),
        Ref::Head("x".into()),
        Ref::Tag("v1".into()),
        Ref::Local("y".into()),
    ];
    assert_eq!(
        shown_refs(&refs),
        (
            vec![Ref::Head("x".into()), Ref::Remote("origin/x".into())],
            2
        )
    );
    assert_eq!(shown_refs(&[]), (vec![], 0));
}

#[test]
fn the_cards_when_says_how_long_ago_and_the_date() {
    // 2026-11-12T03:52:00Z, seen at UTC+7: 10:52 AM.
    let at = 1_794_455_520;
    assert_eq!(
        card_when(at, at + 3_600, 7 * 3_600),
        "1h ago (November 12, 2026 at 10:52 AM)"
    );
    assert_eq!(
        card_when(at, at + 30, 0),
        "just now (November 12, 2026 at 3:52 AM)"
    );
    assert_eq!(
        card_when(at + 12 * 3_600, at + 12 * 3_600, 0),
        "just now (November 12, 2026 at 3:52 PM)"
    );
}
