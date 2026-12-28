//! Agent-state heuristics: is a session working, waiting for you, or done?
//!
//! Signals: output timing, terminal notifications (OSC 9 / 99 / 777 and BEL), the screen's
//! last lines, and the shell's marks round a command run at its prompt (OSC 133, M11q): the end
//! mark settles the status at once, where silence is only a guess. The guess still runs while a
//! command does, so an agent started from the prompt keeps its Working / Waiting / Done.
//! Pure — the caller passes the time in — so every rule is unit-tested. The constants are a
//! first guess; tune them against real agents during the M2 manual check.

use std::time::{Duration, Instant};

pub use fuxx_wire::status::Status;

/// Output this soon after a keystroke is the echo of typing, not work.
pub const ECHO_WINDOW: Duration = Duration::from_millis(150);
/// A working session that has been silent this long has settled.
pub const IDLE_AFTER: Duration = Duration::from_secs(3);
/// Plain output this soon after a resize is the program redrawing for its new size (it got
/// SIGWINCH), not work. Every resize renews it, so a drag keeps it open.
pub const RESIZE_WINDOW: Duration = Duration::from_millis(500);
/// How many non-blank screen lines (from the bottom) to search for a question.
pub const TAIL_LINES: usize = 8;
/// Lowercased substrings meaning "the program is asking you something".
pub const WAITING_PATTERNS: &[&str] = &[
    "(y/n)",
    "[y/n]",
    "(yes/no)",
    "[yes/no]",
    "do you want to",
    "would you like to",
    "press enter to continue",
    "waiting for input",
    "waiting for your input",
];

pub fn looks_like_waiting(screen_tail: &str) -> bool {
    waiting_match(screen_tail).is_some()
}

/// The last line of `screen_tail` holding a waiting pattern (the newest question on screen).
fn waiting_match(screen_tail: &str) -> Option<&str> {
    screen_tail.lines().rev().find(|line| asks(line))
}

/// Whether `line` holds a waiting pattern.
fn asks(line: &str) -> bool {
    let line = line.to_lowercase();
    WAITING_PATTERNS.iter().any(|p| line.contains(p))
}

/// The longest question line kept; the renderer ellipsises it to fit.
const QUESTION_MAX_CHARS: usize = 120;

/// Words that mark a prompt for a secret; its line is never shown in the sidebar.
const SECRET_WORDS: &[&str] = &["password", "passphrase", "token"];

/// The screen line that made a session look Waiting, for the sidebar's question: without the
/// box it may be drawn in (agents like Claude Code frame their prompts with box-drawing
/// characters), tabs as spaces, trimmed, without control characters, at most 120 chars. A line
/// that is only the pattern ("(y/n)") gets the line above it in front, which holds the question.
/// A prompt for a secret gives none.
pub fn waiting_line(tail: &str) -> Option<String> {
    let lines: Vec<&str> = tail.lines().collect();
    let at = lines.iter().rposition(|line| asks(line))?;
    let mut line = clean_line(lines[at]);
    let lower = line.to_lowercase();
    let bare = WAITING_PATTERNS
        .iter()
        .any(|p| lower.trim_end_matches([':', '?', ' ']) == *p);
    if bare {
        let above = lines[..at]
            .iter()
            .rev()
            .map(|l| clean_line(l))
            .find(|l| !l.is_empty());
        if let Some(above) = above {
            line = format!("{above} {line}");
        }
    }
    let lower = line.to_lowercase();
    if SECRET_WORDS.iter().any(|w| lower.contains(w)) {
        return None;
    }
    Some(line.chars().take(QUESTION_MAX_CHARS).collect())
}

/// A screen line as the question shows it: tabs as spaces, no control characters, and no box
/// border or spaces at either end.
fn clean_line(line: &str) -> String {
    let line = fuxx_base::text::plain_text(&line.replace('\t', " "));
    line.trim_matches(|c: char| c.is_whitespace() || ('\u{2500}'..='\u{257f}').contains(&c))
        .to_string()
}

