//! A pane tab's right-click menu (M11b): Close Tab, Close Other Tabs in Pane, Rename Tab…, for
//! a browser tab Pop Out, and for an agent tab Open in Classic View (M11aa; Show Classic View
//! while that terminal is open). Close Tab ends the tab at once (as its × and ⌘W do); Close
//! Other Tabs is a bulk close, so it asks first in a native sheet; Rename Tab… names the tab's
//! terminal (as `session.rename` does), or an agent tab; Pop Out moves a browser tab's page into
//! a window of its own (M10c's).
//!
//! `closes`, `enabled` and `confirm_text` are the pure model; the rest opens, draws and acts on
//! the menu. Like the row menu, it is one of the overlays (one open at a time): it opens at the
//! pointer and holds the keyboard so Escape closes it, and a click anywhere else closes it too.

use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, MouseButton, MouseDownEvent, Pixels, Point,
    PromptLevel, Window, anchored, div, prelude::*, px,
};

use crate::layout_model::{Pane, TabId, TabKind};
use crate::tab_menu::{self, Dismiss};
use crate::workspace::{Overlay, Workspace};
use fuxx_term::status::Status;
use fuxx_ui::components::overlay_panel;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// The menu's width and an item's height (as the row menu's).
const MENU_WIDTH: f32 = 224.0;
/// How far from the window's edges the menu keeps.
const EDGE_MARGIN: f32 = 8.0;

/// An open tab menu: whose tab, where it opened, and the focus it holds.
pub(crate) struct PaneTabMenu {
    pub tab: TabId,
    at: Point<Pixels>,
    focus: FocusHandle,
}

/// What the menu can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneTabAction {
    Close,
    CloseOthers,
    Rename,
    PopOut,
    /// An agent tab's conversation in the agent's own UI, in a terminal tab (R13).
    OpenClassic,
}

impl PaneTabAction {
    /// Its row's icon (the icons chore, 2026-12-04); Close Others has none.
    pub fn icon(self) -> Option<fuxx_ui::icons::Icon> {
        use fuxx_ui::icons::Icon;
        match self {
            PaneTabAction::Close => Some(Icon::Close),
            PaneTabAction::CloseOthers => None,
            PaneTabAction::Rename => Some(Icon::Pencil),
            PaneTabAction::PopOut => Some(Icon::OpenExternal),
            PaneTabAction::OpenClassic => Some(Icon::Terminal),
        }
    }

    /// Whether its row is drawn in the danger colour: the rows that close tabs.
    pub fn danger(self) -> bool {
        matches!(self, PaneTabAction::Close | PaneTabAction::CloseOthers)
    }
}

/// The tabs `action` from `tab`'s menu closes, in bar order: itself, or every other tab of its
/// pane; none for Rename (or a tab not in `pane`).
pub fn closes(action: PaneTabAction, pane: &Pane, tab: TabId) -> Vec<TabId> {
    if !pane.tabs.iter().any(|t| t.id == tab) {
        return Vec::new();
    }
    match action {
        PaneTabAction::Close => vec![tab],
        PaneTabAction::CloseOthers => pane
            .tabs
            .iter()
            .map(|t| t.id)
            .filter(|&id| id != tab)
            .collect(),
        PaneTabAction::Rename | PaneTabAction::PopOut | PaneTabAction::OpenClassic => Vec::new(),
    }
}

/// Whether `action` can be chosen from `tab`'s menu: Close Other Tabs needs another tab in the
/// pane; Rename Tab… needs a terminal or an agent tab to name; Pop Out, a browser tab (so a
/// file tab has neither); Open in Classic View, an agent tab with a conversation.
pub fn enabled(action: PaneTabAction, pane: &Pane, tab: TabId) -> bool {
    match action {
        PaneTabAction::Close => pane.tabs.iter().any(|t| t.id == tab),
        PaneTabAction::CloseOthers => !closes(action, pane, tab).is_empty(),
        PaneTabAction::Rename => pane
            .tabs
            .iter()
            .any(|t| t.id == tab && matches!(t.kind, TabKind::Terminal(_) | TabKind::Agent { .. })),
        PaneTabAction::PopOut => pane
            .tabs
            .iter()
            .any(|t| t.id == tab && matches!(t.kind, TabKind::Browser { .. })),
        PaneTabAction::OpenClassic => pane.tabs.iter().any(|t| {
            t.id == tab
                && matches!(
                    t.kind,
                    TabKind::Agent {
                        conversation: Some(_),
                        ..
                    }
                )
        }),
    }
}

/// The sheet Close Other Tabs asks with: closing `count` tabs, `busy` of whose terminals have
/// an agent working or waiting.
pub fn confirm_text(count: usize, busy: usize) -> (String, Option<String>) {
    let tabs = if count == 1 { "tab" } else { "tabs" };
    (
        format!("Close {count} other {tabs}?"),
        tab_menu::busy_line(busy),
    )
}

impl Workspace {
    /// Right-click on a pane tab: its menu opens at `at` (the pointer) and takes the keyboard.
    pub(crate) fn open_pane_tab_menu(
        &mut self,
        tab: TabId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlays(Overlay::PaneTabMenu);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.pane_tab_menu = Some(PaneTabMenu { tab, at, focus });
        cx.notify();
    }

