//! Agents' `browser.*`: `fuxx browser open` uses the agent's workspace's browser tab (the most recently used, if it has
//! several), else splits the agent's pane to the right with a new one; it never moves the person's focus. Every other
//! command acts on that tab, and fails when there is none. Each is checked at once, then answered from a GPUI task once
//! the page has loaded or answered, each wait with its time limit, so the UI thread never waits for a page. Agents don't
//! reach popped-out windows. Must not: parse a command (`fuxx_browser::command`) or place a tab (`pages`).

use fuxx_browser::command::{BrowserCommand, action_answer, screenshot_file};
use fuxx_terminal_ui::layout::TerminalLayout;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{App, AsyncApp, BackgroundExecutor, Context, WeakEntity, Window, prelude::*};
use serde_json::{Value, json};

use crate::api_server::Conn;
use crate::workspace::Workspace;
use fuxx_browser::address::normalize_url;
use fuxx_browser::drive::{self, Act, Script};
use fuxx_browser::scripts::Snapshot;
use fuxx_browser_ui::engine::{Engine, World, settled};
use fuxx_browser_ui::state::BrowserPlace;
use fuxx_ui::platform::web_answer::{CLOSED, didnt_answer, within};
use fuxx_wire::scripting::{self as api, ApiError, Request};
use fuxx_workspace::model::TabId;

use super::tab_item::agent_place;

/// How often `open`, `back` and `reload` look at the page.
const BROWSER_POLL: Duration = Duration::from_millis(200);
/// How long `open`, `back` and `reload` wait for the page to load.
const LOAD_LIMIT: Duration = Duration::from_secs(30);
/// How long a script (`eval`, and fuxx's own) or a screenshot may take.
const SCRIPT_LIMIT: Duration = Duration::from_secs(10);

/// The error every browser command but `open` answers when the agent's workspace has no
/// browser tab.
fn no_browser(session: u64) -> ApiError {
    ApiError::not_found(format!(
        "no browser for s{session} (fuxx browser open URL first)"
    ))
}

/// The page has no comment `number`.
fn no_comment(number: u32) -> ApiError {
    ApiError::not_found(format!("no comment {number} on this page"))
}

/// A page's own error as the reply's: a time limit passed is `timeout`, the rest `refused`.
fn page_error(message: String) -> ApiError {
    if message.starts_with("the page didn't answer") {
        ApiError::timeout(message)
    } else {
        ApiError::refused(message)
    }
}

