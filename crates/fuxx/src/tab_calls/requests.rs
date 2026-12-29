//! The three tools' requests, answered for the tab whose secret they carry: the other tabs, a tab's chat, a call. Must
//! not: say anything about any tab without a secret that is some open tab's.

use std::time::Duration;

use fuxx_calls::transcript::{self, Much};
use fuxx_calls::words::MAX_CHARS;
use fuxx_wire::scripting::{ApiError, Request};
use fuxx_workspace::model::TabId;
use gpui::Context;
use serde_json::{Value, json};

use super::{TabCalls, Waiter};
use crate::api_server::Conn;
use crate::workspace::Workspace;

/// The longest a call may be waited for, whatever its request says.
const LONGEST: u64 = 60 * 60;

impl TabCalls {
    /// The tab whose own tools ask this.
    pub(crate) fn asker(&self, request: &Request) -> Result<TabId, ApiError> {
        let tab = (request.params["secret"].as_str()).and_then(|secret| self.secrets.get(secret));
        tab.copied()
            .ok_or_else(|| ApiError::refused("only an agent tab's own tools may ask this"))
    }
}

/// How long the caller waits for `request`'s answer, if it says so.
pub(crate) fn longest_wait(request: &Request) -> Option<Duration> {
    let wait = request.params["wait"].as_u64()?;
    Some(Duration::from_secs(wait.min(LONGEST)))
}

impl Workspace {
    /// Answer `request` (one of `TAB_METHODS`); none: a call, answered when it ends.
    pub(crate) fn tab_request(
        &mut self,
        request: &Request,
        conn: &Conn,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, ApiError> {
        let p = &request.params;
        let own = self.calls.asker(request)?;
        if request.method == "tab.list" {
            return Ok(Some(self.other_tabs(own)));
        }
        let name = p["tab"].as_str().unwrap_or_default();
        let tab = self.calls.names.find(name).map_err(|e| {
            let others = self.open_tabs().into_iter().filter(|line| line.tab != own);
            let open: Vec<String> = others.map(|line| line.handle).collect();
            let open = match open.is_empty() {
                true => "no other agent tab is open".to_string(),
                false => format!("open now: {}", open.join(", ")),
            };
            ApiError::not_found(format!("{e} ({open})"))
        })?;
        if request.method == "tab.read" {
            let much = match (p["all"] == true, p["turns"].as_u64()) {
                (true, _) => Much::All,
                (_, Some(n)) => Much::Turns(u32::try_from(n).unwrap_or(u32::MAX).max(1)),
                _ => Much::default(),
            };
            let slot = (self.agents.slot(tab))
                .ok_or_else(|| ApiError::unavailable("that tab isn't ready yet"))?;
            let text = transcript::read(slot.view.read(cx).chat_lines(), much);
            return Ok(Some(json!({ "text": text })));
        }
        self.ask_tab(own, tab, request, conn, cx)?;
        Ok(None)
    }

    /// `own`'s call of `target`: refused, or in line for it, and answered when it ends or its wait runs out.
    fn ask_tab(
        &mut self,
        own: TabId,
        target: TabId,
        request: &Request,
        conn: &Conn,
        cx: &mut Context<Self>,
    ) -> Result<(), ApiError> {
        let p = &request.params;
        let message = (p["message"].as_str())
            .filter(|m| !m.trim().is_empty())
            .ok_or_else(|| ApiError::bad_request("message is required"))?;
        if message.chars().nth(MAX_CHARS).is_some() {
            return Err(ApiError::bad_request(format!(
                "the message is over {MAX_CHARS} characters; put the long part in a file and say where it is"
            )));
        }
        let limit = longest_wait(request)
            .ok_or_else(|| ApiError::bad_request("wait is required, in seconds"))?;
        if !self.agents.slot(target).is_some_and(|s| s.attachable) {
            return Err(ApiError::unavailable("that tab's agent can't run"));
        }
        let id = (self.calls.calls.ask(own, target, message.to_string()))
            .map_err(|r| ApiError::refused(r.words(|tab| self.calls.name(tab))))?;
        let limit = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(limit).await;
            this.update(cx, |this, _| this.call_waited_out(id)).ok();
        });
        let waiter = Waiter {
            conn: conn.clone(),
            request: request.id,
            target: self.calls.name(target),
            _limit: limit,
        };
        self.calls.waiters.insert(id, waiter);
        self.deliver(target, cx);
        Ok(())
    }

    /// The other agent tabs, as `list_tabs` tells them.
    fn other_tabs(&self, own: TabId) -> Value {
        let others = self.open_tabs().into_iter().filter(|line| line.tab != own);
        let tabs: Vec<Value> = others
            .map(|line| {
                json!({
                    "handle": line.handle,
                    "agent": line.agent.as_ref(),
                    "status": line.status.as_str(),
                    "folder": line.folder,
                    "title": line.title,
                })
            })
            .collect();
        json!({ "tabs": tabs })
    }
}
