//! The agent chat's layout rules (chores after M11ab, the lead designer's spec B-B): which items
//! are drawn as rows, the gaps between them, how a run of tool rows groups, where the avatar
//! goes, and when the "Thinking…" line shows. Pure; `agent_tab` draws with them.

use std::hash::{Hash, Hasher};

use crate::agent_conversation::Item;
use crate::agent_lanes::View;
use crate::agent_tool_modal::parent_of;
pub use crate::ui_tokens::chat;

/// The items drawn as rows in `view`, in order (M11ar): Main's — everything but a lane's steps
/// (a step whose lane's call is gone stays) — or a lane's own steps. One pass. A relay to a
/// lane (the lanes chore) is in Main's rows and its lane's: there the last row until it
/// settles, then where it settled (it never moves after).
pub fn rows_of(items: &[Item], view: &View, lanes: &[&str]) -> Vec<usize> {
    #[cfg(test)]
    ROWS_OF_CALLS.with(|n| n.set(n.get() + 1));
    let tools: std::collections::HashSet<&str> = items
        .iter()
        .filter_map(|i| match i {
            Item::Tool { id, .. } => Some(id.as_str()),
            _ => None,
        })
        .collect();
    // A step is its lane's only when that lane exists (a Task whose subagent never became a
    // lane keeps its steps in Main).
    let lane_of = |p: &str| tools.contains(p) && lanes.contains(&p);
    let mut rows: Vec<usize> = Vec::new();
    let mut asks: Vec<usize> = Vec::new();
    // A lane's relays: settled ones by where they settled, waiting ones last.
    let mut settled: Vec<(usize, usize)> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    for (ix, item) in items.iter().enumerate() {
        match (view, item) {
            (View::Lane(lane), Item::You { to: Some(r), .. }) => {
                if r.lane == *lane && !r.about {
                    match r.settled_at {
                        Some(at) => settled.push((at, ix)),
                        None => waiting.push(ix),
                    }
                }
            }
            // A question waits in whichever view is shown, at its end (M11ar: Enter answers it
            // there); once answered it stays in Main's and its own lane's.
            (View::Lane(lane), Item::Permission { answer, by, .. }) => {
                if by.as_deref() == Some(lane.as_str()) {
                    rows.push(ix);
                } else if answer.is_none() {
                    asks.push(ix);
                }
            }
            // The agent's own question (batch 3, chore 8): as a permission.
            (View::Lane(lane), Item::Question { reply, by, .. }) => {
                if by.as_deref() == Some(lane.as_str()) {
                    rows.push(ix);
                } else if reply.is_none() {
                    asks.push(ix);
                }
            }
            (View::Main, item) => {
                if in_main(item, &lane_of) {
                    rows.push(ix);
                }
            }
            (View::Lane(lane), item) => {
                if parent_of(item) == Some(lane.as_str()) {
                    rows.push(ix);
                }
            }
        }
    }
    // Each settled relay goes before the first row that came after it settled.
    if !settled.is_empty() {
        let mut keyed: Vec<((usize, u8), usize)> = rows.iter().map(|&r| ((r, 1), r)).collect();
        keyed.extend(settled.into_iter().map(|(at, ix)| ((at, 0), ix)));
        keyed.sort_by_key(|&(key, _)| key);
        rows = keyed.into_iter().map(|(_, ix)| ix).collect();
    }
    rows.extend(waiting);
    rows.extend(asks);
    rows
}

// How many times `rows_of` ran on this thread (the perf chore's work-count tests).
#[cfg(test)]
thread_local! {
    pub static ROWS_OF_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether item `item` is a row of Main's (`rows_of`'s rule, one item at a time): `live` says
/// which tool calls have a lane (and are there).
pub fn in_main(item: &Item, live: &dyn Fn(&str) -> bool) -> bool {
    parent_of(item).is_none_or(|p| !live(p))
}

