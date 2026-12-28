//! An agent's background shells (chore 16, note 93): what the shells tab (`▣ 1/3`), its popover
//! and the chat's "running in the background" row read. Pure and GPUI-free; the tab and the
//! popover are `agent_shells_view`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::providers::ShellEnd;

mod live;
pub use live::START_WAIT;

/// A finished shell's row leaves the popover this long after it ended (the tab still counts it
/// until your next message).
pub const DROP_AFTER: Duration = Duration::from_secs(120);

/// How much of an output file's end is read for its last line.
pub const TAIL_BYTES: u64 = 4096;

/// The longest last line a row keeps, in characters (the row truncates it to its width).
const LINE_MAX: usize = 200;

/// One background shell.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    /// Its task id (what ■ stops).
    pub id: String,
    /// The tool call that started it (its chat row).
    pub call: String,
    pub description: String,
    pub command: String,
    /// The file its output goes to, when the agent said.
    pub output: Option<PathBuf>,
    pub started: Instant,
    pub ended: Option<(ShellEnd, Instant)>,
    /// ■ works on it (M11bj: the agent said it can stop it; a shell only the turn-end rule knows has none).
    pub stop: bool,
    /// Its process, when only that is known (M11bj: Gemini's).
    pub pid: Option<u32>,
    /// Its output's last line, as last read.
    pub last_line: Option<String>,
}

impl Shell {
    pub fn running(&self) -> bool {
        self.ended.is_none()
    }

    /// How long it ran (so far, while it runs).
    pub fn elapsed(&self, now: Instant) -> Duration {
        let to = self.ended.map_or(now, |(_, at)| at);
        to.saturating_duration_since(self.started)
    }
}

/// The tab's colour: peach while any runs, green once all are done, red after a failure you
/// haven't opened the popover on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Running,
    Done,
    Failed,
}

/// This conversation's shells since your last message (and any still running from before).
#[derive(Clone, Debug, Default)]
pub struct Shells {
    list: Vec<Shell>,
    /// A shell failed since you last opened the popover.
    failure_unseen: bool,
    /// What the agent's own lists of what runs said (M11bl: Claude's).
    listed: live::Listed,
}

impl Shells {
    /// A shell starts; one already kept with its id, or for its call (M11bj: the agent's own word on a call the
    /// turn-end rule made a shell of), is replaced. The same shell told again (M11bl: its result names its file; its
    /// row came from the list) keeps its time, its last line and its end.
    pub fn start(&mut self, mut shell: Shell) {
        self.listed.started(&shell.id);
        match self
            .list
            .iter_mut()
            .find(|s| s.id == shell.id || s.call == shell.call)
        {
            Some(old) => {
                if old.id == shell.id && (old.call == shell.call || old.call.is_empty()) {
                    shell.started = old.started.min(shell.started);
                    shell.ended = old.ended;
                    shell.last_line = shell.last_line.or(old.last_line.take());
                    shell.output = shell.output.or(old.output.take());
                }
                *old = shell;
            }
            None => self.list.push(shell),
        }
    }

    /// Shell `id` ended `end` at `now` (`output`: its file, when said; else the start's stays).
    /// The shell, when it was running (for the banner).
    pub fn end(
        &mut self,
        id: &str,
        end: ShellEnd,
        output: Option<PathBuf>,
        now: Instant,
    ) -> Option<&Shell> {
        let shell = self.list.iter_mut().find(|s| s.id == id && s.running())?;
        shell.ended = Some((end, now));
        if output.is_some() {
            shell.output = output;
        }
        self.failure_unseen |= end == ShellEnd::Failed;
        Some(shell)
    }

    /// Your message: the finished shells go (the running ones stay).
    pub fn you_sent(&mut self) {
        self.list.retain(Shell::running);
        self.failure_unseen = false;
    }

