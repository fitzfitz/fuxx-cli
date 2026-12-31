//! What a page asked its servers for, as Chrome tells of it (Browser 3): the page itself, and what its scripts asked for,
//! each with a number to ask for it in full by. Chrome's word, unlike the page's own recorder, and it outlives the page.
//! Secrets are hidden as a request is given out (`exchange`). Must not: keep a body, or ask Chrome for one.

use std::collections::{BTreeMap, VecDeque};

use serde_json::Value;

use fuxx_base::temp_files::model::size_label;
use fuxx_base::text::cut;

use super::page::reason;
use crate::drive::{Exchange, Header, Part, Request};
use crate::pick::redact::traffic;

/// How many requests are kept.
const KEPT: usize = 200;
/// How many of the network's own words wait for their request.
const EARLY: usize = 50;
/// How much of a body an agent is given, in bytes, and how much of one is looked at for that.
const BODY: usize = 20_000;
const LOOKED_AT: usize = 1_000_000;
/// The most of one header, in characters.
const HEADER: usize = 2000;
/// A sent body kept with its request, at most: Chrome forgets it with the page.
const POSTED: usize = 64 * 1024;

/// Chrome's names for a page or a frame, and for what a script asks for.
const KINDS: [&str; 4] = ["Document", "XHR", "Fetch", "EventSource"];

type Headers = BTreeMap<String, String>;

/// One request.
#[derive(Clone, Debug)]
pub struct Entry {
    number: u64,
    /// Goes up when it begins, is answered and ends: what is new to someone.
    changed: u64,
    /// Chrome's own name for it; none once another step or another Chrome may have it.
    id: Option<String>,
    method: String,
    url: String,
    sent: Headers,
    got: Headers,
    /// The network has said what was really sent, and what came.
    sent_known: bool,
    got_known: bool,
    posts: bool,
    posted: Option<String>,
    status: Option<u16>,
    kind: String,
    /// It was sent on: what follows is the next request, under the same id.
    steps: bool,
    error: Option<String>,
    /// When it began: in milliseconds of the time of day, and in seconds of Chrome's clock.
    began: (f64, f64),
    ms: Option<u64>,
}

/// The network's word for one side of a request, under the request's id.
#[derive(Debug)]
struct Early {
    id: String,
    sent: bool,
    params: Value,
}

#[derive(Debug, Default)]
pub struct Log {
    entries: VecDeque<Entry>,
    early: VecDeque<Early>,
    count: u64,
    last: u64,
}

impl Log {
    pub fn hears(&mut self, method: &str, params: &Value) {
        let Some(id) = params["requestId"].as_str() else {
            return;
        };
        match method {
            "Network.requestWillBeSent" => self.begins(id, params),
            "Network.requestWillBeSentExtraInfo" => self.knows(id, true, params),
            "Network.responseReceivedExtraInfo" => self.knows(id, false, params),
            "Network.responseReceived" => self.answered(id, params),
            "Network.loadingFinished" => self.ends(id, params, None),
            "Network.loadingFailed" => {
                let why = match params["canceled"] == true {
                    true => "canceled".to_string(),
                    false => reason(params["errorText"].as_str().unwrap_or_default()),
                };
                self.ends(id, params, Some(why));
            }
            _ => {}
        }
    }

    /// Those that began, were answered or ended after `after` (as this gave it before), and what to ask from next.
    pub fn requests(&self, after: u64) -> (u64, Vec<Request>) {
        let new = self.entries.iter().filter(|e| e.changed > after);
        (self.last.max(after), new.map(Entry::request).collect())
    }

    pub fn find(&self, number: u64) -> Option<&Entry> {
        self.entries.iter().find(|e| e.number == number)
    }

    /// Its Chrome is gone, and what it held; the next one may use the same ids.
    pub fn chrome_goes(&mut self) {
        self.early.clear();
        for entry in &mut self.entries {
            entry.id = None;
            if entry.ms.is_none() {
                entry.error = Some("Chromium stopped".into());
                entry.ms = Some(0);
            }
        }
    }

    fn newest(&mut self, id: &str) -> Option<&mut Entry> {
        let mut entries = self.entries.iter_mut().rev();
        entries.find(|e| e.is(id))
    }