    /// Escape or a click outside: the menu goes and the typing returns to the terminal.
    fn dismiss_pane_tab_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pane_tab_menu.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// A choice from the menu: it closes, then does `action` to its tab.
    fn choose_for_tab(
        &mut self,
        action: PaneTabAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = self.pane_tab_menu.take() else {
            return;
        };
        cx.notify();
        let tab = menu.tab;
        let Some(pane) = self
            .model
            .locate(tab)
            .and_then(|(_, pane)| self.model.pane(pane))
            .cloned()
        else {
            self.focus_active(window, cx);
            return;
        };
        match action {
            PaneTabAction::Close => {
                self.focus_active(window, cx);
                self.close_tab(tab, window, cx);
            }
            PaneTabAction::CloseOthers => {
                self.focus_active(window, cx);
                self.confirm_close_tabs(closes(action, &pane, tab), window, cx);
            }
            PaneTabAction::Rename => match self.terminal_of(tab) {
                Some(id) => self.start_tab_rename(id, window, cx),
                None if self.agents.contains_key(&tab) => self.start_agent_rename(tab, window, cx),
                None => self.focus_active(window, cx),
            },
            PaneTabAction::OpenClassic => {
                self.focus_active(window, cx);
                self.open_classic(tab, window, cx);
            }
            PaneTabAction::PopOut => {
                self.focus_active(window, cx);
                self.pop_out(tab, window, cx);
            }
        }
    }

    /// Close `tabs` once a native sheet has asked (always: it is a bulk close). Cancel keeps
    /// them all. By id, so the ones closed are the ones asked about, whatever moves meanwhile.
    fn confirm_close_tabs(
        &mut self,
        tabs: Vec<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if tabs.is_empty() {
            return;
        }
        let busy = tabs
            .iter()
            .filter_map(|&t| self.terminal_of(t))
            .filter_map(|id| self.index_of(id))
            .filter(|&i| {
                matches!(
                    self.sessions.items()[i].status,
                    Status::Working | Status::Waiting
                )
            })
            .count()
            + tabs.iter().filter(|&&t| self.agent_busy(t, cx)).count();
        let (message, detail) = confirm_text(tabs.len(), busy);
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
            this.update_in(cx, |this, window, cx| {
                // Asked already: an agent tab closes without asking again.
                for tab in tabs {
                    if this.agents.contains_key(&tab) {
                        this.close_agent_tab(tab, false, window, cx);
                    } else {
                        this.close_tab(tab, window, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// The open tab menu, over the window at the pointer, with its click-away backdrop.
    pub(crate) fn render_pane_tab_menu(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.pane_tab_menu.as_ref()?;
        let (_, pane) = self.model.locate(menu.tab)?;
        let pane = self.model.pane(pane)?;
        let is_agent = pane
            .tabs
            .iter()
            .any(|t| t.id == menu.tab && matches!(t.kind, TabKind::Agent { .. }));
        let classic_open = self
            .classic_seen(menu.tab, cx)
            .1
            .is_some_and(|id| self.index_of(id).is_some());
        let hover = ui.panel_hover;
        let item = |n: usize, label: &'static str, action: PaneTabAction| {
            let on = enabled(action, pane, menu.tab);
            let look = fuxx_ui::components::menu_row::RowLook {
                icon: action.icon(),
                label: label.into(),
                keys: None,
                on,
                danger: action.danger(),
                lit: false,
            };
            fuxx_ui::components::menu_row::menu_row(("pane-tab-menu", n), look, &ui)
                .when(on, |item| {
                    item.cursor_pointer()
                        .hover(move |s| s.bg(hsla(hover)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.choose_for_tab(action, window, cx)
                        }))
                })
                .into_any_element()
        };
        let separator = div()
            .my(px(4.0))
            .mx(px(8.0))
            .h(px(1.0))
            .bg(hsla(ui.panel_border));
        let panel = overlay_panel::shell(&ui, MENU_WIDTH)
            .p(px(4.0))
            .gap(px(0.0))
            .track_focus(&menu.focus)
            .key_context("TabMenu")
            .on_action(
                cx.listener(|this, _: &Dismiss, window, cx| this.dismiss_pane_tab_menu(window, cx)),
            )
            // Its own clicks don't reach the backdrop under it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_mouse_down(MouseButton::Right, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .child(item(0, "Close Tab", PaneTabAction::Close))
            .child(item(
                1,
                "Close Other Tabs in Pane",
                PaneTabAction::CloseOthers,
            ))
            .child(separator)
            .child(item(2, "Rename Tab\u{2026}", PaneTabAction::Rename))
            .when(enabled(PaneTabAction::PopOut, pane, menu.tab), |panel| {
                panel.child(item(3, "Pop Out", PaneTabAction::PopOut))
            })
            // Its classic view open already: the item shows that terminal (R13: never a second).
            .when(is_agent, |panel| {
                let label = if classic_open {
                    "Show Classic View"
                } else {
                    "Open in Classic View"
                };
                panel.child(item(4, label, PaneTabAction::OpenClassic))
            });
        Some(
            div()
                .id("pane-tab-menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.dismiss_pane_tab_menu(window, cx)
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.dismiss_pane_tab_menu(window, cx)
                    }),
                )
                .child(
                    anchored()
                        .position(menu.at)
                        .snap_to_window_with_margin(px(EDGE_MARGIN))
                        .child(panel),
                )
                .into_any_element(),
        )
    }
}

#[cfg(test)]
#[path = "pane_tab_menu_tests.rs"]
mod tests;
