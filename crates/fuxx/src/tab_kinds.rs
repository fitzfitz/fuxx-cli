//! The saved form of the tab kinds not yet on the tab registry (Arch 3b, transitional: Tasks 3–5 move each kind to
//! its own module and this file goes). Each struct writes its fields in the order the file always had, so
//! `sessions.json` reads and writes byte for byte as before. Must not: gain a kind; a moved kind saves itself.

use std::path::PathBuf;

use fuxx_workspace::tab::SavedTab;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::accounts::AccountId;
use crate::file_tab::FileTab;
use fuxx_workspace::tab::{TabData, TabItem};

const TERMINAL: &str = "terminal";
const BROWSER: &str = "browser";
const AGENT: &str = "agent";

#[derive(Serialize, Deserialize)]
struct TerminalSaved {
    session: usize,
}

#[derive(Serialize, Deserialize)]
struct BrowserSaved {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

/// M11aa: an agent tab keeps its provider, folder and (once it has one) conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AgentSaved {
    pub provider: String,
    pub cwd: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// The background service's id of the terminal its classic view opened in (R13).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub classic: Option<u64>,
    /// M11aw: the account it runs on; a file from before reads as System.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<AccountId>,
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

pub fn browser(url: Option<String>) -> SavedTab {
    saved(BROWSER, BrowserSaved { url })
}

pub fn agent(fields: AgentSaved) -> SavedTab {
    saved(AGENT, fields)
}

/// A saved tab, read back.
pub enum Loaded {
    Terminal(usize),
    Browser(Option<String>),
    Agent(AgentSaved),
    Item(Box<dyn TabData>),
}

fn read<T: for<'de> Deserialize<'de>>(map: &Map<String, Value>) -> Option<T> {
    serde_json::from_value(Value::Object(map.clone())).ok()
}

/// `saved` read back; none when its kind is unknown or its fields don't read.
pub fn load(saved: &SavedTab) -> Option<Loaded> {
    match saved.kind.as_str() {
        TERMINAL => read::<TerminalSaved>(&saved.data).map(|t| Loaded::Terminal(t.session)),
        BROWSER => read::<BrowserSaved>(&saved.data).map(|b| Loaded::Browser(b.url)),
        AGENT => read::<AgentSaved>(&saved.data).map(Loaded::Agent),
        kind if kind == FileTab::KIND => crate::file_tab::data::load(&saved.data).map(Loaded::Item),
        _ => None,
    }
}

/// A file tab's saved form (the tests' shorthand; the model saves every registry tab through its data).
#[cfg(test)]
pub fn file(data: crate::file_tab::data::FileData) -> SavedTab {
    SavedTab::from_data(&data, &mut fuxx_workspace::tab::SaveSink::default())
}
