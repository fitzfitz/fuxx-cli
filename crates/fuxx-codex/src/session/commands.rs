//! fuxx's `/new` on Codex, and its own commands and skills (M11ay): a fresh thread in place of this one; `/review`
//! and `/goal` typed as the whole message go as its own requests; a skill named `$name` in a message rides on the
//! turn as a `skill` input. Owns: reading those, and the answers. Must not: run a turn's items (`items` does).

use super::{CodexClient, Pending, Phase};
use crate::menus;
use fuxx_acp::{AcpError, AcpEvent, Output, StopReason};
use serde_json::{Value, json};

/// One of Codex's own commands, typed as the whole message.
pub(super) enum Own {
    Review,
    /// `/goal <objective>` sets it; bare `/goal` shows it.
    Goal(Option<String>),
}

/// The own command `text` is, if any.
pub(super) fn own_command(text: &str) -> Option<Own> {
    let text = text.trim();
    if text == "/review" {
        return Some(Own::Review);
    }
    let rest = text.strip_prefix("/goal")?;
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let objective = rest.trim();
    Some(Own::Goal(
        (!objective.is_empty()).then(|| objective.to_string()),
    ))
}

/// Whether `text` names skill `name` as `$name` (not the start of a longer name).
fn mentions(text: &str, name: &str) -> bool {
    let mark = format!("${name}");
    text.match_indices(&mark).any(|(at, _)| {
        text[at + mark.len()..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '-' | '_' | ':')))
    })
}

/// A goal's answer as a notice: "Goal: <objective>", or "No goal set"; then the end of the message the tab sent it as
/// (it counts every message as a turn).
pub(super) fn goal_answered(result: Result<Value, AcpError>, o: &mut Output) {
    let event = match result {
        Ok(r) => AcpEvent::Notice(match r["goal"]["objective"].as_str() {
            Some(objective) => format!("Goal: {objective}"),
            None => "No goal set".to_string(),
        }),
        Err(e) => AcpEvent::Error(e.to_string()),
    };
    o.events.push(event);
    o.events.push(AcpEvent::TurnDone {
        stop: StopReason::EndTurn,
    });
}

impl CodexClient {
    /// Its own command, as its request: a review runs as a turn; a goal is asked and the next held message goes.
    pub(super) fn own(&mut self, own: Own, thread: String, o: &mut Output) {
        match own {
            Own::Review => {
                let params = json!({"threadId": thread, "target": {"type": "uncommittedChanges"}});
                self.running = true;
                self.turn = None;
                self.turn_error = None;
                self.request(Pending::Review, "review/start", params, o);
            }
            Own::Goal(Some(objective)) => {
                let params = json!({"threadId": thread, "objective": objective});
                self.request(Pending::Goal, "thread/goal/set", params, o);
                self.flush(o);
            }
            Own::Goal(None) => {
                let params = json!({"threadId": thread});
                self.request(Pending::Goal, "thread/goal/get", params, o);
                self.flush(o);
            }
        }
    }

    /// The `skill` inputs for the skills `text` names.
    pub(super) fn skill_inputs(&self, text: &str) -> Vec<Value> {
        self.skills
            .iter()
            .filter(|s| mentions(text, &s.name))
            .map(|s| json!({"type": "skill", "name": s.name, "path": s.path}))
            .collect()
    }

    /// `skills/list` answered: the `/` list gains them, marked as skills.
    pub(super) fn skills_listed(&mut self, result: &Value, o: &mut Output) {
        self.skills = menus::skills(result);
        o.events.push(AcpEvent::Catalog(self.catalog()));
        let names = self.skills.iter().map(|s| s.name.clone()).collect();
        o.events.push(AcpEvent::Skills(names));
    }

    /// A fresh thread in place of this one (M11ay `/new`): the old conversation is cleared, `thread/start` asked for
    /// in the same folder; the mode, model and effort ride on its turns as before. Held work waits for it.
    pub(super) fn start_fresh(&mut self, o: &mut Output) {
        self.keep = Some((self.model.clone(), self.effort.clone()));
        self.tools.clear();
        o.events.push(AcpEvent::Cleared);
        self.phase = Phase::Starting;
        self.open_new(o);
    }

    /// `/compact`: Codex's own request; its turn runs like a message's.
    pub(super) fn compact(&mut self, thread: String, o: &mut Output) {
        self.running = true;
        self.turn = None;
        self.turn_error = None;
        let params = json!({"threadId": thread});
        self.request(Pending::Compact, "thread/compact/start", params, o);
    }

    /// A fresh thread opened: the model and effort in force before it stay (its answer names Codex's default).
    pub(super) fn restore_kept(&mut self) {
        if let Some((model, effort)) = self.keep.take() {
            self.model = model.or(self.model.take());
            self.effort = effort.or(self.effort.take());
        }
    }
}