/// A lane's rows by `rows_of`'s rule, from what the conversation keeps (the perf chore: no
/// scan): `own`, its items in order (its words, steps and resumes, and what it asked);
/// `relays`, your messages relayed to any lane; `asks`, the open asks of every lane, in order.
pub fn lane_rows(
    items: &[Item],
    lane: &str,
    own: impl Iterator<Item = usize>,
    relays: impl Iterator<Item = usize>,
    asks: impl Iterator<Item = usize>,
) -> Vec<usize> {
    let mut settled: Vec<(usize, usize)> = Vec::new();
    let mut waiting: Vec<usize> = Vec::new();
    for ix in relays {
        if let Item::You { to: Some(r), .. } = &items[ix]
            && r.lane == lane
            && !r.about
        {
            match r.settled_at {
                Some(at) => settled.push((at, ix)),
                None => waiting.push(ix),
            }
        }
    }
    // Each settled relay goes before the first row that came after it settled (ties: in item
    // order, as a stable sort leaves them).
    settled.sort_by_key(|&(at, _)| at);
    let mut rows: Vec<usize> = Vec::new();
    let mut next = settled.into_iter().peekable();
    for ix in own {
        while let Some(&(_, relay)) = next.peek().filter(|&&(at, _)| at <= ix) {
            rows.push(relay);
            next.next();
        }
        rows.push(ix);
    }
    rows.extend(next.map(|(_, relay)| relay));
    rows.extend(waiting);
    let by = |ix: usize| match &items[ix] {
        Item::Permission { by, .. } | Item::Question { by, .. } => by.as_deref(),
        _ => None,
    };
    rows.extend(asks.filter(|&ix| by(ix) != Some(lane)));
    rows
}

/// An item said by the agent (its avatar's column), not you or the tab.
pub fn agent_side(item: &Item) -> bool {
    matches!(
        item,
        Item::Agent { .. }
            | Item::Tool { .. }
            | Item::Todo(_)
            | Item::Permission { .. }
            | Item::Question { .. }
    )
}

/// The line under the last row while the turn works and nothing else moves (your word,
/// 2026-11-21: "thinking change to cultivating…").
pub const THINKING_WORD: &str = "Cultivating…";

/// A tool row's place in its run of tool rows (spec B-B): alone, first, between, last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Solo,
    First,
    Middle,
    Last,
}

/// Row `k` of `rows` (item indexes) in its run of tool rows. A row that stands `alone` (a
/// subagent's lane row, a "Passed on" row: the agent activity chore) is Solo and breaks the run.
pub fn group_shape_at(
    items: &[Item],
    rows: &[usize],
    k: usize,
    alone: &dyn Fn(&Item) -> bool,
) -> Option<Shape> {
    let tool = |k: Option<usize>| {
        k.and_then(|k| rows.get(k))
            .map(|&i| &items[i])
            .filter(|i| matches!(i, Item::Tool { .. }))
    };
    if alone(tool(Some(k))?) {
        return Some(Shape::Solo);
    }
    let is_tool = |k: Option<usize>| tool(k).is_some_and(|i| !alone(i));
    Some(match (is_tool(k.checked_sub(1)), is_tool(Some(k + 1))) {
        (false, false) => Shape::Solo,
        (false, true) => Shape::First,
        (true, true) => Shape::Middle,
        (true, false) => Shape::Last,
    })
}

/// The gap above row `k`, from the row before it (spec B-B's table).
pub fn gap_before_at(items: &[Item], rows: &[usize], k: usize) -> f32 {
    let Some(prev) = k.checked_sub(1).map(|p| &items[rows[p]]) else {
        return chat::FIRST_TOP;
    };
    let item = &items[rows[k]];
    let text = |i: &Item| matches!(i, Item::Agent { .. });
    let tool = |i: &Item| matches!(i, Item::Tool { .. });
    match (prev, item) {
        (_, Item::You { .. }) => chat::GAP_TURN,
        (Item::You { .. }, i) if agent_side(i) => chat::GAP_TURN,
        (_, Item::Notice(_) | Item::Error(_)) => chat::GAP_NOTICE,
        (p, i) if tool(p) && tool(i) => chat::GAP_STACK,
        (p, i) if (text(p) && tool(i)) || (tool(p) && text(i)) => chat::GAP_TEXT_TOOL,
        _ => chat::GAP_ITEM,
    }
}

