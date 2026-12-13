//! Subagent lanes for the agent tab's UI (M11ar): which view is shown, and stepping between
//! views. Pure and GPUI-free; the lanes themselves are the conversation's.

use crate::agent_conversation::{Lane, LaneStatus};
use alacritty_terminal::vte::ansi::Rgb;

/// What the agent tab's chat shows: the main agent's conversation, or one subagent's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Main,
    Lane(String),
}

/// The view `dir` steps from `view` (⌥⌘[ / ⌥⌘]: Main first, then the lanes newest first:
/// `shown_order`; no wrap). A lane no longer there goes back to Main.
pub fn step(view: &View, lanes: &[Lane], dir: i32) -> View {
    let order = shown_order(lanes);
    let at = match view {
        View::Main => 0,
        View::Lane(id) => match order.iter().position(|&i| &lanes[i].id == id) {
            Some(p) => p + 1,
            None => return View::Main,
        },
    };
    let to = (at as i64 + dir as i64).clamp(0, order.len() as i64) as usize;
    match to {
        0 => View::Main,
        p => View::Lane(lanes[order[p - 1]].id.clone()),
    }
}

/// How long a lane has run: to its end, else to `now`; none without a start (a resumed lane).
pub fn elapsed(
    started: Option<std::time::Instant>,
    ended: Option<std::time::Instant>,
    now: std::time::Instant,
) -> Option<std::time::Duration> {
    let start = started?;
    Some(ended.unwrap_or(now).saturating_duration_since(start))
}

/// Each lane no longer going gets its end time (once), so its clock stops — also one stopped by
/// its process ending, which sends no `SubagentEnded`.
pub fn stamp_ends(
    times: &mut std::collections::HashMap<String, (std::time::Instant, Option<std::time::Instant>)>,
    lanes: &[Lane],
    now: std::time::Instant,
) {
    for lane in lanes.iter().filter(|l| !l.status.live()) {
        if let Some((_, end)) = times.get_mut(&lane.id) {
            end.get_or_insert(now);
        }
    }
}

/// What the tab shows (its mark, the sidebar, the status pill): Main's status — but Working
/// while a subagent still runs after Main finished (your words, 2026-11-22: "it says done …
/// but in reality there are subagents running under the hood").
pub fn shown_status(main: fuxx_term::status::Status, lanes: &[Lane]) -> fuxx_term::status::Status {
    use fuxx_term::status::Status;
    match main {
        Status::Done | Status::Idle if lanes.iter().any(|l| l.status.live()) => Status::Working,
        other => other,
    }
}

/// The status pill's word while only subagents run (your words, 2026-11-22: "if subagents are
/// working, change cultivating to divining … if main is working while subagents working as
/// well, cultivating wins"; renamed 2026-11-24: "'Divining' label status indicator, change it to
/// 'Orchestrating'"): "Orchestrating…"; none when none does.
pub fn running_word(lanes: &[Lane]) -> Option<String> {
    lanes
        .iter()
        .any(|l| l.status.live())
        .then(|| "Orchestrating…".to_string())
}

/// The lanes' order for ⌥⌘[ / ⌥⌘], after Main: newest first (your words, 2026-11-22: "make
/// sure it sorts by newest"). Indexes into `lanes` (start order).
pub fn shown_order(lanes: &[Lane]) -> Vec<usize> {
    (0..lanes.len()).rev().collect()
}

/// How often a lane's followed file is read: often while it works, rarely once it ended (a
/// woken subagent still shows up), so a long session's finished lanes cost next to nothing.
/// The main conversation's own record (`main`: agy's questions are only there) is read as
/// often as a working lane's.
pub fn follow_every(lane: Option<&Lane>, main: bool) -> std::time::Duration {
    match lane {
        _ if main => std::time::Duration::from_millis(500),
        Some(l) if l.status.live() => std::time::Duration::from_millis(500),
        _ => std::time::Duration::from_secs(5),
    }
}

/// What the box shows in a lane's view (the lanes chore, 2026-11-24).
#[derive(Clone, Debug, PartialEq)]
pub enum LaneBox {
    /// The box talks to Main (a running lane of an agent whose Main can't pass a message on:
    /// agy).
    ToMain,
    /// Main passes your message on to the lane's subagent; with `images` (which can't be
    /// passed on) its send is off.
    Relay { images: bool },
    /// The closing bar, in place of the box's contents: the lane can't be messaged.
    Bar(Bar),
}

