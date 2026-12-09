use super::*;

fn list(n: usize) -> SessionList<usize> {
    let mut l = SessionList::new();
    for i in 0..n {
        l.push(i);
    }
    l
}

#[test]
fn push_makes_the_new_item_active() {
    let l = list(3);
    assert_eq!(l.active_index(), Some(2));
    assert_eq!(l.active(), Some(&2));
}

#[test]
fn deselect_leaves_none_active_until_the_next_select() {
    let mut l = list(3);
    l.deselect();
    assert_eq!(l.active_index(), None);
    assert_eq!(l.active(), None);
    // Sorting and removing keep none active.
    l.sort_by_key(|&i| std::cmp::Reverse(i));
    l.remove(0);
    assert_eq!(l.active_index(), None);
    assert!(l.select(1));
    assert_eq!(l.active(), Some(&0));
}

#[test]
fn select_rejects_out_of_range() {
    let mut l = list(2);
    assert!(l.select(0));
    assert!(!l.select(5));
    assert_eq!(l.active_index(), Some(0));
}

#[test]
fn removing_the_active_item_activates_its_neighbour() {
    let mut l = list(3);
    l.select(1);
    assert_eq!(l.remove(1), Some(1));
    assert_eq!(l.active(), Some(&2)); // the next one slid into its place
    l.remove(1);
    assert_eq!(l.active(), Some(&0)); // removed the last: previous one
}

#[test]
fn removing_before_the_active_item_keeps_it_active() {
    let mut l = list(3);
    l.select(2);
    l.remove(0);
    assert_eq!(l.active(), Some(&2));
    assert_eq!(l.active_index(), Some(1));
}

#[test]
fn removing_the_last_item_leaves_nothing_active() {
    let mut l = list(1);
    l.remove(0);
    assert!(l.is_empty());
    assert_eq!(l.active_index(), None);
    assert_eq!(l.remove(0), None);
}

#[test]
fn insert_puts_the_item_at_the_index_and_activates_it() {
    let mut l = list(3);
    assert_eq!(l.insert(1, 9), 1);
    assert_eq!(l.items(), &[0, 9, 1, 2]);
    assert_eq!(l.active(), Some(&9));
    assert_eq!(l.insert(99, 7), 4); // clamped to the end
}

#[test]
fn sorting_keeps_the_same_item_active() {
    let mut l = list(5);
    l.select(1);
    // Reverse order: item 1 is now at index 3, and still active.
    l.sort_by_key(|&i| std::cmp::Reverse(i));
    assert_eq!(l.items(), [4, 3, 2, 1, 0]);
    assert_eq!(l.active(), Some(&1));
    let mut empty: SessionList<usize> = SessionList::new();
    empty.sort_by_key(|&i| i);
    assert_eq!(empty.active_index(), None);
}
