//! A tool call's events as the adapter shows them: its start (and the lane it opens), its changes (a diff drawn
//! again only when it changed), each file it writes named once. Owns: nothing; the adapter's calls and named files.

use super::adapter::AcpTranslator;
use super::tools::{activity, detail, edit_text, kind_name};
use crate::providers::{EditText, Event};
use fuxx_acp::{ToolCall, ToolContent};

impl AcpTranslator {
    pub(super) fn tool_started(&mut self, call: ToolCall) -> Vec<Event> {
        let id = call.id.0.clone();
        let (writes, texts) = self.new_writes(&call);
        // A lane no task named yet (agy's) is shown before the first call that runs in it.
        let lane = call
            .parent
            .as_ref()
            .and_then(|lane| self.show_lane(&lane.0, String::new()));
        let mut events: Vec<Event> = lane.into_iter().collect();
        events.extend([
            Event::ToolStarted {
                id: id.clone(),
                name: kind_name(&call.kind),
                summary: call.title.clone(),
                parent: call.parent.as_ref().map(|lane| lane.0.clone()),
                detail: detail(&call),
                writes,
                texts,
            },
            Event::Activity {
                id: id.clone(),
                activity: activity(&call, true, None),
            },
        ]);
        self.calls.insert(id, call);
        events
    }

    pub(super) fn tool_changed(&mut self, call: ToolCall) -> Vec<Event> {
        let (writes, texts) = self.new_writes(&call);
        // The detail (a whole diff) is drawn again only when the call's content changed.
        let changed = self
            .calls
            .get(&call.id.0)
            .is_none_or(|old| old.content != call.content);
        let event = Event::ToolChanged {
            id: call.id.0.clone(),
            summary: Some(call.title.clone()),
            detail: if changed { detail(&call) } else { None },
            writes,
            texts,
            parent: call.parent.as_ref().map(|lane| lane.0.clone()),
        };
        self.calls.insert(call.id.0.clone(), call);
        vec![event]
    }

    /// The files `call` writes that it hadn't named yet, and what it puts in them.
    pub(super) fn new_writes(&mut self, call: &ToolCall) -> (Vec<String>, Vec<EditText>) {
        let named = self.named.entry(call.id.0.clone()).or_default();
        let mut writes = Vec::new();
        let mut texts = Vec::new();
        for content in &call.content {
            if let ToolContent::Diff { path, old, new } = content {
                let path = path.display().to_string();
                if named.insert(path.clone()) {
                    writes.push(path);
                    texts.push(edit_text(old.as_deref(), new));
                }
            }
        }
        (writes, texts)
    }
}
