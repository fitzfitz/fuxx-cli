//! The right sidebar (M11g): one per window, on the right of the panes, showing the focused
//! terminal's files.
//!
//! It opens and closes with ⌥⌘\, View → Toggle Right Sidebar, or its icon
//! (`tab_bar::BarButton::RightSidebar`): at the far right of the top-right pane's tab bar while
//! it's closed, at the right end of its own top strip, lit, while it's open (chore 2026-12-08),
//! sliding like
//! the left sidebar (`sidebar_toggle::Slide`, not with Reduce motion on) in from the card's
//! right edge, clipped by it. It sits inside the one floating card (M11al §3.2, §6.1), right of
//! the panes behind a 1 px `card_border` hairline, the card's full height, filled `side` and
//! rounding the card's top-right and bottom-right corners; a 6 pt strip centred on the hairline
//! resizes it (220–560 pt, 300 by default: from the hairline to the card's outer right).
//! Open state and width live in `sessions.json`. A narrow window draws it narrower
//! (`drawn_width`) so the panes keep 200 pt inside the card's 1 px edges.
//!
//! It follows the focused terminal (with a browser or file tab focused, the last terminal it
//! followed; none yet, as after a relaunch, the focused workspace's first terminal): that
//! terminal's folder, found like a sidebar row's (`git_branch::refresh_places`: its OSC 7
//! report, else the kernel's answer, else the folder it started in; an SSH terminal's only as
//! reported). The lookup runs off the UI thread, on a focus change and every 2 s while the
//! sidebar can be seen (`tick_right_sidebar`, which stops once it can't).
//!
//! M11h: the panel's top strip, level with the pane tab bars, holds Files · Changes · Activity
//! · Agents (the last one chosen is saved), since M11al one segmented switch. Only the shown
//! panel refreshes; choosing another brings it up to date at once, and leaving one that has the
//! keyboard gives the keyboard to the focused tab (`show_right_panel`).
//!
//! The frame is here and in `strip`, `edge` and `follow`. The panels are a list (`workspace_panels`, Arch 3c), each in a
//! module of its own. Must not: name a panel.

mod edge;
mod follow;
mod strip;

#[cfg(feature = "ui-shots")]
use std::cell::RefCell;
#[cfg(feature = "ui-shots")]
use std::collections::HashMap;
use std::path::PathBuf;
#[cfg(feature = "ui-shots")]
use std::rc::Rc;
use std::time::Instant;

use gpui::{AnyElement, App, Context, MouseButton, MouseDownEvent, Window, div, prelude::*, px};

#[cfg(feature = "ui-shots")]
use gpui::{Bounds, Pixels};

use crate::restore::SavedState;
use crate::sidebar_toggle::{self, Slide};
use crate::workspace::Workspace;
use crate::workspace_panels::panel_list;
#[cfg(feature = "ui-shots")]
pub(crate) use edge::drawn_width;
use edge::{clamp, corner_cap};
pub(crate) use follow::{Follow, REFRESH, back_off, due, find_root};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::{CARD_RADIUS, HAIRLINE, RIGHT_SIDEBAR_DEFAULT_WIDTH, TAB_BAR};
use fuxx_workspace::panel::PanelRoom;
#[cfg(feature = "ui-shots")]
pub(crate) use strip::SWITCH_SEGMENT;
pub(crate) use strip::{SWITCH_GAP, SWITCH_SIDE};

/// The right sidebar's state: what's saved (closed, width) and what isn't.
pub struct RightSidebarState {
    pub hidden: bool,
    pub width: f32,
    /// Its left edge is being dragged.
    pub resizing: bool,
    /// It is sliding in or out; none when it isn't moving.
    pub slide: Option<Slide>,
    /// The terminal it follows (`sN`): the focused one, or the last one focused.
    pub(crate) followed: Option<u64>,
    /// An agent tab's folder, while one is focused (or was the last followed tab): Files and
    /// Changes show it in place of the followed terminal's (`right_sidebar_folder`).
    pub(crate) agent_folder: Option<PathBuf>,
    /// That agent tab, while it is followed: the status bar describes it (your report,
    /// 2026-11-22: "it doesn't follow the active tab status").
    pub(crate) followed_agent: Option<fuxx_workspace::model::TabId>,
    /// The last folder found: for which terminal, the folder (none: not found) and whether that
    /// terminal is an SSH one.
    pub(crate) found: Option<(u64, Option<PathBuf>, bool)>,
    /// The last lookup started: for which terminal, and when.
    looked: Option<(u64, Instant)>,
    /// Whether the 2 s refresh is running (only while the sidebar can be seen).
    ticking: bool,
    /// The chosen panel's key (M11h; saved). Another may show in its place (`PanelList::chosen`).
    pub(crate) panel: &'static str,
    /// The panel tabs, as last drawn (the screenshots click them).
    #[cfg(feature = "ui-shots")]
    tabs_at: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
}

