//! Agents' `browser.*`: `fuxx browser open` uses the agent's workspace's browser tab (the most recently used, if it has
//! several), else splits the agent's pane to the right with a new one; it never moves the person's focus. Every other
//! command acts on that tab, and fails when there is none. Each is checked at once, then answered from a GPUI task once
//! the page has loaded or answered, each wait with its time limit, so the UI thread never waits for a page. Agents don't
//! reach popped-out windows. `caller` is who asks and where its browser goes, `run` a command on its page,
//! `doing` what an agent does between its commands.
//! Must not: parse a command (`fuxx_browser::command`) or place a tab (`pages`).

use std::rc::Rc;
use std::time::{Duration, Instant};

use futures::future::{self, Either};

use fuxx_agent::providers;
use fuxx_browser::address::normalize_url;
use fuxx_browser::command::{BrowserCommand, Step};
use fuxx_browser::drive::{Mark, Who};
use fuxx_browser_ui::engine::Engine;
use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_browser_ui::state::BrowserPlace;
use fuxx_browser_ui::steps::Asked;
use fuxx_browser_ui::tab::{Agent, MARK};
use fuxx_term::status::Status;
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::platform::web_answer::CLOSED;
use fuxx_ui::settings::Setting;
use fuxx_ui::theme::ActiveTheme;
use fuxx_wire::scripting::{self as api, ApiError, Request};
use fuxx_workspace::model::TabId;
use gpui::{App, BackgroundExecutor, Context, IntoElement, Task, Window};
use serde_json::{Value, json};

use crate::agent_tab::tab_item::AgentData;
use crate::api_server::Conn;
use crate::logos::LogoArt;
use crate::tab_calls::longest_wait;
use crate::workspace::Workspace;
use crate::workspace_agent::{UNKNOWN_RGB, agent_mark, provider_look};

mod caller;
mod doing;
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

/// An agent of `provider` in tab `id`, as a browser tab draws it.
pub(crate) fn provider_agent(id: u64, provider: &str, turns: bool) -> Agent {
    let (label, badge, rgb) = provider_look(provider);
    let logo = providers::by_name(provider).and_then(|p| p.info().logo);
    let drawn = logo.and_then(LogoArt::mark);
    let provider = provider.to_string();
    Agent {
        who: Who {
            id,
            name: label.to_string(),
            turns,
            thinks: true,
        },
        drawn: drawn.unwrap_or_else(|| Mark::letters(badge, rgb)),
        mark: Rc::new(move |cx| agent_mark(&provider, MARK, cx)),
    }
}

/// Whether an agent tab opened now gets the browser tools.
pub(crate) fn tools_in_agent_tabs(cx: &App) -> bool {
    BrowserSettings::get(cx).agent_tools
}

/// A command's answer: now, or once the page has loaded or answered.
pub(crate) enum Answered {
    Now(Value),
    Later(Task<Result<Value, ApiError>>),
}

/// `answer`, or once the caller waits no longer (`limit`) that it isn't there: a step still held is then never done.
async fn in_time(
    answer: Task<Result<Value, ApiError>>,
    limit: Option<Duration>,
    executor: &BackgroundExecutor,
) -> Result<Value, ApiError> {
    let Some(limit) = limit else {
        return answer.await;
    };
    match future::select(answer, executor.timer(limit)).await {
        Either::Left((answer, _)) => answer,
        Either::Right(_) => Err(ApiError::timeout(format!(
            "no answer within {} s, as long as you may wait: look at the page, then try again (if the user has it, ask \
             them to give it back)",
            limit.as_secs()
        ))),
    }
}

