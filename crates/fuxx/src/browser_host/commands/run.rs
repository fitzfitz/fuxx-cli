//! A `browser.*` command on its tab's page, in a GPUI task; what acts goes through `fuxx_browser_ui::steps`.
//! Must not: hold the UI thread for a page, or read one there.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use fuxx_browser::command::{BrowserCommand, screenshot_file};
use fuxx_browser::drive::{self, Act, Cursor, Driver, Script, Seen, Upload};
use fuxx_browser::scripts::Snapshot;
use fuxx_browser_ui::engine::{Engine, settled};
use fuxx_browser_ui::steps::{Asked, Reach, Steps};
use fuxx_browser_ui::tab::{BrowserTab, Read};
use fuxx_ui::platform::web_answer::{CLOSED, didnt_answer};
use fuxx_wire::scripting::ApiError;
use fuxx_workspace::model::TabId;
use gpui::{AsyncApp, BackgroundExecutor, Context, Entity, WeakEntity};
use serde_json::{Value, json};

use super::Caller;
use crate::api_server::Conn;
use crate::workspace::Workspace;

/// How often `open`, `back` and `reload` look at the page.
const BROWSER_POLL: Duration = Duration::from_millis(200);
/// How long `open`, `back` and `reload` wait for the page to load.
const LOAD_LIMIT: Duration = Duration::from_secs(30);
/// An agent's browser tab, as a command running in a GPUI task reaches it: one gone meanwhile
/// (its tab closed or popped out) answers `browser closed`.
pub(super) struct TabPage {
    workspace: WeakEntity<Workspace>,
    tab: TabId,
    caller: Caller,
    /// The caller's tab: whose reading of the console this is.
    reader: u64,
    /// Who asked, when the person can take the page over from them.
    by: Option<Asked>,
    /// Who waits for the answer.
    conn: Option<Conn>,
    cx: AsyncApp,
    executor: BackgroundExecutor,
}

impl Reach for TabPage {
    fn page<R>(&self, f: impl FnOnce(&dyn Engine) -> R) -> Result<R, ApiError> {
        self.view(|v| v.page().map(f))?
            .ok_or_else(|| ApiError::refused(CLOSED))
    }

    fn keep(&self, before: Option<Seen>) {
        // A tab closed meanwhile has nothing to keep.
        let _ = self.view(|v| v.heard().before.replace(before));
    }

    fn kept(&self) -> Option<Seen> {
        self.view(|v| v.heard().before.take()).ok().flatten()
    }

    fn driver<R>(&self, f: impl FnOnce(&mut Driver) -> R) -> Result<R, ApiError> {
        let mut cx = self.cx.clone();
        self.workspace
            .update(&mut cx, |this, cx| {
                let view = this.browser_tab(self.tab)?.clone();
                Some(view.update(cx, |view, cx| view.driver(f, cx)))
            })
            .ok()
            .flatten()
            .ok_or_else(|| ApiError::refused(CLOSED))
    }

    fn given_up(&self) -> bool {
        self.conn.as_ref().is_some_and(Conn::peer_gone)
    }
}

impl TabPage {
    pub(super) fn new(
        tab: TabId,
        caller: Caller,
        reader: u64,
        by: Option<Asked>,
        cx: &Context<Workspace>,
    ) -> Self {
        Self {
            workspace: cx.weak_entity(),
            tab,
            caller,
            reader,
            by,
            conn: None,
            cx: cx.to_async(),
            executor: cx.background_executor().clone(),
        }
    }

    pub(super) fn asked_by(mut self, conn: &Conn) -> Self {
        self.conn = Some(conn.clone());
        self
    }

    /// Until who asked may use the page.
    pub(super) async fn turn(&self) -> Result<(), ApiError> {
        self.steps().turn().await
    }

    /// How far the caller has read, and that it has read on (`f`).
    fn read(&self, f: impl FnOnce(&mut Read)) -> Result<Read, ApiError> {
        self.view(|v| {
            let mut all = v.heard().read.borrow_mut();
            let read = all.entry(self.reader).or_default();
            f(read);
            *read
        })
    }

