//! Where everything on the New Tab page goes, from its pane's size alone, and which thing an arrow key takes next. Pure
//! numbers. Must not: draw, or know a window.

use gpui::{Bounds, point, size};

use crate::new_tab::model::{Lit, NewKind};

/// What the page's parts are placed from.
pub struct Input<'a> {
    /// The pane's, under its tab bar.
    pub width: f32,
    pub height: f32,
    /// The agents' presets, in their order.
    pub agents: &'a [usize],
    /// How wide each thing to go on with is by itself.
    pub last: &'a [f32],
    /// The chosen one: its row always shows.
    pub lit: Option<&'a Lit>,
}

/// One thing to choose, from the page's top left.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub lit: Lit,
    /// All of it, its name too.
    pub bounds: Bounds<f32>,
    /// What the plate lies under.
    pub plate: Bounds<f32>,
    /// Its row, from the top, shown or not.
    pub row: usize,
    pub shown: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageLayout {
    pub sign: bool,
    /// The names under the icons.
    pub names: bool,
    /// An icon's side, and its plate's corner.
    pub icon: f32,
    pub corner: f32,
    pub field: Bounds<f32>,
    pub field_corner: f32,
    pub spots: Vec<Spot>,
    pub divider: Option<Bounds<f32>>,
    /// What Enter does, in words (no height: not said).
    pub words: Bounds<f32>,
    /// The foot of it all.
    pub bottom: f32,
    pub scenery: Bounds<f32>,
}

impl PageLayout {
    /// Where the results start, and how high they may be, in a pane `height` high.
    pub fn results(&self, height: f32) -> (f32, f32) {
        let top = self.field.origin.y + self.field.size.height + RESULTS_GAP;
        let most = (height - top - RESULTS_FOOT).clamp(RESULTS_MIN, RESULTS_MAX);
        (top, most)
    }
}

/// The sign's own height, and what is under it.
pub const SIGN: f32 = 28.0;
pub const SIGN_GAP: f32 = 26.0;
/// A name's line, and what is between it and its icon's plate.
pub const NAME: f32 = 18.0;
pub const NAME_GAP: f32 = 7.0;
/// The results: under the box, no higher than this, and clear of the pane's foot (in a pane too low for that, as high as
/// the least).
const RESULTS_GAP: f32 = 10.0;
const RESULTS_MAX: f32 = 350.0;
const RESULTS_FOOT: f32 = 24.0;
const RESULTS_MIN: f32 = 96.0;
/// The landscape's share of the pane's height, on its foot.
const SCENERY: f32 = 0.46;
const COLUMN_MAX: f32 = 680.0;
const FIELD_MAX: f32 = 540.0;
const DIVIDER: f32 = 30.0;
const LAST_MAX: f32 = 220.0;
const LAST_GAP: f32 = 8.0;
const STACK_MAX: f32 = 300.0;
const WORDS: f32 = 24.0;

/// What you did last, when it shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lasts {
    None,
    Row,
    /// Two, one over the other.
    Stack,
}

/// The sizes a pane gets.
struct Sizes {
    pad: f32,
    /// An icon's column, its plate, its glyph and the plate's corner.
    column: f32,
    plate: f32,
    glyph: f32,
    corner: f32,
    names: bool,
    sign: bool,
    field: f32,
    field_corner: f32,
    /// Between the kinds and the agents (none: they are one group), two icons, and two rows of them.
    groups: Option<f32>,
    items: f32,
    rows: f32,
    lasts: Lasts,
    /// Over the icons, what you did last, and the words.
    over_icons: f32,
    over_lasts: f32,
    over_words: f32,
    words: bool,
    /// At least this much over and under it all; `even`: as much over it as under it, else half.
    room: f32,
    even: bool,
}

impl Sizes {
    /// The plan's table, a later row over an earlier one.
    fn of(width: f32, height: f32) -> Self {
        let mut s = Self {
            pad: 20.0,
            column: 64.0,
            plate: 52.0,
            glyph: 22.0,
            corner: 16.0,
            names: true,
            sign: true,
            field: 52.0,
            field_corner: 17.0,
            groups: Some(29.0),
            items: 4.0,
            rows: 12.0,
            lasts: Lasts::Row,
            over_icons: 24.0,
            over_lasts: 20.0,
            over_words: 16.0,
            words: true,
            room: 20.0,
            even: false,
        };
        if width <= 660.0 {
            (s.column, s.plate, s.glyph, s.corner) = (56.0, 46.0, 20.0, 14.0);
            (s.groups, s.items, s.rows) = (Some(25.0), 0.0, 10.0);
        }
        if width <= 500.0 {
            s.lasts = if height <= 620.0 {
                Lasts::None
            } else {
                Lasts::Stack
            };
        }
        if width <= 360.0 {
            (s.column, s.plate, s.glyph, s.corner) = (42.0, 40.0, 19.0, 12.0);
            (s.names, s.pad, s.field, s.field_corner) = (false, 14.0, 44.0, 14.0);
            (s.items, s.rows) = (2.0, 4.0);
        }
        if height <= 540.0 {
            s.sign = false;
        }
        if height <= 430.0 {
            (s.lasts, s.over_icons, s.over_words) = (Lasts::None, 16.0, 12.0);
        }
        if height <= 310.0 {
            (s.column, s.plate, s.glyph, s.corner) = (40.0, 38.0, 18.0, 12.0);
            (s.names, s.field, s.field_corner) = (false, 42.0, 14.0);
            (s.over_icons, s.over_words) = (10.0, 6.0);
            (s.room, s.even) = (12.0, true);
        }
        if height <= 260.0 {
            (s.groups, s.items, s.rows) = (None, 2.0, 4.0);
            (s.words, s.room) = (false, 6.0);
        }
        s
    }

