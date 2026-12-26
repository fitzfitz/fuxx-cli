//! Sidebar rows as tabs (M11; M11b: a row is a workspace): a row's right-click menu (Close
//! Workspace, Close Other Workspaces, Close Workspaces Below, Show All Workspaces, Rename
//! Workspace…, Pin / Unpin Workspace, Workspace Color) and the closes it starts. Closing one
//! workspace ends all its terminals and asks first when it has two or more (`asks_to_close`);
//! closing several always asks, in a native sheet.
//!
//! `closes`, `enabled`, `asks_to_close`, `confirm_text` and `confirm_workspace_text` are the pure
//! model; the rest opens, draws and acts on the menu. It is one of the overlays (one open at a time): it opens at the pointer, holds the
//! keyboard so Escape closes it, and a click anywhere else (or any choice) closes it too.

use crate::terminal_layout::TerminalLayout;
use crate::window_settings::WindowSettings;
use fuxx_ui::components::popup::{self, Buttons, Placement};
use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::overlay::Overlay;
use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, MouseButton, MouseDownEvent, Pixels, Point,
    PromptLevel, Window, actions, div, prelude::*, px,
};

use crate::workspace::Workspace;
use fuxx_term::status::Status;
use fuxx_ui::components::overlay_panel;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tab_color::TabColor;
use fuxx_ui::theme::tokens::text;
use fuxx_workspace::model::groups::GroupKey;
use fuxx_workspace::model::{TabId, WorkspaceId};

// Bound in main.rs with the "TabMenu" key context.
actions!(tab_menu, [Dismiss]);

/// The menu's width, an item's height, and the colour swatches (and the cell each sits in,
/// which rings the current one).
const MENU_WIDTH: f32 = 224.0;
const SWATCH: f32 = 16.0;
const SWATCH_CELL: f32 = 24.0;
const SWATCH_GAP: f32 = 6.0;
/// How far from the window's edges the menu keeps.
const EDGE_MARGIN: f32 = 8.0;

/// An open row menu: whose row (its workspace), where it opened, and the focus it holds.
pub(crate) struct TabMenu {
    pub workspace: WorkspaceId,
    at: Point<Pixels>,
    focus: FocusHandle,
}

impl Overlay<Workspace> for TabMenu {
    const CLOSES_WITH_FOCUS: bool = true;

    fn render(
        ws: &mut Workspace,
        _: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let ui = cx.theme().ui();
        ws.render_tab_menu(ui, cx)
    }

    fn stands(&self, ws: &Workspace) -> bool {
        ws.model.workspace(self.workspace).is_some()
    }
}

/// What the menu can do to its workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAction {
    Close,
    CloseOthers,
    CloseToRight,
    ShowAll,
    Rename,
    /// Pin it (true) to the top of the sidebar, or unpin it.
    Pin(bool),
    Color(Option<TabColor>),
}

impl TabAction {
    /// Its row's icon (the icons chore, 2026-12-04); the close-many rows have none.
    pub fn icon(self) -> Option<fuxx_ui::icons::Icon> {
        use fuxx_ui::icons::Icon;
        match self {
            TabAction::Close => Some(Icon::Close),
            TabAction::ShowAll => Some(Icon::Eye),
            TabAction::Rename => Some(Icon::Pencil),
            TabAction::Pin(true) => Some(Icon::Pin),
            TabAction::Pin(false) => Some(Icon::PinOff),
            TabAction::CloseOthers | TabAction::CloseToRight | TabAction::Color(_) => None,
        }
    }

    /// Whether its row is drawn in the danger colour: the rows that close workspaces.
    pub fn danger(self) -> bool {
        matches!(
            self,
            TabAction::Close | TabAction::CloseOthers | TabAction::CloseToRight
        )
    }
}

/// The menu's pin item for a workspace that is (or isn't) `pinned`: what it says and does.
pub fn pin_item(pinned: bool) -> (&'static str, TabAction) {
    if pinned {
        ("Unpin Workspace", TabAction::Pin(false))
    } else {
        ("Pin Workspace", TabAction::Pin(true))
    }
}

