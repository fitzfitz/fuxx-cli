//! Many clients on one Chrome (Browser 3): each gets a browser session of its own, its calls numbers of their own, and
//! hears only its own answers and events. Without IO: lines in, lines out. A message's inside is passed on unread, as a
//! page's frames are large. Must not: know who a client is, or do anything for one by itself.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::json;
use serde_json::value::RawValue;

/// Someone who speaks to Chrome through here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ClientId(pub(crate) u64);

/// A line, and who it is for.
#[derive(Debug)]
pub(crate) enum Out {
    Chrome(String),
    Client(ClientId, String),
}

#[derive(Default, Deserialize, Serialize)]
struct Line {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    method: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Box<RawValue>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<Box<RawValue>>,
    #[serde(rename = "sessionId", skip_serializing_if = "Option::is_none")]
    session: Option<String>,
}

impl Line {
    fn read(text: &str) -> Option<Line> {
        serde_json::from_str(text).ok()
    }

    fn text(&self) -> String {
        serde_json::to_string(self).expect("a line is plain JSON")
    }
}

/// The one field of a message's inside that is read here.
#[derive(Deserialize)]
struct Session {
    #[serde(rename = "sessionId")]
    id: String,
}

fn session_in(raw: Option<&RawValue>) -> Option<String> {
    let session: Session = serde_json::from_str(raw?.get()).ok()?;
    Some(session.id)
}

/// What a call to Chrome was for.
enum Asked {
    /// The browser session of a client that joined.
    Root(ClientId),
    /// A client's own call, under its own number.
    Call(ClientId, u64),
    /// Nobody waits for it.
    Nothing,
}

#[derive(Default)]
struct Client {
    /// Its browser session, once Chrome has made it.
    root: Option<String>,
    /// What it asked before that.
    early: Vec<Line>,
}

#[derive(Default)]
pub(crate) struct Mux {
    last: u64,
    clients: HashMap<ClientId, Client>,
    asked: HashMap<u64, Asked>,
    /// Whose each session is.
    sessions: HashMap<String, ClientId>,
}

impl Mux {
    /// `client` is here: it gets a browser session of its own.
    pub(crate) fn joins(&mut self, client: ClientId) -> Vec<Out> {
        self.clients.insert(client, Client::default());
        let id = self.number(Asked::Root(client));
        let line = json!({ "id": id, "method": "Target.attachToBrowserTarget", "params": {} });
        vec![Out::Chrome(line.to_string())]
    }

    /// `client` is gone: Chrome lets go of its session, and of what it had attached to.
    pub(crate) fn leaves(&mut self, client: ClientId) -> Vec<Out> {
        self.sessions.retain(|_, whose| *whose != client);
        let Some(root) = self.clients.remove(&client).and_then(|c| c.root) else {
            return Vec::new();
        };
        vec![self.let_go(&root)]
    }

    pub(crate) fn client_says(&mut self, client: ClientId, text: &str) -> Vec<Out> {
        let Some(line) = Line::read(text).filter(|l| l.id.is_some() && l.method.is_some()) else {
            return Vec::new();
        };
        match self.clients.get_mut(&client) {
            None => Vec::new(),
            Some(Client { root: None, early }) => {
                early.push(line);
                Vec::new()
            }
            Some(_) => vec![self.passed_on(client, line)],
        }
    }

    pub(crate) fn chrome_says(&mut self, text: &str) -> Vec<Out> {
        let Some(line) = Line::read(text) else {
            return Vec::new();
        };
        match line.id {
            Some(id) => self.answered(id, line),
            None => self.happened(line),
        }
    }

    fn number(&mut self, asked: Asked) -> u64 {
        self.last += 1;
        self.asked.insert(self.last, asked);
        self.last
    }

    fn let_go(&mut self, session: &str) -> Out {
        let id = self.number(Asked::Nothing);
        let params = json!({ "sessionId": session });
        let line = json!({ "id": id, "method": "Target.detachFromTarget", "params": params });
        Out::Chrome(line.to_string())
    }

    /// A call of `client`, whose browser session is there, on its way to Chrome.
    fn passed_on(&mut self, client: ClientId, mut line: Line) -> Out {
        let own = line.id.unwrap_or_default();
        match &line.session {
            // Chrome's own words for a session it doesn't know.
            Some(session) if self.sessions.get(session) != Some(&client) => {
                let error =
                    json!({ "code": -32001, "message": "Session with given id not found." });
                let refusal = json!({ "id": own, "sessionId": session, "error": error });
                return Out::Client(client, refusal.to_string());
            }
            Some(_) => {}
            None => line.session = self.clients.get(&client).and_then(|c| c.root.clone()),
        }
        line.id = Some(self.number(Asked::Call(client, own)));
        Out::Chrome(line.text())
    }

    fn answered(&mut self, id: u64, mut line: Line) -> Vec<Out> {
        match self.asked.remove(&id) {
            None | Some(Asked::Nothing) => Vec::new(),
            Some(Asked::Root(client)) => self.rooted(client, session_in(line.result.as_deref())),
            Some(Asked::Call(client, own)) => {
                if !self.clients.contains_key(&client) {
                    return Vec::new();
                }
                line.id = Some(own);
                self.unmark(client, &mut line);
                vec![Out::Client(client, line.text())]
            }
        }
    }

    /// `client`'s browser session is there: what it asked meanwhile goes out.
    fn rooted(&mut self, client: ClientId, root: Option<String>) -> Vec<Out> {
        let Some(root) = root else {
            return Vec::new();
        };
        let Some(known) = self.clients.get_mut(&client) else {
            // It left before Chrome answered.
            return vec![self.let_go(&root)];
        };
        known.root = Some(root.clone());
        let early = std::mem::take(&mut known.early);
        self.sessions.insert(root, client);
        early
            .into_iter()
            .map(|line| self.passed_on(client, line))
            .collect()
    }

    fn happened(&mut self, mut line: Line) -> Vec<Out> {
        let whose = line.session.as_ref().and_then(|s| self.sessions.get(s));
        let Some(&client) = whose else {
            return Vec::new();
        };
        match line.method.as_deref() {
            Some("Target.attachedToTarget") => {
                if let Some(session) = session_in(line.params.as_deref()) {
                    self.sessions.insert(session, client);
                }
            }
            Some("Target.detachedFromTarget") => {
                if let Some(session) = session_in(line.params.as_deref()) {
                    self.sessions.remove(&session);
                }
            }
            _ => {}
        }
        self.unmark(client, &mut line);
        vec![Out::Client(client, line.text())]
    }

    /// Its browser session is ours to know: to the client it is the browser itself.
    fn unmark(&self, client: ClientId, line: &mut Line) {
        let root = self.clients.get(&client).and_then(|c| c.root.as_ref());
        if line.session.as_ref() == root {
            line.session = None;
        }
    }
}

#[cfg(test)]
#[path = "mux_tests.rs"]
mod tests;
