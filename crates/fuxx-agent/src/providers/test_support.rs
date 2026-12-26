//! Test helpers the app's tests share with the providers' own (Arch 2c): an ACP tab's translator and its
//! lines decoded, and the events that make a subagent lane. Never in a release build.

use std::path::PathBuf;

use super::{Event, LaneControls, Start, Translator, by_name};

/// An ACP tab's start in `/tmp/fx`, resuming `resume` if given.
pub fn acp_start(resume: Option<&str>) -> Start {
    Start {
        tools: None,
        env: Vec::new(),
        cwd: PathBuf::from("/tmp/fx"),
        resume: resume.map(String::from),
        new_id: None,
        mode: None,
        model: None,
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    }
}

/// Provider `id`'s translator for `start`, past its hello.
pub fn acp_translator(id: &str, start: &Start) -> Box<dyn Translator> {
    let mut t = by_name(id)
        .expect("an ACP provider")
        .translator_for(start, true);
    t.hello();
    t
}

/// Decodes every line; the events, and the lines the translator wants written meanwhile.
pub fn decode_lines(t: &mut Box<dyn Translator>, lines: &str) -> (Vec<Event>, Vec<String>) {
    let (mut events, mut out) = (Vec::new(), Vec::new());
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        events.extend(t.decode(line));
        out.extend(t.take_lines());
    }
    (events, out)
}

/// The Agent call that starts subagent `id`.
pub fn agent_call(id: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Agent".into(),
        summary: "Explore".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

/// Subagent `id` (an Explore, `label`) starting: a lane you can stop and message.
pub fn started(id: &str, label: &str) -> Event {
    Event::SubagentStarted {
        id: id.into(),
        parent: None,
        label: label.into(),
        kind: "Explore".into(),
        task: "Find the config loader".into(),
        model: None,
        controls: LaneControls {
            stop: true,
            message: true,
            woken_by_steps: false,
            without_call: false,
        },
    }
}

/// A Read step `id` of the lane under call `parent`.
pub fn sub_tool(id: &str, parent: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Read".into(),
        summary: "src/cfg.rs".into(),
        parent: Some(parent.into()),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}
