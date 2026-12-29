//! The pane bar's + menu (chore 2026-11-23): its search box over the kinds and the agents, and the Workspace's side of it
//! (open, act, close). Must not: open a tab itself (`open.rs`) or decide what is listed (`results.rs`).

use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::overlay::Overlay;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use fuxx_ui::components::popup::{self, Buttons, Placement};
use gpui::{
    Anchor, AnyElement, AnyView, App, Bounds, ClickEvent, Context, Entity, EventEmitter,
    FocusHandle, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render,
    ScrollHandle, SharedString, Subscription, Window, actions, canvas, div, point, prelude::*, px,
};

use super::agents::{agent_logo, history_for, preset_commands};
use super::model::{AgentRow, Choice, Lit, MenuModel, NewKind, NewTabPlan, plan_like};
use super::results::{Line, Row, RowIcon, Sources, TabEntry, results};
use crate::agent_detect::Found;
use crate::workspace::Workspace;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::components::overlay_panel;
use fuxx_ui::components::scrollbar::{self, Axis as ScrollAxis};
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;
use fuxx_workspace::model::PaneId;

// ---- The menu over the window (GPUI) ----

// Bound in main.rs under the "NewTabMenu" key context, as "Palette" is: ↑↓ always; ←→ only while
// the icon row is lit (its context then says `icons`), else they stay the caret's. Enter and
// Escape are the box's own.
actions!(new_tab_menu, [SelectPrev, SelectNext, IconPrev, IconNext]);

/// The panel's width, its search box's placeholder, and its parts' sizes (the designer's spec).
pub const PANEL_WIDTH: f32 = 290.0;
pub const PLACEHOLDER: &str = "Search tabs, files, URLs, agents\u{2026}";
const BUTTON: f32 = 28.0;
const BUTTON_ICON: f32 = 14.0;
const AGENT_ROW: f32 = 28.0;
const LOGO: f32 = 16.0;
const RESULT_ROW: f32 = 26.0;
const RESULT_ICON: f32 = 14.0;
const HEADING: f32 = 22.0;
/// At most this many agent rows show; more scroll.
pub const MAX_AGENT_ROWS: usize = 8;
/// Its tooltip.
pub const NOT_FOUND_TIP: &str = "Not found on your PATH";

pub enum NewTabMenuEvent {
    /// Do this (the menu closes first).
    Pick(Choice),
    /// Escape with nothing typed, or the box lost focus.
    Close,
}

/// The + menu: its search box (a `NameInput`, as the palette's) and its model.
pub struct NewTabMenu {
    input: Entity<NameInput>,
    model: MenuModel,
    /// The presets' commands its agent rows were made for (PATH answers for others are
    /// dropped).
    commands: Vec<String>,
    /// The tabs, as they were at open.
    tabs: Vec<TabEntry>,
    /// The workspace is on this Mac: a files row.
    files: bool,
    icons: ScrollHandle,
    agent_scroll: ScrollHandle,
    results_scroll: ScrollHandle,
    /// Where the panel was last drawn (the UI screenshots read it).
    panel_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    _input_events: Subscription,
    _input_changes: Subscription,
}

impl EventEmitter<NewTabMenuEvent> for NewTabMenu {}