/// The workspaces (by place in the sidebar's `len`) that `action` from workspace `at`'s menu
/// closes: itself; every other one; or the rows shown below it (`shown`: the workspaces the
/// sidebar has a row for, in order; those folded in a closed group have none and stay). None for
/// the actions that close nothing.
pub fn closes(action: TabAction, shown: &[usize], len: usize, at: usize) -> Vec<usize> {
    match action {
        TabAction::Close => vec![at],
        TabAction::CloseOthers => (0..len).filter(|&i| i != at).collect(),
        TabAction::CloseToRight => match shown.iter().position(|&i| i == at) {
            Some(row) => shown[row + 1..].to_vec(),
            None => Vec::new(),
        },
        TabAction::ShowAll | TabAction::Rename | TabAction::Pin(_) | TabAction::Color(_) => {
            Vec::new()
        }
    }
}

/// Whether `action` can be chosen from workspace `at`'s menu (of `len`, `shown` as in `closes`):
/// Close Other Workspaces needs another workspace, Close Workspaces Below a row below it.
pub fn enabled(action: TabAction, shown: &[usize], len: usize, at: usize) -> bool {
    match action {
        TabAction::CloseOthers | TabAction::CloseToRight => {
            !closes(action, shown, len, at).is_empty()
        }
        _ => true,
    }
}

/// Whether closing one workspace of `terminals` sessions (terminals and agent tabs) asks first:
/// with any, while "Ask before closing a tab" is on (the 2026-11-24 chores); with two or more
/// when it's off.
pub fn asks_to_close(terminals: usize, confirm_close: bool) -> bool {
    terminals >= if confirm_close { 1 } else { 2 }
}

/// Whether closing one tab asks first (the 2026-11-24 chores): an agent or terminal tab
/// (`session`), while "Ask before closing a tab" is on; a browser or file tab never.
pub fn asks_to_close_tab(session: bool, confirm_close: bool) -> bool {
    session && confirm_close
}

/// The sheet for closing tab `title`, and its line about a busy agent, if any.
pub fn close_tab_text(title: &str, busy: Option<String>) -> (String, Option<String>) {
    (format!("Close {title}?"), busy)
}

/// The sheet's buttons for one tab: the third turns the asking off (the 2026-11-24 chores).
pub const CLOSE_TAB_BUTTONS: [&str; 3] = ["Close", "Cancel", "Don't Ask Again"];

/// The confirm sheet for closing `count` workspaces, `busy` of their terminals with an agent
/// still working or waiting: its message, and a line about the busy ones when there are any.
pub fn confirm_text(count: usize, busy: usize) -> (String, Option<String>) {
    let message = format!(
        "Close {count} {}?",
        plural(count, "workspace", "workspaces")
    );
    (message, busy_line(busy))
}

/// The confirm sheet for closing one workspace of `terminals` terminals, `busy` as in
/// `confirm_text`.
pub fn confirm_workspace_text(terminals: usize, busy: usize) -> (String, Option<String>) {
    let message = format!(
        "Close workspace with {terminals} {}?",
        plural(terminals, "terminal", "terminals")
    );
    (message, busy_line(busy))
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { one } else { many }.to_string()
}

/// The sheet's line about the busy agents, when there are any.
pub(crate) fn busy_line(busy: usize) -> Option<String> {
    (busy > 0).then(|| {
        let who = plural(busy, "agent is", "agents are");
        format!("{busy} {who} still working or waiting.")
    })
}

impl Workspace {
    /// Right-click on a workspace's row: its menu opens at `at` (the pointer) and takes the
    /// keyboard.
    pub(crate) fn open_tab_menu(
        &mut self,
        workspace: WorkspaceId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.overlay.open(TabMenu {
            workspace,
            at,
            focus,
        });
        cx.notify();
    }

