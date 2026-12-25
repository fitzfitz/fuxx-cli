//! The status bar's one rule for a room too narrow for everything: pieces give way in one order over the whole bar, a form
//! at a time, until the rest fits. Pure. Must not: measure or draw.

/// Which end of the bar a piece stands at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// One way to draw a piece.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    /// How wide it is drawn; 0: it isn't there, and takes no gap.
    pub width: f32,
    /// When it gives way to the piece's next form: lower numbers go first, over the whole bar. None: never.
    pub gives_way: Option<u32>,
}

impl Form {
    /// `width` wide, until `number` comes up in the bar's order of giving way.
    pub fn until(number: u32, width: f32) -> Self {
        Self {
            width,
            gives_way: Some(number),
        }
    }

    /// `width` wide, and it never gives way.
    pub fn stays(width: f32) -> Self {
        Self {
            width,
            gives_way: None,
        }
    }

    /// Not there: a piece's last form, when it can go altogether.
    pub fn gone() -> Self {
        Self::stays(0.0)
    }
}

/// Which of its forms each piece is drawn in, in a bar with `room` inside its padding: the widest of each if they fit;
/// else forms give way, the lowest number first, until the rest fits or none is left to go. `gap` stands between two
/// pieces of a side, and at least `gap` between the sides.
pub fn fit(pieces: &[(Side, &[Form])], gap: f32, room: f32) -> Vec<usize> {
    let mut at = vec![0; pieces.len()];
    while needed(pieces, &at, gap) > room {
        let Some(next) = first_to_go(pieces, &at) else {
            break;
        };
        at[next] += 1;
    }
    at
}

/// The piece whose form gives way next: the lowest number among those with a next form.
fn first_to_go(pieces: &[(Side, &[Form])], at: &[usize]) -> Option<usize> {
    let number = |i: usize| {
        let forms = pieces[i].1;
        forms.get(at[i] + 1)?;
        forms[at[i]].gives_way
    };
    (0..pieces.len())
        .filter_map(|i| Some((number(i)?, i)))
        .min()
        .map(|(_, i)| i)
}

/// How wide the bar's content is with each piece in its form `at`.
fn needed(pieces: &[(Side, &[Form])], at: &[usize], gap: f32) -> f32 {
    let side = |side: Side| {
        let widths = pieces
            .iter()
            .zip(at)
            .filter(|((of, _), _)| *of == side)
            .filter_map(|((_, forms), at)| forms.get(*at))
            .map(|f| f.width);
        apart(widths, gap)
    };
    apart([side(Side::Left), side(Side::Right)].into_iter(), gap)
}

/// The width of `widths` with `gap` between those that are there.
fn apart(widths: impl Iterator<Item = f32>, gap: f32) -> f32 {
    widths
        .filter(|w| *w > 0.0)
        .fold(0.0, |sum, w| if sum > 0.0 { sum + gap + w } else { w })
}

#[cfg(test)]
#[path = "fit_tests.rs"]
mod tests;
