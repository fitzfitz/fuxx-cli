//! The subagents corner tab (chore 19, note 93): `🤖 4/6` beside the shells and plan tabs, and
//! its popover's list. Pure: the view (`agent_subagents_view`) hands it the lanes.

use fuxx_agent::agent_conversation::{Lane, LaneStatus};

/// The tab's ink: peach while one runs, green once all finished, red while one needs you.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabTone {
    Running,
    Done,
    NeedsYou,
}

/// Whether the chat shows the running mark (chore 31: then it is the only one that spins):
/// Main's status line (`status_line_shown`, chore 17), or a subagent's own view while it is live
/// (`lane_live`: its header and rows say it).
pub fn chat_mark_shown(status_line: bool, lane_live: Option<bool>) -> bool {
    status_line || lane_live == Some(true)
}

/// Whether the folder tab's status mark hides (chores 17 and 31): while the chat shows the
/// running mark, except a wait on you (`waiting`) in a subagent's view, where nothing else says
/// it (Main's status line, which would, isn't there).
pub fn folder_mark_hidden(status_line: bool, lane_live: Option<bool>, waiting: bool) -> bool {
    status_line || (lane_live == Some(true) && !waiting)
}

/// Whether the tab spins beside its count: a subagent runs and the chat shows no running mark.
pub fn tab_spins(lanes: &[Lane], chat_mark: bool) -> bool {
    !chat_mark && lanes.iter().any(|l| l.status == LaneStatus::Working)
}

/// Finished (in any way) and all.
pub fn counts(lanes: &[Lane]) -> (usize, usize) {
    let done = lanes.iter().filter(|l| !l.status.live()).count();
    (done, lanes.len())
}

/// The tab's words: `4/6`; none once all finished (chore 34: the tab is its green icon).
pub fn tab_words(lanes: &[Lane]) -> String {
    match counts(lanes) {
        (done, all) if done == all => String::new(),
        (done, all) => format!("{done}/{all}"),
    }
}

/// The tab's tone: one waiting on you wins, then one running.
pub fn tab_tone(lanes: &[Lane]) -> TabTone {
    if lanes.iter().any(|l| l.status == LaneStatus::Waiting) {
        TabTone::NeedsYou
    } else if lanes.iter().any(|l| l.status.live()) {
        TabTone::Running
    } else {
        TabTone::Done
    }
}

/// The popover's header: "2 of 6 done · 3 running · 1 needs you" (no zero parts after the first).
pub fn header(lanes: &[Lane]) -> String {
    let (done, all) = counts(lanes);
    let count = |s: LaneStatus| lanes.iter().filter(|l| l.status == s).count();
    let (running, waiting) = (count(LaneStatus::Working), count(LaneStatus::Waiting));
    [
        Some(format!("{done} of {all} done")),
        (running > 0).then(|| format!("{running} running")),
        (waiting > 0).then(|| format!("{waiting} needs you")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// The popover's rows, as indexes into `lanes` (start order): the ones that need you, then the
/// running ones, then the finished ones; newest first in each.
pub fn order(lanes: &[Lane]) -> Vec<usize> {
    let rank = |s: &LaneStatus| match s {
        LaneStatus::Waiting => 0,
        LaneStatus::Working => 1,
        _ => 2,
    };
    let mut out: Vec<usize> = (0..lanes.len()).rev().collect();
    // A stable sort keeps newest first inside each group.
    out.sort_by_key(|&i| rank(&lanes[i].status));
    out
}

/// A row's right-side words for the popover: the chat row's (`agent_lanes::lane_row_words`),
/// with one waiting on you saying "Needs you".
pub fn row_words(words: &str, status: &LaneStatus) -> String {
    match status {
        LaneStatus::Waiting => words.replacen("Needs input", "Needs you", 1),
        _ => words.to_string(),
    }
}

#[cfg(test)]
#[path = "agent_subagents_tests.rs"]
mod tests;