impl Focusable for NewTabMenu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl NewTabMenu {
    pub fn new(
        agents: Vec<AgentRow>,
        commands: Vec<String>,
        plan: &NewTabPlan,
        tabs: Vec<TabEntry>,
        files: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| NameInput::new(String::new(), window, cx));
        let input_events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.confirm(cx),
                // Escape with something typed clears it; with nothing (or the box losing the
                // keyboard) the menu closes.
                NameInputEvent::Cancel => {
                    let typed = !input.read(cx).text().is_empty();
                    if typed && input.focus_handle(cx).is_focused(window) {
                        input.update(cx, |input, cx| {
                            input.set_text(String::new());
                            cx.notify();
                        });
                    } else {
                        cx.emit(NewTabMenuEvent::Close);
                    }
                }
            }
        });
        let input_changes = cx.observe(&input, |this, _, cx| this.query_changed(cx));
        Self {
            input,
            model: MenuModel::new(agents, plan),
            commands,
            tabs,
            files,
            icons: ScrollHandle::new(),
            agent_scroll: ScrollHandle::new(),
            results_scroll: ScrollHandle::new(),
            panel_bounds: Rc::default(),
            _input_events: input_events,
            _input_changes: input_changes,
        }
    }

    /// The box changed: its rows again, only when the query did (a caret move notifies too).
    fn query_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().to_string();
        let query = if text.trim().is_empty() { "" } else { &text };
        if query != self.model.query {
            self.relist_for(&text, cx);
        }
    }

    /// The rows again for what is typed (the browser history came).
    pub fn relist(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text().to_string();
        self.relist_for(&text, cx);
    }

    fn relist_for(&mut self, text: &str, cx: &mut Context<Self>) {
        let lines = if text.trim().is_empty() {
            Vec::new()
        } else {
            let history = history_for(text, cx);
            results(
                text,
                &Sources {
                    agents: &self.model.agents,
                    tabs: &self.tabs,
                    history: &history,
                    files: self.files,
                },
            )
        };
        self.model.set_results(text, lines);
        self.scroll_to_lit();
        cx.notify();
    }

    /// The PATH answers for `commands` came.
    pub fn set_found(&mut self, commands: &[String], found: &[Found], cx: &mut Context<Self>) {
        if commands == self.commands {
            self.model.set_found(found);
            cx.notify();
        }
    }

    /// Enter: the lit item (with nothing typed and nothing lit, ⌘T's).
    fn confirm(&mut self, cx: &mut Context<Self>) {
        if let Some(choice) = self.model.chosen() {
            cx.emit(NewTabMenuEvent::Pick(choice));
        }
    }

    /// A click: `lit` lights (if it can be chosen), then it's done.
    fn pick(&mut self, lit: Lit, cx: &mut Context<Self>) {
        self.model.hover(lit.clone());
        if self.model.lit == Some(lit) {
            self.confirm(cx);
        }
    }

    /// The pointer moved onto `lit`: it lights (a redraw only if that changed). Only a move
    /// does it, so rows drawn again under a still pointer while you type never take the light.
    fn hover(&mut self, lit: Lit, cx: &mut Context<Self>) {
        if self.model.hover(lit) {
            cx.notify();
        }
    }

    fn select_by(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.model.step(delta);
        self.scroll_to_lit();
        cx.notify();
    }

    fn side(&mut self, delta: i32, cx: &mut Context<Self>) {
        if self.model.side(delta) {
            cx.notify();
        }
    }

    fn scroll_to_lit(&self) {
        match self.model.lit {
            Some(Lit::Agent(p)) => {
                if let Some(at) = self.model.agents.iter().position(|a| a.preset == p) {
                    self.agent_scroll.scroll_to_item(at);
                }
            }
            Some(Lit::Line(at)) => self.results_scroll.scroll_to_item(at),
            _ => {}
        }
    }

    /// The icon row: Terminal, Browser, File; the lit one's name and key at its right.
    fn icon_row(&self, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let buttons: Vec<AnyElement> = NewKind::ALL
            .iter()
            .map(|&k| {
                let lit = self.model.lit == Some(Lit::Icon(k));
                let tip: SharedString = self.model.tooltip(k).into();
                let ink = if lit { ui.text } else { ui.text_dim };
                div()
                    .id(("new-tab-menu-icon", k as usize))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(BUTTON))
                    .rounded(px(6.0))
                    .when(lit, |b| b.bg(hsla(ui.panel_hover)))
                    .cursor_pointer()
                    .child(fuxx_ui::icons::icon(k.icon(), px(BUTTON_ICON), hsla(ink)))
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        this.hover(Lit::Icon(k), cx)
                    }))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(Lit::Icon(k), cx)),
                    )
                    .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone())).into() })
                    .into_any_element()
            })
            .collect();
        let meta = self.model.icon_meta().map(|(name, key)| {
            div()
                .flex_none()
                .flex()
                .gap(px(8.0))
                .pr(px(6.0))
                .text_size(px(text::MENU_META))
                .child(div().text_color(hsla(ui.text_dim)).child(name))
                .children(key.map(|key| div().text_color(hsla(ui.text_faint)).child(key)))
        });
        div()
            .id("new-tab-menu-icons")
            .flex()
            .items_center()
            .h(px(BUTTON))
            .gap(px(2.0))
            .track_scroll(&self.icons)
            .children(buttons)
            .child(div().flex_1())
            .children(meta)
            .into_any_element()
    }

    /// The agent rows (one per preset; at most `MAX_AGENT_ROWS` show, the rest scroll under an
    /// overlay thumb).
    fn agent_list(&self, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = self
            .model
            .agents
            .iter()
            .map(|a| self.agent_row(a, ui, cx))
            .collect();
        let n = rows.len();
        let viewport = n.min(MAX_AGENT_ROWS) as f32 * AGENT_ROW;
        let content = n as f32 * AGENT_ROW;
        let handle = self.agent_scroll.clone();
        let ink = ui.text;
        div()
            .relative()
            .child(
                div()
                    .id("new-tab-menu-agents")
                    .flex()
                    .flex_col()
                    .max_h(px(viewport))
                    .overflow_y_scroll()
                    .track_scroll(&self.agent_scroll)
                    .children(rows),
            )
            .when(n > MAX_AGENT_ROWS, |list| {
                list.child(
                    canvas(
                        |_, _, _| {},
                        move |area, _, window, _| {
                            let offset = -f32::from(handle.offset().y);
                            if let Some(t) = scrollbar::thumb(viewport, content, offset) {
                                let alpha = scrollbar::alpha(Duration::ZERO, false);
                                scrollbar::paint(
                                    window,
                                    area,
                                    ScrollAxis::Vertical,
                                    &t,
                                    alpha,
                                    ink,
                                );
                            }
                        },
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
            })
            .into_any_element()
    }

    /// A preset's row: its logo, its name, and its slot (⌘T on the row ⌘T would open; "Not
    /// installed", the row greyed and not choosable, when its command isn't on your PATH).
    fn agent_row(&self, a: &AgentRow, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let enabled = a.enabled();
        let preset = a.preset;
        let lit = enabled && self.model.lit == Some(Lit::Agent(preset));
        let ink = if enabled { ui.text } else { ui.text_faint };
        div()
            .id(("new-tab-menu-agent", preset))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(AGENT_ROW))
            .pl(px(8.0))
            .pr(px(8.0))
            .rounded(px(6.0))
            .text_size(px(text::MENU))
            .when(lit, |r| r.bg(hsla(ui.panel_hover)))
            .child(agent_logo(a, LOGO, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(hsla(ink))
                    .child(a.name.clone()),
            )
            .children(self.model.agent_slot(a).map(|slot| {
                div()
                    .flex_none()
                    .text_size(px(text::KEYS))
                    .text_color(hsla(ui.text_faint))
                    .child(slot)
            }))
            .when(enabled, |r| {
                r.cursor_pointer()
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        this.hover(Lit::Agent(preset), cx)
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.pick(Lit::Agent(preset), cx)
                    }))
            })
            .when(!enabled, |r| {
                r.tooltip(|_, cx| -> AnyView { cx.new(|_| Tip(NOT_FOUND_TIP.into())).into() })
            })
            .into_any_element()
    }

    /// The typed results under their headings, or one line when nothing matches.
    fn results_list(&self, ui: &UiColors, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        if self.model.lines.is_empty() {
            return div()
                .px(px(8.0))
                .py(px(4.0))
                .text_size(px(text::MENU))
                .text_color(hsla(ui.text_dim))
                .child(format!(
                    "No matches for \u{2018}{}\u{2019}",
                    self.model.query.trim()
                ))
                .into_any_element();
        }
        let lines: Vec<AnyElement> = self
            .model
            .lines
            .iter()
            .enumerate()
            .map(|(at, line)| match line {
                Line::Heading(h) => div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(px(HEADING))
                    .px(px(8.0))
                    .text_size(px(text::MENU_META))
                    .text_color(hsla(ui.text_dim))
                    .child(*h)
                    .into_any_element(),
                Line::Row(row) => self.result_row(at, row, ui, cx),
            })
            .collect();
        let max_h = fuxx_ui::components::pick_rows::list_max_height(f32::from(
            window.viewport_size().height,
        ));
        div()
            .id("new-tab-menu-results")
            .flex()
            .flex_col()
            .max_h(px(max_h))
            .overflow_y_scroll()
            .track_scroll(&self.results_scroll)
            .children(lines)
            .into_any_element()
    }

    fn result_row(
        &self,
        at: usize,
        row: &Row,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let lit = row.enabled && self.model.lit == Some(Lit::Line(at));
        let icon = match row.icon {
            RowIcon::Icon(icon) => {
                fuxx_ui::icons::icon(icon, px(RESULT_ICON), hsla(ui.text_dim)).into_any_element()
            }
            RowIcon::Agent(p) => match self.model.agents.iter().find(|a| a.preset == p) {
                Some(a) => agent_logo(a, RESULT_ICON, cx),
                None => div().size(px(RESULT_ICON)).into_any_element(),
            },
            RowIcon::Tab(icon) => crate::tab_bar::tile(icon, ui, cx).into_any_element(),
        };
        let ink = if row.enabled { ui.text } else { ui.text_faint };
        div()
            .id(("new-tab-menu-row", at))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(RESULT_ROW))
            .px(px(8.0))
            .rounded(px(5.0))
            .text_size(px(text::MENU))
            .when(lit, |r| r.bg(hsla(ui.panel_hover)))
            .child(icon)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(hsla(ink))
                    .child(fuxx_ui::components::pick_rows::highlighted(
                        &row.label,
                        &row.positions,
                    )),
            )
            .children(row.meta.clone().map(|meta| {
                div()
                    .flex_none()
                    .max_w(px(120.0))
                    .truncate()
                    .text_size(px(text::MENU_META))
                    .text_color(hsla(ui.text_faint))
                    .child(meta)
            }))
            .when(row.enabled, |r| {
                r.cursor_pointer()
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        this.hover(Lit::Line(at), cx)
                    }))
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.pick(Lit::Line(at), cx)
                        }),
                    )
            })
            .into_any_element()
    }
}

