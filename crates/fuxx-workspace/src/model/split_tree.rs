//! Nested binary split tree (like Ghostty/iTerm panes). Pure and GPUI-free, so the rules are unit-tested.

use serde::{Deserialize, Serialize};

/// `Row` = side by side (split right), `Column` = stacked (split down).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const MIN_RATIO: f32 = 0.1;
pub const MAX_RATIO: f32 = 0.9;

/// Slack when comparing rect edges.
const EPS: f32 = 1e-4;

/// A leaf (one pane) or a split of two subtrees; `ratio` is the share the first child gets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Node<T> {
    Leaf(T),
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<Node<T>>,
        second: Box<Node<T>>,
    },
}

/// Clamp into `MIN_RATIO..=MAX_RATIO`; NaN becomes an even split.
pub fn clamp_ratio(ratio: f32) -> f32 {
    if ratio.is_nan() {
        0.5
    } else {
        ratio.clamp(MIN_RATIO, MAX_RATIO)
    }
}

/// The areas of a split's two children.
fn child_rects(axis: Axis, ratio: f32, area: Rect) -> (Rect, Rect) {
    match axis {
        Axis::Row => {
            let w = area.w * ratio;
            (
                Rect { w, ..area },
                Rect {
                    x: area.x + w,
                    w: area.w - w,
                    ..area
                },
            )
        }
        Axis::Column => {
            let h = area.h * ratio;
            (
                Rect { h, ..area },
                Rect {
                    y: area.y + h,
                    h: area.h - h,
                    ..area
                },
            )
        }
    }
}

impl<T: Copy + PartialEq> Node<T> {
    /// Leaves in reading order (first before second, recursively).
    pub fn leaves(&self) -> Vec<T> {
        match self {
            Node::Leaf(id) => vec![*id],
            Node::Split { first, second, .. } => {
                let mut out = first.leaves();
                out.extend(second.leaves());
                out
            }
        }
    }

    /// The leaves with no pane above them, i.e. whose top edge is the layout's top edge: in a
    /// stacked split only the first (upper) child's count, in a side-by-side one both sides'.
    pub fn top_leaves(&self) -> Vec<T> {
        match self {
            Node::Leaf(id) => vec![*id],
            Node::Split {
                axis: Axis::Column,
                first,
                ..
            } => first.top_leaves(),
            Node::Split { first, second, .. } => {
                let mut out = first.top_leaves();
                out.extend(second.top_leaves());
                out
            }
        }
    }

    pub fn contains(&self, id: T) -> bool {
        match self {
            Node::Leaf(leaf) => *leaf == id,
            Node::Split { first, second, .. } => first.contains(id) || second.contains(id),
        }
    }

    /// Replace the `target` leaf by a split of it and `new`; false if `target` is absent.
    pub fn split(&mut self, target: T, new: T, axis: Axis) -> bool {
        match self {
            Node::Leaf(leaf) => {
                if *leaf != target {
                    return false;
                }
                *self = Node::Split {
                    axis,
                    ratio: 0.5,
                    first: Box::new(Node::Leaf(target)),
                    second: Box::new(Node::Leaf(new)),
                };
                true
            }
            Node::Split { first, second, .. } => {
                first.split(target, new, axis) || second.split(target, new, axis)
            }
        }
    }

    /// The tree without `target`; its sibling takes the parent's place. `None` if the tree was
    /// only that leaf; unchanged if `target` is absent.
    pub fn remove(self, target: T) -> Option<Node<T>> {
        match self {
            Node::Leaf(leaf) => (leaf != target).then_some(Node::Leaf(leaf)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (first, second) = (*first, *second);
                if first.contains(target) {
                    match first.remove(target) {
                        None => Some(second),
                        Some(first) => Some(Node::Split {
                            axis,
                            ratio,
                            first: Box::new(first),
                            second: Box::new(second),
                        }),
                    }
                } else if second.contains(target) {
                    match second.remove(target) {
                        None => Some(first),
                        Some(second) => Some(Node::Split {
                            axis,
                            ratio,
                            first: Box::new(first),
                            second: Box::new(second),
                        }),
                    }
                } else {
                    Some(Node::Split {
                        axis,
                        ratio,
                        first: Box::new(first),
                        second: Box::new(second),
                    })
                }
            }
        }
    }

