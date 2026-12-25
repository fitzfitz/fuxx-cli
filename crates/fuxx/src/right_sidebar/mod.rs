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
//! (`Panel`; the last one shown is saved), since M11al one segmented switch. Only the shown
//! panel does any work: Files lists and marks, Changes (`changes_panel`) asks git, Activity
//! asks nothing; switching brings the new one up to date at once, and leaving Files while it has
//! the keyboard gives the keyboard to the focused tab (`show_right_panel`).
//!
//! The frame is here and in `strip`, `edge` and `follow`; each panel in its own module (`files_panel`, `changes_panel`,
//! `activity_panel`, `right_sidebar_agents`).

mod edge;
mod follow;
mod strip;

#[cfg(feature = "ui-shots")]
use std::cell::Cell;
use std::path::PathBuf;
#[cfg(feature = "ui-shots")]
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Context, ListAlignment, ListState, MouseButton, MouseDownEvent, Window, div,
    prelude::*, px,
};

#[cfg(feature = "ui-shots")]
use gpui::{Bounds, Pixels};

use crate::changes_panel::ChangesPanel;
use crate::files_panel::FilesPanel;
use crate::restore::SavedState;
use crate::sidebar_toggle::{self, Slide};
use crate::workspace::Workspace;
#[cfg(feature = "ui-shots")]
pub(crate) use edge::drawn_width;
use edge::{clamp, corner_cap};
pub(crate) use follow::{Follow, REFRESH, back_off, due, find_root};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::{CARD_RADIUS, HAIRLINE, RIGHT_SIDEBAR_DEFAULT_WIDTH, TAB_BAR};
#[cfg(feature = "ui-shots")]
pub(crate) use strip::SWITCH_SEGMENT;
pub(crate) use strip::{SWITCH_GAP, SWITCH_SIDE};

/// A panel the right sidebar shows (M11h), chosen with the tabs in its strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Files,
    Changes,
    Activity,
    /// The followed agent tab's sessions (chore 2026-12-19); only while an agent tab fuxx records is followed.
    Agents,
}

impl Panel {
    /// Every panel, in the strip's order.
    pub const ALL: [Panel; 4] = [Panel::Files, Panel::Changes, Panel::Activity, Panel::Agents];

    /// Its segment's icon in the switch (since 2026-11-20 the switch shows icons only).
    pub fn icon(self) -> fuxx_ui::icons::Icon {
        match self {
            Panel::Files => fuxx_ui::icons::Icon::Folder,
            Panel::Changes => fuxx_ui::icons::Icon::GitCompare,
            Panel::Activity => fuxx_ui::icons::Icon::Activity,
            Panel::Agents => fuxx_ui::icons::Icon::Users,
        }
    }