impl Render for NewTabMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let empty = self.input.read(cx).text().is_empty();
        let field = overlay_panel::filter_box(&ui, &self.input, empty, PLACEHOLDER);
        let context = if matches!(self.model.lit, Some(Lit::Icon(_))) {
            "NewTabMenu icons"
        } else {
            "NewTabMenu"
        };
        let blank = self.model.query.is_empty();
        let hairline = || {
            div()
                .flex_none()
                .h(px(1.0))
                .mx(px(8.0))
                .bg(hsla(ui.panel_border))
        };
        let body: Vec<AnyElement> = if blank {
            let mut body = vec![self.icon_row(&ui, cx)];
            if !self.model.agents.is_empty() {
                body.push(hairline().into_any_element());
                body.push(self.agent_list(&ui, cx));
            }
            body
        } else {
            vec![self.results_list(&ui, window, cx)]
        };
        let bounds = self.panel_bounds.clone();
        overlay_panel::shell(&ui, PANEL_WIDTH)
            .relative()
            .key_context(context)
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.select_by(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select_by(1, cx)))
            .on_action(cx.listener(|this, _: &IconPrev, _, cx| this.side(-1, cx)))
            .on_action(cx.listener(|this, _: &IconNext, _, cx| this.side(1, cx)))
            .child(field)
            .children(body)
            .child(
                canvas(move |b, _, _| bounds.set(Some(b)), |_, _, _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
    }
}

