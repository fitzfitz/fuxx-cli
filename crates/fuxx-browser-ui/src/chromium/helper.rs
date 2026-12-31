//! The plugin's helper while it runs: a Chrome behind it, spoken to in lines over a socket pair (`fuxx_browser::cdp`).
//! A call is answered to whoever made it, an event goes to its page. A thread starts it, reads what comes and sees it end,
//! another writes; everything else is on the main thread. When the last page lets go of it, it is closed, and with it
//! Chrome. Must not: know what a page is made of.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::{Command, Stdio};
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{ForegroundExecutor, Task};
use serde_json::{Value, json};

use fuxx_base::text::from_base64;
use fuxx_browser::cdp::page::{Frame, user_agent};
use fuxx_browser::cdp::{self, CallId, Client, Incoming, SessionId};

use self::others::{Listener, Others};
use super::Setup;
use super::decode::{Decoder, Picture};

pub(super) mod others;

/// How long a Chrome waits for the one before it to close.
const BEFORE: Duration = Duration::from_secs(10);

/// What a call's answer is given to.
pub(super) type Then = Box<dyn FnOnce(Result<Value, String>)>;

/// Where a page is made: a context's name, or none for Chrome's own.
pub(super) type Context = Option<String>;
type WithContext = Box<dyn FnOnce(Result<Context, String>)>;

/// A page, as the helper knows it.
pub(super) trait Listens {
    fn hears(&self, method: &str, params: &Value);
    /// A picture of it came.
    fn sees(&self, seen: Seen);
    /// Chrome is gone, and the reason.
    fn loses_chrome(&self, why: &str);
}

/// A picture of a page, made ready on the reading thread.
pub(super) struct Seen {
    /// None: it couldn't be read, and is only answered.
    pub(super) picture: Option<Picture>,
    /// The page's size then, in CSS pixels.
    pub(super) size: (f64, f64),
    /// How large one of those is on its screen.
    pub(super) scale: f64,
    pub(super) ack: u64,
}

/// What the reading thread hears.
enum Heard {
    Chrome(Incoming),
    Picture(SessionId, Seen),
    /// Where others can come in, or why not.
    Door(Result<String, String>),
    Gone(String),
}

/// The context of the pages that keep nothing: its own cookies and logins, in memory, for as long as Chrome runs.
enum Unkept {
    No,
    Asked(Vec<WithContext>),
    Made(String),
}

pub(super) struct Helper {
    client: RefCell<Client>,
    calls: RefCell<HashMap<CallId, Then>>,
    pages: RefCell<HashMap<SessionId, Weak<dyn Listens>>>,
    unkept: RefCell<Unkept>,
    /// What pages say their browser is, once Chrome has said its own.
    agent: RefCell<Option<Value>>,
    others: Others,
    lines: Sender<String>,
    ours: Option<UnixStream>,
    gone: Cell<bool>,
    _hears: Task<()>,
}

impl Helper {
    /// Started once `before` has closed; what the second closes when this one has. `listener` hears of others' pages.
    pub(super) fn start(
        setup: Setup,
        before: Option<Receiver<()>>,
        listener: Listener,
        executor: &ForegroundExecutor,
    ) -> (Rc<Helper>, Receiver<()>) {
        let (tell, heard) = unbounded();
        let (ending, ended) = mpsc::channel();
        let (lines, to_send) = mpsc::channel();
        let ours = match UnixStream::pair() {
            Ok((ours, theirs)) => {
                let streams = (ours.try_clone(), ours.try_clone());
                if let (Ok(reads), Ok(writes)) = streams {
                    std::thread::spawn(move || {
                        attend(&setup, before, reads, theirs, &tell);
                        drop(ending);
                    });
                    std::thread::spawn(move || send(writes, to_send));
                }
                Some(ours)
            }
            Err(e) => {
                let _ = tell.unbounded_send(Heard::Gone(format!("Chromium didn't start: {e}")));
                None
            }
        };
        let helper = Rc::new_cyclic(|this: &Weak<Helper>| Helper {
            client: RefCell::default(),
            calls: RefCell::default(),
            pages: RefCell::default(),
            unkept: RefCell::new(Unkept::No),
            agent: RefCell::default(),
            others: Others::told_to(listener),
            lines,
            ours,
            gone: Cell::new(false),
            _hears: executor.spawn(hear(this.clone(), heard)),
        });
        helper.begin();
        (helper, ended)
    }