impl Workspace {
    /// A `browser.*` request for the agent tab whose tool it is, else for the target session (by default the caller's);
    /// `None`: it replies to `conn` later.
    pub(crate) fn browser_request(
        &mut self,
        request: &Request,
        conn: &Conn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Option<Value>, ApiError> {
        // Its own words before whose browser it is.
        let step = Step::parse(&request.method, &request.params)?;
        let caller = if api::of_a_tab(request) {
            Caller::AgentTab(self.calls.asker(request)?)
        } else {
            let index = self.target_index(&request.params, "target")?;
            Caller::Terminal(self.sessions.items()[index].id)
        };
        let limit = longest_wait(request);
        let answered = self.browser_step(caller, step, conn, window, cx);
        let answered = answered.inspect_err(|e| self.agent_hears(caller, Err(&e.message), cx))?;
        match answered {
            Answered::Now(value) => {
                self.agent_answered(caller, cx);
                Ok(Some(value))
            }
            Answered::Later(answer) => {
                let (conn, id) = (conn.clone(), request.id);
                let executor = cx.background_executor().clone();
                cx.spawn(async move |this, cx| {
                    let answer = in_time(answer, limit, &executor).await;
                    // The window is gone: so is its page.
                    let _ = this.update(cx, |this, cx| {
                        let words = answer.as_ref().map_err(|e| e.message.as_str());
                        this.agent_hears(caller, words, cx);
                        this.agent_answered(caller, cx);
                    });
                    conn.send_line(&api::reply(id, answer))
                })
                .detach();
                Ok(None)
            }
        }
    }

    /// `caller` gets `answer`: it may answer what its page asks if that says so (`page_asks`).
    fn agent_hears(&self, caller: Caller, answer: Result<&Value, &str>, cx: &App) {
        let place = caller.place(&self.model, |t| self.browser_used(t, cx));
        if let Some(BrowserPlace::Reuse(tab)) = place
            && let (Some(who), Some(view)) = (caller.tab(&self.model), self.browser_tab(tab))
            && let Some(asked) = self.tab_page(tab, cx).and_then(|p| p.dialog())
        {
            let told = &view.read(cx).heard().told;
            told.borrow_mut().hears(who.0, &asked, answer);
        }
    }

    /// Why `command` isn't done on browser tab `tab` now: its page asks something, and `command` would wait for the answer, or
    /// is the answer to another question than the one there.
    fn page_asks(
        &self,
        caller: Caller,
        command: &BrowserCommand,
        tab: TabId,
        cx: &App,
    ) -> Option<ApiError> {
        let asked = self.tab_page(tab, cx)?.dialog()?;
        let answers = matches!(command, BrowserCommand::Dialog(_));
        let known = || {
            let told = &self.browser_tab(tab)?.read(cx).heard().told;
            Some(told.borrow().knows(caller.tab(&self.model)?.0, &asked))
        };
        let goes = command.goes_on_while_asked() && (!answers || known() == Some(true));
        (!goes).then(|| ApiError::refused(asked.refusal()))
    }

    /// `step` on the browser tab of `caller`'s workspace (`caller::place`), as asked by `conn`. One that uses the page waits
    /// first while the person has it (`fuxx_browser_ui::steps::Steps::turn`).
    pub(crate) fn browser_step(
        &mut self,
        caller: Caller,
        step: Step,
        conn: &Conn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Answered, ApiError> {
        // A tab waits for its Chrome as fuxx starts, and gets its page with the next frame: a minimized window has none.
        self.ensure_browser_pages(cx);
        let place = caller.place(&self.model, |t| self.browser_used(t, cx));
        let Some(BrowserPlace::Reuse(tab)) = place.filter(|_| step.command.uses()) else {
            return self.browser_step_now(caller, step, place, None, window, cx);
        };
        let (Some(agent), Some(view)) = (self.browser_agent(caller), self.browser_tab(tab)) else {
            return self.browser_step_now(caller, step, place, None, window, cx);
        };
        let by = Some(Asked {
            who: agent.who.clone(),
            at: Instant::now(),
        });
        let reader = agent.who.id;
        view.clone().update(cx, |view, _| view.meet_agent(agent));
        let page = TabPage::new(tab, caller, reader, by.clone(), cx).asked_by(conn);
        Ok(Answered::Later(cx.spawn_in(
            window,
            async move |this, cx| {
                page.turn().await?;
                let answered = this.update_in(cx, |this, window, cx| {
                    this.browser_step_now(caller, step, place, by, window, cx)
                });
                match answered.map_err(|_| ApiError::refused(CLOSED))?? {
                    Answered::Now(value) => Ok(value),
                    Answered::Later(answer) => answer.await,
                }
            },
        )))
    }

    /// `caller` as its browser tab draws it: its agent, else the terminal it runs in.
    fn browser_agent(&self, caller: Caller) -> Option<Agent> {
        let id = caller.tab(&self.model)?.0;
        let session = match caller {
            Caller::Terminal(session) => session,
            Caller::AgentTab(tab) => {
                let data = self.model.data_of::<AgentData>(tab)?;
                return Some(provider_agent(id, &data.provider, true));
            }
        };
        let Some(provider) = self.programs.agent(session).map(str::to_string) else {
            let who = Who {
                id,
                name: format!("Terminal {}", caller.name()),
                turns: false,
                thinks: false,
            };
            return Some(Agent {
                who,
                drawn: Mark::letters(">_", UNKNOWN_RGB),
                mark: Rc::new(|cx| {
                    glyph_sized(Icon::Terminal, cx.theme().ui().text_dim, MARK).into_any_element()
                }),
            });
        };
        // Its terminal says when it is done, if it says that it works.
        let session = self.sessions.items().iter().find(|s| s.id == session);
        let told = session.is_some_and(|s| s.standing.status == Status::Working);
        Some(provider_agent(id, &provider, told))
    }

    /// The turn of the agent in `tab` is over, or the tab is gone, a terminal's too: it uses no page any more.
    pub(crate) fn browser_turn_ended(&mut self, tab: TabId, cx: &mut Context<Self>) {
        let views: Vec<_> = self.browser_views().map(|(_, v)| v.clone()).collect();
        for view in views {
            view.update(cx, |view, cx| view.agent_ended(tab.0, cx));
        }
    }

    /// `step` at `place`. A workspace with no browser tab is answered now, as are `url`, `tabs`, `close` and `comments`.
    fn browser_step_now(
        &mut self,
        caller: Caller,
        step: Step,
        place: Option<BrowserPlace>,
        by: Option<Asked>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<Answered, ApiError> {
        let none = || caller.no_browser();
        if let Some(BrowserPlace::Reuse(tab)) = place
            && let Some(why) = self.page_asks(caller, &step.command, tab, cx)
        {
            return Err(why);
        }
        if let BrowserCommand::Cdp = step.command {
            return self.browser_door(caller, place, window, cx);
        }
        let tab = match (&step.command, place) {
            // The tab it waited for, whichever the person has used since.
            (BrowserCommand::Open { url }, Some(BrowserPlace::Reuse(tab))) => {
                let url = normalize_url(url).map_err(ApiError::bad_request)?;
                let view =
                    (self.browser_tab(tab).cloned()).ok_or_else(|| ApiError::refused(CLOSED))?;
                view.update(cx, |view, cx| view.load(&url, false, cx));
                tab
            }
            (BrowserCommand::Open { url }, Some(BrowserPlace::Split(_))) => {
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
            (BrowserCommand::Reload, Some(BrowserPlace::Reuse(tab))) => {
                let view =
                    (self.browser_tab(tab).cloned()).ok_or_else(|| ApiError::refused(CLOSED))?;
                view.update(cx, |view, cx| view.reload(false, cx));
                tab
            }
            (_, Some(BrowserPlace::Reuse(tab))) => tab,
            _ => return Err(none()),
        };
        self.use_browser_tab(tab, cx);
        let page = self.tab_page(tab, cx).map(|p| p.state());
        let page = page.ok_or_else(|| ApiError::refused(CLOSED));
        if step.expect_url.is_some() {
            let url = &page.as_ref().map_err(Clone::clone)?.url;
            step.expects(url).map_err(ApiError::refused)?;
        }
        // The one it goes on with is its own from here on, whatever it does there first.
        let goes_to = matches!(
            step.command,
            BrowserCommand::Tab { .. } | BrowserCommand::NewTab { .. }
        );
        if (step.command.uses() || goes_to)
            && let (Some(agent), Some(view)) =
                (self.browser_agent(caller), self.browser_tab(tab).cloned())
        {
            // It leaves the one it was on.
            self.agent_goes_to(TabId(agent.who.id), tab, cx);
            view.update(cx, |view, cx| {
                let who = agent.who.clone();
                view.meet_agent(agent);
                view.driver(|d| d.step(who, Instant::now()), cx);
            });
        }
        match &step.command {
            BrowserCommand::Url
            | BrowserCommand::Tab { .. }
            | BrowserCommand::NewTab { url: None } => {
                // A tab just made, or not shown since the start, may have no page yet.
                let state = match (page, &step.command) {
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
        let agent = caller.tab(&self.model);
        let page = TabPage::new(tab, caller, agent.map_or(0, |t| t.0), by, cx);
        let cursor = self.browser_tab(tab).zip(agent);
        let cursor =
            cursor.map(|(view, agent)| view.read(cx).agent_cursor(agent.0, step.why.clone(), cx));
        let cursor = cursor.unwrap_or_default();
        Ok(Answered::Later(cx.spawn(async move |_, _| {
            page.run(step.command, &cursor).await
        })))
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
