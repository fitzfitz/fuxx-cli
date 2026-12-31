//! One page as Chrome tells of it (Browser 3): where it is, whether it loads and why it didn't, where it can go, what it
//! asks and its two worlds. It hears the events of the page's session, and what the calls fuxx made for it answered.
//! Must not: make a call (it says what it heard, and whoever drives the page does what follows), or know the time.

use std::time::Instant;

use serde_json::{Value, json};

use super::hands::{self, Told};
use crate::dialog::{Asks, Dialog, Insistence, Reply};

/// What fuxx's scripts in a page speak through: something for fuxx (JSON), and the page's title when it changes (Chrome
/// tells nobody of one set after the page has loaded).
pub const SAYS: &str = "fuxxSays";
pub const TITLED: &str = "fuxxTitled";
/// And what they ask fuxx to read for them, `{id, url}`: a page's rules (its Content-Security-Policy) hold for fuxx's world
/// too here, unlike in WebKit, even for a script the page has.
pub const READS: &str = "fuxxReads";

/// Whether fuxx's layer is up in the page (`true`): what it says as the page is left never comes.
pub const WAKES: &str = "fuxxWakes";

/// And what a person's mouse and keys come to in it (`hands`), said by any frame.
pub const HANDS: &str = "fuxxHands";

/// The name of fuxx's own world in a page.
pub const FUXX: &str = "fuxx";

/// `source` for a page to run before its own scripts: in the page itself, not in every frame of it.
pub fn at_start(source: &str) -> String {
    format!("if (window === window.top) {{\n{source}\n}}")
}

/// What fuxx's world begins with.
pub fn world_js() -> &'static str {
    include_str!("world.js")
}

/// What an event meant to whoever shows the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// Its address, its title or whether it loads.
    Changed,
    /// Another page is there. `awake`: fuxx's layer was up in the one before, and what it said last was never told.
    Arrived { awake: bool },
    /// It has stopped loading: `settles` is due.
    Stopped,
    /// A world is there to run scripts in.
    World,
    /// It asks something, or no longer does.
    Asked,
    /// It asks what nobody is to be shown: this is the answer.
    Answers(bool),
    /// fuxx's own script in it said this.
    Said(Value),
    /// fuxx's own script in it needs the text at this address (`fuxxHas` gets it).
    Reads { id: u64, url: String },
    /// What a person's mouse or key came to in it.
    Hands(Told),
    /// It wants this address in a window of its own.
    Opens(String),
    /// Its process ended: nothing in it answers any more.
    Crashed,
}

/// The event each picture of a page comes with, while it is streamed (`Page.startScreencast`).
pub const FRAMES: &str = "Page.screencastFrame";

/// One of those pictures.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// A JPEG, in base64.
    pub data: String,
    /// How large the page was then, in CSS pixels.
    pub size: (f64, f64),
    /// How large one of those was on the page's screen: less than 1 for a page made for no phone, on one.
    pub scale: f64,
    /// What it is answered with (`Page.screencastFrameAck`): Chrome sends the next ones after that.
    pub ack: u64,
}

impl Frame {
    /// The picture that `method` with `params` is, taken out of them; none for any other event.
    pub fn of(method: &str, params: &mut Value) -> Option<Self> {
        if method != FRAMES {
            return None;
        }
        let ack = params["sessionId"].as_u64()?;
        let side = |of: &str| params["metadata"][of].as_f64();
        let scale = side("pageScaleFactor").filter(|s| *s > 0.0).unwrap_or(1.0);
        let size = (side("deviceWidth")? / scale, side("deviceHeight")? / scale);
        let Value::String(data) = params["data"].take() else {
            return None;
        };
        Some(Self {
            data,
            size,
            scale,
            ack,
        })
    }
}

#[derive(Clone, Debug)]
struct World {
    number: u64,
    /// Never used again, by any page (a number can be).
    id: String,
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    id: i64,
    /// The blank page fuxx's tab began as.
    blank: bool,
}

