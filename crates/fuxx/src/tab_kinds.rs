//! The saved form of the terminal tab, the one kind not yet on the tab registry (Arch 3b, transitional: it moves with
//! the session in Arch 3c and this file goes); every other kind loads through the registry. Each struct writes its fields in the order the file always had, so
//! `sessions.json` reads and writes byte for byte as before. Must not: gain a kind; a moved kind saves itself.

use fuxx_workspace::tab::SavedTab;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use fuxx_workspace::tab::TabData;

const TERMINAL: &str = "terminal";

#[derive(Serialize, Deserialize)]
struct TerminalSaved {
    session: usize,
}

/// A saved tab of kind `kind` with `fields`.
fn saved(kind: &str, fields: impl Serialize) -> SavedTab {
    let data = match serde_json::to_value(fields) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    SavedTab {
        kind: kind.to_string(),
        data,
    }
}

pub fn terminal(session: usize) -> SavedTab {
    saved(TERMINAL, TerminalSaved { session })
}

/// A saved tab, read back.
pub enum Loaded {
    Terminal(usize),
    Item(Box<dyn TabData>),
}

fn read<T: for<'de> Deserialize<'de>>(map: &Map<String, Value>) -> Option<T> {
    serde_json::from_value(Value::Object(map.clone())).ok()
}

/// `saved` read back; none when its kind is unknown or its fields don't read.
pub fn load(saved: &SavedTab) -> Option<Loaded> {
    match saved.kind.as_str() {
        TERMINAL => read::<TerminalSaved>(&saved.data).map(|t| Loaded::Terminal(t.session)),
        // Every other kind as the registry loads it (one table with the workspace's).
        kind => crate::workspace_tabs::kinds()
            .load(kind, &saved.data)
            .map(Loaded::Item),
    }
}

/// A file tab's saved form (the tests' shorthand; the model saves every registry tab through its data).
#[cfg(test)]
pub fn file(data: crate::file_tab::data::FileData) -> SavedTab {
    SavedTab::from_data(&data, &mut fuxx_workspace::tab::SaveSink::default())
}
