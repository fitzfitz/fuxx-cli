//! The core's state: which tabs are remote, each one's topic, and what to post when they turn remote, land, close,
//! or fuxx quits; and what an incoming update means. Posts for a tab whose topic is still being made wait for it.
//! Must not: obey anyone but the paired person in the paired chat, or reach a tab that isn't remote.

use crate::commands::{Phone, parse};
use crate::{Button, CardId, Incoming, Kind, Look, Out, Pairing, Place, Step, ThreadId, ToTab};
use fuxx_base::ids::TabId;
use std::collections::BTreeMap;

/// A message sent longer ago than this when it arrives (seconds, by the chat app's clock) is dropped.
pub const LATE_AFTER: u64 = 600;

const LANDED: &str = "✈ landed: remote off";
const TAB_CLOSED: &str = "✕ tab closed";
const QUIT: &str = "fuxx quit: remote off";
const LATE: &str = "This came in over 10 minutes late (the Mac may have been asleep or offline), so fuxx dropped \
                    it. Send it again if you still want it.";
const AWAY: &str = "This tap came in while the Mac was away, so fuxx dropped it. Tap again.";
const NOT_TEXT: &str = "Only text for now — send it as a message.";
const EDITED: &str = "Edits aren't sent to the agent — send it again.";
const AT_THE_MAC: &str = "Do this at the Mac.";
pub(crate) const NOT_REMOTE: &str =
    "This tab isn't remote any more. Turn it on at the Mac with /flying-fuxx.";
const NO_TABS: &str = "No remote tabs. Turn one on at the Mac with /flying-fuxx.";
const TABS: &str = "Remote tabs:";

/// A topic's name: `✈ {title} · {agent}`, cut to the chat app's limit with `…`.
pub fn thread_name(title: &str, agent: &str, max: usize) -> String {
    let full = format!("✈ {title} · {agent}");
    if full.chars().count() <= max {
        return full;
    }
    let mut cut: String = full.chars().take(max - 1).collect();
    cut.push('…');
    cut
}

/// A post waiting for its tab's topic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Draft {
    pub(crate) text: String,
    pub(crate) file: Option<(String, String)>,
    pub(crate) buttons: Vec<Vec<Button>>,
    pub(crate) card: Option<CardId>,
}

impl Draft {
    /// fuxx's own words, shown exactly as written.
    pub(crate) fn text(text: impl AsRef<str>) -> Draft {
        Draft::markdown(crate::plain(text.as_ref()))
    }

    /// The agent's words: markdown, formatted where the chat app can.
    pub(crate) fn markdown(text: impl Into<String>) -> Draft {
        Draft {
            text: text.into(),
            file: None,
            buttons: Vec::new(),
            card: None,
        }
    }

    pub(crate) fn to(self, place: Place) -> Out {
        Out::Post {
            to: place,
            text: self.text,
            file: self.file,
            buttons: self.buttons,
            card: self.card,
        }
    }
}

/// One tab fuxx has made a topic for (or is making one for) this run.
#[derive(Debug, Default)]
pub(crate) struct TabRemote {
    pub(crate) thread: Option<ThreadId>,
    pub(crate) on: bool,
    /// The tab closed while its topic was being made: close the topic once it exists.
    pub(crate) gone: bool,
    /// The name it should have, and the name the chat app has.
    pub(crate) name: String,
    pub(crate) named: String,
    pub(crate) queued: Vec<Draft>,
}

/// The core.
pub struct Remote {
    pub(crate) pairing: Pairing,
    /// This run's mark, in each card's id (its high 16 bits), so a card from an earlier run never matches.
    pub(crate) run: u16,
    pub(crate) tabs: BTreeMap<TabId, TabRemote>,
    /// Cards, what each tab last showed, posts already retried (`push`, `cards`).
    pub(crate) push: crate::push::PushState,
}

impl Remote {
    /// `run`: a random number per run (cards from another run never match one of this run's).
    pub fn new(pairing: Pairing, run: u16) -> Remote {
        Remote {
            pairing,
            run,
            tabs: BTreeMap::new(),
            push: crate::push::PushState::default(),
        }
    }

    /// What the paired chat app allows.
    pub fn limits(&self) -> crate::Limits {
        crate::Limits::of(self.pairing.app)
    }

    pub fn pairing(&self) -> Pairing {
        self.pairing
    }