#[derive(Debug, Default)]
pub struct PageModel {
    frame: String,
    url: String,
    title: String,
    requested: Option<String>,
    /// How many addresses it was sent to that Chrome hasn't answered for.
    on_its_way: u32,
    loading: bool,
    /// Stopped, its title and history not told yet.
    settling: bool,
    /// Why the document on its way didn't come.
    failing: Option<String>,
    failure: Option<String>,
    history: Vec<Entry>,
    at: usize,
    page: Option<World>,
    fuxx: Option<World>,
    dialog: Option<Dialog>,
    insistence: Insistence,
    awake: bool,
}

impl PageModel {
    /// The blank page is there: `frame` is its main frame. It may have been sent somewhere already.
    pub fn begins(&mut self, frame: &str) {
        self.frame = frame.to_string();
    }

    /// fuxx sends it to an address (`sent` hears what came of it), or back, forward or here again (none).
    pub fn leaves(&mut self, to: Option<&str>) {
        self.failure = None;
        self.failing = None;
        match to {
            Some(url) => {
                self.requested = Some(url.to_string());
                self.on_its_way += 1;
            }
            None => self.loading = true,
        }
    }

    /// What Chrome answered to the oldest address it was sent to.
    pub fn sent(&mut self, answer: &Result<Value, String>) {
        self.on_its_way = self.on_its_way.saturating_sub(1);
        // A newer one is on its way: this one's end is no news.
        if self.on_its_way > 0 {
            return;
        }
        match answer {
            Err(why) => self.fails(why),
            Ok(answer) if answer["isDownload"] == json!(true) => {
                self.fails("it is a file to download");
            }
            Ok(answer) => match answer["errorText"].as_str() {
                Some(ABORTED) if self.url.is_empty() => {
                    let requested = self.requested.clone().unwrap_or_default();
                    self.fails(&requested);
                }
                Some(ABORTED) => {}
                Some(why) if self.failure.is_none() => self.fails(&reason(why)),
                Some(_) => {}
                // A part of the page that is there.
                None if answer["loaderId"].is_null() => self.loading = false,
                None => {}
            },
        }
    }

    /// The history (`Page.getNavigationHistory`), asked for once it stopped; none: it wasn't told.
    pub fn settles(&mut self, history: Option<&Value>) {
        self.settling = false;
        let Some(entries) = history.and_then(|h| h["entries"].as_array()) else {
            return;
        };
        self.at = history.map_or(0, |h| h["currentIndex"].as_u64().unwrap_or(0) as usize);
        if let Some(title) = entries.get(self.at).and_then(|e| e["title"].as_str()) {
            // Chrome's own page about a failure has a title of its own.
            let failed = self.failure.is_some();
            self.title = if failed { "" } else { title }.to_string();
        }
        let entries = entries.iter().enumerate().map(|(i, e)| Entry {
            id: e["id"].as_i64().unwrap_or_default(),
            blank: i == 0 && e["url"] == "about:blank",
        });
        self.history = entries.collect();
    }

    /// What `method` of the page's session meant, if anything, `now`.
    pub fn hears(&mut self, method: &str, params: &Value, now: Instant) -> Option<Heard> {
        let ours = params["frameId"] == self.frame.as_str();
        match method {
            // `Page.frameStartedLoading` comes for a script's `pushState` too, which leaves the page where it is.
            "Network.requestWillBeSent"
                if ours
                    && params["type"] == "Document"
                    && params["requestId"] == params["loaderId"] =>
            {
                self.loading = true;
                Some(Heard::Changed)
            }
            "Page.frameStoppedLoading" if ours => {
                self.settling = std::mem::take(&mut self.loading);
                Some(Heard::Stopped)
            }
            "Page.frameNavigated" => self.arrives(&params["frame"]),
            "Page.navigatedWithinDocument" if ours => {
                self.url = params["url"].as_str()?.to_string();
                Some(Heard::Changed)
            }
            "Network.loadingFailed" if params["type"] == "Document" => {
                let why = params["errorText"].as_str().filter(|why| *why != ABORTED);
                self.failing = why.map(reason);
                None
            }
            "Runtime.executionContextCreated" => self.gets_world(&params["context"]),
            "Runtime.executionContextDestroyed" => {
                let gone = params["executionContextUniqueId"].as_str()?;
                for world in [&mut self.page, &mut self.fuxx] {
                    world.take_if(|w| w.id == gone);
                }
                None
            }
            "Runtime.executionContextsCleared" => {
                (self.page, self.fuxx) = (None, None);
                None
            }
            "Runtime.bindingCalled" => self.says(params),
            "Page.javascriptDialogOpening" => self.asks(params, now),
            "Page.javascriptDialogClosed" => self.dialog.take().map(|_| Heard::Asked),
            "Page.windowOpen" => {
                let url = params["url"].as_str()?;
                is_web(url).then(|| Heard::Opens(url.to_string()))
            }
            "Inspector.targetCrashed" => {
                self.stops("the page crashed: load it again");
                Some(Heard::Crashed)
            }
            _ => None,
        }
    }

