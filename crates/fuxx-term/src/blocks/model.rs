//! Reading blocks back from the grid (Arch 2b split): the list, the segments, a block's text
//! and command, the ones in view, and walking the grid's tags and wrapped lines.

use super::*;

/// Every running or finished command still in the grid, oldest first; none on the alternate
/// screen. Each block keeps to the rows between the tags around it (any tag, a prompt's too),
/// so no row is in two blocks, whatever a forged tag claims, and the walks add up to one pass
/// over the grid. Reads the whole scrollback: on a keypress or off the UI thread only.
pub fn list<L>(term: &Term<L>) -> Vec<Block> {
    segments(term)
        .into_iter()
        .filter_map(|s| match s {
            Segment::Command(b) => Some(b),
            Segment::Prompt { .. } => None,
        })
        .collect()
}

/// One tagged stretch of the grid (M11ab's card view): a command (running or finished), or a
/// prompt with no command (an empty Return, ⌃C on a half-typed line, or the prompt shown now),
/// from its prompt's top to the row above the next segment's.
#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Prompt {
        id: String,
        /// Its tag's row (the first row of B's line).
        row: Line,
        top: Line,
        bottom: Line,
        /// Where the typing starts: its row and column (from the tag; none for an older one).
        input: Option<(Line, usize)>,
    },
    Command(Block),
}

/// Every segment still in the grid, oldest first (`list`'s blocks with the prompts between
/// them); none on the alternate screen. Reads the whole scrollback, as `list`.
pub fn segments<L>(term: &Term<L>) -> Vec<Segment> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Vec::new();
    }
    let grid = term.grid();
    let cursor = grid.cursor.point.line;
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let tags: Vec<(Line, Tag)> = (top.0..=bottom.0)
        .map(Line)
        .filter_map(|row| Some((row, tag_at(grid, row)?)))
        .collect();
    let mut segments = Vec::new();
    // The first row the next block may use: below the last tag and block seen.
    let mut floor = top;
    for (i, (row, tag)) in tags.iter().enumerate() {
        if tag.state == BlockState::Prompt {
            // To the row above the next segment's prompt (its tag's prompt lines above it).
            let last = tags.get(i + 1).map_or(bottom, |(next, next_tag)| {
                lines_up(grid, *next, next_tag.prompt_lines.into(), *row + 1i32) - 1i32
            });
            segments.push(Segment::Prompt {
                id: tag.id.clone(),
                row: *row,
                input: tag
                    .input
                    .map(|(r, c)| (*row + i32::from(r), usize::from(c))),
                top: lines_up(grid, *row, tag.prompt_lines.into(), floor),
                bottom: last.max(*row),
            });
            floor = *row + 1i32;
            continue;
        }
        let stop = tags.get(i + 1).map_or(bottom, |(next, next_tag)| {
            stop_before(grid, tag, *row, *next, next_tag.prompt_lines)
        });
        let (b, cmd_end) = block(grid, *row, tag.clone(), cursor, Bounds { floor, stop });
        floor = last_row(&b, cmd_end) + 1i32;
        segments.push(Segment::Command(b));
    }
    segments
}

/// A block's last row: its output's, or its command's.
pub(super) fn last_row(block: &Block, cmd_end: Line) -> Line {
    block.output.map_or(cmd_end, |(_, last)| last.max(cmd_end))
}

/// Block `id`, read as `list` reads it (between the tags around it); none on the alternate
/// screen, when it is gone, or when it is only a prompt. Column-0 scans only.
pub(super) fn find_block<L>(term: &Term<L>, id: &str) -> Option<Block> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid();
    let (row, tag) = find_tag(grid, id).filter(|(_, tag)| tag.state != BlockState::Prompt)?;
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let cursor = grid.cursor.point.line;
    // As `list` bounds it: below the tag above, and below that one's block if it is one.
    let above = match row > top {
        true => nearest_tag(grid, row - 1i32, (row.0 - top.0) as usize),
        false => None,
    };
    let floor = match above {
        None => top,
        Some((r, t)) if t.state == BlockState::Prompt => r + 1i32,
        Some((r, t)) => {
            let bounds = Bounds {
                floor: r,
                stop: row - 1i32,
            };
            let (b, cmd_end) = block(grid, r, t, cursor, bounds);
            last_row(&b, cmd_end) + 1i32
        }
    };
    let stop = next_tag_row(grid, row, bottom).map_or(bottom, |r| {
        let next_p = tag_at(grid, r).map_or(0, |t| t.prompt_lines);
        stop_before(grid, &tag, row, r, next_p)
    });
    Some(block(grid, row, tag, cursor, Bounds { floor, stop }).0)
}

