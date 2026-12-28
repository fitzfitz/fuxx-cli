//! M11ab's card view of a shell tab (note 88): finished commands as message cards painted from
//! their grid lines, the live terminal in a framed box at the bottom. The column itself here (its
//! items, their folds); `cache` reads it from the terminal, `layout` sizes and places it, `state` is
//! what a tab keeps between frames, `frame` what one frame paints. Must not: paint, or know the view.

mod cache;
mod frame;
mod layout;
mod state;

use alacritty_terminal::index::Line;

use fuxx_base::clock::clock_hm;
use fuxx_term::blocks::{Block, Outcome, Segment};
use fuxx_term::command_name::card_duration;

pub(crate) use cache::{CacheKey, SegmentCache, items_for};
pub(crate) use frame::{CardDraw, CardFrame, Draw, Fold, LiveDraw, Rows, frame};
pub(crate) use layout::{
    CTX_ROW, Crop, HEADER_H, INDENT_COLS, INNER_PAD_X, INNER_PAD_Y, OUT_GAP, SURF_PAD_TOP,
    SURF_PAD_X, card_dims, composer_tab, crop, keep_view, layout, page, remembered_cut, reveal,
    seen_right_side, visible_rows,
};
pub(crate) use state::{CardHit, CardsState, Region, card_point, clip_hit, running_words};

/// Below this pane width a tab keeps today's terminal (the card's panel needs room).
pub(crate) const CARD_MIN_WIDTH: f32 = 260.0;

/// Whether a tab shows cards: the setting on, its zsh started with fuxx's marks, not on the
/// alternate screen (a full-screen program takes the whole pane), and wide enough.
pub(crate) fn card_mode(
    shell_cards: bool,
    integrated: bool,
    alt_screen: bool,
    pane_width: f32,
) -> bool {
    shell_cards && integrated && !alt_screen && pane_width >= CARD_MIN_WIDTH
}

/// One item of the column, top to bottom. Rows are grid lines (negative in scrollback),
/// inclusive.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    /// Rows above the first tagged command (a login message, a session from an older fuxx).
    Earlier { top: Line, bottom: Line },
    /// A finished command.
    Card(Card),
    /// Rows after a card that belong to no command (a background job printing later).
    Loose { top: Line, bottom: Line },
    /// The live box: the prompt shown now, or the command running now; `typing`: at a prompt,
    /// the column the typing starts at on its first row (the crop, rework).
    Live {
        top: Line,
        bottom: Line,
        typing: Option<usize>,
    },
}

/// A finished command as its card shows it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    pub(crate) id: String,
    pub(crate) header: Header,
    /// The command the shell reported; none when it was too long (then `cmd_rows` show it).
    pub(crate) cmd: Option<String>,
    /// The command's rows as printed.
    pub(crate) cmd_rows: (Line, Line),
    pub(crate) output: Option<(Line, Line)>,
    pub(crate) failed: bool,
    /// How it ended (M11aa's drag onto an agent tab carries it).
    pub(crate) outcome: Outcome,
}

/// A card's header words: when it started, how long it ran, how it ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Header {
    pub(crate) start: Option<String>,
    pub(crate) took: Option<String>,
    pub(crate) exit: Option<i32>,
}