/// Why a lane's box is the closing bar.
#[derive(Clone, Debug, PartialEq)]
pub enum Bar {
    /// It runs inside Main's step: Main can't pass a note on until it ends.
    Foreground,
    /// It ended so (Done, Failed, Stopped, Ended).
    Finished(LaneStatus),
    /// Main's process isn't ready to take a message.
    NotReady,
}

/// The box for `lane`'s view: `relays` (the provider passes messages on), Main's process
/// `ready`, and images waiting in the box. One pure rule, so you can never message a finished
/// subagent.
pub fn lane_box(lane: &Lane, relays: bool, ready: bool, images: bool) -> LaneBox {
    // First, for every provider (agy too): a finished lane can't be messaged.
    if !lane.status.live() {
        return LaneBox::Bar(Bar::Finished(lane.status.clone()));
    }
    if !relays {
        return LaneBox::ToMain;
    }
    if !lane.controls.message {
        return LaneBox::Bar(Bar::Foreground);
    }
    if !ready {
        return LaneBox::Bar(Bar::NotReady);
    }
    LaneBox::Relay { images }
}

/// A lane header's kind and model, "Plan · Haiku"; the kind goes when it is the label (any
/// case), so a lane named for its kind doesn't read "Explore Explore".
pub fn header_kind(lane: &Lane) -> String {
    let kind = Some(lane.kind.clone()).filter(|k| !k.eq_ignore_ascii_case(&lane.label));
    [kind, lane.model.clone()]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// The closing bar's row 1 words for lane `name` (`time`: its run's clock): the strong words,
/// the quiet rest, and a tooltip on them (a failure's full reason; why a foreground lane can't
/// be reached).
pub fn bar_words(
    why: &Bar,
    name: &str,
    time: Option<&str>,
) -> (String, Option<String>, Option<String>) {
    match why {
        Bar::Finished(LaneStatus::Done) => (
            format!("{name} finished"),
            time.map(|t| format!(" in {t}")),
            None,
        ),
        Bar::Finished(LaneStatus::Failed(reason)) => {
            let reason = reason.trim();
            (
                format!("{name} failed"),
                (!reason.is_empty()).then(|| format!(" \u{b7} {reason}")),
                (!reason.is_empty()).then(|| reason.to_string()),
            )
        }
        Bar::Finished(LaneStatus::Stopped) => (
            format!("{name} was stopped"),
            time.map(|t| format!(" after {t}")),
            None,
        ),
        Bar::Finished(_) => (
            format!("{name} ended"),
            Some(" without a report".to_string()),
            None,
        ),
        Bar::Foreground => (
            format!("{name} is working"),
            Some(" \u{b7} Main is waiting on it, so messages can't reach it yet".to_string()),
            Some(format!(
                "Main waits for {name} to finish, so it can't pass a message on until then. \
                 Ask Main now and it reads it when {name} is done."
            )),
        ),
        Bar::NotReady => (
            format!("{name} is working"),
            Some(" \u{b7} you can message it once Main has started".to_string()),
            None,
        ),
    }
}

/// A lane's tooltip (the lanes chore; its chat row's first line): its state and time, its task's first line, whether
/// you can message it (an agent whose Main `relays`), and "resumed" once it ran again.
pub fn pill_tip(lane: &Lane, time: Option<std::time::Duration>, relays: bool) -> String {
    let t = time.map(clock);
    let state = match (&lane.status, t) {
        (LaneStatus::Working | LaneStatus::Waiting, Some(t)) => format!("Running {t}"),
        (LaneStatus::Working | LaneStatus::Waiting, None) => "Running".into(),
        (LaneStatus::Done, Some(t)) => format!("Done in {t}"),
        (LaneStatus::Done, None) => "Done".into(),
        (LaneStatus::Failed(_), _) => "Failed".into(),
        (LaneStatus::Stopped, Some(t)) => format!("Stopped after {t}"),
        (LaneStatus::Stopped, None) => "Stopped".into(),
        (LaneStatus::Ended, _) => "Ended without a report".into(),
    };
    let task = lane.task.lines().next().map(str::trim).unwrap_or("");
    let message = (relays && lane.status.live()).then_some(if lane.controls.message {
        "you can message it"
    } else {
        "Main is waiting on it"
    });
    [
        Some(state.as_str()),
        Some(task),
        message,
        (lane.runs > 1).then_some("resumed"),
    ]
    .into_iter()
    .flatten()
    .filter(|w| !w.is_empty())
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// Whether a lane's header offers Stop: it is still going and its agent can stop it alone.
pub fn shows_stop(lane: &Lane) -> bool {
    lane.controls.stop && lane.status.live()
}

/// The ink a subagent row's right-side words take (the subagent row chore, 2026-11-24).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// `panel_dim`.
    Dim,
    /// Waiting on you: `ask_head`.
    Ask,
    /// `failed_panel`.
    Failed,
}

/// A subagent row's right-side words, led by a verb, and their ink: "Running Read · 12s"
/// (under `narrow`, a known tool drops "Running "), "Needs input · 1m 2s", "14 steps · 2m 10s",
/// "Failed · 48s", "Stopped · 48s", "Ended · 12 steps".
pub fn lane_row_words(
    status: &LaneStatus,
    last_tool: Option<&str>,
    steps: usize,
    time: Option<std::time::Duration>,
    narrow: bool,
) -> (String, Tone) {
    let tool = last_tool.map(str::trim).filter(|t| !t.is_empty());
    let (what, tone) = match status {
        LaneStatus::Working => (
            match (tool, narrow) {
                (Some(t), true) => t.to_string(),
                (Some(t), false) => format!("Running {t}"),
                (None, _) => "Running".into(),
            },
            Tone::Dim,
        ),
        LaneStatus::Waiting => ("Needs input".into(), Tone::Ask),
        LaneStatus::Done => (steps_label(steps), Tone::Dim),
        LaneStatus::Failed(_) => ("Failed".into(), Tone::Failed),
        LaneStatus::Stopped => ("Stopped".into(), Tone::Dim),
        LaneStatus::Ended => {
            return (format!("Ended \u{b7} {}", steps_label(steps)), Tone::Dim);
        }
    };
    let words = match time {
        Some(t) => format!("{what} \u{b7} {}", clock(t)),
        None => what,
    };
    (words, tone)
}

/// A subagent row's tooltip, two lines: the pill's (`pill_tip`), then what it is and what a
/// click does — "Explore subagent · click to open its lane"; a `kind` the provider calls
/// generic (or none) just "Subagent".
pub fn lane_row_tip(
    lane: &Lane,
    time: Option<std::time::Duration>,
    relays: bool,
    kind: Option<&str>,
) -> String {
    let what = match kind.map(str::trim).filter(|k| !k.is_empty()) {
        Some(k) => format!("{k} subagent"),
        None => "Subagent".into(),
    };
    format!(
        "{}\n{what} \u{b7} click to open its lane",
        pill_tip(lane, time, relays)
    )
}

/// The fewest degrees a lane's ink stands apart from the accent and the status colours.
pub const LANE_HUE_MIN: f32 = 25.0;

/// Of `candidates`, the one whose hue is farthest from every one of `avoid` (greys have no
/// hue: a grey candidate can't win, a grey to avoid doesn't count); none when the best is under
/// `LANE_HUE_MIN` away.
pub fn lane_hue(candidates: &[Rgb], avoid: &[Rgb]) -> Option<Rgb> {
    use crate::ui_tokens::hue_of;
    let apart = |h: f32| {
        avoid
            .iter()
            .filter_map(|&a| hue_of(a))
            .map(|a| {
                let d = (h - a).abs() % 360.0;
                d.min(360.0 - d)
            })
            .fold(180.0_f32, f32::min)
    };
    candidates
        .iter()
        .filter_map(|&c| hue_of(c).map(|h| (c, apart(h))))
        .filter(|&(_, d)| d >= LANE_HUE_MIN)
        .fold(None, |best: Option<(Rgb, f32)>, (c, d)| match best {
            Some((_, bd)) if bd >= d => best,
            _ => Some((c, d)),
        })
        .map(|(c, _)| c)
}

/// "1 step", "14 steps".
pub fn steps_label(n: usize) -> String {
    match n {
        0 => "No steps".into(),
        1 => "1 step".into(),
        n => format!("{n} steps"),
    }
}

/// `3m 51s`: the turn header's words (`ran_label`), so every time in the chat reads one way.
pub fn clock(d: std::time::Duration) -> String {
    fuxx_term::command_name::ran_label(d)
}

#[cfg(test)]
#[path = "agent_lanes_tests.rs"]
mod tests;
