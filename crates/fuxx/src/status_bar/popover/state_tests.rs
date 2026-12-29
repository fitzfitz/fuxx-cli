use super::*;

fn ws(n: u64) -> WorkspaceId {
    WorkspaceId(n)
}

/// Each of `ranked`'s colours.
fn colours(shades: &Shades, of: &[u64]) -> Vec<Option<usize>> {
    of.iter().map(|n| shades.of(ws(*n))).collect()
}

#[test]
fn three_get_a_colour_when_a_popover_opens() {
    let mut shades = Shades::default();
    shades.read(&[ws(1), ws(2)]);
    assert_eq!(colours(&shades, &[1, 2]), [None, None], "none open yet");
    shades.open(Some(&[ws(1), ws(2), ws(3), ws(4)]));
    let first = [Some(0), Some(1), Some(2), None];
    assert_eq!(colours(&shades, &[1, 2, 3, 4]), first);
    // A read with the popover open changes nothing, however busy the fourth is now.
    shades.read(&[ws(4), ws(3), ws(2), ws(1)]);
    assert_eq!(colours(&shades, &[1, 2, 3, 4]), first);
    // Opened again: those that still belong keep theirs.
    shades.open(Some(&[ws(4), ws(3), ws(2), ws(1)]));
    let next = [None, Some(1), Some(2), Some(0)];
    assert_eq!(colours(&shades, &[1, 2, 3, 4]), next);
}

#[test]
fn opened_before_the_first_read_the_colours_come_with_it() {
    let mut shades = Shades::default();
    shades.open(None);
    shades.read(&[ws(2), ws(1)]);
    assert_eq!(colours(&shades, &[1, 2]), [Some(1), Some(0)]);
    shades.read(&[ws(3), ws(1)]);
    assert_eq!(colours(&shades, &[1, 2, 3]), [Some(1), Some(0), None]);
}

#[test]
fn a_closed_workspace_frees_no_colour_while_open() {
    let mut shades = Shades::default();
    shades.open(Some(&[ws(1), ws(2), ws(3), ws(4)]));
    shades.read(&[ws(2), ws(3), ws(4)]);
    assert_eq!(colours(&shades, &[2, 3, 4]), [Some(1), Some(2), None]);
}

#[test]
fn the_pointer_leaving_one_doesnt_undo_the_next() {
    let mut shades = Shades::default();
    let (one, two) = (Whose::Space(ws(1)), Whose::Fuxx);
    shades.point(one, true);
    shades.point(two, true);
    shades.point(one, false);
    assert_eq!(shades.pointed(), Some(two));
    shades.point(two, false);
    assert_eq!(shades.pointed(), None);
}

#[test]
fn titles_start_open_and_the_rest_folded() {
    let mut folds = Folds::default();
    let (title, tab) = (Fold::Workspace(ws(1)), Fold::Tab(TabId(1)));
    assert!(folds.is_open(title));
    let folded = [
        tab,
        Fold::Fuxx,
        Fold::QuietTabs(ws(1)),
        Fold::QuietWorkspaces,
    ];
    assert!(folded.iter().all(|f| !folds.is_open(*f)));
    folds.toggle(title);
    folds.toggle(tab);
    assert!(!folds.is_open(title) && folds.is_open(tab));
    folds.toggle(title);
    assert!(folds.is_open(title));
}

#[test]
fn only_the_last_fold_moves_and_none_after_opening_again() {
    let mut folds = Folds::default();
    let (one, two) = (Fold::Workspace(ws(1)), Fold::Fuxx);
    assert_eq!(folds.turned(one), None);
    folds.toggle(one);
    let first = folds.turned(one);
    assert!(first.is_some());
    folds.toggle(two);
    assert_eq!(folds.turned(one), None, "the last one alone");
    folds.toggle(one);
    assert!(folds.turned(one) > first, "a number of its own");
    folds.rest();
    assert_eq!(folds.turned(one), None);
    assert!(folds.is_open(one) && folds.is_open(two), "still as left");
}