/// Block `id`'s command line, if it is in the grid and was recorded.
pub fn block_cmd<L>(term: &Term<L>, id: &str) -> Option<String> {
    find_block(term, id)?.cmd
}

/// The top row of the prompt shown now: the newest tag's, if it is a prompt's. Looks from the
/// bottom of the screen to `C_SCAN_ROWS` above the cursor (as far as a `C` looks for its
/// prompt). Tests only, since the hairline above it went (2026-11-10).
#[cfg(test)]
pub fn live_prompt<L>(term: &Term<L>) -> Option<Line> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let grid = term.grid();
    let bottom = grid.bottommost_line();
    let below_cursor = (bottom.0 - grid.cursor.point.line.0).max(0) as usize;
    let (row, tag) = nearest_tag(grid, bottom, below_cursor + C_SCAN_ROWS)?;
    // A prompt's lines are short: its top is never further up than a `C` would look.
    let floor = row - C_SCAN_ROWS as i32;
    (tag.state == BlockState::Prompt).then(|| lines_up(grid, row, tag.prompt_lines.into(), floor))
}

/// The output of the block `id`, lines right-trimmed and trailing empty lines dropped (empty
/// when it has none); none when no such block is in the grid.
pub fn output_text<L>(term: &Term<L>, id: &str) -> Option<String> {
    Some(text_of(term, &find_block(term, id)?))
}

/// Block `id`'s output (as `output_text`) and its outcome now, from one scan; none when no
/// such block is in the grid. (A block dropped on an agent tab is read as it is then.)
pub fn output_and_outcome<L>(term: &Term<L>, id: &str) -> Option<(String, Outcome)> {
    let block = find_block(term, id)?;
    Some((text_of(term, &block), block.outcome))
}

/// `block`'s output rows as text (see `output_text`).
pub(super) fn text_of<L>(term: &Term<L>, block: &Block) -> String {
    let Some((first, last)) = block.output else {
        return String::new();
    };
    let start = Point::new(first, Column(0));
    let end = Point::new(last, term.grid().last_column());
    let raw = term.bounds_to_string(start, end);
    let mut lines: Vec<&str> = raw.split('\n').map(str::trim_end).collect();
    while lines.last() == Some(&"") {
        lines.pop();
    }
    lines.join("\n")
}

/// Rows under the viewport whose tags `visible` also reads: a block's prompt can be shown
/// while its tag (on the command row) is still just under the view.
pub(super) const BELOW_VIEW: i32 = 8;