    /// Nothing in it runs any more, for the reason `error` then gives.
    pub fn stops(&mut self, why: &str) {
        (self.page, self.fuxx) = (None, None);
        self.dialog = None;
        self.on_its_way = 0;
        self.halts();
        self.failure = Some(why.to_string());
    }

    /// The whole browser is gone, for the reason `error` then gives: there is no going back, only loading it anew.
    pub fn ends(&mut self, why: &str) {
        self.stops(why);
        self.history.clear();
    }

    /// It is told to stop loading.
    pub fn halts(&mut self) {
        (self.loading, self.settling) = (false, false);
    }

    /// The person or an agent answers what it asks: what to tell Chrome, if it asks anything.
    pub fn replied(&mut self, reply: &Reply, now: Instant) -> Option<Value> {
        let dialog = self.dialog.take()?;
        self.insistence.answered(reply, now);
        let text = match (reply, dialog.asks) {
            (Reply::Accept(Some(text)), _) => text.clone(),
            (Reply::Accept(None), Asks::Prompt { text }) => text,
            _ => String::new(),
        };
        let accept = matches!(reply, Reply::Accept(_));
        Some(json!({ "accept": accept, "promptText": text }))
    }

    /// Empty until there is a page.
    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn loading(&self) -> bool {
        self.loading || self.settling || self.on_its_way > 0
    }

    /// Why the last page didn't come, or what ended it, once nothing loads.
    pub fn error(&self) -> Option<&str> {
        self.failure.as_deref().filter(|_| !self.loading())
    }

    /// The address it was last sent to.
    pub fn requested(&self) -> Option<&str> {
        self.requested.as_deref()
    }

    /// What to load in a new browser once its own is gone: where it was, or where it was going.
    pub fn comes_back_to(&self) -> &str {
        match self.url.as_str() {
            "" => self.requested().unwrap_or_default(),
            url => url,
        }
    }

    /// Whether it can go back, and forward.
    pub fn can_go(&self) -> (bool, bool) {
        (self.entry(-1).is_some(), self.entry(1).is_some())
    }

    /// The history's entry `by` steps from this one, for `Page.navigateToHistoryEntry`.
    pub fn entry(&self, by: isize) -> Option<i64> {
        let entry = self.history.get(self.at.checked_add_signed(by)?)?;
        (!entry.blank).then_some(entry.id)
    }

    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The page's own world, or fuxx's, for a script to run in; none between two pages.
    pub fn world(&self, fuxx: bool) -> Option<&str> {
        let world = if fuxx { &self.fuxx } else { &self.page };
        world.as_ref().map(|w| w.id.as_str())
    }

    fn fails(&mut self, why: &str) {
        self.failure = Some(format!("the page failed to load: {why}"));
    }

    fn arrives(&mut self, frame: &Value) -> Option<Heard> {
        if frame["id"] != self.frame.as_str() {
            return None;
        }
        let unreachable = frame["unreachableUrl"].as_str();
        let url = unreachable.or(frame["url"].as_str())?;
        let part = frame["urlFragment"].as_str().unwrap_or_default();
        self.url = format!("{url}{part}");
        self.title.clear();
        self.dialog = None;
        self.insistence = Insistence::default();
        let why = self.failing.take();
        match unreachable {
            Some(_) => self.fails(&why.unwrap_or_else(|| "it can't be reached".into())),
            None => self.failure = None,
        }
        Some(Heard::Arrived {
            awake: std::mem::take(&mut self.awake),
        })
    }

