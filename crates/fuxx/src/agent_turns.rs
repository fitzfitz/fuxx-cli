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

/// The turns of a view that fold (`kinds`, row by row): each one after your message that hides at
/// least one tool row. What it keeps shown starts at its last message from the agent, or earlier
/// at a card waiting on you; a turn with no message from the agent yet hides nothing.
pub fn turns(kinds: &[Kind]) -> Vec<Turn> {
    let mut out = Vec::new();
    let yous: Vec<usize> = (0..kinds.len())
        .filter(|&k| matches!(kinds[k], Kind::You | Kind::Plan))
        .collect();
    for (i, &you) in yous.iter().enumerate() {
        let end = yous.get(i + 1).copied().unwrap_or(kinds.len());
        let head = you + 1;
        let body = &kinds[head..end];
        let Some(last_agent) = body.iter().rposition(|&k| k == Kind::Agent) else {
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
mod tests {
    use super::Kind::{Agent, Ask, Other, Tool, You};
    use super::*;

    #[test]
    fn a_done_turn_keeps_its_last_message() {
        let kinds = [You, Agent, Tool, Tool, Agent, Tool, Agent];
        assert_eq!(
            turns(&kinds),
            [Turn {
                head: 1,
                tail: 6,
                end: 7,
                steps: 2
            }]
        );
    }

    #[test]
    fn a_working_turn_keeps_its_current_step() {
        // The latest message and the calls after it stay; the steps before fold.
        let kinds = [You, Agent, Tool, Agent, Tool, Tool];
        let t = &turns(&kinds)[0];
        assert_eq!((t.head, t.tail, t.end, t.steps), (1, 3, 6, 2));
        assert_eq!(t.folds(), 1..3);
    }

    #[test]
    fn nothing_to_hide_is_no_fold() {
        assert!(turns(&[You, Agent]).is_empty(), "a plain answer");
        assert!(turns(&[You, Agent, Tool]).is_empty(), "the first step only");
        assert!(turns(&[You, Tool, Tool]).is_empty(), "no message yet");
        assert!(turns(&[You]).is_empty());
    }

    #[test]
    fn a_waiting_card_is_never_folded() {
        let kinds = [You, Agent, Tool, Ask, Agent, Tool, Agent];
        let t = &turns(&kinds)[0];
        assert_eq!(t.tail, 3, "the card and everything after it stay shown");
        // Waiting right after the first step: nothing before it to fold but that step.
        assert!(turns(&[You, Ask, Agent, Tool, Agent]).is_empty());
    }

    #[test]
    fn an_answered_plan_stays_and_the_work_after_it_folds_on_its_own() {
        use super::Kind::Plan;
        let kinds = [
            You, Agent, Tool, Agent, Plan, Agent, Tool, Agent, Tool, Agent,
        ];
        let got: Vec<(usize, usize, usize)> = turns(&kinds)
            .iter()
            .map(|t| (t.head, t.tail, t.end))
            .collect();
        assert_eq!(
            got,
            [(1, 3, 4), (5, 9, 10)],
            "the plan's row (4) in neither"
        );
    }

    #[test]
    fn each_turn_folds_on_its_own() {
        let kinds = [
            Other, Agent, Tool, // before your first message: no turn
            You, Agent, Tool, Agent, // turn 1
            You, Agent, // a plain answer
            You, Agent, Tool, Other, Tool, Agent, // turn 3: two steps
        ];
        let got: Vec<(usize, usize, usize, usize)> = turns(&kinds)
            .iter()
            .map(|t| (t.head, t.tail, t.end, t.steps))
            .collect();
        assert_eq!(got, [(4, 6, 7, 1), (10, 14, 15, 2)]);
        let all = turns(&kinds);
        assert_eq!(turn_at(&all, 5).map(|t| t.head), Some(4));
        assert_eq!(turn_at(&all, 6), None, "the kept message");
        assert_eq!(turn_at(&all, 3), None, "your message");
        assert_eq!(turn_at(&all, 8), None, "a turn that doesn't fold");
    }

    #[test]
    fn turn_ends_pairs_each_message_with_its_last_row() {
        use super::Kind::Plan;
        assert_eq!(
            turn_ends(&[You, Agent, Tool, Agent, You, Agent, Other]),
            [(0, 3), (4, 6)]
        );
        assert!(turn_ends(&[You]).is_empty(), "nothing after it yet");
        assert_eq!(
            turn_ends(&[You, Tool, Plan, Tool, Agent]),
            [(0, 4)],
            "an answered plan doesn't end the turn"
        );
        assert_eq!(turn_ends(&[Other, You, Agent]), [(1, 2)]);
    }

    #[test]
    fn the_line_says_how_long_and_how_many_steps() {
        let m = |s| Some(Duration::from_secs(s));
        assert_eq!(words(9, m(341), false), "Worked for 5m 41s · 9 steps");
        assert_eq!(words(4, m(125), true), "Working for 2m 5s · 4 steps");
        assert_eq!(words(1, None, false), "Worked · 1 step");
    }
}