/// How long ago, for a sidebar row: "12s", "4m", "2h", "3d" (rounded down).
pub fn age_label(d: Duration) -> String {
    let secs = d.as_secs();
    match secs {
        0..60 => format!("{secs}s"),
        60..3600 => format!("{}m", secs / 60),
        3600..86400 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86400),
    }
}

/// Whether the end mark of a command that ran for `ran` settles a session in `status` on Done:
/// one that worked or waited does; an idle one (the command printed nothing, or only at once)
/// when the command ran as long as silence takes to settle (`IDLE_AFTER`); a Done one stays (no
/// second Done). The window's and the service's trackers and the Workspace all ask this.
pub fn settles_on_end(status: Status, ran: Duration) -> bool {
    match status {
        Status::Working | Status::Waiting => true,
        Status::Idle => ran >= IDLE_AFTER,
        Status::Done => false,
    }
}

pub struct StatusTracker {
    status: Status,
    last_input: Option<Instant>,
    last_output: Option<Instant>,
    /// A notification (or a BEL while working) arrived since the last keystroke: settle on the
    /// next tick.
    attention: bool,
    /// Until when plain output is a redraw for a resize and changes nothing.
    resize_until: Option<Instant>,
    /// New output (or a BEL) arrived since the screen was last read.
    dirty: bool,
    /// A keystroke came since the last command's start mark: the next start mark counts as one.
    typed: bool,
}

impl Default for StatusTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl StatusTracker {
    pub fn new() -> Self {
        Self {
            status: Status::Idle,
            last_input: None,
            last_output: None,
            attention: false,
            resize_until: None,
            dirty: false,
            typed: false,
        }
    }

    #[cfg(test)]
    pub fn status(&self) -> Status {
        self.status
    }

    /// The user typed into this session. Typing into a settled (Waiting/Done) session means
    /// you've seen it, so it goes back to Idle. Returns the new status when it changed.
    pub fn on_input(&mut self, now: Instant) -> Option<Status> {
        self.typed = true;
        self.attended(now)
    }

    /// What a keystroke does to the status (`on_input`), a start mark too (`on_command_start`).
    fn attended(&mut self, now: Instant) -> Option<Status> {
        self.last_input = Some(now);
        self.attention = false;
        if matches!(self.status, Status::Waiting | Status::Done) {
            self.status = Status::Idle;
            return Some(Status::Idle);
        }
        None
    }

    /// The shell's start mark for a command. With a keystroke since the previous start mark it
    /// does what that keystroke did (`on_input`), now: a command typed ahead while the last one
    /// ran starts after that one's end mark, with no keystroke of its own, and still works.
    /// Without one (several pasted lines; marks a program printed) it does nothing, so marks
    /// alone never make a session work again. Returns the new status when it changed.
    pub fn on_command_start(&mut self, now: Instant) -> Option<Status> {
        if !std::mem::take(&mut self.typed) {
            return None;
        }
        self.attended(now)
    }

    /// The shell's end mark for a command that ran for `ran`: Done at once when
    /// `settles_on_end`. Whatever the status, the command's notification or bell is dropped
    /// with it, nothing is left to read, and output is prompt noise until the next keystroke (as
    /// at startup): the prompt drawn after the mark is not work and makes no second Done.
    /// Returns the new status when it changed.
    pub fn on_command_end(&mut self, _now: Instant, ran: Duration) -> Option<Status> {
        self.attention = false;
        self.dirty = false;
        self.last_input = None;
        if !settles_on_end(self.status, ran) {
            return None;
        }
        self.status = Status::Done;
        Some(Status::Done)
    }

    /// A new size was sent to the program. Plain output for the next `RESIZE_WINDOW` is its
    /// redraw: no Working, no settling, no new notification. Each call renews the window.
    pub fn on_resize(&mut self, now: Instant) {
        self.resize_until = Some(now + RESIZE_WINDOW);
    }

