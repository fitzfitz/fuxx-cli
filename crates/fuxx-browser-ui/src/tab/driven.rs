//! The tab's side of an agent that uses its page (Browser 2): who does, said in a strip under the bar with a button that
//! takes the page over or gives it back; the agent's cursor; the page kept for it (`kept`); and how far its console and
//! requests have been read.
//! Must not: hold an agent's step (`crate::steps` does, by the driver kept here), or know what an agent is.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, ClickEvent, Context, FontWeight, HighlightStyle, StyledText, Task, Window,
    div, prelude::*, px,
};

use fuxx_browser::dialog::Told;
use fuxx_browser::drive::{Cursor, Driver, Mark, Seen, Shows, Who};
use fuxx_ui::theme::{UiColors, hsla};

use super::BrowserTab;
use super::strip::{choice, strip_row};

mod kept;

use kept::Kept;

/// How far an agent has read a page's console and its scripts' requests (`fuxx_browser::drive::recorded`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Read {
    pub console: u64,
    pub requests: u64,
}

/// What fuxx keeps for the agents that use the page, each by its tab.
#[derive(Default)]
pub struct Heard {
    /// Each its own: what is new to one another may have read.
    pub read: RefCell<HashMap<u64, Read>>,
    pub told: RefCell<Told>,
    /// How the page was before the act that made it ask something (`crate::steps::Reach::keep`).
    pub before: RefCell<Option<Seen>>,
}

/// An agent as the tab draws it.
#[derive(Clone)]
pub struct Agent {
    pub who: Who,
    /// Its mark in the page: its cursor, and what says that it thinks.
    pub drawn: Mark,
    /// Its logo, `MARK` square.
    pub mark: Rc<dyn Fn(&App) -> AnyElement>,
}

/// How large `Agent::mark` is.
pub const MARK: f32 = 18.0;

#[derive(Default)]
pub(super) struct Driven {
    driver: Driver,
    /// Those that have used the page, or wait for it.
    agents: Vec<Agent>,
    /// What the strip says now.
    says: Option<Says>,
    kept: Kept,
    /// There while Take over stands out.
    points: Option<Task<()>>,
    /// Looks again when what it says ends by itself; there only then.
    _watch: Option<Task<()>>,
}

/// The strip's words, who they are about, and its button.
#[derive(Clone, Debug, PartialEq)]
struct Says {
    who: u64,
    words: String,
    bold: Range<usize>,
    dim: Range<usize>,
    /// Its button gives the page back, and doesn't take it over.
    gives: bool,
}

impl Says {
    fn new(shows: Shows<'_>) -> Self {
        let (who, bold, plain, dim) = match shows {
            Shows::Using(who) => (who, who.name.clone(), " is using this page", String::new()),
            Shows::Thinking(who) => {
                let thinks = " is thinking about this page";
                (who, who.name.clone(), thinks, String::new())
            }
            Shows::Typing(who) => (
                who,
                who.name.clone(),
                "",
                " waits while you type".to_string(),
            ),
            Shows::Yours { who, waits } => {
                let waits = waits.then(|| format!(" {} is waiting", who.name));
                let have = "You have the page.".to_string();
                (who, have, "", waits.unwrap_or_default())
            }
        };
        let words = format!("{bold}{plain}{dim}");
        Self {
            who: who.id,
            bold: 0..bold.len(),
            dim: words.len() - dim.len()..words.len(),
            words,
            gives: matches!(shows, Shows::Yours { .. }),
        }
    }
}

impl BrowserTab {
    pub fn heard(&self) -> &Heard {
        &self.heard
    }

    /// `agent` is about to use the page, or to wait for it: how it is drawn from now on.
    pub fn meet_agent(&mut self, agent: Agent) {
        self.driven.agents.retain(|a| a.who.id != agent.who.id);
        self.driven.agents.push(agent);
    }

    /// `f` of who uses the page, and the strip as it is after that.
    pub fn driver<R>(&mut self, f: impl FnOnce(&mut Driver) -> R, cx: &mut Context<Self>) -> R {
        let done = f(&mut self.driven.driver);
        self.follow_driver(cx);
        let ends = self.driven.driver.next(Instant::now()).is_some();
        self.driven._watch = ends.then(|| {
            cx.spawn(async move |this, cx| {
                loop {
                    let next =
                        this.read_with(cx, |this, _| this.driven.driver.next(Instant::now()));
                    let Ok(Some(wait)) = next else { return };
                    cx.background_executor().timer(wait).await;
                    if this.update(cx, |this, cx| this.follow_driver(cx)).is_err() {
                        return;
                    }
                }
            })
        });
        done
    }

    fn follow_driver(&mut self, cx: &mut Context<Self>) {
        let says = self.driven.driver.shows(Instant::now()).map(Says::new);
        if says != self.driven.says {
            self.driven.says = says;
            cx.notify();
        }
        let kept = self.to_tell(cx);
        if kept != self.driven.kept {
            self.driven.kept = kept;
            self.tell_held();
        }
    }

    /// The turn of agent `id` is over, or its tab is gone.
    pub fn agent_ended(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.agent(id).is_none() {
            return;
        }
        self.driver(|d| d.ended(id, Instant::now()), cx);
        self.driven.agents.retain(|a| a.who.id != id);
    }

    /// How the cursor of agent `id` looks for a step it does for `why`.
    pub fn agent_cursor(&self, id: u64, why: Option<String>, cx: &App) -> Cursor {
        Cursor {
            mark: self.drawn(id),
            why,
            moves: !cx.reduce_motion(),
            ..Cursor::default()
        }
    }

    fn agent(&self, id: u64) -> Option<&Agent> {
        self.driven.agents.iter().find(|a| a.who.id == id)
    }

    fn drawn(&self, id: u64) -> Mark {
        self.agent(id).map(|a| a.drawn.clone()).unwrap_or_default()
    }

    /// Take over: the page is yours, and has the keyboard.
    pub fn take_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.driver(Driver::take, cx);
        self.focus.focus(window, cx);
        self.wants_keyboard.set(true);
        cx.notify();
    }

    /// Give back: what an agent waits to do is done now.
    pub fn give_back(&mut self, cx: &mut Context<Self>) {
        self.driver(|d| d.give(Instant::now()), cx);
    }

    /// Who uses the page, if an agent does.
    pub(super) fn driven_strip(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let says = self.driven.says.clone()?;
        let mark = self.agent(says.who).map(|a| (a.mark)(cx));
        let semibold = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let dim = HighlightStyle::color(hsla(ui.text_dim));
        let button = if says.gives {
            choice("page-give", "Give back", true, ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.give_back(cx)))
        } else {
            choice("page-take", "Take over", self.driven.points.is_some(), ui).on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.take_over(window, cx);
                }),
            )
        };
        let words =
            StyledText::new(says.words).with_highlights([(says.bold, semibold), (says.dim, dim)]);
        Some(
            strip_row(ui)
                .children(mark)
                .child(div().flex_1().min_w(px(0.0)).truncate().child(words))
                .child(button)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "driven_tests.rs"]
mod tests;
