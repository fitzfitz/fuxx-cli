//! The New Tab page (chore 2026-12-29): what ⌘T opens, a search box over every kind of tab, the one ⌘T makes already
//! chosen. Must not: open a tab itself (`open.rs`), or be the + menu (`menu.rs`: they share `Choosing`).

mod draw;
pub mod layout;
pub(crate) mod own_workspace;
pub mod place;
mod scenery;
mod shell;
pub mod tab_item;
pub mod words;

use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::theme::{ActiveTheme, hsla};
use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, Render, ScrollHandle,
    Subscription, Window, container_query, div, prelude::*,
};

use super::choosing::Choosing;
use super::last::LastRow;
use super::menu::{IconNext, IconPrev, SelectNext, SelectPrev};
use super::model::{AgentRow, Choice, Lit, MenuModel};
use super::results::{Order, TabEntry};
use crate::agent_detect::Found;
use draw::Glide;
use layout::{PageLayout, Step, step};
use scenery::Scenery;
use tab_item::Origin;

pub enum NewTabPageEvent {
    /// Do this; what opens takes the page's place.
    Pick(Choice),
    /// Escape with nothing typed.
    Back,
    /// It has the keyboard again: what it knows of the open tabs may be old.
    Looked,
}

pub struct NewTabPage {
    choosing: Choosing,
    origin: Origin,
    /// Where everything was last drawn: the arrow keys go by it.
    shown: PageLayout,
    glide: Glide,
    scenery: Entity<Scenery>,
    results_scroll: ScrollHandle,
    /// What the button went down on: a click is for that, though the press gave the page the keyboard and it was told
    /// what is new since.
    pressed: Option<Choice>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<NewTabPageEvent> for NewTabPage {}

impl Focusable for NewTabPage {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.choosing.input.focus_handle(cx)
    }
}

impl NewTabPage {
    pub fn new(
        origin: Origin,
        agents: Vec<AgentRow>,
        commands: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut input = NameInput::new(String::new(), window, cx);
            input.bare();
            input.stays();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, _, cx| match event {
            NameInputEvent::Confirm(_) => this.confirm(cx),
            NameInputEvent::Cancel if input.read(cx).text().is_empty() => {
                cx.emit(NewTabPageEvent::Back)
            }
            NameInputEvent::Cancel => this.clear(cx),
        });
        let changes = cx.observe(&input, |this, _, cx| {
            if this.choosing.query_changed(cx) {
                this.results_scroll.scroll_to_item(0);
                cx.notify();
            }
        });
        let focus = input.focus_handle(cx);
        let looked = cx.on_focus(&focus, window, |_, _, cx| cx.emit(NewTabPageEvent::Looked));
        Self {
            choosing: Choosing::new(
                input,
                MenuModel::on_page(agents, &origin.plan),
                Order::Page,
                commands,
                Vec::new(),
                origin.local,
            ),
            origin,
            shown: PageLayout::default(),
            glide: Glide::default(),
            scenery: cx.new(Scenery::new),
            results_scroll: ScrollHandle::new(),
            pressed: None,
            _subscriptions: [events, changes, looked],
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.choosing.input.update(cx, |input, cx| {
            input.set_text(String::new());
            cx.notify();
        });
    }

    /// ⌘T from another tab of its pane: that tab's kind is chosen now, nothing typed, and `last` is what you did last
    /// there.
    pub fn retarget(&mut self, origin: Origin, last: Vec<LastRow>, cx: &mut Context<Self>) {
        self.clear(cx);
        let agents = std::mem::take(&mut self.choosing.model.agents);
        self.choosing.model = MenuModel::on_page(agents, &origin.plan);
        self.choosing.model.set_last(last);
        self.origin = origin;
        cx.notify();
    }

    /// The agents, and their `commands`, as they are now (Settings can change them while it is open). `set_known` lists
    /// what is typed again.
    pub fn set_agents(&mut self, agents: Vec<AgentRow>, commands: Vec<String>) {
        (self.choosing).set_agents(agents, commands, &self.origin.plan);
    }

    /// The open tabs and what you did last, as they are now (and the browser's history, read since).
    pub fn set_known(&mut self, tabs: Vec<TabEntry>, last: Vec<LastRow>, cx: &mut Context<Self>) {
        self.choosing.tabs = tabs;
        self.choosing.model.set_last(last);
        if !self.choosing.model.query.is_empty() {
            self.choosing.relist(cx);
        }
        cx.notify();
    }

    /// The PATH answers for `commands` came.
    pub fn set_found(&mut self, commands: &[String], found: &[Found], cx: &mut Context<Self>) {
        if self.choosing.set_found(commands, found) {
            cx.notify();
        }
    }

    /// Enter, or ⌘T on the page: what is chosen.
    pub fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(choice) = self.choosing.model.chosen() {
            cx.emit(NewTabPageEvent::Pick(choice));
        }
    }

    /// An arrow key: with nothing typed over the page, typed over the results' rows (↑↓; ←→ are the caret's).
    fn go(&mut self, way: Step, cx: &mut Context<Self>) {
        let model = &mut self.choosing.model;
        if model.query.is_empty() {
            let next = step(
                &self.shown.spots,
                model.lit.as_ref(),
                |l| model.can_light(l),
                way,
            );
            if !next.is_some_and(|lit| model.hover(lit)) {
                return;
            }
        } else {
            model.step(if way == Step::Up { -1 } else { 1 });
            if let Some(Lit::Line(at)) = model.lit {
                self.results_scroll.scroll_to_item(at);
            }
        }
        cx.notify();
    }
}

impl Render for NewTabPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blank = self.choosing.model.query.is_empty();
        let page = cx.entity();
        div()
            .size_full()
            .overflow_hidden()
            .bg(hsla(cx.theme().ui().card))
            .key_context(if blank {
                "NewTabPage icons"
            } else {
                "NewTabPage"
            })
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.go(Step::Up, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.go(Step::Down, cx)))
            .on_action(cx.listener(|this, _: &IconPrev, _, cx| this.go(Step::Left, cx)))
            .on_action(cx.listener(|this, _: &IconNext, _, cx| this.go(Step::Right, cx)))
            // A press beside everything: the box has the keyboard again.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    let focus = this.choosing.input.focus_handle(cx);
                    focus.focus(window, cx);
                }),
            )
            // Its pane's size, never the window's, and known before anything is drawn.
            .child(container_query(move |pane, window, cx| {
                let (width, height) = (f32::from(pane.width), f32::from(pane.height));
                page.update(cx, |page, cx| page.draw(width, height, window, cx))
            }))
    }
}

/// The UI screenshots' look inside.
#[cfg(feature = "ui-shots")]
impl NewTabPage {
    pub fn model(&self) -> &MenuModel {
        &self.choosing.model
    }

    pub fn shown(&self) -> &PageLayout {
        &self.shown
    }

    pub fn has_scenery(&self, cx: &App) -> bool {
        self.scenery.read(cx).is_shown()
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