    /// An icon's height, its name too.
    fn icon(&self) -> f32 {
        self.plate + if self.names { NAME_GAP + NAME } else { 0.0 }
    }

    /// How wide `n` icons in a row are.
    fn run(&self, n: usize) -> f32 {
        n as f32 * self.column + n.saturating_sub(1) as f32 * self.items
    }

    /// The icons in rows, each with where it starts, in `width`; and where the divider goes when they are in one line.
    fn icons(&self, input: &Input, width: f32) -> (Vec<(f32, Vec<Lit>)>, Option<f32>) {
        let kinds: Vec<Lit> = NewKind::ALL.map(Lit::Icon).to_vec();
        let agents: Vec<Lit> = input.agents.iter().map(|&p| Lit::Agent(p)).collect();
        let mid = input.width / 2.0;
        // As many to a row as fit, each row in the middle.
        let wrapped = |group: &[Lit]| -> Vec<(f32, Vec<Lit>)> {
            let fit = ((width + self.items) / (self.column + self.items)).floor() as usize;
            let rows = group.chunks(fit.max(1));
            rows.map(|r| (mid - self.run(r.len()) / 2.0, r.to_vec()))
                .collect()
        };
        let Some(gap) = self.groups else {
            return (wrapped(&[kinds, agents].concat()), None);
        };
        let first = self.run(kinds.len());
        let line = first + gap + self.run(agents.len());
        if agents.is_empty() || line > width {
            return ([wrapped(&kinds), wrapped(&agents)].concat(), None);
        }
        // One line: the agents start `gap` after the kinds.
        let left = mid - line / 2.0;
        let row = [kinds, agents].concat();
        (vec![(left, row)], Some(left + first + gap / 2.0))
    }
}