    /// The agent's process is gone: what still runs is stopped (no banner). The calls that
    /// started them (their rows say so no more).
    pub fn gone(&mut self, now: Instant) -> Vec<String> {
        let mut calls = Vec::new();
        for shell in self.list.iter_mut().filter(|s| s.running()) {
            shell.ended = Some((ShellEnd::Stopped, now));
            calls.push(shell.call.clone());
        }
        self.listed = live::Listed::default();
        calls
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// (done, all): every ending counts as done.
    pub fn counts(&self) -> (usize, usize) {
        let done = self.list.iter().filter(|s| !s.running()).count();
        (done, self.list.len())
    }

    pub fn tone(&self) -> Tone {
        if self.failure_unseen {
            Tone::Failed
        } else if self.list.iter().any(Shell::running) {
            Tone::Running
        } else {
            Tone::Done
        }
    }

    /// The popover was opened: a failure is seen.
    pub fn seen(&mut self) {
        self.failure_unseen = false;
    }

    /// The popover's rows: the running ones, then the finished ones under `DROP_AFTER`, each in
    /// start order.
    pub fn rows(&self, now: Instant) -> Vec<&Shell> {
        let running = self.list.iter().filter(|s| s.running());
        let recent = self.list.iter().filter(|s| {
            s.ended
                .is_some_and(|(_, at)| now.saturating_duration_since(at) < DROP_AFTER)
        });
        running.chain(recent).collect()
    }

    /// The popover's header: "1 of 3 done · 2 running" (and "· 1 failed").
    pub fn header(&self) -> String {
        let (done, all) = self.counts();
        let running = all - done;
        let failed = self
            .list
            .iter()
            .filter(|s| matches!(s.ended, Some((ShellEnd::Failed, _))))
            .count();
        let mut words = format!("{done} of {all} done");
        if running > 0 {
            words.push_str(&format!(" \u{b7} {running} running"));
        }
        if failed > 0 {
            words.push_str(&format!(" \u{b7} {failed} failed"));
        }
        words
    }

    /// The processes of the running shells known only by them (M11bj: Gemini's): what the tab watches.
    pub fn watched_pids(&self) -> Vec<u32> {
        self.list
            .iter()
            .filter(|s| s.running())
            .filter_map(|s| s.pid)
            .collect()
    }

    /// The running shells known only by their process (M11bj: Gemini's) whose process is gone (`alive` says), by id.
    pub fn gone_pids(&self, alive: impl Fn(u32) -> bool) -> Vec<String> {
        self.list
            .iter()
            .filter(|s| s.running())
            .filter_map(|s| s.pid.filter(|&pid| !alive(pid)).map(|_| s.id.clone()))
            .collect()
    }

    /// The running shell started by tool call `call` (its chat row).
    pub fn running_for_call(&self, call: &str) -> Option<&Shell> {
        self.list.iter().find(|s| s.call == call && s.running())
    }

    pub fn get(&self, id: &str) -> Option<&Shell> {
        self.list.iter().find(|s| s.id == id)
    }

    pub fn set_last_line(&mut self, id: &str, line: Option<String>) {
        if let Some(shell) = self.list.iter_mut().find(|s| s.id == id) {
            shell.last_line = line;
        }
    }

    /// The rows' output files, to read their last lines from.
    pub fn row_files(&self, now: Instant) -> Vec<(String, PathBuf)> {
        self.rows(now)
            .into_iter()
            .filter_map(|s| Some((s.id.clone(), s.output.clone()?)))
            .collect()
    }

    /// Every shell (scenes date them back).
    #[cfg(feature = "ui-shots")]
    pub fn list_mut(&mut self) -> &mut Vec<Shell> {
        &mut self.list
    }
}

/// The tab's words: "1/3", "3/3 ✓" all done, "1/2 ✕" after a failure.
pub fn tab_words(shells: &Shells) -> String {
    let (done, all) = shells.counts();
    match shells.tone() {
        Tone::Failed => format!("{done}/{all} \u{2715}"),
        // Chore 34: none once all are done (the tab is its green icon).
        Tone::Done => String::new(),
        Tone::Running => format!("{done}/{all}"),
    }
}

/// A Bash row's right-hand words while its shell runs.
pub fn row_words(elapsed: Duration) -> String {
    format!(
        "running in the background \u{b7} {}",
        crate::agent_lanes::clock(elapsed)
    )
}

/// The banner's text when a shell ends: "Build · done in 6m 40s" / "Build · failed".
pub fn banner_words(shell: &Shell) -> String {
    let how = match shell.ended {
        Some((ShellEnd::Failed, _)) => "failed".to_string(),
        Some((ShellEnd::Stopped, _)) => "stopped".to_string(),
        Some((ShellEnd::Done, at)) => format!(
            "done in {}",
            crate::agent_lanes::clock(at.saturating_duration_since(shell.started))
        ),
        None => "running".to_string(),
    };
    format!("{} \u{b7} {how}", shell.description)
}

/// An output's last line from its file's end: the last line with words, after any `\r`
/// rewrite (a progress bar) and without terminal colours.
pub fn last_line(tail: &str) -> Option<String> {
    tail.lines().rev().find_map(|line| {
        let shown = line.rsplit('\r').next().unwrap_or(line);
        let plain = strip_colours(shown);
        let words = plain.trim();
        (!words.is_empty()).then(|| words.chars().take(LINE_MAX).collect())
    })
}

/// `text` without its terminal escape sequences (`ESC [ … letter`, and a lone `ESC x`).
fn strip_colours(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        if chars.next() == Some('[') {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() || c == '~' {
                    break;
                }
            }
        }
    }
    out
}

/// The last `TAIL_BYTES` of file `path` (blocking: run it off the UI thread).
pub fn read_tail(path: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES)))
        .ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
#[path = "agent_shells_tests.rs"]
mod tests;