    /// What is asked of Chrome before any page is.
    fn begin(self: &Rc<Self>) {
        let this = Rc::downgrade(self);
        self.call(None, "Browser.getVersion", json!({}), move |version| {
            if let (Some(this), Ok(version)) = (this.upgrade(), version) {
                let chip = if cfg!(target_arch = "aarch64") {
                    "arm"
                } else {
                    "x86"
                };
                this.agent.replace(Some(user_agent(&version, chip)));
            }
        });
        // It tells of the pages that pages open.
        let discover = json!({ "discover": true });
        self.tell(None, "Target.setDiscoverTargets", discover);
        self.refuse_downloads(None);
    }

    fn refuse_downloads(&self, context: Option<&str>) {
        let mut params = json!({ "behavior": "deny" });
        if let Some(context) = context {
            params["browserContextId"] = context.into();
        }
        self.tell(None, "Browser.setDownloadBehavior", params);
    }

    /// The helper sees its fuxx go, and closes Chrome.
    pub(super) fn closes(&self) {
        if let Some(ours) = &self.ours {
            let _ = ours.shutdown(Shutdown::Both);
        }
    }

    pub(super) fn is_gone(&self) -> bool {
        self.gone.get()
    }

    /// What `Emulation.setUserAgentOverride` is to be given.
    pub(super) fn agent(&self) -> Option<Value> {
        self.agent.borrow().clone()
    }

    /// Ask for `method`, of the page `on` (none: the browser). With Chrome gone the answer is that, at once.
    pub(super) fn call(
        &self,
        on: Option<&SessionId>,
        method: &str,
        params: Value,
        then: impl FnOnce(Result<Value, String>) + 'static,
    ) {
        if self.gone.get() {
            then(Err(STOPPED.to_string()));
            return;
        }
        let id = self.client.borrow_mut().call(on, method, params);
        self.calls.borrow_mut().insert(id, Box::new(then));
        for line in self.client.borrow_mut().outgoing() {
            let _ = self.lines.send(line);
        }
    }

    /// The same, when nobody waits for the answer.
    pub(super) fn tell(&self, on: Option<&SessionId>, method: &'static str, params: Value) {
        self.call(on, method, params, move |answer| {
            if let Err(why) = answer.as_ref().map_err(|why| why.as_str())
                && why != STOPPED
                && !why.contains("not found")
            {
                eprintln!("[fuxx] browser: Chromium refused {method}: {why}");
            }
        });
    }

    /// The events of `session` go to `page` from now on.
    pub(super) fn listens(&self, session: SessionId, page: Weak<dyn Listens>) {
        self.pages.borrow_mut().insert(session, page);
    }

    pub(super) fn forgets(&self, session: &SessionId) {
        self.pages.borrow_mut().remove(session);
    }

    /// Where a page's cookies and logins are (`Target.createTarget`'s context; none: Chrome's own, saved): made with the
    /// first page that keeps nothing.
    pub(super) fn context(
        self: &Rc<Self>,
        keep: bool,
        then: impl FnOnce(Result<Context, String>) + 'static,
    ) {
        if keep {
            then(Ok(None));
            return;
        }
        let made = match &mut *self.unkept.borrow_mut() {
            Unkept::Made(context) => Some(context.clone()),
            Unkept::Asked(waiting) => {
                waiting.push(Box::new(then));
                return;
            }
            Unkept::No => None,
        };
        if made.is_some() {
            then(Ok(made));
            return;
        }
        self.unkept.replace(Unkept::Asked(vec![Box::new(then)]));
        let this = Rc::downgrade(self);
        let make = "Target.createBrowserContext";
        self.call(None, make, json!({}), move |answer| {
            let Some(this) = this.upgrade() else { return };
            let context = answer.map(|a| a["browserContextId"].as_str().map(str::to_string));
            let next = match &context {
                Ok(Some(made)) => {
                    this.refuse_downloads(Some(made));
                    Unkept::Made(made.clone())
                }
                _ => Unkept::No,
            };
            if let Unkept::Asked(waiting) = this.unkept.replace(next) {
                for then in waiting {
                    then(context.clone());
                }
            }
        });
    }