impl RightSidebarState {
    /// Closed, at the default width.
    pub fn new() -> Self {
        Self {
            hidden: true,
            width: RIGHT_SIDEBAR_DEFAULT_WIDTH,
            resizing: false,
            slide: None,
            followed: None,
            found: None,
            looked: None,
            agent_folder: None,
            followed_agent: None,
            ticking: false,
            panel: panel_list().known(None),
            #[cfg(feature = "ui-shots")]
            tabs_at: Rc::default(),
        }
    }

    /// Take its open state, width and panel from the sessions file.
    pub fn load(&mut self, saved: &SavedState) {
        self.hidden = saved.right_sidebar_hidden;
        self.width = clamp(saved.right_sidebar_width);
        self.panel = panel_list().known(saved.right_sidebar_panel.as_deref());
    }

    /// Panel `key`'s tab, as last drawn.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn panel_tab_bounds(&self, key: &str) -> Option<Bounds<Pixels>> {
        self.tabs_at.borrow().get(key).copied()
    }
}

impl Workspace {
    /// The chosen panel brings itself up to date at once (chosen, shown again, something else followed).
    pub(super) fn refresh_panel_now(&mut self) {
        if let Some(panel) = panel_list().get(self.right_sidebar.panel) {
            (panel.stale)(self);
        }
    }

