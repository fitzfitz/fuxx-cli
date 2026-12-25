use super::*;

fn three() -> Node<u32> {
    // 1 | (2 over 3)
    let mut t = Node::Leaf(1);
    assert!(t.split(1, 2, Axis::Row));
    assert!(t.split(2, 3, Axis::Column));
    t
}
const AREA: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 100.0,
    h: 50.0,
};

#[test]
fn top_leaves_are_the_panes_with_nothing_above_them() {
    // One pane: it is the top.
    assert_eq!(Node::Leaf(1).top_leaves(), [1]);
    // 1 | (2 over 3): the two columns both reach the top, 3 sits under 2.
    assert_eq!(three().top_leaves(), [1, 2]);
    // 1 over 2: only 1.
    let mut stacked = Node::Leaf(1);
    assert!(stacked.split(1, 2, Axis::Column));
    assert_eq!(stacked.top_leaves(), [1]);
    // (1 | 2) over 3: 1 and 2, not 3.
    let mut t = Node::Leaf(1);
    assert!(t.split(1, 3, Axis::Column));
    assert!(t.split(1, 2, Axis::Row));
    assert_eq!(t.top_leaves(), [1, 2]);
    // 1 over (2 | 3): only 1, however the lower half is cut.
    let mut t = Node::Leaf(1);
    assert!(t.split(1, 2, Axis::Column));
    assert!(t.split(2, 3, Axis::Row));
    assert_eq!(t.top_leaves(), [1]);
    // Nested: ((1 over 2) | 3) over 4 -> 1 and 3.
    let mut t = Node::Leaf(1);
    assert!(t.split(1, 4, Axis::Column));
    assert!(t.split(1, 3, Axis::Row));
    assert!(t.split(1, 2, Axis::Column));
    assert_eq!(t.top_leaves(), [1, 3]);
}

#[test]
fn split_keeps_reading_order() {
    let mut t = three();
    assert_eq!(t.leaves(), [1, 2, 3]);
    assert!(!t.split(9, 4, Axis::Row));
    assert!(t.contains(3) && !t.contains(9));
}

#[test]
fn remove_gives_the_space_to_the_sibling() {
    let t = three().remove(2).unwrap();
    assert_eq!(
        t,
        Node::Split {
            axis: Axis::Row,
            ratio: 0.5,
            first: Box::new(Node::Leaf(1)),
            second: Box::new(Node::Leaf(3))
        }
    );
    assert_eq!(Node::Leaf(1).remove(1), None);
    assert_eq!(three().remove(7), Some(three()));
}

#[test]
fn heir_is_the_pane_that_takes_the_space() {
    let t = three();
    assert_eq!(t.heir(2), Some(3));
    assert_eq!(t.heir(3), Some(2));
    assert_eq!(t.heir(1), Some(2)); // the (2 over 3) subtree takes the space; its first pane
    assert_eq!(t.heir(9), None);
    assert_eq!(Node::Leaf(1).heir(1), None);
}

#[test]
fn rects_follow_the_ratios() {
    assert_eq!(
        three().rects(AREA),
        vec![
            (
                1,
                Rect {
                    x: 0.0,
                    y: 0.0,
                    w: 50.0,
                    h: 50.0
                }
            ),
            (
                2,
                Rect {
                    x: 50.0,
                    y: 0.0,
                    w: 50.0,
                    h: 25.0
                }
            ),
            (
                3,
                Rect {
                    x: 50.0,
                    y: 25.0,
                    w: 50.0,
                    h: 25.0
                }
            ),
        ]
    );
    assert_eq!(
        three().split_rect(&[true], AREA),
        Some((
            Axis::Column,
            Rect {
                x: 50.0,
                y: 0.0,
                w: 50.0,
                h: 50.0
            }
        ))
    );
    assert_eq!(three().split_rect(&[false], AREA), None);
}

#[test]
fn neighbor_by_direction() {
    let t = three();
    assert_eq!(t.neighbor(2, Dir::Left), Some(1));
    assert_eq!(t.neighbor(3, Dir::Left), Some(1));
    assert_eq!(t.neighbor(1, Dir::Right), Some(2)); // tie on gap and overlap: reading order
    assert_eq!(t.neighbor(2, Dir::Down), Some(3));
    assert_eq!(t.neighbor(3, Dir::Up), Some(2));
    assert_eq!(t.neighbor(1, Dir::Up), None);
}

#[test]
fn cycle_wraps() {
    assert_eq!(three().cycle(3, true), Some(1));
    assert_eq!(three().cycle(1, false), Some(3));
    assert_eq!(Node::Leaf(1).cycle(1, true), None);
}

#[test]
fn set_ratio_clamps() {
    let mut t = three();
    assert!(t.set_ratio(&[], 0.05));
    assert!(t.set_ratio(&[true], 0.95));
    assert!(!t.set_ratio(&[false], 0.5));
    let Node::Split { ratio, second, .. } = &t else {
        panic!()
    };
    assert_eq!(*ratio, MIN_RATIO);
    assert!(matches!(**second, Node::Split { ratio, .. } if ratio == MAX_RATIO));
    assert!(t.set_ratio(&[], f32::NAN));
    assert!(matches!(t, Node::Split { ratio, .. } if ratio == 0.5));
}

#[test]
fn equalize_counts_leaves_along_the_axis() {
    let mut t = three(); // the Column child counts as 1 across a Row
    t.set_ratio(&[], 0.8);
    t.equalize();
    assert!(matches!(t, Node::Split { ratio, .. } if ratio == 0.5));
    let mut row3 = Node::Leaf(1);
    row3.split(1, 2, Axis::Row);
    row3.split(2, 3, Axis::Row); // 1 | 2 | 3
    row3.equalize();
    let Node::Split { ratio, second, .. } = &row3 else {
        panic!()
    };
    assert!((ratio - 1.0 / 3.0).abs() < 1e-6);
    assert!(matches!(**second, Node::Split { ratio, .. } if ratio == 0.5));
}

#[test]
fn sanitize_drops_bad_trees_and_fixes_ratios() {
    let leaf = |i| Box::new(Node::Leaf(i));
    let ok = Node::Split {
        axis: Axis::Row,
        ratio: 2.0,
        first: leaf(0),
        second: leaf(1),
    };
    let out_of_range = Node::Split {
        axis: Axis::Row,
        ratio: 0.5,
        first: leaf(2),
        second: leaf(7),
    };
    let repeated = Node::Leaf(1);
    let (trees, changed) = sanitize(vec![ok, out_of_range, repeated], 3);
    assert!(changed);
    assert_eq!(
        trees,
        vec![
            Node::Split {
                axis: Axis::Row,
                ratio: MAX_RATIO,
                first: leaf(0),
                second: leaf(1)
            },
            Node::Leaf(2),
        ]
    );
    assert_eq!(
        sanitize(vec![Node::Leaf(0)], 1),
        (vec![Node::Leaf(0)], false)
    );
}
