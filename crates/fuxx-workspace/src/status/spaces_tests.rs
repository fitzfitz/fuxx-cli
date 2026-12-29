use super::*;

fn of(s: &Spaces<char>) -> Vec<Option<usize>> {
    "abcd".chars().map(|k| s.of(k)).collect()
}

#[test]
fn the_first_three_have_a_colour() {
    let s = assign(&Spaces::default(), &['a', 'b', 'c', 'd']);
    assert_eq!(of(&s), [Some(0), Some(1), Some(2), None]);
    let s = assign(&Spaces::default(), &['b']);
    assert_eq!(of(&s), [None, Some(0), None, None]);
}

#[test]
fn one_that_still_belongs_keeps_its_colour() {
    let s = assign(&Spaces::default(), &['a', 'b', 'c', 'd']);
    let s = assign(&s, &['d', 'c', 'a', 'b']);
    assert_eq!(of(&s), [Some(0), None, Some(2), Some(1)]);
    let s = assign(&s, &['c']);
    assert_eq!(of(&s), [None, None, Some(2), None]);
}
