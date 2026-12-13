//! The chat's status line (the 2026-11-24 chores: the status moved out of the folder tab, which
//! it ran past): under the last row while a turn is live, `Cultivating… · <running action> ·
//! 0:31`, led by the plan's task when there is one; `Waiting for you · <question>` while the
//! agent asks; `Done · 0:42` (after the strip's ✓) once the turn ends. On its right, pinned, the
//! ledger's chips (chore 22): `⧉ 4 changed` and `✓ checks`. Pure: the view hands it the facts.

use std::time::{Duration, Instant};

use crate::agent_ledger::{Ledger, Running, SEP};
use fuxx_agent::agent_lanes::clock;
use fuxx_term::status::Status;

/// What the line is made from.
#[derive(Clone, Debug)]
pub struct LineState<'a> {
    /// The status word as the tab's pill would say it ("Cultivating…").
    pub word: &'a str,
    pub status: Status,
    /// The open question, while Waiting.
    pub question: Option<&'a str>,
    /// The plan's task being built, and how many there are (`Task 5/6`).
    pub task: Option<(usize, usize)>,
    /// The call running now.
    pub running: Option<&'a Running>,
    /// How long the last turn worked (Done).
    pub took: Option<Duration>,
    pub now: Instant,
}

/// A text's first line (the line is one row).
fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or("").trim_end().to_string()
}

/// The line in three: what leads it (the task, the status word), the action (the running
/// call's title, or the question) that gives way with "…" when room runs short, and what
/// trails it (its time, "+N more").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineParts {
    pub lead: String,
    pub action: Option<String>,
    pub tail: Option<String>,
}

impl LineParts {
    /// The parts as one line (the tests' and the scenes' view of it).
    #[cfg(any(test, feature = "ui-shots"))]
    pub fn joined(&self) -> String {
        std::iter::once(self.lead.clone())
            .chain(self.action.clone())
            .chain(self.tail.clone())
            .collect::<Vec<_>>()
            .join(SEP)
    }
}

/// The line's parts (`LineParts`).
pub fn line_parts(s: &LineState) -> LineParts {
    let joined = |words: Vec<String>| (!words.is_empty()).then(|| words.join(SEP));
    match s.status {
        Status::Waiting => LineParts {
            lead: "Waiting for you".into(),
            action: s.question.map(first_line),
            tail: None,
        },
        // The strip's mark is the ✓.
        Status::Done => LineParts {
            lead: joined(
                std::iter::once("Done".to_string())
                    .chain(s.took.map(clock))
                    .collect(),
            )
            .unwrap_or_default(),
            action: None,
            tail: None,
        },
        Status::Working | Status::Idle => {
            let mut lead: Vec<String> = Vec::new();
            lead.extend(s.task.map(|(at, of)| format!("Task {at}/{of}")));
            lead.push(s.word.to_string());
            let mut tail: Vec<String> = Vec::new();
            if let Some(r) = s.running {
                tail.extend(r.started.map(|t| clock(s.now.saturating_duration_since(t))));
                if r.more > 0 {
                    tail.push(format!("+{} more", r.more));
                }
            }
            LineParts {
                lead: lead.join(SEP),
                action: s.running.map(|r| first_line(&r.title)),
                tail: joined(tail),
            }
        }
    }
}

/// The line's words as one string (its counts are the chips on its right: `chips`).
#[cfg(test)]
pub fn status_line(s: &LineState) -> String {
    line_parts(s).joined()
}

/// A chip on the status row's right (chore 22): what it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipKind {
    /// `⧉ 4 changed`: opens the changed files.
    Changed,
    /// `✓ checks`: opens the check results.
    Checks,
}

/// How a chip stands: its glyph and ink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipState {
    /// The changed files' (dim, no state).
    Quiet,
    /// A check runs now: the arc.
    Running,
    /// Every check's latest run passed: ✓.
    Passed,
    /// Checks ran, not all known to pass: a ring.
    Ran,
    /// One fails for real: red, ✕.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub kind: ChipKind,
    pub state: ChipState,
    pub text: String,
}

/// The status row's chips (chore 22): `N changed` once a file in the project (`roots`, the
/// tab's folder) changed (chore 36: those outside it aren't counted); the checks once one ran
/// or runs — running (the arc) while one runs, failing (red, what fails), passing, or ran.
pub fn chips(ledger: &Ledger, roots: &[std::path::PathBuf]) -> Vec<Chip> {
    use fuxx_agent::agent_activity::CheckWhat;
    let mut out = Vec::new();
    let changed = ledger.changed_in(roots);
    if changed > 0 {
        out.push(Chip {
            kind: ChipKind::Changed,
            state: ChipState::Quiet,
            text: format!("{changed} changed"),
        });
    }
    let checks = |state, text: &str| Chip {
        kind: ChipKind::Checks,
        state,
        text: text.to_string(),
    };
    let chip = match ledger.failing {
        _ if ledger.checking => Some(checks(ChipState::Running, "checks")),
        Some(CheckWhat::Tests) => Some(checks(ChipState::Failed, "tests")),
        Some(CheckWhat::Build) => Some(checks(ChipState::Failed, "build")),
        Some(CheckWhat::Lint) => Some(checks(ChipState::Failed, "lint")),
        None if ledger.scopes.is_empty() => None,
        None if ledger
            .scopes
            .iter()
            .all(crate::agent_ledger::Scope::passing) =>
        {
            Some(checks(ChipState::Passed, "checks"))
        }
        None => Some(checks(ChipState::Ran, "checks")),
    };
    out.extend(chip);
    out
}

#[cfg(test)]
#[path = "agent_status_line_tests.rs"]
mod tests;