    /// Whether a resize window is open at `now`.
    fn resize_open(&self, now: Instant) -> bool {
        self.resize_until.is_some_and(|until| now < until)
    }

    /// The session produced output; `notifications` = OSC 9 / 99 / 777 notifications seen in it.
    /// Returns the new status when it changed.
    pub fn on_output(&mut self, now: Instant, notifications: usize) -> Option<Status> {
        if notifications > 0 {
            self.attention = true;
            self.last_output = Some(now);
            self.dirty = true;
            return None;
        }
        if self.resize_open(now) {
            // The redraw for a resize: no status change. A working session's output still
            // counts as output, so the idle timer doesn't run out while it streams.
            if self.status == Status::Working {
                self.last_output = Some(now);
            }
            return None;
        }
        let Some(input) = self.last_input else {
            return None; // never typed in: shell startup / prompt noise
        };
        if now.duration_since(input) < ECHO_WINDOW {
            return None; // echo of typing
        }
        self.last_output = Some(now);
        self.dirty = true;
        if !self.attention && self.status != Status::Working {
            self.status = Status::Working;
            return Some(Status::Working);
        }
        None
    }

    /// The program rang the bell (a real BEL, reported by the parser). Claude Code uses it to say
    /// "look at me" in Terminal.app. It only counts while Working, so a shell's beep at a failed
    /// tab completion doesn't mark a session Done.
    pub fn on_bell(&mut self, now: Instant) {
        if self.status == Status::Working {
            self.attention = true;
            self.last_output = Some(now);
            self.dirty = true;
        }
    }

    /// Call periodically. `screen_tail` is evaluated only when the session is settling and there
    /// is something new to read: a settled session is not read again until new output or a BEL
    /// arrives. Returns the new status when it changed.
    pub fn tick(&mut self, now: Instant, screen_tail: impl FnOnce() -> String) -> Option<Status> {
        // Not while a resize window is open: the session may be mid-redraw.
        let quiet = !self.resize_open(now)
            && self
                .last_output
                .is_some_and(|t| now.duration_since(t) >= IDLE_AFTER);
        let settling = self.attention || (self.status == Status::Working && quiet);
        if !settling {
            return None;
        }
        if self.attention && !self.dirty && matches!(self.status, Status::Waiting | Status::Done) {
            return None;
        }
        self.dirty = false;
        let next = if looks_like_waiting(&screen_tail()) {
            Status::Waiting
        } else {
            Status::Done
        };
        if next == self.status {
            return None;
        }
        self.status = next;
        Some(next)
    }
}

/// Focus-aware rule: notify when a session *changes* to Done or Waiting, unless you are looking
/// at it (it's the active session AND the fuxx window is focused).
pub fn should_notify(
    old: Status,
    new: Status,
    is_active_session: bool,
    window_active: bool,
) -> bool {
    let noteworthy = matches!(new, Status::Done | Status::Waiting);
    let looking_at_it = is_active_session && window_active;
    noteworthy && old != new && !looking_at_it
}

/// Notification body for a status, if that status is worth one.
pub fn message(status: Status) -> Option<&'static str> {
    match status {
        Status::Done => Some("Finished"),
        Status::Waiting => Some("Needs your input"),
        Status::Idle | Status::Working => None,
    }
}

/// How much a status needs you, for roll-ups: Waiting > Working > Done > Idle. (Your report,
/// 2026-11-21: a workspace still working shows it, not a finished tab's ✓ beside it; was
/// Waiting > Done > Working since M7. The closed group header already ranked so.)
pub fn urgency(status: Status) -> u8 {
    match status {
        Status::Idle => 0,
        Status::Done => 1,
        Status::Working => 2,
        Status::Waiting => 3,
    }
}

/// The most urgent status of a group: Waiting > Working > Done > Idle.
pub fn rolled_up(statuses: impl IntoIterator<Item = Status>) -> Status {
    statuses
        .into_iter()
        .max_by_key(|s| urgency(*s))
        .unwrap_or(Status::Idle)
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