    /// Escape or a click outside: the menu goes and the typing returns to the terminal.
    fn dismiss_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take::<TabMenu>().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// A choice from the menu: it closes, then does `action` to its workspace.
    pub(crate) fn choose(
        &mut self,
        action: TabAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.overlay.take::<TabMenu>() else {
            return;
        };
        cx.notify();
        let ws = menu.workspace;
        let order = self.model.display_order();
        let Some(at) = order.iter().position(|&w| w == ws) else {
            self.focus_active(window, cx);
            return;
        };
        match action {
            TabAction::Close => {
                self.focus_active(window, cx);
                self.close_workspace(ws, window, cx);
            }
            TabAction::CloseOthers | TabAction::CloseToRight => {
                self.focus_active(window, cx);
                let shown = self.workspaces_with_rows();
                let chosen = closes(action, &shown, order.len(), at)
                    .into_iter()
                    .filter_map(|i| order.get(i).copied())
                    .collect();
                self.confirm_close(chosen, window, cx);
            }
            TabAction::ShowAll => {
                self.open_palette(crate::palette_items::Scope::Workspaces, window, cx)
            }
            TabAction::Rename => self.start_rename(ws, window, cx),
            TabAction::Pin(pinned) => {
                // Pinned ones lead the sidebar (out of their groups); unpinned, it goes back to
                // the end of its group. The terminals follow the new order (`sync`).
                let groups: Vec<(WorkspaceId, Option<GroupKey>)> = self
                    .model
                    .workspaces()
                    .iter()
                    .map(|w| (w.id, self.workspace_group(w.id)))
                    .collect();
                let group = |w: &fuxx_workspace::model::Workspace| {
                    groups
                        .iter()
                        .find(|(id, _)| *id == w.id)
                        .and_then(|(_, key)| key.clone())
                };
                let changed = if pinned {
                    self.model.set_pinned(ws, true)
                } else {
                    self.model.unpin(ws, group)
                };
                if changed {
                    self.sync();
                    self.save();
                }
                self.focus_active(window, cx);
            }
            TabAction::Color(color) => {
                self.model.set_color(ws, color);
                self.save();
                self.focus_active(window, cx);
            }
        }
    }

    /// Close a workspace (its ×, a middle-click, its menu's Close): every tab in it closes,
    /// every terminal ending. With two or more terminals, or an agent tab working or waiting for
    /// you (M11aa), it asks first, in a native sheet; Cancel keeps it.
    pub(crate) fn close_workspace(
        &mut self,
        ws: WorkspaceId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let terminals = self.model.terminals(ws);
        let tabs = self.model.tabs_of(ws);
        let busy_agent = tabs.iter().any(|&tab| self.agent_busy(tab, cx));
        let sessions =
            terminals.len() + tabs.iter().filter(|t| self.agents.contains_key(t)).count();
        let on = cx.global::<WindowSettings>().confirm_close;
        if !asks_to_close(sessions, on) && !busy_agent {
            self.end_tabs(&tabs, window, cx);
            return;
        }
        let busy = self.busy(&terminals, &tabs, cx);
        let (message, detail) = confirm_workspace_text(terminals.len(), busy);
        self.ask_then_end(message, detail, tabs, window, cx);
    }

    /// Close the workspaces `chosen`, once a native sheet has asked (always, for a bulk close
    /// from the menu). Cancel keeps them all.
    fn confirm_close(
        &mut self,
        chosen: Vec<WorkspaceId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if chosen.is_empty() {
            return;
        }
        let terminals: Vec<u64> = chosen
            .iter()
            .flat_map(|&ws| self.model.terminals(ws))
            .collect();
        let tabs: Vec<TabId> = chosen
            .iter()
            .flat_map(|&ws| self.model.tabs_of(ws))
            .collect();
        let (message, detail) = confirm_text(chosen.len(), self.busy(&terminals, &tabs, cx));
        self.ask_then_end(message, detail, tabs, window, cx);
    }

    /// How many of `terminals` have an agent still working or waiting, and of `tabs` are agent
    /// tabs working or waiting for you (M11aa).
    fn busy(&self, terminals: &[u64], tabs: &[TabId], cx: &gpui::App) -> usize {
        let terminals = self
            .sessions
            .items()
            .iter()
            .filter(|s| terminals.contains(&s.id))
            .filter(|s| matches!(s.standing.status, Status::Working | Status::Waiting))
            .count();
        terminals + tabs.iter().filter(|&&tab| self.agent_busy(tab, cx)).count()
    }

