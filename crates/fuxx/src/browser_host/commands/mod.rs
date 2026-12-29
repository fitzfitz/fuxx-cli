//! Agents' `browser.*`: `fuxx browser open` uses the agent's workspace's browser tab (the most recently used, if it has
//! several), else splits the agent's pane to the right with a new one; it never moves the person's focus. Every other
//! command acts on that tab, and fails when there is none. Each is checked at once, then answered from a GPUI task once
//! the page has loaded or answered, each wait with its time limit, so the UI thread never waits for a page. Agents don't
//! reach popped-out windows. `caller` is who asks and where its browser goes, `run` a command on its page.
//! Must not: parse a command (`fuxx_browser::command`) or place a tab (`pages`).

use fuxx_browser::address::normalize_url;
use fuxx_browser::command::{BrowserCommand, Step};
use fuxx_browser_ui::engine::Engine;
use fuxx_browser_ui::state::BrowserPlace;
use fuxx_ui::platform::web_answer::CLOSED;
use fuxx_wire::scripting::{self as api, ApiError, Request};
use fuxx_workspace::model::TabId;
use gpui::{App, Context, Task, Window};
use serde_json::{Value, json};

use crate::api_server::Conn;
use crate::workspace::Workspace;

mod caller;
mod run;

pub(crate) use caller::Caller;
use run::TabPage;

/// The page has no comment `number`.
fn no_comment(number: u32) -> ApiError {
    ApiError::not_found(format!("no comment {number} on this page"))
}

/// The workspace has no `n`th browser tab.
fn no_tab(n: usize) -> ApiError {
    ApiError::not_found(format!("no browser tab {n} (see tabs)"))
}

/// A command's answer: now, or once the page has loaded or answered.
pub(crate) enum Answered {
    Now(Value),
    Later(Task<Result<Value, ApiError>>),
}

