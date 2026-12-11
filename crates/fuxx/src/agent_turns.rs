//! The turn fold (chore 52, your pick A, 2026-12-01): a turn — your message and the rows after
//! it up to your next — folds to one line, "Worked for 5m 41s · 9 steps", with only its end
//! shown under it: the agent's last message (or, while it works, its current step). Opened, the
//! line heads the whole turn. A card waiting on you never folds. Pure and GPUI-free: built from
//! what each row of the shown view is.

use std::ops::Range;
use std::time::Duration;

/// What a row of the shown view is, for the turn fold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Your message: a turn starts after it.
    You,
    /// The agent's words in the main conversation.
    Agent,
    /// The agent's words that ended one of its turns (`Item::Agent::ends_turn`; your report,
    /// 2026-12-11): when the agent goes on by itself after them (a background task's report
    /// coming in), not after your message, what follows folds as a turn of its own.
    Answer,
    /// A tool call's row (or a subagent's), drawn alone or inside a step's card.
    Tool,
    /// A question or permission still waiting on you.
    Ask,
    /// A plan you answered: its line stays shown (Show plan), and the work after it folds as a
    /// turn of its own, as after your message.
    Plan,
    /// Anything else (a notice, an error, the todo list, an answered card).
    Other,
}

/// A turn that folds: rows in the shown view's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    /// The row carrying the fold line: the first after your message.
    pub head: usize,
    /// The first row still shown while folded (the last message on, or a waiting card).
    pub tail: usize,
    /// One past the turn's last row.
    pub end: usize,
    /// Its steps: the runs of tool rows in it.
    pub steps: usize,
}

impl Turn {
    /// The rows a folded turn hides (its head draws the line instead of itself).
    pub fn folds(&self) -> Range<usize> {
        self.head..self.tail
    }
}

/// The turns of a view that fold (`kinds`, row by row): each one after your message (or after an
/// answer the agent went on from by itself) that hides at least one tool row. What it keeps shown
/// starts at its last message from the agent, or earlier at a card waiting on you; a turn with no
/// message from the agent yet hides nothing.
pub fn turns(kinds: &[Kind]) -> Vec<Turn> {
    let starts_turn = |k: usize| matches!(kinds.get(k), Some(Kind::You | Kind::Plan));
    // Each turn's start: where the turn before it ends, and its own first row. Your message (or
    // an answered plan) is in neither; an answer ends the turn before.
    let starts: Vec<(usize, usize)> = (0..kinds.len())
        .filter_map(|k| match kinds[k] {
            Kind::You | Kind::Plan => Some((k, k + 1)),
            Kind::Answer if k + 1 < kinds.len() && !starts_turn(k + 1) => Some((k + 1, k + 1)),
            _ => None,
        })
        .collect();
    let mut out = Vec::new();
    for (i, &(_, head)) in starts.iter().enumerate() {
        let end = starts.get(i + 1).map_or(kinds.len(), |s| s.0);
        let body = &kinds[head..end];
        let said = |k: &Kind| matches!(k, Kind::Agent | Kind::Answer);
        let Some(last_agent) = body.iter().rposition(said) else {
            continue;
        };
        let ask = body.iter().position(|&k| k == Kind::Ask);
        let tail = head + ask.map_or(last_agent, |a| a.min(last_agent));
        if !kinds[head..tail].contains(&Kind::Tool) {
            continue;
        }
        let steps = body
            .iter()
            .enumerate()
            .filter(|&(j, &k)| k == Kind::Tool && (j == 0 || body[j - 1] != Kind::Tool))
            .count();
        out.push(Turn {
            head,
            tail,
            end,
            steps,
        });
    }
    out
}

/// Each of your messages with its turn's last row (the Done card's place): the row before your
/// next message, or the view's last; an answered plan doesn't end a turn. None while nothing
/// came after your message.
pub fn turn_ends(kinds: &[Kind]) -> Vec<(usize, usize)> {
    let yous: Vec<usize> = (0..kinds.len())
        .filter(|&k| kinds[k] == Kind::You)
        .collect();
    yous.iter()
        .enumerate()
        .filter_map(|(i, &you)| {
            let last = yous.get(i + 1).copied().unwrap_or(kinds.len()) - 1;
            (last > you).then_some((you, last))
        })
        .collect()
}

/// The turn row `k` belongs to (its fold line or a row it hides), if any.
pub fn turn_at(turns: &[Turn], k: usize) -> Option<&Turn> {
    turns.iter().find(|t| t.folds().contains(&k))
}

/// The fold line's words: "Working for 2m 5s · 4 steps" while the turn goes on, "Worked for
/// 5m 41s · 9 steps" once it is over; with no time (a turn from before this run), "Worked ·
/// 9 steps".
pub fn words(steps: usize, took: Option<Duration>, live: bool) -> String {
    let sep = crate::agent_ledger::SEP;
    let verb = if live { "Working" } else { "Worked" };
    let lead = match took {
        Some(d) => format!("{verb} for {}", crate::command_name::ran_label(d)),
        None => verb.to_string(),
    };
    format!("{lead}{sep}{}", crate::agent_lanes::steps_label(steps))
}

#[cfg(test)]
#[path = "agent_turns_tests.rs"]
mod tests;