/// Whether row `k` carries the avatar: the first of a run of the agent's rows.
pub fn shows_avatar_at(items: &[Item], rows: &[usize], k: usize) -> bool {
    agent_side(&items[rows[k]])
        && !k
            .checked_sub(1)
            .is_some_and(|p| agent_side(&items[rows[p]]))
}

/// Row `k`'s print: which item it is and that item's version (`Conversation::version`: never
/// its text, the perf chore), its shape, whether it is the last row and carries the thinking
/// line — what makes it laid out again (`agent_view_cache`).
pub fn row_print_at(
    items: &[Item],
    version: &dyn Fn(usize) -> u64,
    rows: &[usize],
    k: usize,
    thinking: bool,
    alone: &dyn Fn(&Item) -> bool,
) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rows[k].hash(&mut h);
    version(rows[k]).hash(&mut h);
    group_shape_at(items, rows, k, alone).hash(&mut h);
    let last = k + 1 == rows.len();
    last.hash(&mut h);
    (last && thinking).hash(&mut h);
    h.finish()
}

#[cfg(test)]
/// Whether the "Thinking…" line shows under the last of `rows`: the turn works and nothing
/// else there moves (no text streaming, no tool running, no question waiting).
pub fn shows_thinking_in(working: bool, items: &[Item], rows: &[usize]) -> bool {
    let Some(&last) = rows.last() else {
        return false;
    };
    working
        && !rows
            .iter()
            .any(|&i| matches!(items[i], Item::Tool { running: true, .. }))
        && !matches!(
            items[last],
            Item::Agent { done: false, .. }
                | Item::Permission { answer: None, .. }
                | Item::Question { reply: None, .. }
        )
}

/// Main's rows (the helpers below as before M11ar, for the tests and callers by item index).
fn main_rows(items: &[Item]) -> Vec<usize> {
    rows_of(items, &View::Main, &[])
}

pub fn group_shape(items: &[Item], ix: usize, alone: &dyn Fn(&Item) -> bool) -> Option<Shape> {
    let rows = main_rows(items);
    group_shape_at(items, &rows, rows.iter().position(|&r| r == ix)?, alone)
}

/// The gap above row `ix`, from the row before it (spec B-B's table).
/// The thinking line's opacity at `t` (0..1) of its fade: nothing while short gaps pass
/// (`THINKING_HOLD`), then eased in, and exactly full for its last few percent, so a cached view
/// that keeps a frame from the fade's tail shows what a full redraw does.
pub fn thinking_opacity(t: f32) -> f32 {
    let t = ((t - chat::THINKING_HOLD) / (1. - chat::THINKING_HOLD)).clamp(0., 1.);
    let o = crate::agent_top::ease_out_cubic(t);
    if o >= 0.99 { 1.0 } else { o }
}

#[cfg(test)]
pub fn gap_before(items: &[Item], ix: usize) -> f32 {
    let rows = main_rows(items);
    rows.iter()
        .position(|&r| r == ix)
        .map_or(chat::FIRST_TOP, |k| gap_before_at(items, &rows, k))
}

/// Whether row `ix` carries the avatar: the first of a run of the agent's rows.
#[cfg(test)]
pub fn shows_avatar(items: &[Item], ix: usize) -> bool {
    let rows = main_rows(items);
    rows.iter()
        .position(|&r| r == ix)
        .is_some_and(|k| shows_avatar_at(items, &rows, k))
}

/// How far down the avatar sits, so it centres on the item's first line.
pub fn avatar_top(item: &Item) -> f32 {
    match item {
        Item::Tool { .. } => 6.0,
        Item::Todo(_) => 11.0,
        Item::Permission { answer: None, .. } | Item::Question { reply: None, .. } => 16.0,
        _ => 2.0,
    }
}