impl Workspace {
    /// A `browser.*` request for the target session (by default the caller's); `None`: it replies to `conn` later.
    pub(crate) fn browser_request(
        &mut self,
        request: &Request,
        conn: &Conn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, ApiError> {
        // Its own words before whose browser it is.
        let step = Step::parse(&request.method, &request.params)?;
        let index = self.target_index(&request.params, "target")?;
        let caller = Caller::Terminal(self.sessions.items()[index].id);
        match self.browser_step(caller, step, window, cx)? {
            Answered::Now(value) => Ok(Some(value)),
            Answered::Later(answer) => {
                let (conn, id) = (conn.clone(), request.id);
                cx.spawn(async move |_, _| conn.send_line(&api::reply(id, answer.await)))
                    .detach();
                Ok(None)
            }
        }
    }

    /// `step` on the browser tab of `caller`'s workspace (`caller::place`). A workspace with no browser tab is answered now,
    /// as are `url`, `tabs`, `close` and `comments`.
    pub(crate) fn browser_step(
        &mut self,
        caller: Caller,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Answered, ApiError> {
        let none = || caller.no_browser();
        let place = caller.place(&self.model, |t| self.browser_used(t, cx));
        if let Some(BrowserPlace::Reuse(tab)) = place
            && !step.command.goes_on_while_asked()
            && let Some(asked) = self.tab_page(tab, cx).and_then(|p| p.dialog())
        {
            return Err(ApiError::refused(asked.text()));
        }
        let tab = match (&step.command, place) {
            (BrowserCommand::Open { url }, Some(_)) => {
                let url = normalize_url(url).map_err(ApiError::bad_request)?;
                let (ws, pane) = caller.seat(&self.model).ok_or_else(none)?;
                self.browser_in(ws, pane, &url, false, window, cx)
                    .ok_or_else(|| ApiError::refused("the browser tab couldn't be opened"))?
            }
            (BrowserCommand::NewTab { url }, Some(_)) => {
                let url = (url.as_deref().map(normalize_url).transpose())
                    .map_err(ApiError::bad_request)?;
                let (ws, pane) = caller.seat(&self.model).ok_or_else(none)?;
                self.another_browser_tab(ws, pane, url.as_deref(), window, cx)
                    .ok_or_else(|| ApiError::refused("the browser tab couldn't be opened"))?
            }
            (BrowserCommand::Tabs, Some(place)) => {
                let used = match place {
                    BrowserPlace::Reuse(tab) => Some(tab),
                    BrowserPlace::Split(_) => None,
                };
                return Ok(Answered::Now(self.listed_tabs(caller, used, cx)));
            }
            (BrowserCommand::Tab { n }, Some(_)) => {
                let tabs = caller.browser_tabs(&self.model);
                *tabs.get(n - 1).ok_or_else(|| no_tab(*n))?
            }
            (_, Some(BrowserPlace::Reuse(tab))) => tab,
            _ => return Err(none()),
        };
        self.use_browser_tab(tab, cx);
        let page = || {
            let page = self.tab_page(tab, cx);
            page.map(|p| p.state())
                .ok_or_else(|| ApiError::refused(CLOSED))
        };
        if step.expect_url.is_some() {
            step.expects(&page()?.url).map_err(ApiError::refused)?;
        }
        match &step.command {
            BrowserCommand::Url
            | BrowserCommand::Tab { .. }
            | BrowserCommand::NewTab { url: None } => {
                // A tab just made, or not shown since the start, may have no page yet.
                let state = match (page(), &step.command) {
                    (Err(e), BrowserCommand::Url) => return Err(e),
                    (state, _) => state.ok(),
                };
                return Ok(Answered::Now(json!({
                    "url": state.as_ref().map_or("", |s| &s.url),
                    "title": state.as_ref().map_or("", |s| &s.title),
                    "loading": state.as_ref().is_some_and(|s| s.loading),
                })));
            }
            BrowserCommand::Close => {
                // An agent's: the person's focus stays where it is.
                self.close_browser_tab(tab, window, cx);
                return Ok(Answered::Now(json!({})));
            }
            BrowserCommand::Comments { resolve } => {
                return self.page_comments(tab, *resolve, cx).map(Answered::Now);
            }
            _ => {}
        }
        let page = TabPage::new(tab, caller, cx);
        Ok(Answered::Later(
            cx.spawn(async move |_, _| page.run(step.command).await),
        ))
    }

    /// The browser tabs of `caller`'s workspace, in reading order; `used` is the one its commands go to.
    fn listed_tabs(&self, caller: Caller, used: Option<TabId>, cx: &App) -> Value {
        let tabs = caller.browser_tabs(&self.model).into_iter().zip(1..);
        let listed = tabs.map(|(tab, n)| {
            let view = self.browser_tab(tab).map(|v| v.read(cx));
            json!({
                "n": n,
                "url": view.map_or("", |v| &v.bar_state().url),
                "title": view.map(|v| v.title()).unwrap_or_default(),
                "used": used == Some(tab),
            })
        });
        json!({ "tabs": listed.collect::<Vec<_>>() })
    }

    /// The unsent comments of the page browser tab `tab` shows, once `resolve` is taken away.
    fn page_comments(
        &self,
        tab: TabId,
        resolve: Option<u32>,
        cx: &mut App,
    ) -> Result<Value, ApiError> {
        let view = self
            .browser_tab(tab)
            .ok_or_else(|| ApiError::refused(CLOSED))?;
        if let Some(number) = resolve
            && !view.update(cx, |view, cx| view.resolve(number, cx))
        {
            return Err(no_comment(number));
        }
        Ok(json!({ "comments": view.read(cx).listed() }))
    }

    /// Browser tab `tab`'s page, if it has one.
    fn tab_page<'a>(&'a self, tab: TabId, cx: &'a App) -> Option<&'a dyn Engine> {
        self.browser_tab(tab)?.read(cx).page()
    }
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