    fn hears(&self, heard: Heard) {
        match heard {
            Heard::Chrome(incoming) => {
                if let Err(e) = self.client.borrow_mut().takes(&incoming) {
                    eprintln!("[fuxx] browser: {e}");
                    return;
                }
                match incoming {
                    Incoming::Answer(id, answer) => {
                        let then = self.calls.borrow_mut().remove(&id);
                        if let Some(then) = then {
                            then(answer);
                        }
                    }
                    Incoming::Event {
                        on: Some(on),
                        method,
                        params,
                    } => {
                        let page = self.pages.borrow().get(&on).and_then(Weak::upgrade);
                        if let Some(page) = page {
                            page.hears(&method, &params);
                        }
                    }
                    Incoming::Event { method, params, .. } => {
                        self.hears_of_a_target(&method, &params)
                    }
                }
            }
            Heard::Picture(on, seen) => {
                let page = self.pages.borrow().get(&on).and_then(Weak::upgrade);
                if let Some(page) = page {
                    page.sees(seen);
                }
            }
            Heard::Door(door) => self.door_is(&door),
            Heard::Gone(why) => self.ends(&why),
        }
    }

    fn ends(&self, why: &str) {
        self.gone.set(true);
        self.client.borrow_mut().closed();
        let calls = self.calls.take();
        for then in calls.into_values() {
            then(Err(STOPPED.to_string()));
        }
        let pages = self.pages.take();
        for page in pages.into_values().filter_map(|p| p.upgrade()) {
            page.loses_chrome(why);
        }
        self.others_end();
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        self.closes();
    }
}

/// What a call answers with no Chrome to answer it.
pub(super) const STOPPED: &str = "Chromium stopped";

/// What the reading thread hears, on the main thread, for as long as the helper is there.
async fn hear(helper: Weak<Helper>, mut heard: UnboundedReceiver<Heard>) {
    while let Some(heard) = heard.next().await {
        let Some(helper) = helper.upgrade() else {
            return;
        };
        helper.hears(heard);
    }
}

/// The reading thread: start the helper, once the one before it is gone, tell what it says, and see it end.
fn attend(
    setup: &Setup,
    before: Option<Receiver<()>>,
    ours: UnixStream,
    theirs: UnixStream,
    tell: &UnboundedSender<Heard>,
) {
    if let Some(before) = before {
        // Nobody sends: this ends when that one has.
        let _ = before.recv_timeout(BEFORE);
    }
    let started = Command::new(&setup.helper)
        .arg("run")
        .arg("--chrome")
        .arg(&setup.chrome)
        .arg("--profile")
        .arg(&setup.profile)
        .args(["--scale", &setup.scale.to_string()])
        .stdin(Stdio::from(OwnedFd::from(theirs)))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(e) => {
            let _ = tell.unbounded_send(Heard::Gone(format!("Chromium didn't start: {e}")));
            return;
        }
    };
    let mut answered = false;
    let mut decoder = Decoder::default();
    for line in BufReader::with_capacity(256 * 1024, ours).lines() {
        let Ok(line) = line else { break };
        let heard = match (cdp::door(&line), cdp::read(&line)) {
            (Some(door), _) => Heard::Door(door),
            (None, Ok(incoming)) => {
                answered = true;
                seen(incoming, &mut decoder)
            }
            (None, Err(_)) => continue,
        };
        if tell.unbounded_send(heard).is_err() {
            break;
        }
    }
    let why = if answered {
        "Chromium stopped: load the page again"
    } else {
        "Chromium didn't start"
    };
    let _ = tell.unbounded_send(Heard::Gone(why.to_string()));
    let _ = child.wait();
}

/// What came, its picture ready to be drawn if it is one.
fn seen(incoming: Incoming, decoder: &mut Decoder) -> Heard {
    match incoming {
        Incoming::Event {
            on: Some(on),
            method,
            mut params,
        } => match Frame::of(&method, &mut params) {
            Some(Frame {
                data,
                size,
                scale,
                ack,
            }) => {
                let picture = from_base64(&data).and_then(|jpeg| decoder.decode(&jpeg));
                Heard::Picture(
                    on,
                    Seen {
                        picture,
                        size,
                        scale,
                        ack,
                    },
                )
            }
            None => Heard::Chrome(Incoming::Event {
                on: Some(on),
                method,
                params,
            }),
        },
        other => Heard::Chrome(other),
    }
}

/// The writing thread, until the helper is dropped or gone.
fn send(mut to: UnixStream, lines: Receiver<String>) {
    for mut line in lines {
        line.push('\n');
        if to.write_all(line.as_bytes()).is_err() {
            return;
        }
    }
}
