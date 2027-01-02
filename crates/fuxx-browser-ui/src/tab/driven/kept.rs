//! The page kept for the agent that uses it, as `Driver::hold` says: told to it whenever that changes, and again to each new
//! page; and a press in it that makes Take over stand out. Must not: lock the page (`drive/hold.js` does).

use std::time::{Duration, Instant};

use gpui::{App, Context};
use serde_json::Map;

use fuxx_browser::drive::{Cursor, Held, Hold, cursor_gone_js, cursor_leaves_js, free_js};

use crate::tab::BrowserTab;

/// How long Take over stands out once the person pressed something in a page that is kept from them.
const POINTS: Duration = Duration::from_millis(1800);

/// What the page was last told of who it is kept for.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) enum Kept {
    #[default]
    Free,
    /// Free, its agent on another page.
    Away,
    /// Free, the cursor still on it.
    Rests(Cursor),
    Held(Held),
}

impl BrowserTab {
    /// What the page should know now of who it is kept for.
    pub(super) fn to_tell(&self, cx: &App) -> Kept {
        let (who, works) = match self.driven.driver.hold(Instant::now()) {
            Hold::Free => return Kept::Free,
            Hold::Away => return Kept::Away,
            Hold::Rests(who) => return Kept::Rests(self.agent_cursor(who.id, None, cx)),
            Hold::Acts(who) => (who, false),
            Hold::Works(who) => (who, true),
        };
        Kept::Held(Held {
            mark: self.drawn(who.id),
            name: who.name.clone(),
            works,
            moves: !cx.reduce_motion(),
            few: self.surface().is_some_and(|s| s.drawn().is_some()),
        })
    }

    pub(super) fn tell_held(&self) {
        let at = self.driven.driver.cursor();
        let script = match &self.driven.kept {
            Kept::Held(held) => held.script(at),
            Kept::Rests(cursor) => cursor.rests(at),
            Kept::Away => return self.leaves_page(cursor_leaves_js()),
            Kept::Free => return self.page_goes_free(),
        };
        self.tell_picker(&script.body, &script.args);
    }

    /// The bar shows another state of the page, which may be another page: it is told again whose it is.
    pub(in crate::tab) fn hold_follows(&self) {
        if let Kept::Held(_) | Kept::Rests(_) = self.driven.kept {
            self.tell_held();
        }
    }

    /// The person pressed something in the page while it is kept from them: the way out stands out for a moment.
    pub(in crate::tab) fn on_locked(&mut self, cx: &mut Context<Self>) {
        self.driven.points = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(POINTS).await;
            // The tab may be gone.
            let _ = this.update(cx, |this, cx| {
                this.driven.points = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// As if a press in the kept page was just told (the UI screenshots).
    #[cfg(feature = "ui-shots")]
    pub fn show_locked(&mut self, cx: &mut Context<Self>) {
        self.on_locked(cx);
    }

    /// Nothing of an agent's is on the page any more.
    pub(in crate::tab) fn page_goes_free(&self) {
        self.leaves_page(cursor_gone_js());
    }

    fn leaves_page(&self, cursor: &str) {
        let script = format!("{}\n{cursor}", free_js());
        self.tell_picker(&script, &Map::new());
    }
}