    /// `command`'s reply; what needs no waiting has been answered in `browser_step`.
    /// `cursor` shows what it acts on.
    pub(super) async fn run(
        &self,
        command: BrowserCommand,
        cursor: &Cursor,
    ) -> Result<Value, ApiError> {
        match command {
            // `browser_step` has started the load.
            BrowserCommand::Open { .. } | BrowserCommand::NewTab { .. } => self.loaded().await,
            BrowserCommand::Back => {
                self.page(|p| p.back())?;
                self.loaded().await
            }
            BrowserCommand::Reload => {
                self.page(|p| p.reload())?;
                self.loaded().await
            }
            BrowserCommand::Snapshot => {
                let value = self.steps().script(drive::outline()).await?;
                let snapshot: Snapshot = serde_json::from_value(value).map_err(|e| {
                    ApiError::refused(format!("the page's snapshot didn't parse ({e})"))
                })?;
                Ok(json!(snapshot))
            }
            BrowserCommand::Act(act) => Ok(json!(self.steps().act(act, cursor).await?)),
            BrowserCommand::Upload { r#ref, path } => {
                let file = self
                    .executor
                    .spawn(async move { Upload::read(&path) })
                    .await
                    .map_err(ApiError::refused)?;
                let act = Act::Upload(r#ref, file);
                Ok(json!(self.steps().act(act, cursor).await?))
            }
            BrowserCommand::Find(by) => {
                let found = self.steps().script(drive::find(&by)).await?;
                Ok(json!({ "found": found }))
            }
            BrowserCommand::Highlight(on) => {
                self.steps().point(cursor, Some(&on), true).await?;
                Ok(json!({}))
            }
            BrowserCommand::Console => {
                let seen = self.read(|_| ())?.console;
                let new = self.steps().recorded(seen).await?;
                self.read(|r| r.console = new.last)?;
                Ok(json!({ "lines": new.console }))
            }
            BrowserCommand::Network { n: None } => {
                let seen = self.read(|_| ())?.requests;
                let (last, requests) = match self.page(|p| p.requests(seen))? {
                    Some(told) => told,
                    None => {
                        let new = self.steps().recorded(seen).await?;
                        (new.last, new.requests)
                    }
                };
                self.read(|r| r.requests = last)?;
                Ok(json!({ "requests": requests }))
            }
            BrowserCommand::Network { n: Some(n) } => {
                let answer = self.page(|p| p.request(n))?;
                let request = self.steps().answered(answer).await?;
                Ok(json!({ "request": request }))
            }
            BrowserCommand::Device(device) => {
                let answer = self.page(|p| p.device(device))?;
                let device = self.steps().answered(answer).await?;
                Ok(json!({ "device": device }))
            }
            BrowserCommand::Dialog(reply) => Ok(json!(self.steps().reply(reply).await?)),
            BrowserCommand::Read => {
                let text = self.steps().script(drive::read()).await?;
                Ok(json!({ "text": text }))
            }
            BrowserCommand::Eval { js } => {
                let answer = self.page(|p| p.eval(&js))?;
                let value = self.steps().answered(answer).await?;
                Ok(json!({ "value": value }))
            }
            BrowserCommand::Wait {
                text,
                selector,
                limit,
            } => {
                let check = drive::shows(text.as_deref(), selector.as_deref());
                self.shows(check, limit).await
            }
            BrowserCommand::Screenshot { path } => self.screenshot(path).await,
            BrowserCommand::Url
            | BrowserCommand::Tabs
            | BrowserCommand::Tab { .. }
            | BrowserCommand::Close
            | BrowserCommand::Cdp
            | BrowserCommand::Comments { .. } => unreachable!("answered in browser_step"),
        }
    }

    /// `f` of the tab's view, if it is still there.
    fn view<R>(&self, f: impl FnOnce(&BrowserTab) -> R) -> Result<R, ApiError> {
        self.workspace
            .read_with(&self.cx, |this, cx| {
                let view: Option<&Entity<BrowserTab>> = this.browser_tab(self.tab);
                view.map(|v| f(v.read(cx)))
            })
            .ok()
            .flatten()
            .ok_or_else(|| ApiError::refused(CLOSED))
    }

    fn steps(&self) -> Steps<'_, Self> {
        Steps {
            page: self,
            executor: &self.executor,
            by: self.by.as_ref(),
        }
    }

    /// The address and title once the page has loaded (looked at every 200 ms, for at most
    /// 30 s), or why it didn't.
    async fn loaded(&self) -> Result<Value, ApiError> {
        let deadline = Instant::now() + LOAD_LIMIT;
        loop {
            self.executor.timer(BROWSER_POLL).await;
            // One that asks something as it loads waits for the answer.
            self.steps().free()?;
            if let Some(reply) = settled(&self.page(|p| p.state())?) {
                return reply;
            }
            if Instant::now() >= deadline {
                return Err(ApiError::timeout(didnt_answer(LOAD_LIMIT)));
            }
        }
    }

    /// `{}` once the wait script `check` answers true (asked every 200 ms, for at most
    /// `limit`); its error (a bad selector) at once.
    async fn shows(&self, check: Script, limit: Duration) -> Result<Value, ApiError> {
        let deadline = Instant::now() + limit;
        loop {
            if self.steps().script(check.clone()).await? == json!(true) {
                return Ok(json!({}));
            }
            if Instant::now() >= deadline {
                return Err(ApiError::timeout("timed out waiting"));
            }
            self.executor.timer(BROWSER_POLL).await;
        }
    }

    /// A PNG of the page, written to `path` (or a new temp file) off the UI thread; its path.
    async fn screenshot(&self, path: Option<PathBuf>) -> Result<Value, ApiError> {
        let answer = self.page(|p| p.screenshot(None))?;
        let png = self.steps().answered(answer).await?;
        let path = path.unwrap_or_else(|| {
            screenshot_file(
                &std::env::temp_dir(),
                &self.caller.name(),
                fuxx_base::clock::now_unix_ms(),
            )
        });
        let file = path.clone();
        self.executor
            .spawn(async move { std::fs::write(file, png) })
            .await
            .map_err(|e| ApiError::refused(format!("couldn't write {}: {e}", path.display())))?;
        Ok(json!({ "path": path.display().to_string() }))
    }
}