/// Whether the "Thinking…" line shows under Main's last row: never since the 2026-11-24 chores
/// (the status strip over the box says it, always in view). The tab reads
/// `ViewCache::thinking_now` (no scan); the rule stays here for its tests.
#[cfg(test)]
pub fn shows_thinking(_working: bool, _items: &[Item]) -> bool {
    false
}

/// Whether a tool row says its summary (not when it only repeats the name, or is empty).
pub fn summary_shown(name: &str, summary: &str) -> bool {
    !summary.is_empty() && summary != name
}

/// Row `ix`'s print in Main.
#[cfg(test)]
pub fn row_print(items: &[Item], ix: usize, thinking: bool) -> u64 {
    let rows = main_rows(items);
    match rows.iter().position(|&r| r == ix) {
        Some(k) => row_print_at(
            items,
            &|ix| crate::agent_tab::fingerprint(&items[ix]),
            &rows,
            k,
            thinking,
            &|_| false,
        ),
        None => 0,
    }
}

/// The most characters the latest-prompt strip keeps of your message (chore after M11ar): it is
/// one line, cut again to its width as it is drawn; this only bounds what is shaped.
pub const STRIP_CHARS: usize = 200;

/// Your message as the latest-prompt strip says it: one line, its whitespace collapsed, cut
/// with "…" past `STRIP_CHARS`. A pasted image's `[Image #N]` stays as text (the icon set has
/// no image glyph). Built once per message, not per frame.
pub fn strip_line(text: &str) -> String {
    let mut line = String::new();
    let mut count = 0;
    for word in text.split_whitespace() {
        for ch in (!line.is_empty())
            .then_some(' ')
            .into_iter()
            .chain(word.chars())
        {
            if count == STRIP_CHARS {
                line.push('\u{2026}');
                return line;
            }
            line.push(ch);
            count += 1;
        }
    }
    line
}

/// Whether the latest-prompt strip shows: your message's row (`row`) is scrolled above the
/// view, judged from the list's scroll top (`top`: the first row in sight and how far into it;
/// `None` before the list is laid out). A message mostly scrolled off counts once what is left
/// of it (its measured `height` less the offset) fits under the strip (`cover`).
pub fn strip_shows(
    row: Option<usize>,
    top: Option<(usize, f32)>,
    height: Option<f32>,
    cover: f32,
) -> bool {
    let (Some(row), Some((ix, offset))) = (row, top) else {
        return false;
    };
    ix > row || (ix == row && height.is_some_and(|h| h - offset <= cover))
}

/// The jumped-to message's highlight: how long it lasts, and how much of that it holds full.
pub const FLASH_MS: u64 = 600;
pub const FLASH_HOLD: f32 = 0.3;

/// The highlight's strength at `t` (0..1 of `FLASH_MS`): full while held, then easing to none.
pub fn flash_strength(t: f32) -> f32 {
    if t <= FLASH_HOLD {
        return 1.0;
    }
    1.0 - crate::agent_top::ease_out_cubic((t - FLASH_HOLD) / (1.0 - FLASH_HOLD))
}

/// The jump's glide: how long it takes, and at most how many screens of it are seen (from
/// further down it starts that far from your message: the rest would only blur by).
pub const GLIDE_MS: u64 = 220;
pub const GLIDE_SCREENS: f32 = 1.5;

/// Where the glide to `to` starts, from `from` (scroll offsets in points), in a view `screen`
/// tall: at most `GLIDE_SCREENS` away, below it (a glide up) or above it (down).
pub fn glide_from(from: f32, to: f32, screen: f32) -> f32 {
    if from <= to {
        from.max(to - screen * GLIDE_SCREENS)
    } else {
        from.min(to + screen * GLIDE_SCREENS)
    }
}

/// The glide's offset at `t` (0..1 of `GLIDE_MS`), eased out.
pub fn glide_at(from: f32, to: f32, t: f32) -> f32 {
    from + (to - from) * crate::agent_top::ease_out_cubic(t)
}

#[cfg(test)]
#[path = "agent_chat_tests.rs"]
mod tests;