    /// At least the time, as the page's recorder counts: what someone has read of one holds for the other.
    fn next(&mut self, at: f64) -> u64 {
        self.last = (self.last + 1).max(at as u64);
        self.last
    }

    fn begins(&mut self, id: &str, params: &Value) {
        let clock = params["timestamp"].as_f64().unwrap_or_default();
        let step = &params["redirectResponse"];
        if !step.is_null() {
            if let Some(entry) = self.newest(id) {
                entry.is_answered(step);
                entry.steps = true;
            }
            self.ends(id, params, None);
        }
        let kind = params["type"].as_str().unwrap_or_default();
        if !KINDS.contains(&kind) {
            return;
        }
        let began = params["wallTime"].as_f64().unwrap_or_default() * 1000.0;
        let asked = &params["request"];
        self.count += 1;
        let changed = self.next(began);
        let posted = asked["postData"].as_str().filter(|p| p.len() <= POSTED);
        self.entries.push_back(Entry {
            number: self.count,
            changed,
            id: Some(id.to_string()),
            method: asked["method"].as_str().unwrap_or("GET").to_string(),
            url: asked["url"].as_str().unwrap_or_default().to_string(),
            sent: headers(&asked["headers"]),
            got: Headers::new(),
            sent_known: false,
            got_known: false,
            posts: asked["hasPostData"] == true,
            posted: posted.map(str::to_string),
            status: None,
            kind: String::new(),
            steps: false,
            error: None,
            began: (began, clock),
            ms: None,
        });
        if self.entries.len() > KEPT {
            self.entries.pop_front();
        }
        while let Some(at) = self.early.iter().position(|e| e.id == id) {
            if let Some(early) = self.early.remove(at) {
                self.knows(id, early.sent, &early.params);
            }
        }
    }

    /// What was really on the wire: of the oldest step under this id it isn't known of.
    fn knows(&mut self, id: &str, sent: bool, params: &Value) {
        let lacks = |e: &&mut Entry| {
            let known = if sent { e.sent_known } else { e.got_known };
            e.is(id) && !known
        };
        match self.entries.iter_mut().find(lacks) {
            Some(entry) if sent => {
                entry.sent = headers(&params["headers"]);
                entry.sent_known = true;
            }
            Some(entry) => {
                entry.got = headers(&params["headers"]);
                entry.got_known = true;
            }
            None => {
                self.early.push_back(Early {
                    id: id.to_string(),
                    sent,
                    params: params.clone(),
                });
                if self.early.len() > EARLY {
                    self.early.pop_front();
                }
            }
        }
    }

    fn answered(&mut self, id: &str, params: &Value) {
        let Some(ms) = self.newest(id).map(|e| e.until(params)) else {
            return;
        };
        let changed = self.next(ms);
        if let Some(entry) = self.newest(id) {
            entry.is_answered(&params["response"]);
            entry.changed = changed;
        }
    }

    fn ends(&mut self, id: &str, params: &Value, error: Option<String>) {
        let clock = params["timestamp"].as_f64().unwrap_or_default();
        let Some(began) = self.newest(id).filter(|e| e.ms.is_none()).map(|e| e.began) else {
            return;
        };
        let ms = ((clock - began.1) * 1000.0).round().max(0.0);
        let changed = self.next(began.0 + ms);
        if let Some(entry) = self.newest(id) {
            entry.ms = Some(ms as u64);
            entry.error = error;
            entry.changed = changed;
        }
    }
}

impl Entry {
    fn is(&self, id: &str) -> bool {
        self.id.as_deref() == Some(id)
    }

    /// The time of day of an event of its, in milliseconds.
    fn until(&self, event: &Value) -> f64 {
        let clock = event["timestamp"].as_f64().unwrap_or_default();
        self.began.0 + ((clock - self.began.1) * 1000.0).max(0.0)
    }

    fn is_answered(&mut self, response: &Value) {
        self.status = response["status"]
            .as_u64()
            .and_then(|s| u16::try_from(s).ok());
        self.kind = response["mimeType"].as_str().unwrap_or_default().into();
        if !self.got_known {
            self.got = headers(&response["headers"]);
        }
    }

