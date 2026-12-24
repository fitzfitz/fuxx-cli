//! Shared test fixtures: a paired core with one remote tab whose topic exists, a tab's view, and updates from you.

use crate::{
    CardId, ChatId, Incoming, Kind, Look, Out, Pairing, Remote, Step, TabView, ThreadId, UserId,
};
use fuxx_base::ids::TabId;
use fuxx_wire::status::Status;

pub(crate) const CHAT: ChatId = ChatId(-1_001_234_567_890);
pub(crate) const YOU: UserId = UserId(42);
pub(crate) const NOW: u64 = 2_000_000;
pub(crate) const TAB: TabId = TabId(1);
pub(crate) const TOPIC: ThreadId = ThreadId(7);

/// A core with `TAB` remote and its topic made.
pub(crate) fn flying() -> Remote {
    flying_on(crate::ChatKind::Telegram)
}

/// `flying` paired on `app`.
pub(crate) fn flying_on(app: crate::ChatKind) -> Remote {
    let mut r = Remote::new(
        Pairing {
            chat: CHAT,
            user: YOU,
            app,
        },
        1,
    );
    r.tab_on(TAB, "api-refactor", "claude");
    r.thread_made(TAB, TOPIC);
    r
}

/// A working tab with nothing open.
pub(crate) fn view() -> TabView {
    TabView {
        title: "api-refactor".into(),
        agent: "claude".into(),
        conversation: "c1".into(),
        status: Status::Working,
        for_secs: 0,
        step: None,
        ask: None,
        settled: Vec::new(),
        todos: Vec::new(),
        lanes_header: None,
        lanes: Vec::new(),
        models: Vec::new(),
        model_now: None,
        modes: Vec::new(),
        mode_now: None,
    }
}

/// A `Look` that always shows this view.
pub(crate) struct Sees(pub(crate) TabView);

impl Look for Sees {
    fn view(&self, _tab: TabId) -> Option<TabView> {
        Some(self.0.clone())
    }
}

pub(crate) fn typed(r: &mut Remote, words: &str, look: &impl Look) -> Step {
    let msg = Incoming {
        chat: CHAT,
        user: YOU,
        thread: Some(TOPIC),
        date: NOW,
        threads_on: true,
        kind: Kind::Text(words.into()),
    };
    r.incoming(msg, NOW, false, look)
}

pub(crate) fn tap(r: &mut Remote, card: CardId, choice: u8) -> Step {
    let msg = Incoming {
        chat: CHAT,
        user: YOU,
        thread: Some(TOPIC),
        date: NOW,
        threads_on: true,
        kind: Kind::Tap {
            tap: "t".into(),
            card,
            choice,
        },
    };
    r.incoming(msg, NOW, false, &Sees(view()))
}

/// The posts in `out` as the phone shows them (their markdown read, no markup).
pub(crate) fn posts(out: &[Out]) -> Vec<String> {
    out.iter()
        .filter_map(|o| match o {
            Out::Post { text, .. } => Some(crate::telegram::html::plain_text(text, usize::MAX)),
            _ => None,
        })
        .collect()
}

/// The first card posted in `out`.
pub(crate) fn card_of(out: &[Out]) -> CardId {
    out.iter()
        .find_map(|o| match o {
            Out::Post {
                card: Some(card), ..
            } => Some(*card),
            _ => None,
        })
        .expect("a card")
}
