//! The New Tab page (chore 2026-12-29): what ⌘T opens, a search box over every kind of tab, the one ⌘T makes already
//! chosen. Must not: open a tab itself (`open.rs`), or be the + menu (`menu.rs`: they share `Choosing`).

pub mod place;
mod shell;
pub mod tab_item;

use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::components::overlay_panel;
use fuxx_ui::theme::{ActiveTheme, hsla};
use gpui::{
    AnyElement, App, Context, EventEmitter, FocusHandle, Focusable, Render, Subscription, Window,
    div, prelude::*, px,
};

use super::choosing::Choosing;
use super::menu::{IconNext, IconPrev, PLACEHOLDER, SelectNext, SelectPrev};
use super::model::{AgentRow, Choice, Lit, MenuModel, NewKind};
use super::results::{Line, TabEntry};
use crate::agent_detect::Found;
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
        tabs: Vec<TabEntry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| NameInput::new(String::new(), window, cx));
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.confirm(cx),
                // Only Escape: the box losing the keyboard (another tab, another app) sends it too, and the page stays.
                NameInputEvent::Cancel if input.focus_handle(cx).is_focused(window) => {
                    if input.read(cx).text().is_empty() {
                        cx.emit(NewTabPageEvent::Back);
                    } else {
                        this.clear(cx);
                    }
                }
                NameInputEvent::Cancel => {}
            }
        });
        let changes = cx.observe(&input, |this, _, cx| {
            if this.choosing.query_changed(cx) {
                cx.notify();
            }
        });
        let focus = input.focus_handle(cx);
        let looked = cx.on_focus(&focus, window, |_, _, cx| cx.emit(NewTabPageEvent::Looked));
        Self {
            choosing: Choosing::new(input, agents, commands, &origin.plan, tabs, origin.local),
            origin,
            _subscriptions: [events, changes, looked],
        }
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        self.choosing.input.update(cx, |input, cx| {
            input.set_text(String::new());
            cx.notify();
        });
    }

    /// ⌘T from another tab of its pane: that tab's kind is chosen now, nothing typed.
    pub fn retarget(&mut self, origin: Origin, cx: &mut Context<Self>) {
        self.clear(cx);
        let agents = std::mem::take(&mut self.choosing.model.agents);
        self.choosing.model = MenuModel::new(agents, &origin.plan);
        self.origin = origin;
        cx.notify();
    }

    /// The open tabs as they are now.
    pub fn set_tabs(&mut self, tabs: Vec<TabEntry>, cx: &mut Context<Self>) {
        if self.choosing.tabs != tabs {
            self.choosing.tabs = tabs;
            self.relist(cx);
        }
    }

    /// The rows again (the browser's history was read).
    pub fn relist(&mut self, cx: &mut Context<Self>) {
        if !self.choosing.model.query.is_empty() {
            self.choosing.relist(cx);
            cx.notify();
        }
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

    fn step(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.choosing.model.step(delta);
        cx.notify();
    }

    fn side(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.choosing.model.side(delta) {
            cx.notify();
        }
    }
}

impl Render for NewTabPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let model = &self.choosing.model;
        let ink = |lit: Lit| {
            let lit = model.lit == Some(lit);
            hsla(if lit { ui.text } else { ui.text_dim })
        };
        let rows: Vec<AnyElement> = if model.query.is_empty() {
            let kinds = NewKind::ALL.map(|k| (k.name().to_string(), Lit::Icon(k)));
            let agents = model.agents.iter();
            let agents = agents.map(|a| (a.name.clone(), Lit::Agent(a.preset)));
            let all = kinds.into_iter().chain(agents);
            all.map(|(name, lit)| div().text_color(ink(lit)).child(name).into_any_element())
                .collect()
        } else {
            let lines = model.lines.iter().enumerate();
            lines
                .map(|(at, line)| match line {
                    Line::Heading(h) => div().child(*h).into_any_element(),
                    Line::Row(r) => div()
                        .text_color(ink(Lit::Line(at)))
                        .child(r.label.clone())
                        .into_any_element(),
                })
                .collect()
        };
        let empty = self.choosing.input.read(cx).text().is_empty();
        div()
            .size_full()
            .p(px(20.0))
            .key_context(if model.query.is_empty() {
                "NewTabPage icons"
            } else {
                "NewTabPage"
            })
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.step(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(1, cx)))
            .on_action(cx.listener(|this, _: &IconPrev, _, cx| this.side(-1, cx)))
            .on_action(cx.listener(|this, _: &IconNext, _, cx| this.side(1, cx)))
            .child(overlay_panel::filter_box(
                &ui,
                &self.choosing.input,
                empty,
                PLACEHOLDER,
            ))
            .children(rows)
    }
}
