//! What the phone gets on request, in a remote tab's topic: `/status` (state, how long, the task it is on, what it
//! is doing or asking), `/tasks` (the list with ticks), `/subagents`, and `/model` / `/mode` (alone: the choices as
//! buttons; with a word: the one it names — an exact id or label, else a unique start — or the choices again), and
//! `/clear` / `/compact` (run in the tab, which answers).

use crate::commands::Phone;
use crate::remote::reply;
use crate::{Choice, Look, OpenAsk, PhoneRun, Pick, Place, Remote, Step, TabView, Tick, ToTab};
use fuxx_base::ids::TabId;
use fuxx_text::fuzzy::Needle;
use fuxx_wire::status::Status;

const GONE: &str = "That tab is gone.";

impl Remote {
    /// A command typed in a remote tab's topic.
    pub(crate) fn requested(
        &mut self,
        tab: TabId,
        place: Place,
        cmd: Phone,
        look: &impl Look,
    ) -> Step {
        let Some(v) = look.view(tab) else {
            return reply(place, GONE);
        };
        match cmd {
            Phone::Status => reply(place, &status_line(&v)),
            Phone::Tasks => reply(place, &tasks(&v)),
            Phone::Subagents => reply(place, &subagents(&v)),
            Phone::Model(word) => {
                self.pick(tab, place, true, v.models, v.model_now.as_deref(), word)
            }
            Phone::Mode(word) => self.pick(tab, place, false, v.modes, v.mode_now.as_deref(), word),
            Phone::Clear => run(tab, PhoneRun::Clear),
            Phone::Compact => run(tab, PhoneRun::Compact),
            Phone::List | Phone::Land | Phone::Refused => Step::default(),
        }
    }

    fn pick(
        &mut self,
        tab: TabId,
        place: Place,
        models: bool,
        choices: Vec<Choice>,
        now: Option<&str>,
        word: Option<String>,
    ) -> Step {
        let (what, title) = if models {
            ("model", "Model")
        } else {
            ("mode", "Mode")
        };
        if choices.is_empty() {
            return reply(place, &format!("This agent offers no {what}s here."));
        }
        let text = match word {
            None => {
                let current = now
                    .and_then(|id| choices.iter().find(|c| c.id == id))
                    .map_or("not set", |c| &c.label);
                format!("{title}: {current}. Pick one:")
            }
            Some(word) => match matching(&choices, &word) {
                Match::One(id) => {
                    let pick = if models {
                        Pick::Model(id)
                    } else {
                        Pick::Mode(id)
                    };
                    return Step {
                        out: Vec::new(),
                        to_tab: vec![ToTab::Choose { tab, pick }],
                    };
                }
                Match::Several => format!("Several match “{word}”. Pick one:"),
                Match::None => format!("No {what} matches “{word}”. Pick one:"),
            },
        };
        self.choices_card(tab, place, text, models, choices, now)
    }
}

enum Match {
    One(String),
    Several,
    None,
}

/// The tab runs it and says how it went.
fn run(tab: TabId, run: PhoneRun) -> Step {
    Step {
        out: Vec::new(),
        to_tab: vec![ToTab::Run { tab, run }],
    }
}

/// The choice `word` names: an exact id or label (any case) first, else the one whose id or label starts with it.
fn matching(choices: &[Choice], word: &str) -> Match {
    let word = word.to_lowercase();
    if let Some(c) = choices
        .iter()
        .find(|c| c.id.to_lowercase() == word || c.label.to_lowercase() == word)
    {
        return Match::One(c.id.clone());
    }
    let needle = Needle::new(&word);
    let starts: Vec<&Choice> = choices
        .iter()
        .filter(|c| needle.starts(&c.id) || needle.starts(&c.label))
        .collect();
    match starts[..] {
        [one] => Match::One(one.id.clone()),
        [] => Match::None,
        _ => Match::Several,
    }
}

/// `Working · 2:14 · Task 3/6 · Running cargo test`.
fn status_line(v: &TabView) -> String {
    let word = match v.status {
        Status::Idle => "Idle",
        Status::Working => "Working",
        Status::Waiting => "Waiting for you",
        Status::Done => "Done",
    };
    let mut parts = vec![word.to_string(), duration(v.for_secs)];
    match v.status {
        Status::Working => {
            if let Some(i) = v.todos.iter().position(|(_, t)| *t == Tick::Active) {
                parts.push(format!("Task {}/{}", i + 1, v.todos.len()));
            }
            parts.extend(v.step.clone());
        }
        Status::Waiting => parts.extend(v.ask.as_ref().map(ask_line)),
        Status::Idle | Status::Done => {}
    }
    parts.join(" · ")
}

fn ask_line(ask: &OpenAsk) -> String {
    match ask {
        OpenAsk::Permission { what, .. } => format!("Permission: {what}"),
        OpenAsk::Question { parts, .. } => {
            format!(
                "Question: {}",
                parts.first().map_or("", |p| p.text.as_str())
            )
        }
        OpenAsk::Plan { title, .. } => format!("Plan ready: {title}"),
    }
}

/// `m:ss`, or `h:mm:ss` from an hour.
fn duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn tasks(v: &TabView) -> String {
    if v.todos.is_empty() {
        return "No task list yet.".into();
    }
    let tick = |t: Tick| match t {
        Tick::Done => "✓",
        Tick::Active => "▸",
        Tick::Pending => "○",
    };
    v.todos
        .iter()
        .map(|(text, t)| format!("{} {text}", tick(*t)))
        .collect::<Vec<_>>()
        .join("\n")
}

fn subagents(v: &TabView) -> String {
    let lines: Vec<&str> = v
        .lanes_header
        .iter()
        .chain(v.lanes.iter())
        .map(String::as_str)
        .collect();
    if lines.is_empty() {
        "No subagents.".into()
    } else {
        lines.join("\n")
    }
}

#[cfg(test)]
#[path = "replies_tests.rs"]
mod tests;
