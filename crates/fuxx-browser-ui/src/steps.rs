//! An agent's step on a page (Browser 2): how the page is, the act, until the page is quiet, and what that caused. Every
//! act takes this one path. Must not: hold a thread for a page, parse a command, or know whose page it is.

use std::time::{Duration, Instant};

use gpui::BackgroundExecutor;
use serde_json::Value;

use fuxx_browser::command::action_answer;
use fuxx_browser::drive::{self, Act, Caused, Line, Recorded, Request, Script, Seen};
use fuxx_ui::platform::web_answer::within;
use fuxx_wire::scripting::ApiError;

use crate::engine::{Engine, PageState, World};

/// How long a script (`eval`, and fuxx's own) or a screenshot may take.
pub const SCRIPT_LIMIT: Duration = Duration::from_secs(10);
/// An act is over once nothing has changed in the page for `QUIET`, or `SETTLE_LIMIT` after it (or after a page it opened
/// is there).
const QUIET: Duration = Duration::from_millis(150);
const SETTLE_LIMIT: Duration = Duration::from_secs(1);
/// How long an act waits for a page it opened, and how often it looks.
const LEAVE_LIMIT: Duration = Duration::from_secs(10);
const ACT_POLL: Duration = Duration::from_millis(50);

/// The way to a page that may be gone by the next look.
pub trait Reach {
    /// `f` of the page, or that it is gone.
    fn page<R>(&self, f: impl FnOnce(&dyn Engine) -> R) -> Result<R, ApiError>;
}

/// A page's own error as the reply's: a time limit passed is `timeout`, the rest `refused`.
pub fn page_error(message: String) -> ApiError {
    if message.starts_with("the page didn't answer") {
        ApiError::timeout(message)
    } else {
        ApiError::refused(message)
    }
}

/// An agent's steps on `page`.
pub struct Steps<'a, P> {
    pub page: &'a P,
    pub executor: &'a BackgroundExecutor,
}

impl<P: Reach> Steps<'_, P> {
    /// The value of a script in `world` (run once, never retried), within the script limit.
    async fn call(&self, world: World, script: Script) -> Result<Value, ApiError> {
        let answer = self
            .page
            .page(|p| p.call(world, &script.body, &script.args))?;
        within(answer, SCRIPT_LIMIT, self.executor)
            .await
            .map_err(page_error)
    }

    /// The same in fuxx's own world.
    pub async fn script(&self, script: Script) -> Result<Value, ApiError> {
        self.call(World::Fuxx, script).await
    }

    /// What the page's console said and its scripts asked for after number `after`.
    pub async fn recorded(&self, after: u64) -> Result<Recorded, ApiError> {
        let value = self.call(World::Page, drive::recorded(after)).await?;
        Ok(self
            .executor
            .spawn(async move { Recorded::read(&value) })
            .await)
    }

    /// The same, or nothing: a page that has broken its own JavaScript still gets its act answered.
    async fn heard(&self, after: u64) -> Recorded {
        self.recorded(after).await.unwrap_or(Recorded {
            last: after,
            ..Recorded::default()
        })
    }

    /// How the page is now, its console read as far as `recorded`.
    async fn seen(&self, recorded: u64) -> Result<Seen, ApiError> {
        let value = self.script(drive::see()).await?;
        self.executor
            .spawn(async move { Seen::read(value, recorded) })
            .await
            .map_err(ApiError::refused)
    }

    /// Do `act`, and once the page is quiet again say what it caused.
    pub async fn act(&self, act: Act) -> Result<Caused, ApiError> {
        let last = self.heard(u64::MAX).await.last;
        let before = self.seen(last).await?;
        let was = self.page.page(|p| p.state())?;
        let answer = self.script(drive::act(&act)).await?;
        action_answer(&answer).map_err(ApiError::refused)?;
        self.quiet(&was, last).await?;
        let heard = self.heard(last).await;
        let after = self.seen(heard.last).await?;
        let caused = self.executor.spawn(async move {
            let errors = heard.console.into_iter().filter(Line::is_error);
            drive::caused(&before, &after, errors.map(|l| l.text).collect())
        });
        Ok(caused.await)
    }

    /// Until nothing in the page has changed for a while and no request it made after number `last` is under way, for at most
    /// `SETTLE_LIMIT`; a page the act opened is waited for first.
    async fn quiet(&self, was: &PageState, last: u64) -> Result<(), ApiError> {
        let start = Instant::now();
        let mut settles = start;
        loop {
            self.executor.timer(ACT_POLL).await;
            let state = self.page.page(|p| p.state())?;
            let leaves = state.loading && !(was.loading && state.url == was.url);
            if leaves && start.elapsed() < LEAVE_LIMIT {
                settles = Instant::now();
                continue;
            }
            // One refused at once was never seen loading.
            if let Some(error) = &state.error
                && (settles != start || state.error != was.error)
            {
                return Err(ApiError::refused(error.clone()));
            }
            // A page on its way out answers nothing: it is looked at again.
            let still = self.script(drive::still()).await.unwrap_or_default();
            let quiet = still["quiet"].as_u64().map(Duration::from_millis);
            if quiet.is_some_and(|q| q >= QUIET) {
                let asked = self.heard(last).await.requests;
                if asked.iter().all(Request::ended) {
                    return Ok(());
                }
            }
            if settles.elapsed() >= SETTLE_LIMIT {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