/// The page in a pane of `input`'s size. It always fits: rows of icons with no room aren't shown, a page of them at a
/// time, the one with the chosen icon.
pub fn layout(input: &Input) -> PageLayout {
    let (width, height) = (input.width, input.height);
    let s = Sizes::of(width, height);
    let column = (width - 2.0 * s.pad).clamp(0.0, COLUMN_MAX);
    let mid = width / 2.0;
    let (rows, divider) = s.icons(input, column);
    let lasts = last_widths(s.lasts, input.last, column);
    let (last_rows, last_height) = match s.lasts {
        _ if lasts.is_empty() => (0, 0.0),
        Lasts::None => (0, 0.0),
        Lasts::Row => (1, 50.0),
        Lasts::Stack => (lasts.len(), 44.0),
    };

    // What is over the icons, and under them.
    let over = if s.sign { SIGN + SIGN_GAP } else { 0.0 } + s.field + s.over_icons;
    let mut under = last_rows as f32 * last_height;
    if last_rows > 0 {
        under += s.over_lasts;
    }
    if s.words {
        under += s.over_words + WORDS;
    }
    let pitch = s.icon() + s.rows;
    let free = height - 2.0 * s.room - over - under;
    let fit = (((free + s.rows) / pitch).floor().max(1.0) as usize).min(rows.len());
    let chosen = |(_, row): &(f32, Vec<Lit>)| input.lit.is_some_and(|lit| row.contains(lit));
    // Whole pages of rows: the pointer choosing in one never moves it.
    let start = rows.iter().position(chosen).unwrap_or(0) / fit * fit;
    let start = start.min(rows.len() - fit);

    let tall = over + fit as f32 * pitch - s.rows + under;
    let share = if s.even { 2.0 } else { 3.0 };
    let top = ((height - tall) / share).max(s.room);

    let field_top = top + if s.sign { SIGN + SIGN_GAP } else { 0.0 };
    let field_width = column.min(FIELD_MAX);
    let field = rect(mid - field_width / 2.0, field_top, field_width, s.field);
    let icons_top = top + over;
    let mut spots = Vec::new();
    let kinds = NewKind::ALL.len();
    for (n, (left, row)) in rows.iter().enumerate() {
        let y = icons_top + (n as f32 - start as f32) * pitch;
        for (i, lit) in row.iter().enumerate() {
            // In one line the agents are a group's gap away, not an item's.
            let apart = match (divider, s.groups) {
                (Some(_), Some(gap)) if i >= kinds => gap - s.items,
                _ => 0.0,
            };
            let x = left + i as f32 * (s.column + s.items) + apart;
            spots.push(Spot {
                lit: lit.clone(),
                bounds: rect(x, y, s.column, s.icon()),
                plate: rect(x + (s.column - s.plate) / 2.0, y, s.plate, s.plate),
                row: n,
                shown: (start..start + fit).contains(&n),
            });
        }
    }
    let mut y = icons_top + fit as f32 * pitch - s.rows;
    if last_rows > 0 {
        y += s.over_lasts;
    }
    let line = lasts.iter().sum::<f32>() + lasts.len().saturating_sub(1) as f32 * LAST_GAP;
    let mut x = mid - line / 2.0;
    for (i, &wide) in lasts.iter().enumerate() {
        let (bounds, row) = if s.lasts == Lasts::Stack {
            let y = y + i as f32 * last_height;
            (rect(mid - wide / 2.0, y, wide, last_height), i)
        } else {
            (rect(x, y, wide, last_height), 0)
        };
        x += wide + LAST_GAP;
        spots.push(Spot {
            lit: Lit::Last(i),
            bounds,
            plate: bounds,
            row: rows.len() + row,
            shown: true,
        });
    }
    y += last_rows as f32 * last_height;
    let words = if s.words {
        rect(mid - column / 2.0, y + s.over_words, column, WORDS)
    } else {
        rect(mid - column / 2.0, y, column, 0.0)
    };
    PageLayout {
        sign: s.sign,
        names: s.names,
        icon: s.glyph,
        corner: s.corner,
        field,
        field_corner: s.field_corner,
        spots,
        divider: divider.map(|x| {
            let y = icons_top + (s.plate - DIVIDER) / 2.0;
            rect(x - 0.5, y, 1.0, DIVIDER)
        }),
        bottom: words.origin.y + words.size.height,
        words,
        scenery: rect(0.0, height * (1.0 - SCENERY), width, height * SCENERY),
    }
}

/// How wide each thing to go on with is drawn: its own width up to a limit, all less in a narrow `column`.
fn last_widths(lasts: Lasts, own: &[f32], column: f32) -> Vec<f32> {
    match lasts {
        Lasts::None => Vec::new(),
        Lasts::Stack => own.iter().take(2).map(|_| column.min(STACK_MAX)).collect(),
        Lasts::Row => {
            let own: Vec<f32> = own.iter().map(|w| w.min(LAST_MAX)).collect();
            let gaps = own.len().saturating_sub(1) as f32 * LAST_GAP;
            let share = ((column - gaps) / own.iter().sum::<f32>()).min(1.0);
            own.iter().map(|w| w * share).collect()
        }
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Bounds<f32> {
    Bounds::new(point(x, y), size(width, height))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
}

/// What `way` takes from `lit`, of the `spots` that `can` be chosen: ← → along all of them, ↑ ↓ the nearest in the row
/// over or under; both go round, and rows that aren't shown count. In one row ↑ ↓ are ← →.
pub fn step(
    spots: &[Spot],
    lit: Option<&Lit>,
    can: impl Fn(&Lit) -> bool,
    way: Step,
) -> Option<Lit> {
    let spots: Vec<&Spot> = spots.iter().filter(|s| can(&s.lit)).collect();
    let back = matches!(way, Step::Left | Step::Up);
    let next = |at: usize, of: usize| (at + if back { of - 1 } else { 1 }) % of;
    let Some(at) = spots.iter().position(|s| Some(&s.lit) == lit) else {
        let end = if back { spots.last() } else { spots.first() };
        return end.map(|s| s.lit.clone());
    };
    let from = spots[at];
    let mut rows: Vec<usize> = spots.iter().map(|s| s.row).collect();
    rows.dedup();
    if matches!(way, Step::Left | Step::Right) || rows.len() < 2 {
        return Some(spots[next(at, spots.len())].lit.clone());
    }
    let row = rows.iter().position(|&r| r == from.row)?;
    let row = rows[next(row, rows.len())];
    let x = |s: &Spot| s.plate.origin.x + s.plate.size.width / 2.0;
    let away = |s: &Spot| (x(s) - x(from)).abs();
    let there = spots.iter().filter(|s| s.row == row);
    let nearest = there.min_by(|a, b| away(a).total_cmp(&away(b)))?;
    Some(nearest.lit.clone())
}

#[cfg(test)]
#[path = "layout_tests.rs"]
mod tests;