impl Header {
    /// `10:42 · 3.2s · exit 1`: the parts it has, the exit only when not 0.
    pub(crate) fn words(&self) -> String {
        let exit = self.exit.filter(|&x| x != 0).map(|x| format!("exit {x}"));
        [self.start.clone(), self.took.clone(), exit]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// A segment's first and last rows.
fn extent(segment: &Segment) -> (Line, Line) {
    match segment {
        Segment::Prompt { top, bottom, .. } => (*top, *bottom),
        Segment::Command(b) => {
            // To its output's end, or its command line's last row (a wrapped one too).
            let last = b.output.map_or(b.cmd_end, |(_, end)| end.max(b.cmd_end));
            (b.prompt_top, last)
        }
    }
}

fn card(b: &Block, utc_offset: i64) -> Card {
    let cmd_end = b.cmd_end.max(b.cmd_row);
    Card {
        id: b.id.clone(),
        header: Header {
            start: b.t0.map(|t| clock_hm(t as i64, utc_offset)),
            took: b.ms.map(card_duration),
            exit: match b.outcome {
                Outcome::Ok => Some(0),
                Outcome::Failed(x) => Some(x),
                Outcome::Unknown | Outcome::Running => None,
            },
        },
        cmd: b.cmd.clone(),
        cmd_rows: (b.cmd_row, cmd_end),
        output: b.output,
        failed: matches!(b.outcome, Outcome::Failed(_)),
        outcome: b.outcome,
    }
}

/// The column for a grid whose first row is `first`, its cursor on `cursor`'s row and its last
/// non-blank row `last_text` (note 88 §1, Settled 2, 3 and 5): the shown prompt or running
/// command (the last segment) and everything after it is the live box; every command before it
/// is a card; prompts before it with no command are hidden; rows between segments are loose,
/// rows before the first are earlier. With no segment, every row is the live box.
pub(crate) fn column(
    segments: &[Segment],
    first: Line,
    cursor: Line,
    last_text: Line,
    utc_offset: i64,
) -> Vec<Item> {
    let end = cursor.max(last_text);
    let Some(last) = segments.last() else {
        // The box keeps to the screen (Settled 4): rows above it are earlier rows.
        let screen_top = Line(0).max(first);
        let mut items = Vec::new();
        if first < screen_top {
            items.push(Item::Earlier {
                top: first,
                bottom: screen_top - 1i32,
            });
        }
        items.push(Item::Live {
            top: screen_top,
            bottom: end.max(screen_top),
            typing: None,
        });
        return items;
    };
    // The last segment is live unless it is a finished command (its prompt not shown yet).
    let live_last = !matches!(last, Segment::Command(b) if b.outcome != Outcome::Running);
    // The live box starts where the typing does (the shown prompt's B row), or at a running
    // command's output (rework: its prompt and command rows are left out, its command is in the
    // chip); the rows above that within the live segment are hidden, not loose.
    let (before, seg_top, live_top, typing) = if live_last {
        let (start, typing) = match last {
            // Where the typing starts (from the tag: a wrapped prompt's lower row), else the
            // tag's row.
            Segment::Prompt { row, input, .. } => (
                input.map_or(*row, |(line, _)| line),
                input.map(|(_, col)| col),
            ),
            Segment::Command(b) => (b.output.map_or(b.cmd_end + 1i32, |(s, _)| s), None),
        };
        (
            &segments[..segments.len() - 1],
            extent(last).0,
            start,
            typing,
        )
    } else {
        let after = extent(last).1 + 1i32;
        (segments, after, after, None)
    };
    let mut items = Vec::new();
    let mut next = first;
    for segment in before {
        let (top, bottom) = extent(segment);
        if top > next {
            let gap = (next, top - 1i32);
            items.push(if items.is_empty() {
                Item::Earlier {
                    top: gap.0,
                    bottom: gap.1,
                }
            } else {
                Item::Loose {
                    top: gap.0,
                    bottom: gap.1,
                }
            });
        }
        if let Segment::Command(b) = segment {
            items.push(Item::Card(card(b, utc_offset)));
        }
        next = next.max(bottom + 1i32);
    }
    if seg_top > next {
        let gap = (next, seg_top - 1i32);
        items.push(if items.is_empty() {
            Item::Earlier {
                top: gap.0,
                bottom: gap.1,
            }
        } else {
            Item::Loose {
                top: gap.0,
                bottom: gap.1,
            }
        });
    }
    // The box holds the screen's rows at most (the terminal is sized to its inside, Settled 4):
    // a running command's rows already in the scrollback show as plain rows above its chips.
    let screen_top = Line(0);
    let typing = typing.filter(|_| live_top >= screen_top);
    let live_top = if live_top < screen_top {
        items.push(Item::Loose {
            top: live_top,
            bottom: screen_top - 1i32,
        });
        screen_top
    } else {
        live_top
    };
    items.push(Item::Live {
        top: live_top,
        bottom: end.max(live_top),
        typing,
    });
    items
}

/// Outputs longer than this many lines are folded (note 88 §2) …
pub(crate) const FOLD_OVER: usize = 20;
/// … to their last this many.
pub(crate) const FOLD_KEEP: usize = 12;

/// The rows of an output a card paints, and how many above them it folds away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    pub(crate) hidden: usize,
    pub(crate) top: Line,
    pub(crate) bottom: Line,
}

pub(crate) fn shown(output: (Line, Line), unfolded: bool) -> Shown {
    let (top, bottom) = output;
    let lines = (bottom.0 - top.0 + 1).max(0) as usize;
    if unfolded || lines <= FOLD_OVER {
        return Shown {
            hidden: 0,
            top,
            bottom,
        };
    }
    Shown {
        hidden: lines - FOLD_KEEP,
        top: bottom - (FOLD_KEEP as i32 - 1),
        bottom,
    }
}

/// Whether the column holds only the prompt (a new tab, or after `clear`): no card, no rows
/// before or between, nothing running — the shell tab then shows its welcome (your words,
/// 2026-11-22: "on empty terminal … add sentences and icons on top on the middle like in
/// claude/agy on empty").
pub(crate) fn is_empty_column(items: &[Item]) -> bool {
    !items.is_empty()
        && items.iter().all(|i| {
            matches!(
                i,
                Item::Live {
                    typing: Some(_),
                    ..
                }
            )
        })
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
