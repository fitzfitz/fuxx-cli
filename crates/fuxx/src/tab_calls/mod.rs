//! Agent tabs calling each other (M11bf), as the window keeps it: each tab's handle, the calls going on with the
//! connection each one is answered on, and the secret that says which tab a tool's request comes from. The rules
//! themselves are `fuxx-calls`'s. `naming` keeps the handles, `open_tabs` lists
//! the tabs for the box, `requests` answers the tools (`reads` once a chat is in), `deliver` moves the calls on as tabs tell what happened;
//! nothing is ever polled. Must not: read a chat or send a message itself.

mod deliver;
mod naming;
pub(crate) mod open_tabs;
mod reads;
mod requests;

pub(crate) use requests::longest_wait;

use std::collections::HashMap;

use fuxx_calls::calls::{AskId, Calls};
use fuxx_calls::names::Names;
use fuxx_calls::words::Ending;
use fuxx_wire::scripting::{ApiError, reply};
use fuxx_workspace::model::TabId;
use gpui::Task;
use serde_json::{Value, json};

use crate::api_server::Conn;

#[derive(Default)]
pub(crate) struct TabCalls {
    names: Names<TabId>,
    calls: Calls<TabId>,
    /// Which tab's tools hold each secret.
    secrets: HashMap<String, TabId>,
    /// The callers still waiting.
    waiters: HashMap<AskId, Waiter>,
    /// The chats asked for that are still coming in.
    reads: reads::Reads,
}

/// A caller's tool, waiting for its answer.
struct Waiter {
    conn: Conn,
    request: Option<u64>,
    /// The called tab's handle, as the answer names it.
    target: String,
    /// Tells the caller to stop waiting; gone with the answer.
    _limit: Task<()>,
}

impl TabCalls {
    /// `tab`'s handle as others are told it.
    fn name(&self, tab: TabId) -> String {
        self.names.of(tab).unwrap_or("a closed tab").to_string()
    }

    /// A secret of `tab`'s own; none when the system gives no random bytes.
    fn new_secret(&mut self, tab: TabId) -> Option<String> {
        let bytes: [u8; 16] = fuxx_base::os::random_bytes()?;
        let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.secrets.insert(secret.clone(), tab);
        Some(secret)
    }

    /// Call `id` ended so, and its caller hears it, if it still waits.
    fn answer(&mut self, id: AskId, ending: &Ending) {
        if let Some(waiter) = self.waiters.remove(&id) {
            let line = reply(waiter.request, result_of(ending, &waiter.target));
            waiter.conn.send_line(&line);
        }
    }

    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_names(&self) -> &Names<TabId> {
        &self.names
    }

    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_secret(&self, tab: TabId) -> Option<String> {
        let held = self.secrets.iter().find(|(_, t)| **t == tab)?;
        Some(held.0.clone())
    }
}

/// What the caller's tool gets: words worth reading, or an error when nothing came of the call.
fn result_of(ending: &Ending, target: &str) -> Result<Value, ApiError> {
    let words = ending.words(target);
    match ending {
        Ending::Answer(_) | Ending::Stopped(_) | Ending::StillWorking(_) => {
            Ok(json!({ "text": words }))
        }
        Ending::TurnedDown | Ending::Closed | Ending::Failed(_) | Ending::InClassic => {
            Err(ApiError::unavailable(words))
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