    /// Ask (`message`, `detail`) in a native sheet; on Close, close `tabs`. By id, so the ones
    /// closed are the ones asked about, whatever moves meanwhile.
    fn ask_then_end(
        &mut self,
        message: String,
        detail: Option<String>,
        tabs: Vec<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = window.prompt(
            PromptLevel::Warning,
            &message,
            detail.as_deref(),
            &["Close", "Cancel"],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await != Ok(0) {
                return;
            }
            this.update_in(cx, |this, window, cx| this.end_tabs(&tabs, window, cx))
                .ok();
        })
        .detach();
    }

    /// Close each of `tabs` as ⌘W would, its terminal ending (those already gone are skipped).
    /// Asked already (or nothing to ask): an agent tab closes without asking.
    fn end_tabs(&mut self, tabs: &[TabId], window: &mut Window, cx: &mut Context<Self>) {
        for &tab in tabs {
            if self.agents.contains_key(&tab) {
                self.close_agent_tab(tab, false, window, cx);
            } else {
                self.close_tab(tab, window, cx);
            }
        }
    }

    /// The open tab menu, over the window at the pointer, with its click-away backdrop.
    fn render_tab_menu(&self, ui: UiColors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.overlay.get::<TabMenu>()?;
        if self.sidebar.hidden {
            return None;
        }
        let order = self.model.display_order();
        let at = order.iter().position(|&w| w == menu.workspace)?;
        let len = order.len();
        let shown = self.workspaces_with_rows();
        let current = self.model.workspace(menu.workspace)?.color;
        let (pin_label, pin) = pin_item(self.model.workspace(menu.workspace)?.pinned);
        let hover = ui.panel_hover;
        let item = |n: usize, label: &'static str, action: TabAction| {
            let on = enabled(action, &shown, len, at);
            let look = fuxx_ui::components::menu_row::RowLook {
                icon: action.icon(),
                label: label.into(),
                keys: None,
                on,
                danger: action.danger(),
                lit: false,
            };
            fuxx_ui::components::menu_row::menu_row(("tab-menu", n), look, &ui)
                .when(on, |item| {
                    item.cursor_pointer()
                        .hover(move |s| s.bg(hsla(hover)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.choose(action, window, cx)
                        }))
                })
                .into_any_element()
        };
        let separator = || {
            div()
                .my(px(4.0))
                .mx(px(8.0))
                .h(px(1.0))
                .bg(hsla(ui.panel_border))
                .into_any_element()
        };
        let swatches = std::iter::once(None)
            .chain(TabColor::ALL.map(Some))
            .enumerate()
            .map(|(n, color)| {
                let chosen = color == current;
                let swatch = match color {
                    Some(c) => div()
                        .size(px(SWATCH))
                        .rounded_full()
                        .bg(hsla(ui.tab(c)))
                        .into_any_element(),
                    None => no_color(ui).into_any_element(),
                };
                div()
                    .id(("tab-color", n))
                    .flex_none()
                    .size(px(SWATCH_CELL))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .when(chosen, |cell| cell.border_2().border_color(hsla(ui.text)))
                    .when(!chosen, |cell| cell.hover(move |s| s.bg(hsla(hover))))
                    .child(swatch)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose(TabAction::Color(color), window, cx)
                    }))
            });
        let panel = overlay_panel::shell(&ui, MENU_WIDTH)
            .p(px(4.0))
            .gap(px(0.0))
            .track_focus(&menu.focus)
            .key_context("TabMenu")
            .on_action(
                cx.listener(|this, _: &Dismiss, window, cx| this.dismiss_tab_menu(window, cx)),
            )
            // Its own clicks don't reach the backdrop under it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_mouse_down(MouseButton::Right, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .child(item(0, "Close Workspace", TabAction::Close))
            .child(item(1, "Close Other Workspaces", TabAction::CloseOthers))
            .child(item(2, "Close Workspaces Below", TabAction::CloseToRight))
            .child(item(3, "Show All Workspaces", TabAction::ShowAll))
            .child(separator())
            .child(item(4, "Rename Workspace\u{2026}", TabAction::Rename))
            .child(item(5, pin_label, pin))
            .child(separator())
            .child(
                div()
                    .px(px(8.0))
                    .pt(px(2.0))
                    .pb(px(4.0))
                    .text_size(px(text::META))
                    .text_color(hsla(ui.text_faint))
                    .child("Workspace Color"),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .px(px(6.0))
                    .pb(px(4.0))
                    .gap(px(SWATCH_GAP))
                    .children(swatches),
            );
        Some(
            popup::backdrop(
                "tab-menu-backdrop",
                Buttons::LeftAndRight,
                false,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.dismiss_tab_menu(window, cx)
                }),
            )
            .child(popup::placed(
                Placement::at(menu.at).snap(px(EDGE_MARGIN)),
                panel,
            ))
            .into_any_element(),
        )
    }
}

/// The "no colour" swatch: an outlined circle with a slash through it (an SVG sprite, 2026-11-25).
fn no_color(ui: UiColors) -> impl IntoElement {
    let color = ui.text_dim;
    div()
        .size(px(SWATCH))
        .rounded_full()
        .border_1()
        .border_color(hsla(color))
        .child(fuxx_ui::icons::icon(
            fuxx_ui::icons::Icon::SwatchSlash,
            px(SWATCH - 2.0),
            hsla(color),
        ))
}

#[cfg(test)]
#[path = "tab_menu_tests.rs"]
mod tests;