    /// Remote on for `tab`: a new topic the first time, the same one reopened after.
    pub fn tab_on(&mut self, tab: TabId, title: &str, agent: &str) -> Vec<Out> {
        let name = thread_name(title, agent, self.limits().name_max);
        let Some(t) = self.tabs.get_mut(&tab).filter(|t| !t.gone) else {
            let t = TabRemote {
                on: true,
                name: name.clone(),
                named: name.clone(),
                ..TabRemote::default()
            };
            self.tabs.insert(tab, t);
            return vec![Out::MakeThread { tab, name }];
        };
        if t.on {
            return Vec::new();
        }
        t.on = true;
        t.name = name;
        let Some(thread) = t.thread else {
            return Vec::new();
        };
        let mut out = vec![Out::ReopenThread { thread }];
        out.extend(rename_if_needed(t, thread));
        out
    }

    /// Remote off for `tab` (at the Mac or `/land`).
    pub fn tab_off(&mut self, tab: TabId) -> Vec<Out> {
        self.land(tab, LANDED)
    }

    /// The tab was renamed (by you, or its first message).
    pub fn tab_renamed(&mut self, tab: TabId, title: &str, agent: &str) -> Vec<Out> {
        let max = self.limits().name_max;
        let Some(t) = self.tabs.get_mut(&tab) else {
            return Vec::new();
        };
        t.name = thread_name(title, agent, max);
        match t.thread {
            Some(thread) if t.on => rename_if_needed(t, thread).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The tab closed.
    pub fn tab_closed(&mut self, tab: TabId) -> Vec<Out> {
        let Some(t) = self.tabs.get_mut(&tab) else {
            return Vec::new();
        };
        if t.thread.is_none() {
            t.gone = true;
            t.on = false;
            t.queued.clear();
            return Vec::new();
        }
        let out = self.land(tab, TAB_CLOSED);
        self.tabs.remove(&tab);
        out
    }

    /// The chat app made `tab`'s topic: send what waited for it (or close it, if the tab landed or closed since).
    pub fn thread_made(&mut self, tab: TabId, thread: ThreadId) -> Vec<Out> {
        let Some(t) = self.tabs.get_mut(&tab) else {
            return vec![Out::CloseThread { thread }];
        };
        t.thread = Some(thread);
        if t.gone {
            self.tabs.remove(&tab);
            return vec![Out::CloseThread { thread }];
        }
        if !t.on {
            return vec![Out::CloseThread { thread }];
        }
        let mut out: Vec<Out> = rename_if_needed(t, thread).into_iter().collect();
        out.extend(t.queued.drain(..).map(|d| d.to(Place::Thread(thread))));
        out
    }

    /// The chat app wouldn't make `tab`'s topic: remote goes off for it (what waited is dropped); turning it on
    /// again tries a new topic.
    pub fn thread_failed(&mut self, tab: TabId) -> Vec<Out> {
        if self.tabs.get(&tab).is_some_and(|t| t.thread.is_none()) {
            self.tabs.remove(&tab);
        }
        Vec::new()
    }

    /// Why every tab landed when someone joined, in the app's words.
    fn joined(&self) -> &'static str {
        match self.pairing.app {
            crate::ChatKind::Telegram => "✈ landed: someone joined this group",
            crate::ChatKind::Discord => "✈ landed: someone joined this server",
        }
    }

    /// Words typed in the main place, which reaches no tab.
    fn in_main(&self) -> &'static str {
        match self.pairing.app {
            crate::ChatKind::Telegram => {
                "Type in a tab's topic. Here in General, /list shows them."
            }
            crate::ChatKind::Discord => {
                "Type in a tab's thread. Here in the channel, /list shows them."
            }
        }
    }

    /// fuxx is quitting: every remote tab lands, saying so.
    pub fn quit(&mut self) -> Vec<Out> {
        self.land_all(QUIT).0
    }

    /// Someone joined the group: every remote tab lands, saying why.
    pub fn someone_joined(&mut self) -> Vec<Out> {
        self.land_all(self.joined()).0
    }

    /// The bot can't reach the group any more (token revoked, kicked, …): every tab off, nothing posted.
    pub fn trouble(&mut self) -> Vec<Out> {
        for t in self.tabs.values_mut() {
            t.on = false;
            t.queued.clear();
        }
        Vec::new()
    }

    /// The topics of the tabs that are remote (closed after a crash).
    pub fn open_threads(&self) -> Vec<ThreadId> {
        self.tabs
            .values()
            .filter(|t| t.on)
            .filter_map(|t| t.thread)
            .collect()
    }

    pub fn remote_tabs(&self) -> Vec<TabId> {
        self.tabs
            .iter()
            .filter(|(_, t)| t.on)
            .map(|(tab, _)| *tab)
            .collect()
    }

    /// The tab a topic belongs to, remote or not.
    pub(crate) fn tab_of(&self, thread: ThreadId) -> Option<TabId> {
        self.tabs
            .iter()
            .find(|(_, t)| t.thread == Some(thread))
            .map(|(tab, _)| *tab)
    }