impl Workspace {
    /// A `browser.*` request for the target session (by default the caller's), on its
    /// workspace's browser tab (`agent_place`). Bad parameters and a workspace with no browser
    /// tab are answered now, as are `url`, `close` and `comments`; the rest (`None`) reply to `conn` from a
    /// GPUI task once the page has loaded or answered.
    pub(crate) fn browser_request(
        &mut self,
        request: &Request,
        conn: &Conn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, ApiError> {
        let p = &request.params;
        let command = BrowserCommand::parse(&request.method, p)?;
        let index = self.target_index(p, "target")?;
        let session = self.sessions.items()[index].id;
        let place = agent_place(&self.model, session, |t| self.browser_used(t, cx));
        let tab = match (&command, place) {
            (BrowserCommand::Open { url }, Some(_)) => {
                let url = normalize_url(url).map_err(ApiError::bad_request)?;
                let (ws, pane) = self
                    .model
                    .terminal_tab(session)
                    .and_then(|t| self.model.locate(t))
                    .ok_or_else(|| no_browser(session))?;
                self.browser_in(ws, pane, &url, false, window, cx)
                    .ok_or_else(|| ApiError::refused("the browser tab couldn't be opened"))?
            }
            (_, Some(BrowserPlace::Reuse(tab))) => {
                self.use_browser_tab(tab, cx);
                tab
            }
            _ => return Err(no_browser(session)),
        };
        match &command {
            BrowserCommand::Url => {
                let state = self
                    .tab_page(tab, cx)
                    .map(|p| p.state())
                    .ok_or_else(|| ApiError::refused(CLOSED))?;
                return Ok(Some(json!({
                    "url": state.url,
                    "title": state.title,
                    "loading": state.loading,
                })));
            }
            BrowserCommand::Close => {
                // An agent's: the person's focus stays where it is.
                self.close_browser_tab(tab, window, cx);
                return Ok(Some(json!({})));
            }
            BrowserCommand::Comments { resolve } => {
                return self.page_comments(tab, *resolve, cx).map(Some);
            }
            _ => {}
        }
        let (conn, id) = (conn.clone(), request.id);
        cx.spawn(async move |this, cx| {
            let page = TabPage {
                workspace: this,
                tab,
                session,
                executor: cx.background_executor().clone(),
            };
            let result = page.run(command, cx).await;
            conn.send_line(&api::reply(id, result));
        })
        .detach();
        Ok(None)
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

/// An agent's browser tab, as a command running in a GPUI task reaches it: one gone meanwhile
/// (its tab closed or popped out) answers `browser closed`.
struct TabPage {
    workspace: WeakEntity<Workspace>,
    tab: TabId,
    /// The agent's terminal (screenshots are named after it).
    session: u64,
    executor: BackgroundExecutor,
}

impl TabPage {
    /// `command`'s reply (`url`, `close` and `comments` are answered before any task).
    async fn run(&self, command: BrowserCommand, cx: &mut AsyncApp) -> Result<Value, ApiError> {
        match command {
            // `browser_request` has started the load.
            BrowserCommand::Open { .. } => self.loaded(cx).await,
            BrowserCommand::Back => {
                self.with(cx, |p| p.back())?;
                self.loaded(cx).await
            }
            BrowserCommand::Reload => {
                self.with(cx, |p| p.reload())?;
                self.loaded(cx).await
            }
            BrowserCommand::Snapshot => {
                let value = self.script(cx, drive::outline()).await?;
                let snapshot: Snapshot = serde_json::from_value(value).map_err(|e| {
                    ApiError::refused(format!("the page's snapshot didn't parse ({e})"))
                })?;
                Ok(json!(snapshot))
            }
            BrowserCommand::Click { r#ref } => self.act(cx, &Act::Click(r#ref)).await,
            BrowserCommand::Fill { r#ref, text } => self.act(cx, &Act::Fill(r#ref, text)).await,
            BrowserCommand::Press { key } => self.act(cx, &Act::Press(key)).await,
            BrowserCommand::Read => {
                let text = self.script(cx, drive::read()).await?;
                Ok(json!({ "text": text }))
            }
            BrowserCommand::Eval { js } => {
                let answer = self.with(cx, |p| p.eval(&js))?;
                let value = within(answer, SCRIPT_LIMIT, &self.executor)
                    .await
                    .map_err(page_error)?;
                Ok(json!({ "value": value }))
            }
            BrowserCommand::Wait {
                text,
                selector,
                limit,
            } => {
                let check = drive::shows(text.as_deref(), selector.as_deref());
                self.shows(cx, check, limit).await
            }
            BrowserCommand::Screenshot { path } => self.screenshot(cx, path).await,
            BrowserCommand::Url | BrowserCommand::Close | BrowserCommand::Comments { .. } => {
                unreachable!("answered in browser_request")
            }
        }
    }

    /// `f` of the tab's page, if it is still there.
    fn with<R>(&self, cx: &AsyncApp, f: impl FnOnce(&dyn Engine) -> R) -> Result<R, ApiError> {
        self.workspace
            .read_with(cx, |this, cx| this.tab_page(self.tab, cx).map(f))
            .ok()
            .flatten()
            .ok_or_else(|| ApiError::refused(CLOSED))
    }

    /// The value of a script in fuxx's own world (run once, never retried), within the script limit.
    async fn script(&self, cx: &AsyncApp, script: Script) -> Result<Value, ApiError> {
        let answer = self.with(cx, |p| p.call(World::Fuxx, &script.body, &script.args))?;
        within(answer, SCRIPT_LIMIT, &self.executor)
            .await
            .map_err(page_error)
    }

    /// `{}` once the page has done it.
    async fn act(&self, cx: &AsyncApp, act: &Act) -> Result<Value, ApiError> {
        let answer = self.script(cx, drive::act(act)).await?;
        action_answer(&answer).map_err(ApiError::refused)?;
        Ok(json!({}))
    }

    /// The address and title once the page has loaded (looked at every 200 ms, for at most
    /// 30 s), or why it didn't.
    async fn loaded(&self, cx: &AsyncApp) -> Result<Value, ApiError> {
        let deadline = Instant::now() + LOAD_LIMIT;
        loop {
            self.executor.timer(BROWSER_POLL).await;
            if let Some(reply) = settled(&self.with(cx, |p| p.state())?) {
                return reply;
            }
            if Instant::now() >= deadline {
                return Err(ApiError::timeout(didnt_answer(LOAD_LIMIT)));
            }
        }
    }

    /// `{}` once the wait script `check` answers true (asked every 200 ms, for at most
    /// `limit`); its error (a bad selector) at once.
    async fn shows(
        &self,
        cx: &AsyncApp,
        check: Script,
        limit: Duration,
    ) -> Result<Value, ApiError> {
        let deadline = Instant::now() + limit;
        loop {
            if self.script(cx, check.clone()).await? == json!(true) {
                return Ok(json!({}));
            }
            if Instant::now() >= deadline {
                return Err(ApiError::timeout("timed out waiting"));
            }
            self.executor.timer(BROWSER_POLL).await;
        }
    }

    /// A PNG of the page, written to `path` (or a new temp file) off the UI thread; its path.
    async fn screenshot(&self, cx: &AsyncApp, path: Option<PathBuf>) -> Result<Value, ApiError> {
        let answer = self.with(cx, |p| p.screenshot(None))?;
        let png = within(answer, SCRIPT_LIMIT, &self.executor)
            .await
            .map_err(page_error)?;
        let path = path.unwrap_or_else(|| {
            screenshot_file(
                &std::env::temp_dir(),
                self.session,
                fuxx_base::clock::now_unix_ms(),
            )
        });
        let file = path.clone();
        cx.background_spawn(async move { std::fs::write(file, png) })
            .await
            .map_err(|e| ApiError::refused(format!("couldn't write {}: {e}", path.display())))?;
        Ok(json!({ "path": path.display().to_string() }))
    }
}

#[cfg(test)]
#[path = "commands_tests.rs"]
mod tests;