    fn gets_world(&mut self, context: &Value) -> Option<Heard> {
        let aux = &context["auxData"];
        if aux["frameId"] != self.frame.as_str() {
            return None;
        }
        let world = World {
            number: context["id"].as_u64()?,
            id: context["uniqueId"].as_str()?.to_string(),
        };
        if aux["isDefault"] == json!(true) {
            self.page = Some(world);
        } else if context["name"] == FUXX {
            self.fuxx = Some(world);
        } else {
            return None;
        }
        Some(Heard::World)
    }

    fn says(&mut self, said: &Value) -> Option<Heard> {
        let from = said["executionContextId"].as_u64()?;
        if said["name"] == HANDS {
            return hands::told(said["payload"].as_str()?, from).map(Heard::Hands);
        }
        if self.fuxx.as_ref()?.number != from {
            return None;
        }
        let words = said["payload"].as_str()?;
        match said["name"].as_str()? {
            SAYS => serde_json::from_str(words).ok().map(Heard::Said),
            TITLED if words != self.title && self.failure.is_none() => {
                self.title = words.to_string();
                Some(Heard::Changed)
            }
            WAKES => {
                self.awake = words == "true";
                None
            }
            READS => {
                let asked: Value = serde_json::from_str(words).ok()?;
                let url = asked["url"].as_str().filter(|url| is_web(url))?;
                Some(Heard::Reads {
                    id: asked["id"].as_u64()?,
                    url: url.to_string(),
                })
            }
            _ => None,
        }
    }

    fn asks(&mut self, asked: &Value, now: Instant) -> Option<Heard> {
        let asks = match asked["type"].as_str()? {
            "alert" => Asks::Alert,
            "confirm" => Asks::Confirm,
            "prompt" => Asks::Prompt {
                text: asked["defaultPrompt"].as_str().unwrap_or_default().into(),
            },
            // Leaving, as in a WebKit tab, isn't asked about.
            _ => return Some(Heard::Answers(true)),
        };
        // What it holds up would never be told.
        self.settling = false;
        let Some(insists) = self.insistence.asks(now) else {
            return Some(Heard::Answers(false));
        };
        let host = host(asked["url"].as_str().unwrap_or_default());
        let words = asked["message"].as_str().unwrap_or_default();
        self.dialog = Some(Dialog::new(host, words, asks, insists));
        Some(Heard::Asked)
    }
}

/// How a navigation that something else replaced or refused ends: the page that was there stays.
const ABORTED: &str = "net::ERR_ABORTED";

fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Chrome's `net::ERR_CONNECTION_REFUSED` in words.
pub(super) fn reason(error: &str) -> String {
    let name = error.strip_prefix("net::ERR_").unwrap_or(error);
    name.replace('_', " ").to_lowercase()
}

/// `localhost:3000` of an address; nothing of one without a host.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host.rsplit('@').next().unwrap_or_default()
}

/// What `Emulation.setUserAgentOverride` is given, from what `Browser.getVersion` answered: the browser's own name without
/// its "Headless", which some sites turn away. `chip`: `arm` or `x86`.
pub fn user_agent(version: &Value, chip: &str) -> Value {
    let agent = version["userAgent"].as_str().unwrap_or_default();
    let agent = agent.replace("Headless", "");
    let product = version["product"].as_str().unwrap_or_default();
    let full = product.split_once('/').map_or("", |(_, version)| version);
    let major = full.split('.').next().unwrap_or_default();
    let name = if agent.contains(" Edg/") {
        "Microsoft Edge"
    } else {
        "Google Chrome"
    };
    let brands = |version: &str| {
        json!([
            { "brand": "Chromium", "version": version },
            { "brand": name, "version": version },
        ])
    };
    json!({
        "userAgent": agent,
        "userAgentMetadata": {
            "brands": brands(major),
            "fullVersionList": brands(full),
            "platform": "macOS",
            "platformVersion": "15.0.0",
            "architecture": chip,
            "bitness": "64",
            "model": "",
            "mobile": false,
        },
    })
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
