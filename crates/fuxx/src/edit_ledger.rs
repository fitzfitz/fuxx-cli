//! The edit ledger: an app-wide record of agents' file edits and working spans, and the rule that
//! decides who changed a file (M11af, design note 82 section 3). Pure: times are passed in.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{BorrowAppContext, Global};

use crate::layout_model::WorkspaceId;
use crate::live_lines::{AgentMark, Sure, Who, letter_of};

/// How long edits and finished working spans are remembered.
pub const KEEP: Duration = Duration::from_secs(600);
/// Allowance for the poll and the read around a tab's previous read.
pub const SLACK: Duration = Duration::from_secs(2);

struct Edit {
    call: String,
    agent: AgentMark,
    paths: Vec<PathBuf>,
    started: Instant,
    /// `(finish time, ok)` once the tool call has finished.
    finished: Option<(Instant, bool)>,
}

struct Span {
    ws: WorkspaceId,
    agent: AgentMark,
    key: u64,
    start: Instant,
    end: Option<Instant>,
}

/// An app-wide GPUI global, set once in `main`.
#[derive(Default)]
pub struct Ledger {
    edits: Vec<Edit>,
    spans: Vec<Span>,
}

impl Global for Ledger {}

impl Ledger {
    /// `paths` canonical (the caller joins relative ones to the agent's cwd and canonicalizes).
    pub fn edit_started(&mut self, call: &str, agent: AgentMark, paths: Vec<PathBuf>, at: Instant) {
        self.edits.push(Edit {
            call: call.to_string(),
            agent,
            paths,
            started: at,
            finished: None,
        });
    }

    /// Closes the open edit for `call`; an unknown or already finished call is ignored.
    pub fn edit_finished(&mut self, call: &str, ok: bool, at: Instant) {
        if let Some(e) = self
            .edits
            .iter_mut()
            .find(|e| e.call == call && e.finished.is_none())
        {
            e.finished = Some((at, ok));
        }
    }

    /// `key`: a terminal's session id or an agent tab's slot id; `on`: Working began or ended.
    pub fn working(&mut self, ws: WorkspaceId, agent: AgentMark, key: u64, on: bool, at: Instant) {
        let open = self
            .spans
            .iter_mut()
            .find(|s| s.ws == ws && s.key == key && s.end.is_none());
        match (open, on) {
            (None, true) => self.spans.push(Span {
                ws,
                agent,
                key,
                start: at,
                end: None,
            }),
            (Some(s), false) => s.end = Some(at),
            _ => {}
        }
    }

    /// Ends the open working span with `key`, whatever its workspace (its terminal or agent tab
    /// is gone); none open: nothing.
    pub fn end_working(&mut self, key: u64, at: Instant) {
        for s in self
            .spans
            .iter_mut()
            .filter(|s| s.key == key && s.end.is_none())
        {
            s.end = Some(at);
        }
    }

    /// Agent tab `slot` is gone: its open edits (call ids `a{slot}:..`) end as not ok and its
    /// working span ends, so nothing of it stays open.
    pub fn end_agent(&mut self, slot: u64, at: Instant) {
        let prefix = format!("a{slot}:");
        for e in self
            .edits
            .iter_mut()
            .filter(|e| e.finished.is_none() && e.call.starts_with(&prefix))
        {
            e.finished = Some((at, false));
        }
        self.end_working(agent_key(slot), at);
    }

    /// Who changed `path` between `since` (the tab's previous read) and `now`; the bool: an edit to
    /// `path` is still open (started, not finished).
    pub fn decide(
        &self,
        path: &Path,
        ws: Option<WorkspaceId>,
        since: Instant,
        now: Instant,
    ) -> (Who, Sure, bool) {
        self.judge(path, ws, since, now, true)
    }

    /// A look decided while an edit to `path` was open, settled at its check (`read_at + SLACK`,
    /// ruling R10): an edit that finished ok in `read_at ..= read_at + SLACK` made it, exact;
    /// else the look is decided again as at `read_at` without open edits (one still open, or
    /// one that failed, no longer counts): a working agent in `ws` is a guess, else you.
    pub fn settle(
        &self,
        path: &Path,
        ws: Option<WorkspaceId>,
        since: Instant,
        read_at: Instant,
    ) -> (Who, Sure) {
        if let Some(agent) = self.revise(path, read_at) {
            return (Who::Agent(agent), Sure::Exact);
        }
        let (who, sure, _) = self.judge(path, ws, since, read_at, false);
        (who, sure)
    }

