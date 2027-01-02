//! An agent's step on a page (Browser 2): how the page is, the act, until the page is quiet, and what that caused. Every
//! act takes this one path, and waits first while the person has the page (`Steps::turn`). Must not: hold a thread for a
//! page, parse a command, or know whose page it is.

use std::pin::pin;
use std::time::{Duration, Instant};

use futures::future::{self, Either};
use gpui::BackgroundExecutor;
use serde_json::{Map, Value};

use fuxx_browser::command::action_answer;
use fuxx_browser::dialog::{Dialog, Reply};
use fuxx_browser::drive::{
    self, Act, Caused, Cursor, Driver, Hold, Line, May, Recorded, Ref, Request, Script, Seen, Who,
};
use fuxx_ui::platform::web_answer::within;
use fuxx_wire::scripting::ApiError;

use crate::engine::{Answer, Engine, PageState, World};

/// How long a script (`eval`, and fuxx's own) or a screenshot may take.
pub const SCRIPT_LIMIT: Duration = Duration::from_secs(10);
/// An act is over once nothing has changed in the page for `QUIET`, or `SETTLE_LIMIT` after it (or after a page it opened
/// is there).
const QUIET: Duration = Duration::from_millis(150);
const SETTLE_LIMIT: Duration = Duration::from_secs(1);
/// How long an act waits for a page it opened, and how often it looks.
const LEAVE_LIMIT: Duration = Duration::from_secs(10);
const ACT_POLL: Duration = Duration::from_millis(50);

/// How long the page may take to say when it was last typed in.
const TYPED_LIMIT: Duration = Duration::from_secs(1);

/// The way to a page that may be gone by the next look.
pub trait Reach {
    /// `f` of the page, or that it is gone.
    fn page<R>(&self, f: impl FnOnce(&dyn Engine) -> R) -> Result<R, ApiError>;
    /// How the page was before the act whose question it now asks (`Steps::reply` compares with it).
    fn keep(&self, before: Option<Seen>);
    fn kept(&self) -> Option<Seen>;
    /// `f` of who uses the page.
    fn driver<R>(&self, f: impl FnOnce(&mut Driver) -> R) -> Result<R, ApiError>;
    /// Whether nobody waits any more for what is asked of the page.
    fn given_up(&self) -> bool {
        false
    }
}

/// The page once an act is over.
struct After {
    seen: Seen,
    /// What its console told.
    errors: Vec<String>,
    /// The page shortly before, when it never went quiet.
    moving: Option<Seen>,
}

/// Why a step went no further.
enum Stop {
    /// The page asks something, and stands still until it is answered.
    Asked(Dialog),
    Failed(ApiError),
}

impl From<ApiError> for Stop {
    fn from(e: ApiError) -> Self {
        Self::Failed(e)
    }
}

impl From<Stop> for ApiError {
    fn from(stop: Stop) -> Self {
        match stop {
            Stop::Asked(dialog) => Self::refused(dialog.refusal()),
            Stop::Failed(e) => e,
        }
    }
}

/// A page's own error as the reply's: a time limit passed is `timeout`, the rest `refused`.
pub fn page_error(message: String) -> ApiError {
    if message.starts_with("the page didn't answer") {
        ApiError::timeout(message)
    } else {
        ApiError::refused(message)
    }
}

/// Who asked for a step, and when: it isn't done once their turn is over.
#[derive(Clone, Debug)]
pub struct Asked {
    pub who: Who,
    pub at: Instant,
}

/// An agent's steps on `page`.
pub struct Steps<'a, P> {
    pub page: &'a P,
    pub executor: &'a BackgroundExecutor,
    /// None: nobody the person could take the page over from.
    pub by: Option<&'a Asked>,
}