    /// The pane that takes `target`'s space when it closes: the first leaf of its sibling subtree.
    /// `None` if `target` is absent or the tree is only that leaf.
    pub fn heir(&self, target: T) -> Option<T> {
        let Node::Split { first, second, .. } = self else {
            return None;
        };
        match (&**first, &**second) {
            (Node::Leaf(id), sibling) | (sibling, Node::Leaf(id)) if *id == target => {
                sibling.leaves().first().copied()
            }
            _ => first.heir(target).or_else(|| second.heir(target)),
        }
    }

    /// Each leaf's area within `area`, in reading order.
    pub fn rects(&self, area: Rect) -> Vec<(T, Rect)> {
        match self {
            Node::Leaf(id) => vec![(*id, area)],
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let (a, b) = child_rects(*axis, *ratio, area);
                let mut out = first.rects(a);
                out.extend(second.rects(b));
                out
            }
        }
    }

    /// The axis and area of the split reached by `path` (`false` = first child, `true` = second).
    pub fn split_rect(&self, path: &[bool], area: Rect) -> Option<(Axis, Rect)> {
        match self {
            Node::Leaf(_) => None,
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => match path.split_first() {
                None => Some((*axis, area)),
                Some((&to_second, rest)) => {
                    let (a, b) = child_rects(*axis, *ratio, area);
                    if to_second {
                        second.split_rect(rest, b)
                    } else {
                        first.split_rect(rest, a)
                    }
                }
            },
        }
    }

    /// Set the ratio of the split reached by `path`, clamped; false if `path` ends elsewhere.
    pub fn set_ratio(&mut self, path: &[bool], ratio: f32) -> bool {
        match self {
            Node::Leaf(_) => false,
            Node::Split {
                ratio: own,
                first,
                second,
                ..
            } => match path.split_first() {
                None => {
                    *own = clamp_ratio(ratio);
                    true
                }
                Some((&to_second, rest)) => {
                    if to_second {
                        second.set_ratio(rest, ratio)
                    } else {
                        first.set_ratio(rest, ratio)
                    }
                }
            },
        }
    }

    /// The leaf next to `from` in direction `dir`, judged on the rects of a unit square: it lies
    /// wholly on that side and overlaps on the other axis. Nearest wins, then biggest overlap,
    /// then reading order.
    pub fn neighbor(&self, from: T, dir: Dir) -> Option<T> {
        let rects = self.rects(Rect {
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
        });
        let f = rects.iter().find(|(id, _)| *id == from)?.1;
        let mut best: Option<(T, f32, f32)> = None; // (id, gap, overlap)
        for &(id, c) in &rects {
            if id == from {
                continue;
            }
            let (gap, overlap) = match dir {
                Dir::Left => (f.x - (c.x + c.w), span_overlap(f.y, f.h, c.y, c.h)),
                Dir::Right => (c.x - (f.x + f.w), span_overlap(f.y, f.h, c.y, c.h)),
                Dir::Up => (f.y - (c.y + c.h), span_overlap(f.x, f.w, c.x, c.w)),
                Dir::Down => (c.y - (f.y + f.h), span_overlap(f.x, f.w, c.x, c.w)),
            };
            if gap < -EPS || overlap <= EPS {
                continue;
            }
            let better = match best {
                None => true,
                Some((_, bg, bo)) => {
                    gap < bg - EPS || ((gap - bg).abs() <= EPS && overlap > bo + EPS)
                }
            };
            if better {
                best = Some((id, gap, overlap));
            }
        }
        best.map(|(id, ..)| id)
    }

    /// The next (or previous) leaf in reading order, wrapping; `None` if `from` is absent or alone.
    pub fn cycle(&self, from: T, forward: bool) -> Option<T> {
        let leaves = self.leaves();
        if leaves.len() < 2 {
            return None;
        }
        let at = leaves.iter().position(|id| *id == from)?;
        let n = leaves.len();
        Some(
            leaves[if forward {
                (at + 1) % n
            } else {
                (at + n - 1) % n
            }],
        )
    }

    /// Give every leaf an equal share: a child on the same axis counts as all its leaves along it.
    pub fn equalize(&mut self) {
        if let Node::Split {
            axis,
            ratio,
            first,
            second,
        } = self
        {
            first.equalize();
            second.equalize();
            let (a, b) = (first.weight(*axis), second.weight(*axis));
            *ratio = a / (a + b);
        }
    }

    /// How many equal shares this node takes along `axis`.
    fn weight(&self, axis: Axis) -> f32 {
        match self {
            Node::Split {
                axis: own,
                first,
                second,
                ..
            } if *own == axis => first.weight(axis) + second.weight(axis),
            _ => 1.0,
        }
    }

    pub fn map<U>(&self, f: &impl Fn(T) -> U) -> Node<U> {
        match self {
            Node::Leaf(id) => Node::Leaf(f(*id)),
            Node::Split {
                axis,
                ratio,
                first,
                second,
            } => Node::Split {
                axis: *axis,
                ratio: *ratio,
                first: Box::new(first.map(f)),
                second: Box::new(second.map(f)),
            },
        }
    }
}