/// The UI screenshots' look inside.
#[cfg(feature = "ui-shots")]
impl NewTabMenu {
    pub fn model(&self) -> &MenuModel {
        &self.model
    }

    pub fn panel_bounds(&self) -> Option<Bounds<Pixels>> {
        self.panel_bounds.get()
    }

    /// Where icon button `k`, agent row `n` (in order) or typed line `at` was last drawn.
    pub fn icon_bounds(&self, k: NewKind) -> Option<Bounds<Pixels>> {
        self.icons.bounds_for_item(k as usize)
    }

    pub fn agent_bounds(&self, n: usize) -> Option<Bounds<Pixels>> {
        self.agent_scroll.bounds_for_item(n)
    }

    pub fn line_bounds(&self, at: usize) -> Option<Bounds<Pixels>> {
        self.results_scroll.bounds_for_item(at)
    }

    pub fn box_text(&self, cx: &App) -> String {
        self.input.read(cx).text().to_string()
    }

    pub fn input_focused(&self, window: &Window, cx: &App) -> bool {
        self.input.focus_handle(cx).is_focused(window)
    }
}

// ---- The Workspace's side: open, act, close ----

/// An open + menu: whose pane, the point it hangs from (the +'s bottom left), and the menu.
pub(crate) struct OpenNewTabMenu {
    pub pane: PaneId,
    pub at: Point<Pixels>,
    pub menu: Entity<NewTabMenu>,
}

