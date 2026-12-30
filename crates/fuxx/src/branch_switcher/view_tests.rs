use fuxx_git::branch_list::{Mark, Row, Target};

use super::*;

fn row(name: &str, mark: Mark, origin: bool) -> Row {
    Row {
        target: if origin {
            Target::Origin(name.into())
        } else {
            Target::Local(name.into())
        },
        label: name.into(),
        mark,
        conflict: None,
        origin_section: origin,
        subject: String::new(),
        date: 0,
        author: None,
        worktree: None,
    }
}

#[test]
fn a_rows_right_text_is_its_conflict_else_its_mark() {
    let mut r = row(
        "a",
        Mark::Diverged {
            ahead: 2,
            behind: 0,
        },
        false,
    );
    assert_eq!(right_text(&r).as_deref(), Some("\u{2191}2"));
    r.conflict = Some(0);
    assert_eq!(right_text(&r).as_deref(), Some("\u{2191}2"));
    r.conflict = Some(3);
    assert_eq!(right_text(&r).as_deref(), Some("conflict 3 file(s)"));
    assert_eq!(right_text(&row("x", Mark::None, true)), None);
}