/// Length of the overlap of two spans `[a, a + a_len]` and `[b, b + b_len]` (negative if apart).
fn span_overlap(a: f32, a_len: f32, b: f32, b_len: f32) -> f32 {
    (a + a_len).min(b + b_len) - a.max(b)
}

/// Clamp every ratio in place; true if any changed.
fn fix_ratios(node: &mut Node<usize>) -> bool {
    match node {
        Node::Leaf(_) => false,
        Node::Split {
            ratio,
            first,
            second,
            ..
        } => {
            let fixed = clamp_ratio(*ratio);
            let mut changed = fixed != *ratio;
            *ratio = fixed;
            changed |= fix_ratios(first);
            changed |= fix_ratios(second);
            changed
        }
    }
}

/// Make loaded trees match `count` sessions: drop trees with an out-of-range or repeated index,
/// clamp ratios, then add a leaf for every session no kept tree shows. The bool is true when a
/// tree was dropped or a ratio fixed.
pub fn sanitize(trees: Vec<Node<usize>>, count: usize) -> (Vec<Node<usize>>, bool) {
    let mut used = vec![false; count];
    let mut kept = Vec::new();
    let mut changed = false;
    for mut tree in trees {
        let leaves = tree.leaves();
        let valid = leaves.iter().all(|&i| i < count && !used[i])
            && leaves
                .iter()
                .enumerate()
                .all(|(n, i)| !leaves[..n].contains(i));
        if !valid {
            changed = true;
            continue;
        }
        for i in leaves {
            used[i] = true;
        }
        changed |= fix_ratios(&mut tree);
        kept.push(tree);
    }
    for (i, taken) in used.into_iter().enumerate() {
        if !taken {
            kept.push(Node::Leaf(i));
        }
    }
    (kept, changed)
}

/// `node`'s `n`th leaf in reading order.
pub fn nth_leaf<T>(node: &Node<T>, n: usize) -> Option<&T> {
    fn walk<'a, T>(node: &'a Node<T>, n: &mut usize) -> Option<&'a T> {
        match node {
            Node::Leaf(leaf) if *n == 0 => Some(leaf),
            Node::Leaf(_) => {
                *n -= 1;
                None
            }
            Node::Split { first, second, .. } => walk(first, n).or_else(|| walk(second, n)),
        }
    }
    walk(node, &mut { n })
}

/// `node` with each leaf mapped by `keep` (in reading order); a leaf it drops gives its space
/// to its sibling, and ratios are clamped. None when every leaf is dropped.
pub fn filter_leaves<A, B>(
    node: &Node<A>,
    keep: &mut impl FnMut(&A) -> Option<B>,
) -> Option<Node<B>> {
    match node {
        Node::Leaf(a) => keep(a).map(Node::Leaf),
        Node::Split {
            axis,
            ratio,
            first,
            second,
        } => match (filter_leaves(first, keep), filter_leaves(second, keep)) {
            (Some(first), Some(second)) => Some(Node::Split {
                axis: *axis,
                ratio: clamp_ratio(*ratio),
                first: Box::new(first),
                second: Box::new(second),
            }),
            (one, other) => one.or(other),
        },
    }
}

#[cfg(test)]
#[path = "split_tree_tests.rs"]
mod tests;
