//! Chromium, the engine a plugin brings (Browser 3, design 2026-12-10 §6): one Chrome without a window for all its tabs,
//! kept by the plugin's helper (`helper`), and a tab's page in it (`page`).
//! The app sets [`Chromium`] as a global once a Chrome is there and chosen; new tabs are on it from then on, those open
//! stay as they are. Must not: look for a Chrome, or decide which engine a tab gets.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{self, Receiver};

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::channel::oneshot;
use gpui::{ForegroundExecutor, Global};

use helper::Helper;
use helper::others::Listener;

mod decode;
mod helper;
mod keys;
mod menu;
mod page;
mod view;

pub use page::ChromiumPage;
pub use view::{PageClicked, PageView};

/// What a Chrome is run with.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// The plugin's program.
    pub helper: PathBuf,
    pub chrome: PathBuf,
    /// Where it keeps cookies and logins: fuxx's own, never the person's Chrome profile.
    pub profile: PathBuf,
    /// How many pixels a point has on the screen fuxx is on.
    pub scale: f64,
}

/// A page another program has in fuxx's Chrome (a Playwright test's), by Chrome's name for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Guest {
    Came(String),
    Went(String),
}

/// The one Chrome of all Chromium tabs, started by the first and stopped with the last.
#[derive(Clone)]
pub struct Chromium(Rc<Shared>);

impl Global for Chromium {}

struct Shared {
    setup: RefCell<Setup>,
    executor: ForegroundExecutor,
    running: RefCell<Weak<Helper>>,
    /// Closed once the last Chrome has gone: two can't have the same profile.
    ended: RefCell<Option<Receiver<()>>>,
    listener: Listener,
}

impl Chromium {
    pub fn new(setup: Setup, executor: &ForegroundExecutor) -> Self {
        Self(Rc::new(Shared {
            setup: RefCell::new(setup),
            executor: executor.clone(),
            running: RefCell::default(),
            ended: RefCell::default(),
            listener: Listener::default(),
        }))
    }

    pub fn setup(&self) -> Setup {
        self.0.setup.borrow().clone()
    }

    /// What the next Chrome is run with: the tabs open now keep the one they have, and a new tab joins them, since two
    /// can't have the same profile.
    pub fn runs_next(&self, setup: Setup) {
        self.0.setup.replace(setup);
    }

    pub fn is(&self, other: &Chromium) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    /// The pages other programs open and close in it from now on; none when somebody hears of them already.
    pub fn guests(&self) -> Option<UnboundedReceiver<Guest>> {
        let mut listener = self.0.listener.borrow_mut();
        if listener.as_ref().is_some_and(|l| !l.is_closed()) {
            return None;
        }
        let (tell, guests) = unbounded();
        listener.replace(tell);
        Some(guests)
    }

    /// End the Chrome that runs, whoever has a page in it. Closed once it has: nothing of it is used then.
    pub fn stop(&self) -> Option<Receiver<()>> {
        if let Some(helper) = self.0.running.borrow().upgrade() {
            helper.closes();
        }
        self.0.ended.take()
    }

    fn running(&self) -> Option<Rc<Helper>> {
        let running = self.0.running.borrow().upgrade();
        running.filter(|h| !h.is_gone())
    }

    /// The Chrome that runs, or a new one.
    fn helper(&self) -> Rc<Helper> {
        if let Some(helper) = self.running() {
            return helper;
        }
        let listener = self.0.listener.clone();
        let before = self.0.ended.take();
        let (helper, ended) = Helper::start(self.setup(), before, listener, &self.0.executor);
        self.0.running.replace(Rc::downgrade(&helper));
        self.0.ended.replace(Some(ended));
        helper
    }

    /// Delete the cookies, logins and site data its pages saved, once no Chrome uses them. The answer comes when that is
    /// done; none (fuxx quit first) means they are still there.
    pub fn forget_saved_data(&self) -> oneshot::Receiver<()> {
        let (tx, rx) = oneshot::channel();
        let profile = self.setup().profile;
        // A Chrome started meanwhile waits for this in turn.
        let (done, deleted) = mpsc::channel();
        let ended = self.0.ended.replace(Some(deleted));
        std::thread::spawn(move || {
            if let Some(ended) = ended {
                // Nobody sends: this ends when Chrome has.
                let _ = ended.recv();
            }
            let gone = match std::fs::remove_dir_all(&profile) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    eprintln!("[fuxx] browser: Chromium's saved data couldn't be deleted: {e}");
                    false
                }
                _ => true,
            };
            if gone {
                let _ = tx.send(());
            }
            drop(done);
        });
        rx
    }
}
