use super::*;

const WRAP: StepRule = StepRule {
    ends: Ends::Wrap,
    from_none: FromNone::First,
    selectable: None,
};
const CLAMP: StepRule = StepRule {
    ends: Ends::Clamp,
    from_none: FromNone::First,
    selectable: None,
};

#[test]
fn step_wraps_both_ends() {
    assert_eq!(step(Some(2), 3, 1, &WRAP), Some(0));
    assert_eq!(step(Some(0), 3, -1, &WRAP), Some(2));
    assert_eq!(step(Some(1), 3, 1, &WRAP), Some(2));
}

#[test]
fn step_clamps_both_ends() {
    assert_eq!(step(Some(2), 3, 1, &CLAMP), Some(2));
    assert_eq!(step(Some(0), 3, -1, &CLAMP), Some(0));
    assert_eq!(step(Some(0), 3, 5, &CLAMP), Some(2));
}

#[test]
fn step_none_past_the_ends() {
    let rule = StepRule {
        ends: Ends::NoneAtEnds,
        ..WRAP
    };
    assert_eq!(step(Some(2), 3, 1, &rule), None);
    assert_eq!(step(Some(0), 3, -1, &rule), None);
    assert_eq!(step(Some(1), 3, 1, &rule), Some(2));
}

#[test]
fn step_from_none_first_last_or_by_direction() {
    assert_eq!(step(None, 4, -1, &WRAP), Some(0), "first");
    let last = StepRule {
        from_none: FromNone::Last,
        ..WRAP
    };
    assert_eq!(step(None, 4, 1, &last), Some(3));
    let by = StepRule {
        from_none: FromNone::ByDirection,
        ..WRAP
    };
    assert_eq!(step(None, 4, 1, &by), Some(0));
    assert_eq!(step(None, 4, -1, &by), Some(3));
}

/// Headings, separators and disabled rows are passed over: only `selectable` rows are chosen.
#[test]
fn step_over_selectable_skips_headings() {
    let rows = [1, 2, 4];
    let rule = StepRule {
        selectable: Some(&rows),
        ..CLAMP
    };
    assert_eq!(step(Some(2), 5, 1, &rule), Some(4));
    assert_eq!(step(Some(4), 5, 1, &rule), Some(4));
    assert_eq!(step(None, 5, 1, &rule), Some(1));
    let wrap = StepRule {
        selectable: Some(&rows),
        ..WRAP
    };
    assert_eq!(step(Some(4), 5, 1, &wrap), Some(1));
    // A choice that isn't selectable (a heading under the pointer) steps from the nearest one.
    assert_eq!(step(Some(3), 5, 1, &rule), Some(4));
    assert_eq!(step(Some(3), 5, -1, &rule), Some(2));
}

#[test]
fn step_on_an_empty_list_is_none() {
    assert_eq!(step(None, 0, 1, &WRAP), None);
    assert_eq!(step(Some(0), 0, 1, &CLAMP), None);
}

#[test]
fn step_when_nothing_is_selectable_is_none() {
    let rule = StepRule {
        selectable: Some(&[]),
        ..WRAP
    };
    assert_eq!(step(Some(0), 3, 1, &rule), None);
}

#[test]
fn keep_by_key_finds_the_chosen_row() {
    assert_eq!(
        keep_by_key(Some(&"b"), ["a", "b", "c"].into_iter()),
        Some(1)
    );
}

/// Gone, or nothing chosen: none, and the list falls back its own way (the top, mostly).
#[test]
fn keep_by_key_falls_back_to_the_top() {
    assert_eq!(keep_by_key(Some(&"z"), ["a", "b"].into_iter()), None);
    assert_eq!(keep_by_key(None::<&&str>, ["a", "b"].into_iter()), None);
    assert_eq!(
        keep_by_key(Some(&"z"), ["a", "b"].into_iter()).unwrap_or(0),
        0
    );
}

/// A choice left past a list that shrank counts from where it is: wrapped round, clamped, or none.
#[test]
fn step_brings_a_stale_choice_back_in_range() {
    assert_eq!(step(Some(5), 3, 0, &WRAP), Some(2));
    assert_eq!(step(Some(5), 3, 1, &CLAMP), Some(2));
}