impl Overlay<Workspace> for OpenNewTabMenu {
    const CLOSES_WITH_FOCUS: bool = true;

    fn render(
        ws: &mut Workspace,
        _: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        ws.render_new_tab_menu(cx)
    }

    fn stands(&self, ws: &Workspace) -> bool {
        ws.model.pane(self.pane).is_some()
    }
}

/// How far the panel sits from the +'s bottom left, and from the window's edges.
const OFFSET: (f32, f32) = (-8.0, 4.0);
const EDGE_MARGIN: f32 = 8.0;

impl Workspace {
    /// A click on `pane`'s +: its menu opens hanging from `at` (the +'s bottom left), its search
    /// box takes the keyboard; open on this pane already, it closes.
    pub(crate) fn toggle_new_tab_menu(
        &mut self,
        pane: PaneId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if (self.overlay.get::<OpenNewTabMenu>()).is_some_and(|m| m.pane == pane) {
            self.dismiss_new_tab_menu(window, cx);
            return;
        }
        if self.model.pane(pane).is_none() {
            return;
        }
        self.close_overlay();
        let local = self.pane_is_local(pane);
        let commands = preset_commands(cx);
        // Agents run only on this Mac: none in a workspace on another host.
        let agents = if local {
            self.agent_rows(cx)
        } else {
            Vec::new()
        };
        let shown = self
            .model
            .pane(pane)
            .and_then(|p| self.model.tab(p.active))
            .map(|t| t.data.as_ref());
        let plan = plan_like(shown, local);
        let tabs = self.tab_entries();
        let menu = cx.new(|cx| NewTabMenu::new(agents, commands, &plan, tabs, local, window, cx));
        cx.subscribe_in(&menu, window, Self::on_new_tab_menu_event)
            .detach();
        menu.focus_handle(cx).focus(window, cx);
        self.overlay.open(OpenNewTabMenu { pane, at, menu });
        if local {
            self.look_for_agents(cx);
        }
        self.load_history(cx);
        cx.notify();
    }

    /// The menu picked or closed; one already closed or replaced is ignored (its box's late
    /// "lost focus").
    fn on_new_tab_menu_event(
        &mut self,
        menu: &Entity<NewTabMenu>,
        event: &NewTabMenuEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(open) = (self.overlay.get::<OpenNewTabMenu>()).filter(|m| m.menu == *menu) else {
            return;
        };
        let pane = open.pane;
        match event {
            NewTabMenuEvent::Close => self.dismiss_new_tab_menu(window, cx),
            NewTabMenuEvent::Pick(choice) => {
                self.run_new_tab_choice(pane, choice.clone(), window, cx)
            }
        }
    }

    /// Escape, a click outside, the box losing the keyboard: the menu goes and the typing
    /// returns to the pane.
    pub(crate) fn dismiss_new_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take::<OpenNewTabMenu>().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// The open + menu, hanging from its +, with its click-away backdrop.
    fn render_new_tab_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.overlay.get::<OpenNewTabMenu>()?;
        self.model.pane(open.pane)?;
        Some(
            popup::backdrop(
                "new-tab-menu-backdrop",
                Buttons::LeftAndRight,
                false,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.dismiss_new_tab_menu(window, cx)
                }),
            )
            .child(popup::placed(
                Placement::at(open.at)
                    .anchor(Anchor::TopLeft)
                    .offset(point(px(OFFSET.0), px(OFFSET.1)))
                    .snap(px(EDGE_MARGIN)),
                div()
                    // Its own clicks don't reach the backdrop under it.
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                        cx.stop_propagation()
                    })
                    .on_mouse_down(MouseButton::Right, |_: &MouseDownEvent, _, cx| {
                        cx.stop_propagation()
                    })
                    .child(open.menu.clone()),
            ))
            .into_any_element(),
        )
    }
}
