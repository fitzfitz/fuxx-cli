//! A pane tab's right-click menu (M11b): Close Tab, Close Other Tabs in Pane, Rename Tab…, for
//! a browser tab Pop Out, and for an agent tab Open in Classic View (M11aa; Show Classic View
//! while that terminal is open). Close Tab ends the tab at once (as its × and ⌘W do); Close
//! Other Tabs is a bulk close, so it asks first in a native sheet; Rename Tab… names the tab's
//! terminal (as `session.rename` does), or an agent tab; Pop Out moves a browser tab's page into
//! a window of its own (M10c's).
//!
//! `closes`, `enabled` and `confirm_text` are the pure model; what a tab can do comes from its kind (`tab_menu`:
//! a terminal renames; a registry tab as its kind answers). The rest opens, draws and acts on the menu. Like the row menu, it is one of the overlays (one open at a time): it opens at the
//! pointer and holds the keyboard so Escape closes it, and a click anywhere else closes it too.

use fuxx_ui::components::popup::{self, Buttons, Placement};
use gpui::{
    AnyElement, ClickEvent, Context, FocusHandle, MouseButton, MouseDownEvent, Pixels, Point,
    PromptLevel, Window, div, prelude::*, px,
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

/// What a tab can do beyond closing, as its kind answers: be renamed, pop out (a browser tab), open its classic view
/// (an agent tab with a conversation).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TabMenu {
    pub rename: bool,
    pub pop_out: bool,
    /// Its Open in Classic View row (none: no such row) and whether it can be chosen.
    pub classic: Option<bool>,
}

/// Whether `action` can be chosen from `tab`'s menu, `tab` able to do `can`: Close Other Tabs needs another tab in the
/// pane; Rename Tab…, Pop Out and Open in Classic View, a tab of the pane that can.
pub fn enabled(action: PaneTabAction, pane: &Pane, tab: TabId, can: TabMenu) -> bool {
    let here = pane.tabs.iter().any(|t| t.id == tab);
    match action {
        PaneTabAction::Close => here,
        PaneTabAction::CloseOthers => !closes(action, pane, tab).is_empty(),
        PaneTabAction::Rename => here && can.rename,
        PaneTabAction::PopOut => here && can.pop_out,
        PaneTabAction::OpenClassic => here && can.classic == Some(true),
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

    /// What tab `tab` can do beyond closing: a terminal renames; a registry tab as its kind answers.
    pub(crate) fn tab_menu(&self, tab: TabId) -> TabMenu {
        match self.model.tab(tab).map(|t| &t.kind) {
            Some(TabKind::Terminal(_)) => TabMenu {
                rename: true,
                ..TabMenu::default()
            },
            Some(TabKind::Item(_)) => {
                let facts = self.item_facts(tab);
                TabMenu {
                    rename: self.item_renames(tab),
                    pop_out: facts.as_ref().is_some_and(|f| f.pops_out),
                    classic: facts.and_then(|f| f.classic),
                }
            }
            None => TabMenu::default(),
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
                None => {
                    if !self.rename_item_tab(tab, window, cx) {
                        self.focus_active(window, cx);
                    }
                }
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
                for tab in tabs {
                    this.close_tab_asked(tab, window, cx);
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
        let can = self.tab_menu(menu.tab);
        let classic_open = self
            .classic_seen(menu.tab, cx)
            .1
            .is_some_and(|id| self.index_of(id).is_some());
        let hover = ui.panel_hover;
        let item = |n: usize, label: &'static str, action: PaneTabAction| {
            let on = enabled(action, pane, menu.tab, can);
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
            .when(
                enabled(PaneTabAction::PopOut, pane, menu.tab, can),
                |panel| panel.child(item(3, "Pop Out", PaneTabAction::PopOut)),
            )
            // Its classic view open already: the item shows that terminal (R13: never a second).
            .when(can.classic.is_some(), |panel| {
                let label = if classic_open {
                    "Show Classic View"
                } else {
                    "Open in Classic View"
                };
                panel.child(item(4, label, PaneTabAction::OpenClassic))
            });
        Some(
            popup::backdrop(
                "pane-tab-menu-backdrop",
                Buttons::LeftAndRight,
                false,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.dismiss_pane_tab_menu(window, cx)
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

#[cfg(test)]
#[path = "pane_tab_menu_tests.rs"]
mod tests;