    /// ⌥⌘\, View → Toggle Right Sidebar, a pane's icon: open or close the right sidebar. It
    /// slides unless Reduce motion is on (a slide under way turns back from where it got to).
    /// The keyboard stays where it is, unless a panel has it (`PanelKind::holds_keys`): closing
    /// then gives it to the focused tab. (Asked of the panel's own focus, as last drawn:
    /// `Window::focused` keeps answering with a handle no longer drawn, so it can't tell.)
    /// Shown again, the shown panel refreshes.
    pub(crate) fn toggle_right_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.right_sidebar;
        state.hidden = !state.hidden;
        state.resizing = false;
        let current = state.slide;
        state.slide = (!cx.reduce_motion()).then(|| Slide::start(!state.hidden, current));
        if state.hidden {
            let mut panels = panel_list().all().iter();
            if panels.any(|p| (p.has_keys)(self, window, cx)) {
                self.focus_active(window, cx);
            }
        } else {
            self.refresh_panel_now();
        }
        self.save();
        cx.notify();
    }

    /// A panel tab's click: show panel `key` (saved), brought up to date at once. Leaving a panel
    /// that has the keyboard gives the keyboard to the focused tab, as closing the sidebar does.
    pub(crate) fn show_right_panel(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let left = self.right_sidebar.panel;
        if left == key {
            return;
        }
        let had_keys = panel_list()
            .get(left)
            .is_some_and(|p| (p.has_keys)(self, window, cx));
        self.right_sidebar.panel = key;
        self.refresh_panel_now();
        if had_keys {
            self.focus_active(window, cx);
        }
        self.save();
        self.follow_terminal(cx);
        self.refresh_right_sidebar(cx);
        cx.notify();
    }

    /// The right sidebar opened (if it was closed) on panel `key`: a menu's reveal, a card's review.
    pub(crate) fn open_right_panel(
        &mut self,
        key: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_sidebar.hidden {
            self.toggle_right_sidebar(window, cx);
        }
        self.show_right_panel(key, window, cx);
    }

    /// Whether panel `key` may do its work now: it is the chosen one, in a sidebar that can be seen.
    pub(crate) fn right_panel_works(&self, key: &str, cx: &App) -> bool {
        self.right_sidebar.panel == key && self.right_sidebar_wanted(cx)
    }

    /// A pane's right-sidebar icon: that pane takes the focus, then the sidebar opens or closes.
    pub(crate) fn right_sidebar_button(
        &mut self,
        pane: fuxx_workspace::model::PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.focus_pane(pane) {
            self.sync();
        }
        self.activate(window, cx);
        self.toggle_right_sidebar(window, cx);
    }

    /// The right sidebar and how it sits this frame, in the one card (M11al §3.2, §6.7): laid
    /// out beside the panes, or (while sliding) laid over the card's inside from its right edge,
    /// clipped by the card; none when it's closed and still. Ends a slide past its time; until
    /// then every frame asks for the next.
    pub(crate) fn right_sidebar_layout(
        &mut self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        self.right_sidebar.slide = self
            .right_sidebar
            .slide
            .filter(|s| s.since.elapsed() < sidebar_toggle::SLIDE);
        let slide = self.right_sidebar.slide.map(|s| s.shown());
        if slide.is_some() {
            window.request_animation_frame();
        }
        // Closed and still, or a window too narrow for it beside the panes: no card at all (not an
        // empty stub).
        let width = self.right_sidebar_drawn_width(window);
        let drawn = (!self.right_sidebar.hidden || slide.is_some()) && width > 0.0;
        for panel in panel_list().all() {
            (panel.prepare)(self, drawn, window, cx);
        }
        if !drawn {
            return (None, None);
        }
        let node = self.render_right_sidebar(ui, width, window, cx);
        match slide {
            Some(shown) => {
                // The panel and its hairline go out past the card's right edge together, cut
                // there by the card's clip (its inside, a rectangle). The card's rounded right
                // corners: canvas caps over what the cut leaves square there.
                let canvas = hsla(ui.sidebar_background);
                let over = div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(px(-(1.0 - shown) * width))
                            .child(node),
                    )
                    .child(corner_cap(true, canvas))
                    .child(corner_cap(false, canvas))
                    .into_any_element();
                (None, Some(over))
            }
            None => (Some(node), None),
        }
    }

    /// The right sidebar in the one card (M11al §3.2, §6.1), `width` wide from the hairline to
    /// the card's outer right: the 1 px `card_border` hairline, then the panel, filled `side`
    /// and rounding the card's top-right and bottom-right corners (`CARD_RADIUS` − the edge),
    /// the card's full height. In the panel: the panel tabs on a strip drawn like the pane tab
    /// bars, level with them (M11h; its empty part drags the window), then the shown panel. The
    /// strip centred on the hairline resizes it.
    fn render_right_sidebar(
        &self,
        ui: UiColors,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let corner = px(CARD_RADIUS - HAIRLINE);
        // The panel that shows, worked out once for the strip and the body.
        let shown = panel_list().chosen(self.right_sidebar.panel, self);
        // The tabs (the designer's redesign): left-aligned icon tabs, no track. A press on them
        // is theirs (the rest of the strip drags the window, below).
        let track = div()
            .id("right-sidebar-switch")
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(SWITCH_GAP))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .children(
                panel_list()
                    .shown(self)
                    .map(|p| self.render_panel_tab(p, p.key == shown.key, ui, cx)),
            );
        let strip = div()
            .id("right-sidebar-band")
            .flex()
            .flex_row()
            .flex_none()
            .w_full()
            .h(px(TAB_BAR))
            // No fill of its own (M11al, as the pane tab bars): the panel's `side` shows; a
            // 1 pt `card_border` line along its bottom, level with theirs. The track clipped to
            // the strip's bounds (GPUI's mask is a rectangle, not the rounded corners).
            .relative()
            .overflow_hidden()
            .items_center()
            .px(px(SWITCH_SIDE))
            .child(track)
            .child(div().flex_1())
            // Its toggle at the strip's right end while it's open (chore 2026-12-08), lit; back
            // on the top-right pane's bar when it closes (`BarPlace::top_right`).
            .children(self.model.focused_pane().map(|pane| {
                crate::tab_bar::render_button(
                    pane,
                    crate::tab_bar::BarButton::RightSidebar,
                    true,
                    ui,
                    cx,
                )
            }))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(px(HAIRLINE))
                    .bg(hsla(ui.card_border)),
            );
        // What the switch leaves of the strip, its padding, drags the window (not in full
        // screen).
        let strip = if window.is_fullscreen() {
            strip
        } else {
            self.drag_window_by(strip, cx)
        };
        let body = (shown.render)(self, PanelRoom { ui, width }, window, cx);
        let panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .bg(hsla(ui.side))
            .rounded_tr(corner)
            .rounded_br(corner)
            .overflow_hidden()
            .child(strip)
            .child(body);
        div()
            .id("right-sidebar")
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .w(px(width))
            .h_full()
            .child(
                div()
                    .flex_none()
                    .w(px(HAIRLINE))
                    .h_full()
                    .bg(hsla(ui.card_border)),
            )
            .child(panel)
            .child(self.render_right_resize_edge(ui, cx))
            .into_any_element()
    }

    /// The panels whose tabs the strip shows, and the one that shows, by key. For the screenshots' checks.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn right_panels_shown(&self) -> (Vec<&'static str>, &'static str) {
        let list = panel_list();
        (
            list.shown(self).map(|p| p.key).collect(),
            list.chosen(self.right_sidebar.panel, self).key,
        )
    }
}

#[cfg(test)]
mod tests;