    fn request(&self) -> Request {
        Request {
            n: Some(self.number),
            ..Request::new(
                &self.method,
                &self.url,
                self.status,
                self.error.as_deref(),
                self.ms,
            )
        }
    }

    /// Its id, when what was sent with it is to be asked for (`Network.getRequestPostData`).
    pub fn posted_of(&self) -> Option<&str> {
        self.id
            .as_deref()
            .filter(|_| self.posts && !self.steps && self.posted.is_none())
    }

    /// Its id, when there may be a body to ask for (`Network.getResponseBody`).
    pub fn body_of(&self) -> Option<&str> {
        self.id
            .as_deref()
            .filter(|_| self.ms.is_some() && self.error.is_none() && !self.steps)
    }

    /// It in full, with what Chrome answered to those two. Takes as long as the bodies are large.
    pub fn exchange(&self, posted: Option<String>, body: Result<Value, String>) -> Exchange {
        let posted = posted.or_else(|| self.posted.clone());
        let mut sent = Part {
            headers: told(&self.sent),
            ..Part::default()
        };
        let kind = self.sent.get("content-type").map_or("", String::as_str);
        match posted {
            Some(posted) => sent.holds(kind, &posted),
            None if self.posts => sent.note = Some(GONE.into()),
            None => {}
        }
        let mut got = Part {
            headers: told(&self.got),
            ..Part::default()
        };
        let kind = self.got.get("content-type").unwrap_or(&self.kind);
        match body {
            _ if self.ms.is_none() && self.status.is_some() => {
                got.note = Some("its body is still coming".into());
            }
            _ if self.ms.is_none() => got.note = Some("no answer yet".into()),
            _ if self.error.is_some() || self.steps => {}
            Err(_) => got.note = Some(GONE.into()),
            Ok(body) => {
                let text = body["body"].as_str().unwrap_or_default();
                if body["base64Encoded"] == true && !text.is_empty() {
                    let kind = kind.split(';').next().unwrap_or_default();
                    got.note = Some(format!("{kind}, {}: not text", size_label(decoded(text))));
                } else {
                    got.holds(kind, text);
                }
            }
        }
        Exchange {
            request: self.request(),
            sent,
            got,
        }
    }
}

/// Chrome keeps a body only while its page is there, and not every one.
const GONE: &str = "its body is no longer there";

impl Part {
    fn holds(&mut self, kind: &str, text: &str) {
        if text.is_empty() {
            return;
        }
        // Hidden first, then cut: half a secret has no shape to know it by.
        let hidden = traffic::body(kind, start(text, LOOKED_AT));
        let shown = start(&hidden, BODY);
        if shown.len() < hidden.len() || text.len() > LOOKED_AT {
            let (part, whole) = (shown.len() as u64, text.len() as u64);
            self.note = Some(format!(
                "the first {} of {}",
                size_label(part),
                size_label(whole)
            ));
            self.body = Some(format!("{shown}…"));
        } else {
            self.body = Some(hidden);
        }
    }
}

/// The first `most` bytes of `text`, or a few less: a letter stays whole.
fn start(text: &str, most: usize) -> &str {
    &text[..text.floor_char_boundary(most)]
}

/// How many bytes `base64` stands for.
fn decoded(base64: &str) -> u64 {
    let padding = base64.bytes().rev().take_while(|b| *b == b'=').count();
    (base64.len() / 4 * 3).saturating_sub(padding) as u64
}

/// By name in small letters, without those of HTTP/2's own, which say what the address does.
fn headers(from: &Value) -> Headers {
    let all = from.as_object().into_iter().flatten();
    all.filter(|(name, _)| !name.starts_with(':'))
        .filter_map(|(name, value)| Some((name.to_ascii_lowercase(), value.as_str()?.to_string())))
        .collect()
}

fn told(headers: &Headers) -> Vec<Header> {
    let told = headers.iter().map(|(name, value)| Header {
        name: name.clone(),
        value: cut(&traffic::header(name, value), HEADER),
    });
    told.collect()
}

#[cfg(test)]
#[path = "network_tests.rs"]
mod tests;