    /// What an update means. `now` is the chat app's clock; `gap` says the Mac was away just before this batch.
    pub fn incoming(&mut self, msg: Incoming, now: u64, gap: bool, look: &impl Look) -> Step {
        if msg.chat != self.pairing.chat {
            return match msg.kind {
                Kind::AddedElsewhere => Step {
                    out: vec![Out::Leave { chat: msg.chat }],
                    to_tab: Vec::new(),
                },
                _ => Step::default(),
            };
        }
        match msg.kind {
            Kind::Joined => {
                let (out, tabs) = self.land_all(self.joined());
                return Step {
                    out,
                    to_tab: tabs.into_iter().map(|tab| ToTab::Land { tab }).collect(),
                };
            }
            Kind::AddedElsewhere => return Step::default(),
            _ if msg.user != self.pairing.user => return Step::default(),
            _ => {}
        }
        let place = msg.thread.map_or(Place::Main, Place::Thread);
        match msg.kind {
            Kind::Tap { tap, .. } if gap => ack(tap, AWAY),
            Kind::Tap { tap, card, choice } => self.tapped(tap, card, choice, msg.thread),
            _ if now.saturating_sub(msg.date) > LATE_AFTER => reply(place, LATE),
            Kind::NotText => reply(place, NOT_TEXT),
            Kind::Edited => reply(place, EDITED),
            Kind::Text(text) => self.text(place, text, look),
            Kind::Joined | Kind::AddedElsewhere => Step::default(),
        }
    }

    /// Words typed in `place`.
    fn text(&mut self, place: Place, text: String, look: &impl Look) -> Step {
        let tab = match place {
            Place::Thread(thread) => self.tab_of(thread).filter(|tab| self.tabs[tab].on),
            Place::Main => None,
        };
        let away = if place == Place::Main {
            self.in_main()
        } else {
            NOT_REMOTE
        };
        match (parse(&text), tab) {
            (Some(Phone::List), _) => self.list(place),
            (Some(Phone::Refused), _) => reply(place, AT_THE_MAC),
            (Some(Phone::Land), Some(tab)) => Step {
                out: self.tab_off(tab),
                to_tab: vec![ToTab::Land { tab }],
            },
            (Some(cmd), Some(tab)) => self.requested(tab, place, cmd, look),
            (None, Some(tab)) => self.typed(tab, text),
            (_, None) => reply(place, away),
        }
    }

    /// `/list`: a link to each remote tab's topic.
    fn list(&self, place: Place) -> Step {
        let chat = self.pairing.chat.0.to_string();
        let short = chat
            .strip_prefix("-100")
            .unwrap_or(chat.trim_start_matches('-'));
        let buttons: Vec<Vec<Button>> = self
            .tabs
            .values()
            .filter(|t| t.on)
            .filter_map(|t| {
                let thread = t.thread?;
                Some(vec![Button::Link {
                    label: t.named.clone(),
                    url: format!("https://t.me/c/{short}/{}", thread.0),
                }])
            })
            .collect();
        let text = if buttons.is_empty() { NO_TABS } else { TABS };
        let mut draft = Draft::text(text);
        draft.buttons = buttons;
        Step {
            out: vec![draft.to(place)],
            to_tab: Vec::new(),
        }
    }

    /// Lands `tab`, posting `why` in its topic before closing it.
    fn land(&mut self, tab: TabId, why: &str) -> Vec<Out> {
        let Some(t) = self.tabs.get_mut(&tab) else {
            return Vec::new();
        };
        let was_on = std::mem::take(&mut t.on);
        t.queued.clear();
        match t.thread {
            Some(thread) if was_on => vec![
                Draft::text(why).to(Place::Thread(thread)),
                Out::CloseThread { thread },
            ],
            _ => Vec::new(),
        }
    }

    fn land_all(&mut self, why: &str) -> (Vec<Out>, Vec<TabId>) {
        let tabs = self.remote_tabs();
        let out = tabs.iter().flat_map(|tab| self.land(*tab, why)).collect();
        (out, tabs)
    }
}

/// The topic's rename, when its name changed since it was last sent.
fn rename_if_needed(t: &mut TabRemote, thread: ThreadId) -> Option<Out> {
    (t.named != t.name).then(|| {
        t.named = t.name.clone();
        Out::RenameThread {
            thread,
            name: t.name.clone(),
        }
    })
}

pub(crate) fn reply(place: Place, text: &str) -> Step {
    Step {
        out: vec![Draft::text(text).to(place)],
        to_tab: Vec::new(),
    }
}

pub(crate) fn ack(tap: String, text: &str) -> Step {
    Step {
        out: vec![Out::Ack {
            tap,
            text: Some(text.into()),
        }],
        to_tab: Vec::new(),
    }
}

#[cfg(test)]
#[path = "remote_tests.rs"]
mod tests;