impl<P: Reach> Steps<'_, P> {
    /// Refused while the page asks something: whatever ran would wait for the answer, and then be done after all.
    pub fn free(&self) -> Result<(), ApiError> {
        Ok(self.unasked()?)
    }

    fn unasked(&self) -> Result<(), Stop> {
        match self.page.page(|p| p.dialog())? {
            Some(dialog) => Err(Stop::Asked(dialog)),
            None => Ok(()),
        }
    }

    /// What the page answers, within the script limit; a page that asks something meanwhile answers nothing.
    pub async fn answered<T>(&self, answer: Answer<T>) -> Result<T, ApiError> {
        Ok(self.waited(answer).await?)
    }

    async fn waited<T>(&self, answer: Answer<T>) -> Result<T, Stop> {
        let mut answer = pin!(within(answer, SCRIPT_LIMIT, self.executor));
        loop {
            match future::select(answer.as_mut(), self.executor.timer(ACT_POLL)).await {
                Either::Left((answer, _)) => return Ok(answer.map_err(page_error)?),
                Either::Right(_) => self.unasked()?,
            }
        }
    }

    /// The value of a script in `world` (run once, never retried).
    async fn call(&self, world: World, script: Script) -> Result<Value, Stop> {
        self.unasked()?;
        let answer = self
            .page
            .page(|p| p.call(world, &script.body, &script.args))?;
        self.waited(answer).await
    }

    /// The same in fuxx's own world.
    pub async fn script(&self, script: Script) -> Result<Value, ApiError> {
        Ok(self.call(World::Fuxx, script).await?)
    }

    /// What the page's console said and its scripts asked for after number `after`.
    pub async fn recorded(&self, after: u64) -> Result<Recorded, ApiError> {
        Ok(self.read_recorded(after).await?)
    }

    async fn read_recorded(&self, after: u64) -> Result<Recorded, Stop> {
        let value = self.call(World::Page, drive::recorded(after)).await?;
        Ok(self
            .executor
            .spawn(async move { Recorded::read(&value) })
            .await)
    }

    /// The same, or nothing: a page that has broken its own JavaScript still gets its act answered.
    async fn heard(&self, after: u64) -> Recorded {
        let nothing = Recorded {
            last: after,
            ..Recorded::default()
        };
        self.read_recorded(after).await.unwrap_or(nothing)
    }

    /// How the page is now, its console read as far as `recorded`.
    async fn seen(&self, recorded: u64) -> Result<Seen, Stop> {
        let value = self.call(World::Fuxx, drive::see()).await?;
        let seen = self
            .executor
            .spawn(async move { Seen::read(value, recorded) });
        Ok(seen.await.map_err(ApiError::refused)?)
    }

    /// Until who asked may use the page: at once, or after the person has given it back or stopped typing in it. Refused when
    /// that takes too long.
    pub async fn turn(&self) -> Result<(), ApiError> {
        let Some(Asked { who, at }) = self.by else {
            return Ok(());
        };
        loop {
            let typed = self.typed().await;
            let may = |d: &mut Driver| d.may(who, *at, typed, Instant::now());
            match self.page.driver(may)? {
                May::Go => return Ok(()),
                May::No(why) => return Err(ApiError::refused(why)),
                May::Wait(wait) => self.executor.timer(wait).await,
            }
            if self.page.given_up() {
                return Err(ApiError::refused("nobody waits for this any more"));
            }
        }
    }

    /// The person may have taken the page over, begun to type or stopped the agent since `turn`, as its cursor went there: the
    /// step isn't done then.
    async fn still(&self) -> Result<(), ApiError> {
        let Some(Asked { who, at }) = self.by else {
            return Ok(());
        };
        let typed = self.typed().await;
        let still = |d: &mut Driver| d.still(who, *at, typed, Instant::now());
        self.page.driver(still)?.map_err(ApiError::refused)
    }

    /// When the person last typed in the page. One that stands still, or doesn't answer soon, has nobody typing in it.
    async fn typed(&self) -> Option<Instant> {
        let answer = pin!(self.script(drive::typed()));
        let Either::Left((Ok(ago), _)) =
            future::select(answer, self.executor.timer(TYPED_LIMIT)).await
        else {
            return None;
        };
        Instant::now().checked_sub(Duration::from_millis(ago.as_u64()?))
    }

    /// The agent's cursor goes to `at` (`Cursor::to`), and is there after this.
    pub async fn point(
        &self,
        cursor: &Cursor,
        at: Option<&Ref>,
        stays: bool,
    ) -> Result<(), ApiError> {
        let answer = self.script(cursor.to(at, stays)).await?;
        action_answer(&answer).map_err(ApiError::refused)?;
        if let Some(at) = Cursor::place(&answer) {
            self.page.driver(|d| d.cursor_at(at))?;
        }
        // The person took the page over, or stopped the agent, before it came there: nothing else would take it away.
        let free = |d: &mut Driver| matches!(d.hold(Instant::now()), Hold::Free);
        if self.by.is_some() && self.page.driver(free)? {
            self.page
                .page(|p| drop(p.call(World::Fuxx, drive::cursor_gone_js(), &Map::new())))?;
        }
        if Cursor::glides(&answer) {
            self.executor.timer(drive::GLIDE).await;
        }
        Ok(())
    }

    /// Do `act`, `cursor` going there first, and once the page is quiet again say what it caused, or what the page asks.
    pub async fn act(&self, act: Act, cursor: &Cursor) -> Result<Caused, ApiError> {
        let cursor = &cursor.for_act(&act);
        for at in act.touches() {
            // What stops the cursor stops the act too, which says so; else it is done unseen.
            let _ = self.point(cursor, at, false).await;
        }
        let last = self.heard(u64::MAX).await.last;
        let before = self.seen(last).await?;
        let was = self.page.page(|p| p.state())?;
        self.still().await?;
        let done = async {
            let answer = self.call(World::Fuxx, drive::act(&act)).await?;
            action_answer(&answer).map_err(ApiError::refused)?;
            self.after(&before, &was).await
        };
        let done = done.await;
        self.caused(before, done).await
    }

    /// Answer what the page asks, and say what came of it: of the act that made it ask, if one did.
    pub async fn reply(&self, reply: Reply) -> Result<Caused, ApiError> {
        if self.free().is_ok() {
            return Err(ApiError::refused(
                "the page asks nothing (it may be answered already)",
            ));
        }
        let was = self.page.page(|p| p.state())?;
        let kept = self.page.kept();
        self.page.page(|p| p.reply(reply))?;
        let before = match kept {
            Some(before) => before,
            None => Seen {
                recorded: self.heard(u64::MAX).await.last,
                ..Seen::default()
            },
        };
        let done = self.after(&before, &was).await;
        self.caused(before, done).await
    }

    async fn caused(&self, before: Seen, after: Result<After, Stop>) -> Result<Caused, ApiError> {
        match after {
            Ok(After {
                seen,
                errors,
                moving,
            }) => {
                self.page.keep(None);
                let caused = move || drive::caused(&before, &seen, errors, moving.as_ref());
                Ok(self.executor.spawn(async move { caused() }).await)
            }
            Err(Stop::Asked(dialog)) => {
                self.page.keep(Some(before));
                Ok(Caused {
                    asks: Some(dialog),
                    ..Caused::default()
                })
            }
            Err(Stop::Failed(e)) => Err(e),
        }
    }

    /// How the page is once it is quiet again, and the errors its console told since `before`.
    async fn after(&self, before: &Seen, was: &PageState) -> Result<After, Stop> {
        let moving = self.quiet(was, before.recorded).await?;
        let heard = self.heard(before.recorded).await;
        let seen = self.seen(heard.last).await?;
        let errors = heard.console.into_iter().filter(Line::is_error);
        Ok(After {
            seen,
            errors: errors.map(|l| l.text).collect(),
            moving,
        })
    }

    /// Until nothing in the page has changed for a while and no request it made after number `last` is under way, for at most
    /// `SETTLE_LIMIT`; a page the act opened is waited for first. One that goes on changing: how it was shortly before.
    async fn quiet(&self, was: &PageState, last: u64) -> Result<Option<Seen>, Stop> {
        let start = Instant::now();
        let mut settles = start;
        let mut moving = None;
        loop {
            self.executor.timer(ACT_POLL).await;
            self.unasked()?;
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
                return Err(ApiError::refused(error.clone()).into());
            }
            // A page on its way out answers nothing: it is looked at again.
            let still = (self.call(World::Fuxx, drive::still()).await).unwrap_or_default();
            let quiet = still["quiet"].as_u64().map(Duration::from_millis);
            if quiet.is_some_and(|q| q >= QUIET) {
                let asked = self.heard(last).await.requests;
                if asked.iter().all(Request::ended) {
                    return Ok(moving);
                }
            }
            if settles.elapsed() >= SETTLE_LIMIT {
                return Ok(moving);
            }
            if moving.is_none() && settles.elapsed() + QUIET >= SETTLE_LIMIT {
                moving = self.seen(last).await.ok();
            }
        }
    }
}