    /// `decide`, open edits counted (as exact) or not. Only edits finished by `now` count.
    fn judge(
        &self,
        path: &Path,
        ws: Option<WorkspaceId>,
        since: Instant,
        now: Instant,
        count_open: bool,
    ) -> (Who, Sure, bool) {
        let from = since.checked_sub(SLACK).unwrap_or(since);
        // Exact: the latest agent-tab edit to `path` that finished ok since `from`, or is still open.
        let mut best: Option<(Instant, &AgentMark)> = None;
        let mut open = false;
        for e in self
            .edits
            .iter()
            .filter(|e| e.paths.iter().any(|p| p == path))
        {
            let when = match e.finished {
                Some((f, true)) if f >= from && f <= now => f,
                None if count_open && e.started <= now => {
                    open = true;
                    e.started
                }
                _ => continue,
            };
            if best.is_none_or(|(w, _)| when >= w) {
                best = Some((when, &e.agent));
            }
        }
        if let Some((_, agent)) = best {
            return (Who::Agent(agent.clone()), Sure::Exact, open);
        }
        // Guess: an agent in the tab's own workspace was working at some point in `since..=now`.
        if let Some(ws) = ws {
            let guess = self
                .spans
                .iter()
                .filter(|s| s.ws == ws && s.start <= now && s.end.unwrap_or(now) >= since)
                .max_by_key(|s| s.start);
            if let Some(s) = guess {
                return (Who::Agent(s.agent.clone()), Sure::Guess, false);
            }
        }
        (Who::You, Sure::Exact, false)
    }

    /// An agent edit to `path` that finished ok in `read_at ..= read_at + SLACK`.
    pub fn revise(&self, path: &Path, read_at: Instant) -> Option<AgentMark> {
        let until = read_at + SLACK;
        self.edits
            .iter()
            .filter(|e| e.paths.iter().any(|p| p == path))
            .filter_map(|e| match e.finished {
                Some((f, true)) if f >= read_at && f <= until => Some((f, &e.agent)),
                _ => None,
            })
            .max_by_key(|(f, _)| *f)
            .map(|(_, a)| a.clone())
    }

    /// Drops edits and ended spans older than [`KEEP`]; a span still on stays.
    pub fn prune(&mut self, now: Instant) {
        let Some(cut) = now.checked_sub(KEEP) else {
            return;
        };
        self.edits
            .retain(|e| e.finished.map_or(e.started, |(f, _)| f) >= cut);
        self.spans.retain(|s| s.end.is_none_or(|e| e >= cut));
    }
}

/// An agent tab's working-span key: its slot id with the top bit set, so it can't meet a
/// terminal's session id.
pub fn agent_key(slot: u64) -> u64 {
    (1u64 << 63) | slot
}

/// Runs `f` on the app's ledger at the present time, then prunes it. A scene that never set the
/// global gets an empty ledger.
pub fn update(cx: &mut gpui::App, f: impl FnOnce(&mut Ledger, Instant)) {
    if !cx.has_global::<Ledger>() {
        cx.set_global(Ledger::default());
    }
    cx.update_global::<Ledger, _>(|ledger, _| {
        let now = Instant::now();
        f(ledger, now);
        ledger.prune(now);
    });
}

/// The mark drawn for agent program `name`: a provider fuxx knows has its own colour; any other
/// agent is drawn grey (`rgb: None`).
pub fn agent_mark_for(name: &str) -> AgentMark {
    match crate::providers::by_name(name) {
        Some(p) => {
            let info = p.info();
            AgentMark {
                name: info.name.into(),
                letter: letter_of(info.name),
                rgb: Some(info.badge_rgb),
            }
        }
        None => AgentMark {
            name: name.into(),
            letter: letter_of(name),
            rgb: None,
        },
    }
}

/// The canonical path of a file an agent's tool call writes, as the provider read it: empty is
/// nothing; a leading `~` is the home folder; a relative path is the agent's `cwd`'s. The path is
/// canonicalized when the file exists, else its folder is and the file name is put back, else it
/// is kept as joined.
pub fn resolve_write(raw: &str, cwd: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let expanded = match (raw.strip_prefix('~'), home) {
        (Some(""), Some(h)) => h.to_path_buf(),
        (Some(rest), Some(h)) if rest.starts_with('/') => h.join(rest.trim_start_matches('/')),
        _ => PathBuf::from(raw),
    };
    let joined = cwd.join(expanded); // an absolute path replaces the cwd
    if let Ok(c) = joined.canonicalize() {
        return Some(c);
    }
    if let (Some(parent), Some(name)) = (joined.parent(), joined.file_name())
        && let Ok(c) = parent.canonicalize()
    {
        return Some(c.join(name));
    }
    Some(joined)
}

#[cfg(test)]
#[path = "edit_ledger_tests.rs"]
mod tests;
