//! How a Chromium page begins: made in Chrome, given everything fuxx needs of a page before it goes anywhere, and laid
//! out. Must not: know where it goes after.

use std::rc::{Rc, Weak};

use serde_json::{Value, json};

use fuxx_browser::cdp::SessionId;
use fuxx_browser::cdp::hands::hands_js;
use fuxx_browser::cdp::page::{FUXX, HANDS, READS, SAYS, TITLED, WAKES, at_start, world_js};
use fuxx_browser::{drive, pick, scripts};

use super::super::helper::{Context, Helper, Listens};
use super::Inner;
use super::asked::METRICS;
use crate::engine::World;

/// Whether it is light or dark.
const COLOURS: &str = "Emulation.setEmulatedMedia";

impl Inner {
    /// Make the page in Chrome: what is asked of it meanwhile waits.
    pub(super) fn begin(&self) {
        let this = self.this.clone();
        let helper = self.helper.borrow().clone();
        let made = helper.clone();
        helper.context(self.keep_data, move |context| {
            let Some(page) = this.upgrade() else { return };
            match context {
                Ok(context) => page.make(&made, context),
                Err(why) => page.loses_chrome(&format!("Chromium couldn't open a page: {why}")),
            }
        });
    }

    fn make(&self, helper: &Rc<Helper>, context: Context) {
        // A window of its own: Chrome holds back what a page behind another does.
        let mut params = json!({ "url": "about:blank", "newWindow": true });
        if let Some(context) = context {
            params["browserContextId"] = context.into();
        }
        let (this, at) = (self.this.clone(), Rc::downgrade(helper));
        helper.makes_page(params, move |made| {
            let Some(helper) = at.upgrade() else { return };
            let (target, page) = match (made, this.upgrade()) {
                (Ok(target), Some(page)) => (target, page),
                (Ok(target), None) => {
                    // Closed before it was there.
                    helper.tell(None, "Target.closeTarget", json!({ "targetId": target }));
                    return;
                }
                (Err(why), Some(page)) => return page.fails_to_begin(&why),
                (Err(_), None) => return,
            };
            page.attaches(&helper, target);
        });
    }

    /// Speak to `target`, which is there: this is its page.
    pub(super) fn attaches(&self, helper: &Rc<Helper>, target: String) {
        let (this, at) = (self.this.clone(), Rc::downgrade(helper));
        let attach = json!({ "targetId": target, "flatten": true });
        helper.call(None, "Target.attachToTarget", attach, move |attached| {
            let Some(helper) = at.upgrade() else { return };
            let session = attached.map(|a| a["sessionId"].as_str().map(SessionId::new));
            match (session, this.upgrade()) {
                (Ok(Some(session)), Some(page)) => page.is_there(&helper, target, session),
                (Err(why), Some(page)) => page.fails_to_begin(&why),
                _ => helper.tell(None, "Target.closeTarget", json!({ "targetId": target })),
            }
        });
    }

    fn fails_to_begin(&self, why: &str) {
        // With Chrome gone, every page is told of that itself.
        if !self.helper.borrow().is_gone() {
            self.loses_chrome(&format!("Chromium couldn't open a page: {why}"));
        }
    }

    /// The page is there. Everything fuxx needs of one is set, and it has answered, before anything it was asked to do: a
    /// Chrome told to leave an empty page that isn't up yet loses it.
    fn is_there(&self, helper: &Rc<Helper>, target: String, session: SessionId) {
        let this: Weak<dyn Listens> = self.this.clone();
        helper.listens(session.clone(), this);
        self.model.borrow_mut().begins(&target);
        self.target.replace(Some((target, session.clone())));
        let sets = |method, params| helper.tell(Some(&session), method, params);
        for enable in [
            "Page.enable",
            "Runtime.enable",
            "Network.enable",
            "Inspector.enable",
        ] {
            sets(enable, json!({}));
        }
        for name in [SAYS, TITLED, READS, WAKES, HANDS] {
            let binding = json!({ "name": name, "executionContextName": FUXX });
            sets("Runtime.addBinding", binding);
        }
        // A window of fuxx's own page opens in its tab; another program's gets one, as it expects.
        let shim = (!self.guest).then(|| (World::Page, at_start(scripts::window_open_shim())));
        let ours = [
            (World::Page, at_start(drive::recorder_js())),
            (World::Fuxx, at_start(world_js())),
            (World::Fuxx, at_start(pick::guard_js())),
            (World::Fuxx, hands_js().to_string()),
        ];
        for (world, source) in shim.into_iter().chain(ours) {
            let mut script = json!({ "source": source, "runImmediately": true });
            if world == World::Fuxx {
                script["worldName"] = FUXX.into();
            }
            sets("Page.addScriptToEvaluateOnNewDocument", script);
        }
        // A page nobody types in must still think it can be: it is never the front one in Chrome's eyes.
        sets(
            "Emulation.setFocusEmulationEnabled",
            json!({ "enabled": true }),
        );
        // Another program's page is as that program wants it: what it says it is, its size, its colours, where it goes.
        if !self.guest {
            if let Some(agent) = helper.agent() {
                sets("Emulation.setUserAgentOverride", agent);
            }
            // Every address of a file a page or a frame goes to is asked about first (`may_navigate`).
            let files =
                json!({ "patterns": [{ "urlPattern": "file://*", "resourceType": "Document" }] });
            sets("Fetch.enable", files);
            sets(METRICS, self.metrics());
            sets(COLOURS, self.colours());
        }
        let this = self.this.clone();
        let up = json!({ "expression": "1" });
        helper.call(Some(&session), "Runtime.evaluate", up, move |_| {
            let Some(page) = this.upgrade() else { return };
            page.ready.set(true);
            if page.guest {
                page.catches_up();
            } else if page.device.get().is_some() {
                page.touches();
            }
            for (method, params, then) in page.waiting.take() {
                page.call(method, params, then);
            }
        });
    }

    /// Another's page has been somewhere before fuxx heard of it.
    fn catches_up(&self) {
        let this = self.this.clone();
        self.call("Page.getFrameTree", json!({}), move |tree| {
            if let (Some(page), Ok(tree)) = (this.upgrade(), tree) {
                page.hears("Page.frameNavigated", &tree["frameTree"]);
                page.stopped();
            }
        });
    }

    pub(super) fn lays_out(&self) {
        if !self.guest {
            self.tell(METRICS, self.metrics());
        }
        self.streams_anew();
    }

    pub(super) fn takes_colours(&self) {
        if !self.guest {
            self.tell(COLOURS, self.colours());
        }
    }

    fn colours(&self) -> Value {
        let value = if self.look.get().dark {
            "dark"
        } else {
            "light"
        };
        json!({ "features": [{ "name": "prefers-color-scheme", "value": value }] })
    }
}
