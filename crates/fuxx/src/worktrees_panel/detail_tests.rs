use fuxx_git::status::{ChangeList, Counts, Mark};
use fuxx_git::worktrees::{Base, Block, Holds, Verdict};

use super::*;
use crate::worktrees_panel::rows::{State, Tile};

/// Room for every button on one line.
const WIDE: f32 = 400.0;

fn known(files: usize, ahead: u32, listed: usize) -> Known {
    let change = |n: usize| Change {
        path: format!("f{n}").into(),
        mark: Mark::Modified,
        counts: Counts::Unknown,
        folder: false,
        staged: false,
        untracked: false,
    };
    let commit = Line {
        hash: "c0de551".into(),
        subject: "feat: x".into(),
    };
    let holds = Holds {
        changes: ChangeList {
            entries: (0..files).map(change).collect(),
            ..ChangeList::default()
        },
        ahead: Some(ahead),
        commits: vec![commit; listed],
        ..Holds::default()
    };
    Known {
        base: Some(Base {
            name: "master".into(),
            refs: Vec::new(),
        }),
        holds: [("/r/a".into(), Some(holds))].into(),
        ..Known::default()
    }
}

fn row() -> Row {
    Row {
        path: "/r/a".into(),
        name: "a".into(),
        main: false,
        tile: Tile::Free,
        state: State::Idle,
        facts: String::new(),
        added: 0,
        removed: 0,
        verdict: Verdict::Blocked(Block::Unread),
        seats: vec![4, 2],
        busy: false,
        last: None,
        deleting: false,
    }
}

#[test]
fn a_long_list_shows_three_and_how_many_more() {
    let known = known(5, 30, 20);
    let short = detail(&row(), &known, Whole::default(), WIDE);
    assert_eq!((short.commits.len(), short.more_commits), (3, 27));
    assert_eq!((short.files.len(), short.more_files), (3, 2));
    assert_eq!(
        (short.tabs.as_slice(), short.none.as_ref()),
        (&[4, 2][..], None)
    );
    let whole = Whole {
        commits: true,
        files: true,
    };
    let long = detail(&row(), &known, whole, WIDE);
    assert_eq!((long.commits.len(), long.more_commits), (20, 10));
    assert_eq!((long.files.len(), long.more_files), (5, 0));
    // Each line is one more line of height.
    assert_eq!(long.height() - short.height(), (17.0 + 1.0) * LINE);
}

#[test]
fn an_empty_one_says_so_and_an_unread_one_says_nothing() {
    let none = |known: &Known| detail(&row(), known, Whole::default(), WIDE).none;
    let mut known = known(0, 0, 0);
    assert_eq!(
        none(&known).as_deref(),
        Some("No changes, and master has every commit")
    );
    known.base = None;
    assert_eq!(none(&known).as_deref(), Some("No changes"));
    known.holds.clear();
    assert_eq!(none(&known), None);
}

/// Delete… goes to the next line in a panel as wide as it is by default, and the row grows by it.
#[test]
fn buttons_that_dont_fit_go_to_the_next_line() {
    use Offer::{Agent, Delete, Terminal};
    let known = known(0, 0, 0);
    let at = |row: &Row, room| detail(row, &known, Whole::default(), room);
    let free = row();
    assert_eq!(at(&free, WIDE).buttons, [vec![Agent, Terminal, Delete]]);
    assert_eq!(
        at(&free, 270.0).buttons,
        [vec![Agent, Terminal], vec![Delete]]
    );
    let narrow = at(&free, 190.0);
    assert_eq!(narrow.buttons, [vec![Agent], vec![Terminal], vec![Delete]]);
    assert_eq!(narrow.height() - at(&free, WIDE).height(), 2.0 * 32.0);

    let used = Row {
        tile: Tile::Outside,
        busy: true,
        ..row()
    };
    assert_eq!(at(&used, WIDE).buttons, [vec![Agent, Terminal]]);
    let going = Row {
        deleting: true,
        ..row()
    };
    assert!(at(&going, WIDE).buttons.is_empty());
}