/// The blocks to draw, oldest first, in viewport rows (see `BlockView`). Reads column 0 of the viewport and `BELOW_VIEW` rows under it, plus, for the
/// `chosen` block only, the scrollback from it to the view. Nothing on the alternate screen.
///
/// Every walk is bounded by the view: a block's rows stop at the next tag found (of any state)
/// or one row past the view's bottom, which then means "continues below" (rows above the view
/// likewise stop one row above its top). So a frame's work is the viewport's, whatever forged
/// tags claim. A block whose command row is under the view shows no output rows.
pub fn visible<L>(term: &Term<L>, chosen: Option<&str>) -> Vec<BlockView> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return Vec::new();
    }
    let grid = term.grid();
    let (top, bottom) = (grid.topmost_line(), grid.bottommost_line());
    let offset = grid.display_offset() as i32;
    let view_top = Line(-offset);
    let view_bottom = view_top + (grid.screen_lines() as i32 - 1);
    // One row past the view, where there is one.
    let below = (view_bottom + 1i32).min(bottom);
    let above = (view_top - 1i32).max(top);
    let last = (view_bottom + BELOW_VIEW).min(bottom);
    // Every tag in range (a prompt's bounds the block above it), plus the chosen block's.
    let mut tags: Vec<(Line, Tag)> = (view_top.0..=last.0)
        .map(Line)
        .filter_map(|row| Some((row, tag_at(grid, row)?)))
        .collect();
    let mut chosen_outside = None;
    if let Some(id) = chosen
        && !tags.iter().any(|(_, tag)| tag.id == id)
        && let Some(hit) = find_tag(grid, id).filter(|(_, tag)| tag.state != BlockState::Prompt)
    {
        chosen_outside = Some(hit.0);
        tags.push(hit);
        tags.sort_by_key(|(row, _)| *row);
    }
    let cursor = grid.cursor.point.line;
    let mut blocks = Vec::new();
    // The first row the next block may use: below the last tag and block seen (above the view,
    // one row past its top; the chosen block outside it, its own prompt as far as it goes).
    let mut floor = match chosen_outside {
        Some(row) if row < view_top => top,
        _ => above,
    };
    for (i, (row, tag)) in tags.iter().enumerate() {
        let row = *row;
        if tag.state == BlockState::Prompt {
            floor = row + 1i32;
            continue;
        }
        // The next tag's row and prompt lines.
        let next = match chosen_outside == Some(row) && row < view_top {
            // Above the view: the next tag between it and the view's bottom.
            true => next_tag_row(grid, row, below)
                .map(|r| (r, tag_at(grid, r).map_or(0, |t| t.prompt_lines))),
            false => tags.get(i + 1).map(|(r, t)| (*r, t.prompt_lines)),
        };
        let stop = next.map_or(below, |(r, next_p)| {
            stop_before(grid, tag, row, r, next_p).min(below)
        });
        let floor_here = match chosen_outside == Some(row) && row > last {
            // Under the range read: the rows between are unread, so its prompt goes no further
            // up than a `C` would look.
            true => floor.max(row - C_SCAN_ROWS as i32),
            false => floor,
        };
        let (b, cmd_end) = block(
            grid,
            row,
            tag.clone(),
            cursor,
            Bounds {
                floor: floor_here,
                stop,
            },
        );
        floor = (last_row(&b, cmd_end) + 1i32).max(above);
        blocks.push(BlockView {
            chosen: chosen == Some(b.id.as_str()),
            id: b.id,
            outcome: b.outcome,
            prompt: (b.prompt_top.0 + offset, cmd_end.0 + offset),
            cmd_row: b.cmd_row.0 + offset,
            cmd: b.cmd,
            output: b
                .output
                .map(|(first, last)| (first.0 + offset, last.0 + offset)),
        });
    }
    blocks
}

/// The rows a block's walks may cover: from `floor` down to `stop`, inclusive.
#[derive(Clone, Copy)]
pub(super) struct Bounds {
    floor: Line,
    stop: Line,
}

/// The last row the block tagged `tag` on `row` may use, with the next tag on `next` (its
/// prompt `next_p` logical lines): the row above that tag; for a running command, the row above
/// that tag's prompt. A running command's output runs to the cursor, so one stranded without a
/// `D` would otherwise take the next block's prompt rows.
pub(super) fn stop_before(grid: &Grid<Cell>, tag: &Tag, row: Line, next: Line, next_p: u8) -> Line {
    match tag.state {
        BlockState::Running => lines_up(grid, next, next_p.into(), row + 1i32) - 1i32,
        BlockState::Done | BlockState::Prompt => next - 1i32,
    }
}

/// The block tagged on `row`, and the last row of its command, within `bounds` (rows past them
/// are clamped to them).
pub(super) fn block(
    grid: &Grid<Cell>,
    row: Line,
    tag: Tag,
    cursor: Line,
    bounds: Bounds,
) -> (Block, Line) {
    let Bounds { floor, stop } = bounds;
    let out_start = lines_down(grid, row, tag.cmd_lines.unwrap_or(1), stop);
    let cmd_end = (out_start - 1i32).min(stop).max(row);
    let (outcome, output) = match tag.state {
        // A running command's output so far ends on the cursor's row.
        BlockState::Running | BlockState::Prompt => {
            let end = cursor.min(stop);
            (
                Outcome::Running,
                (out_start <= end).then_some((out_start, end)),
            )
        }
        BlockState::Done => {
            let outcome = match tag.exit {
                Some(0) => Outcome::Ok,
                Some(x) => Outcome::Failed(x),
                None => Outcome::Unknown,
            };
            let output = match tag.out_lines {
                Some(o) if o > 0 && out_start <= stop => {
                    let last = lines_down(grid, out_start, o - 1, stop).min(stop);
                    Some((out_start, line_end(grid, last, stop)))
                }
                _ => None,
            };
            (outcome, output)
        }
    };
    let block = Block {
        id: tag.id,
        outcome,
        prompt_top: lines_up(grid, row, tag.prompt_lines.into(), floor),
        cmd_row: row,
        cmd_end,
        output,
        cmd: tag.cmd,
        t0: tag.t0,
        ms: tag.ms,
    };
    (block, cmd_end)
}