    /// Its name: its segment's tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Panel::Files => "Files",
            Panel::Changes => "Changes",
            Panel::Activity => "Activity",
            Panel::Agents => "Agents",
        }
    }

    /// How the sessions file names it (`right_sidebar_panel`).
    pub fn key(self) -> &'static str {
        match self {
            Panel::Files => "files",
            Panel::Changes => "changes",
            Panel::Activity => "activity",
            Panel::Agents => "agents",
        }
    }

    /// The tabs the strip shows: no Changes (git) tab once the folder is known not to be in a
    /// repo (`repo`: none while unknown), and Agents only while an agent tab is followed.
    pub fn shown(repo: Option<bool>, agents: bool) -> Vec<Panel> {
        Panel::ALL
            .into_iter()
            .filter(|&p| p.shown_as(repo, agents) == p)
            .collect()
    }

    /// The panel that shows for this choice: Files when it's Changes and the folder is known not
    /// to be in a repo, or Agents with no agent tab followed.
    pub fn shown_as(self, repo: Option<bool>, agents: bool) -> Panel {
        if (self == Panel::Changes && repo == Some(false)) || (self == Panel::Agents && !agents) {
            Panel::Files
        } else {
            self
        }
    }

    /// The panel saved as `key`; missing or unknown: Files.
    pub fn from_key(key: Option<&str>) -> Panel {
        Panel::ALL
            .into_iter()
            .find(|p| Some(p.key()) == key)
            .unwrap_or_default()
    }
}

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
    /// The Agents panel's sessions (chore 2026-12-19; `right_sidebar_agents`): made when an agent
    /// tab is first followed; and its Project / All choice.
    pub(crate) agents: Option<gpui::Entity<crate::agent_sessions::SessionsGroup>>,
    pub(crate) agents_scope: crate::agent_sessions::Scope,
    /// The last folder found: for which terminal, the folder (none: not found) and whether that
    /// terminal is an SSH one.
    pub(crate) found: Option<(u64, Option<PathBuf>, bool)>,
    /// The last lookup started: for which terminal, and when.
    looked: Option<(u64, Instant)>,
    /// Whether the 2 s refresh is running (only while the sidebar can be seen).
    ticking: bool,
    /// The panel shown (M11h; saved).
    pub(crate) panel: Panel,
    /// The Files panel.
    pub(crate) files: FilesPanel,
    /// The Changes panel (M11h).
    pub(crate) changes: ChangesPanel,
    /// The Activity panel's timeline (part 4: a `list`, its events differ in height) and what
    /// its lines were last made from (whether an agent tab, the terminal's or the tab's id, how
    /// many lines, its newest event's time): when that changes, or the key is dropped (shown
    /// again, another subject), the list starts again at its top, the newest.
    pub(crate) activity_list: ListState,
    pub(crate) activity_key: std::cell::Cell<Option<crate::activity_panel::ActivityKey>>,
    /// The panel tabs, as last drawn (the screenshots click them).
    #[cfg(feature = "ui-shots")]
    tabs_at: Rc<Cell<[Option<Bounds<Pixels>>; 4]>>,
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
            agents: None,
            agents_scope: crate::agent_sessions::Scope::Project,
            ticking: false,
            panel: Panel::Files,
            files: FilesPanel::new(),
            changes: ChangesPanel::new(),
            activity_list: ListState::new(
                0,
                ListAlignment::Top,
                px(crate::activity_panel::OVERDRAW),
            ),
            activity_key: std::cell::Cell::new(None),
            #[cfg(feature = "ui-shots")]
            tabs_at: Rc::default(),
        }
    }

    /// Take its open state, width and panel from the sessions file.
    pub fn load(&mut self, saved: &SavedState) {
        self.hidden = saved.right_sidebar_hidden;
        self.width = clamp(saved.right_sidebar_width);
        self.panel = Panel::from_key(saved.right_sidebar_panel.as_deref());
        self.agents_scope =
            crate::agent_sessions::Scope::from_key(saved.right_sidebar_agents_scope.as_deref());
        self.changes.graph.fraction = crate::graph_panel::saved_fraction(saved.graph_fraction);
    }

    /// The Files, Changes and Activity tabs, as last drawn.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn panel_tab_bounds(&self) -> [Option<Bounds<Pixels>>; 4] {
        self.tabs_at.get()
    }

    /// The shown panel brings itself up to date at once (shown, another terminal); Activity
    /// starts again at its newest row.
    pub(super) fn refresh_now(&mut self) {
        match self.panel {
            Panel::Files => self.files.refreshed = None,
            Panel::Changes => self.changes.refreshed = None,
            Panel::Activity => self.activity_key.set(None),
            // Files stands in while no agent tab is followed: it refreshes at once (its own refresh does nothing
            // unless it shows).
            Panel::Agents => self.files.refreshed = None,
        }
    }
}