/// The id of the tag on `row` (none off the grid or untagged): M11ab's card cache checks its
/// newest card is still where it was (the scrollback cap moves every row when it rotates).
pub fn tag_id_at<L>(term: &Term<L>, row: Line) -> Option<String> {
    let grid = term.grid();
    if row < grid.topmost_line() || row > grid.bottommost_line() {
        return None;
    }
    tag_at(grid, row).map(|t| t.id)
}

/// The tag on column 0 of `row`, if any.
pub(super) fn tag_at(grid: &Grid<Cell>, row: Line) -> Option<Tag> {
    decode(&grid[row][Column(0)].hyperlink()?)
}

pub(super) fn write_tag<L>(term: &mut Term<L>, row: Line, tag: &Tag) {
    term.grid_mut()[row][Column(0)].set_hyperlink(Some(encode(tag)));
}

/// The tag whose id is `id`, anywhere in the grid (column 0 of every row; only the matching
/// one is decoded).
pub(super) fn find_tag(grid: &Grid<Cell>, id: &str) -> Option<(Line, Tag)> {
    (grid.topmost_line().0..=grid.bottommost_line().0)
        .map(Line)
        .find_map(|row| {
            let link = grid[row][Column(0)].hyperlink()?;
            if link.id() != id {
                return None;
            }
            Some((row, decode(&link)?))
        })
}

/// The row of the first tag below `row`, looking no further than `last`.
pub(super) fn next_tag_row(grid: &Grid<Cell>, row: Line, last: Line) -> Option<Line> {
    (row.0 + 1..=last.0)
        .map(Line)
        .find(|&r| tag_at(grid, r).is_some())
}

/// The nearest tag at or above `from`, looking at most `rows` rows (and not past the top).
pub(super) fn nearest_tag(grid: &Grid<Cell>, from: Line, rows: usize) -> Option<(Line, Tag)> {
    let lowest = (from.0 - rows as i32 + 1).max(grid.topmost_line().0);
    (lowest..=from.0)
        .rev()
        .map(Line)
        .find_map(|row| Some((row, tag_at(grid, row)?)))
}

/// `row` soft-wraps into the row below it.
pub(super) fn wraps(grid: &Grid<Cell>, row: Line) -> bool {
    grid[row][grid.last_column()]
        .flags
        .contains(Flags::WRAPLINE)
}

/// The first row of the logical line `row` is in.
pub(super) fn line_start(grid: &Grid<Cell>, mut row: Line) -> Line {
    while row > grid.topmost_line() && wraps(grid, row - 1) {
        row -= 1;
    }
    row
}

/// The last row of the logical line `row` is in, going no lower than `stop` (or the grid's
/// bottom).
pub(super) fn line_end(grid: &Grid<Cell>, mut row: Line, stop: Line) -> Line {
    let stop = stop.min(grid.bottommost_line());
    while row < stop && wraps(grid, row) {
        row += 1;
    }
    row
}

/// The first row `n` logical lines below the one at `row`; one past `stop` (or past the grid)
/// when that runs further.
pub(super) fn lines_down(grid: &Grid<Cell>, mut row: Line, n: u32, stop: Line) -> Line {
    let stop = stop.min(grid.bottommost_line());
    for _ in 0..n {
        if row > stop {
            break;
        }
        row = line_end(grid, row, stop) + 1;
    }
    row
}

/// The first row `n` logical lines above the one at `row`, going no higher than `floor` (or
/// the grid's top).
pub(super) fn lines_up(grid: &Grid<Cell>, mut row: Line, n: u32, floor: Line) -> Line {
    let floor = floor.max(grid.topmost_line());
    for _ in 0..n {
        if row <= floor {
            break;
        }
        row = (row - 1i32).max(floor);
        while row > floor && wraps(grid, row - 1i32) {
            row -= 1;
        }
    }
    row
}

/// Logical lines in the rows `from..to`, the first counted wherever it starts.
pub(super) fn count_lines(grid: &Grid<Cell>, from: Line, to: Line) -> u32 {
    if from >= to {
        return 0;
    }
    let starts = (from.0 + 1..to.0)
        .filter(|&l| !wraps(grid, Line(l - 1)))
        .count();
    1 + starts as u32
}