impl Workspace {
    /// ⌥⌘\, View → Toggle Right Sidebar, a pane's icon: open or close the right sidebar. It
    /// slides unless Reduce motion is on (a slide under way turns back from where it got to).
    /// The keyboard stays where it is, unless the Files panel (its filter box or tree) has it:
    /// closing then gives it to the focused tab. (Asked of the panel's own focus, as last drawn:
    /// `Window::focused` keeps answering with a handle no longer drawn, so it can't tell.)
    /// Shown again, the shown panel refreshes.
    pub(crate) fn toggle_right_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.right_sidebar;
        state.hidden = !state.hidden;
        state.resizing = false;
        let current = state.slide;
        state.slide = (!cx.reduce_motion()).then(|| Slide::start(!state.hidden, current));
        if state.hidden {
            let panel = state.files.focus.as_ref();
            if panel.is_some_and(|f| f.contains_focused(window, cx)) {
                self.focus_active(window, cx);
            }
        } else {
            state.refresh_now();
        }
        self.save();
        cx.notify();
    }

    /// A panel tab's click: show `panel` (saved), brought up to date at once. Leaving Files
    /// while its filter box or tree has the keyboard gives the keyboard to the focused tab (as
    /// closing the sidebar does): Changes and Activity take no keys.
    pub(crate) fn show_right_panel(
        &mut self,
        panel: Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.right_sidebar;
        if state.panel == panel {
            return;
        }
        let files_keys = state.panel == Panel::Files
            && state
                .files
                .focus
                .as_ref()
                .is_some_and(|f| f.contains_focused(window, cx));
        state.panel = panel;
        state.refresh_now();
        if files_keys {
            self.focus_active(window, cx);
        }
        self.save();
        self.follow_terminal(cx);
        self.refresh_right_sidebar(cx);
        cx.notify();
    }

    /// The right sidebar opened (if it was closed) on `panel`: Reveal in Files, a Done card's
    /// Review (Changes).
    pub(crate) fn open_right_panel(
        &mut self,
        panel: Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_sidebar.hidden {
            self.toggle_right_sidebar(window, cx);
        }
        self.show_right_panel(panel, window, cx);
    }

    /// Whether `panel` may do its work now: it is the one shown, in a sidebar that can be seen.
    pub(crate) fn right_panel_works(&self, panel: Panel, cx: &App) -> bool {
        self.right_sidebar.panel == panel && self.right_sidebar_wanted(cx)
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
        if self.right_sidebar.hidden && slide.is_none() {
            return (None, None);
        }
        // A window too narrow for it beside the panes: no card at all (not an empty stub).
        let width = self.right_sidebar_drawn_width(window);
        if width <= 0.0 {
            return (None, None);
        }
        self.ensure_files_panel(window, cx);
        // The follow runs where the focused tab changes (`note_active`) and where a tree
        // arrives; nothing visible changes in a frame. A route that missed it is caught here,
        // after the frame (a read now, the follow deferred).
        let path = self.focused_file_tab().map(|v| v.read(cx).path.clone());
        if self.right_sidebar.files.wants_follow(path.as_deref()) {
            #[cfg(feature = "ui-shots")]
            self.right_sidebar
                .files
                .late_follows
                .set(self.right_sidebar.files.late_follows.get() + 1);
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                this.update(cx, |this, cx| this.follow_active_file(cx)).ok();
            });
        }
        self.update_file_rows();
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
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let corner = px(CARD_RADIUS - HAIRLINE);
        // Whether an agent tab is followed, worked out once for the strip, its tabs and the body.
        let agents = self.agents_shown();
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
                Panel::shown(self.right_sidebar.changes.repo_known(), agents)
                    .into_iter()
                    .map(|p| self.render_panel_tab(p, agents, ui, cx)),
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
        let body = match self
            .right_sidebar
            .panel
            .shown_as(self.right_sidebar.changes.repo_known(), agents)
        {
            Panel::Files => self.render_files_panel(ui, width, cx),
            Panel::Changes => self.render_changes_panel(ui, width, window, cx),
            Panel::Activity => self.render_activity_panel(ui, width, cx),
            Panel::Agents => self.render_agents_panel(ui, cx),
        };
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
}

#[cfg(test)]
mod tests;
