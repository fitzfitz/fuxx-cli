//! The title area (M11b): the selected workspace's name at the window's top, and the 🔔 of
//! this run's notifications (`notification_list`; a dot while some are unseen), which lives in
//! the sidebar's footer beside the Preferences gear, and in the window's band with the sidebar
//! hidden (M11m).
//!
//! With the sidebar shown the pane tab bars are the window's top (they drag it) and the selected
//! row, filled with the accent, already names the workspace, so no band is added over the
//! content to say it again and the terminals keep that height. The sidebar's band holds the
//! app's title, "the Fuxx?", in its middle (M11m), where it fits (`shows_title`), and the
//! sidebar button at its right edge (`sidebar_toggle`).
//!
//! With the sidebar hidden (M11m) the window had a band of its own over the card, with the
//! workspace's name; since 2026-11-20 (critique issue 5: two headers stacked) the card rises to
//! the top as with the sidebar shown, and [sidebar] [🔔] [⚙] sit just past the traffic lights,
//! on the window's line, in the top-left pane's bar, whose tabs start after them
//! (`band_buttons`, `band_reserve`); the 🔔 and ⚙ do what the footer's do. No name: the
//! sidebar's selected row says it.
//!
//! The popover is one of the overlays (one open at a time): it opens upward from the footer's
//! 🔔, over the sidebar with its right edge the gear's, or, with the sidebar hidden, drops down
//! from the band's 🔔 with its left edge the 🔔's; every sidebar toggle closes it (its 🔔
//! goes), giving the keyboard back to the terminal. The 🔔 stays lit on its fill while it shows
//! (as the + with its menu). It holds the keyboard so Escape closes it, and a click anywhere
//! else, or a shortcut that moves the keyboard (`close_menus`), closes it too. Clicking an entry
//! whose terminal is still open shows that terminal (its workspace, pane and tab) as ⇧⌘U does;
//! a closed one's entry is greyed and does nothing. The dot follows the list, which changes
//! only when a notification is raised or the popover opens: no timer.
//!
//! `footer_buttons`, `band_buttons`, `popover_anchor`, `list_room`, `entry_top`, the band's
//! `band_popover_anchor`, `band_popover_width`, `band_list_room` and `band_entry_top`,
//! `band_reserve` and `shows_title` are the pure geometry.

use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::overlay::Overlay;
use gpui::FocusHandle;
use std::time::Instant;

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::popup::{self, Buttons, Placement};
use gpui::{
    Anchor, AnyElement, AnyView, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent,
    Window, div, point, prelude::*, px,
};

use crate::notification_list::Entry;
use crate::preferences;
use crate::sidebar::FOOTER;
use crate::sidebar_toggle::{self, HIT, band_button};
use crate::status_bar::status_bar_room;
use crate::tab_menu::Dismiss;
use crate::workspace::Workspace;
use fuxx_term::status::{self, Status};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::overlay_panel;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::marks;
use fuxx_ui::marks::{MARK_SLOT, mark_size, mark_slot};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::{CHROME_LINE, TOP_BAND};
use fuxx_ui::theme::tokens::{TEXT_MIN, ensure_contrast, text};

/// The footer's controls (New, the 🔔, the gear; the lead designer's spec, 2026-11-22: "make
/// these mess good"): one 28 pt box each, nothing drawn at rest; the least space between New
/// and the 🔔; the footer's inset from the sidebar's sides (the rows'); the narrowest sidebar
/// that shows New's words (narrower: its + alone).
pub(crate) const FOOTER_BUTTON: f32 = 28.0;
pub(crate) const FOOTER_GAP: f32 = 8.0;
pub(crate) const FOOTER_SIDE: f32 = 10.0;
pub(crate) const FOOTER_WORDS_MIN: f32 = 220.0;
/// The app's title, drawn in the open sidebar's band (M11m), the least room it is drawn in
/// (centred on the sidebar's middle), and the least space between it and the sidebar button.
pub(crate) const TITLE: &str = "the Fuxx?";
pub(crate) const TITLE_ROOM: f32 = 64.0;
/// The app title's size: 13 (M11al §2.1), its own since `text::NAME` became 14 for the rows.
const TITLE_TEXT: f32 = 13.0;
/// `TITLE_GAP` never binds at today's widths (the lights' clearance always does first): it is
/// the safeguard should `TITLE_ROOM` grow past 100.
pub(crate) const TITLE_GAP: f32 = 8.0;
/// The Preferences gear's tooltip (the footer's, and the collapsed band's).
pub(crate) const PREFERENCES_TIP: &str = "Preferences (⌘,)";
/// The 🔔's tooltip (the footer's, and the collapsed band's).
pub(crate) const NOTIFICATIONS_TIP: &str = "Notifications";
/// The collapsed sidebar's buttons (M11m; [sidebar] [🔔] [⚙] by the traffic lights since
/// 2026-11-20): the space between them, and between the ⚙ and the top-left pane's first tab.
pub(crate) const BAND_GAP: f32 = 4.0;
pub(crate) const RESERVE_GAP: f32 = 12.0;
/// The band 🔔's and ⚙'s hover groups.
pub(crate) const BAND_BELL_GROUP: &str = "band-notifications";
pub(crate) const BAND_PREFERENCES_GROUP: &str = "band-preferences";
/// The unseen dot, at the 🔔's top right, and the ring of the footer's colour that keeps it apart
/// from the 🔔 (inside `DOT`).
pub(crate) const DOT: f32 = 10.0;
pub(crate) const DOT_INSET: f32 = 1.5;
/// In the footer's 28 pt box: on the 🔔's top-right shoulder.
pub(crate) const FOOTER_DOT_INSET: f32 = 3.0;
/// The popover: its widest and narrowest (the room in the default sidebar), how far above the
/// footer it opens, how far from the window's edges it keeps, and the most its list may take
/// (the rest scrolls).
const POPOVER_WIDTH: f32 = 340.0;
const POPOVER_MIN: f32 = 228.0;
const POPOVER_DROP: f32 = 4.0;
pub(crate) const EDGE_MARGIN: f32 = 8.0;
const LIST_MAX: f32 = 420.0;
/// The popover's inside: its padding (inside a 1 px edge), the space between its header and
/// list, and the header's height.
const PADDING: f32 = 4.0;
const HEADER: f32 = 18.0;
/// An entry: its first line (the mark is centred on it), the line under it, the space above
/// and below them, and the space between entries.
const LINE: f32 = 18.0;
const SUB: f32 = 15.0;
const ENTRY_PAD: f32 = 5.0;
const ENTRY_GAP: f32 = 2.0;
const ENTRY: f32 = ENTRY_PAD + LINE + SUB + ENTRY_PAD;
/// A script's notification's mark (it has no status).
const SCRIPT_DOT: f32 = 6.0;
/// The footer's 🔔 button's hover group, and the footer icons' box (the same for the +,
/// the 🔔 and the gear).
pub(crate) const BELL_GROUP: &str = "notifications-button";
pub(crate) const PREFERENCES_GROUP: &str = "sidebar-preferences";
const ICON: f32 = 15.0;

/// The popover's height around its list: its edge, padding, header and the gap under it.
const PANEL_CHROME: f32 = 2.0 + 2.0 * PADDING + HEADER + PADDING;

/// The left edges, in the sidebar `width` wide, of the footer's controls: New at the footer's
/// left inset, the gear at the right (the same distance from the sidebar's edge), the 🔔
/// `BAND_GAP` before it.
pub(crate) fn footer_buttons(width: f32) -> [f32; 3] {
    let gear = width - FOOTER_SIDE - FOOTER_BUTTON;
    [FOOTER_SIDE, gear - BAND_GAP - FOOTER_BUTTON, gear]
}

/// The popover's width over a sidebar `sidebar_width` wide: the footer's, inside its insets,
/// from `POPOVER_MIN` to `POPOVER_WIDTH`.
pub(crate) fn popover_width(sidebar_width: f32) -> f32 {
    (sidebar_width - 2.0 * FOOTER_SIDE).clamp(POPOVER_MIN, POPOVER_WIDTH)
}

/// The popover's bottom left corner in the window, just above the footer. It hangs from the
/// footer's right-hand buttons (the 🔔 and the gear): its right edge is the gear's, so it sits
/// over the sidebar, unless that is too narrow for it; then it starts at the footer's left
/// inset, as the + menu does.
/// `bar`: the status bar's height (0 while Settings turns it off, M11v part 3).
pub(crate) fn popover_anchor(sidebar_width: f32, viewport_height: f32, bar: f32) -> (f32, f32) {
    let right = footer_buttons(sidebar_width)[2] + FOOTER_BUTTON;
    let left = (right - popover_width(sidebar_width)).max(FOOTER_SIDE);
    (left, viewport_height - bar - FOOTER - POPOVER_DROP)
}

/// The most the list may take in a window `viewport_height` high: up to `LIST_MAX`, and short
/// enough that the whole panel stays under the top band (where the traffic lights are).
pub(crate) fn list_room(viewport_height: f32, bar: f32) -> f32 {
    let above = viewport_height - bar - FOOTER - POPOVER_DROP - TOP_BAND - PANEL_CHROME;
    above.clamp(0.0, LIST_MAX)
}

/// Entry `i`'s top in the window (the list not scrolled) of `count` entries, the popover open
/// above the footer: the list's foot is one padding and the edge above the anchor.
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) fn entry_top(i: usize, count: usize, sidebar_width: f32, viewport_height: f32) -> f32 {
    let (_, y) = popover_anchor(
        sidebar_width,
        viewport_height,
        fuxx_ui::theme::tokens::size::STATUS_BAR,
    );
    let content = count as f32 * ENTRY + count.saturating_sub(1) as f32 * ENTRY_GAP;
    let list = content.min(list_room(
        viewport_height,
        fuxx_ui::theme::tokens::size::STATUS_BAR,
    ));
    y - 1.0 - PADDING - list + i as f32 * (ENTRY + ENTRY_GAP)
}

/// The popover's width from the collapsed band's 🔔 in a window `window_width` wide: inside the
/// window's margins, from `POPOVER_MIN` to `POPOVER_WIDTH`.
pub(crate) fn band_popover_width(window_width: f32) -> f32 {
    (window_width - 2.0 * EDGE_MARGIN).clamp(POPOVER_MIN, POPOVER_WIDTH)
}

/// The popover's top left corner from the collapsed sidebar's 🔔: just under the pane bars, its
/// left edge the 🔔's.
pub(crate) fn band_popover_anchor(full_screen: bool) -> (f32, f32) {
    (band_buttons(full_screen)[1], TOP_BAND + POPOVER_DROP)
}

/// The most the list may take in the popover from the band, in a window `viewport_height` high:
/// up to `LIST_MAX`, and short enough that the whole panel stops `EDGE_MARGIN` above the status
/// bar.
pub(crate) fn band_list_room(viewport_height: f32, bar: f32) -> f32 {
    let below = viewport_height - TOP_BAND - POPOVER_DROP - PANEL_CHROME - bar - EDGE_MARGIN;
    below.clamp(0.0, LIST_MAX)
}

/// Entry `i`'s top in the window (the list not scrolled), the popover dropped from the band:
/// counted down from its top, under its edge, padding, header and the gap under it.
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) fn band_entry_top(i: usize) -> f32 {
    TOP_BAND + POPOVER_DROP + 1.0 + PADDING + HEADER + PADDING + i as f32 * (ENTRY + ENTRY_GAP)
}

/// The left edges, windowed or `full_screen`, of the collapsed sidebar's buttons [sidebar] [🔔]
/// [⚙]: in a row from just past the traffic lights (`lights_clear`; your call, 2026-11-20: "on
/// collapse, put the sidebar toggle button beside the 3 window button on the left"), `BAND_GAP`
/// apart.
pub fn band_buttons(full_screen: bool) -> [f32; 3] {
    let sidebar = sidebar_toggle::lights_clear(full_screen);
    let bell = sidebar + HIT + BAND_GAP;
    [sidebar, bell, bell + HIT + BAND_GAP]
}

/// Where, from the window's left edge, the top-left pane's tabs may start with the sidebar
/// hidden: `RESERVE_GAP` past the ⚙.
pub fn band_reserve(full_screen: bool) -> f32 {
    band_buttons(full_screen)[2] + HIT + RESERVE_GAP
}

/// Whether the open sidebar's band, `sidebar_width` wide in a window `window_width` wide, has
/// room for the title: a `TITLE_ROOM` box centred on its middle clear of the traffic lights on
/// the left and `TITLE_GAP` short of the sidebar button on the right (where it is drawn,
/// `open_button_at`: brought in from the band's edge in a window narrower than the sidebar). It
/// is drawn whole or not at all.
pub fn shows_title(sidebar_width: f32, window_width: f32, full_screen: bool) -> bool {
    let mid = sidebar_width / 2.0;
    mid - TITLE_ROOM / 2.0 >= sidebar_toggle::lights_clear(full_screen)
        && mid + TITLE_ROOM / 2.0 + TITLE_GAP
            <= sidebar_toggle::open_button_at(sidebar_width, window_width)
}

/// The open 🔔 popover: the focus it holds, so Escape closes it.
pub(crate) struct NotificationsPopover {
    focus: FocusHandle,
}

impl Overlay<Workspace> for NotificationsPopover {
    const CLOSES_WITH_FOCUS: bool = true;

    fn render(
        ws: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let ui = cx.theme().ui();
        ws.render_notifications(ui, window, cx)
    }
}

impl Workspace {
    /// A notification was raised: it is listed (seen at once while the popover is open).
    pub(crate) fn note_notification(&mut self, entry: Entry) {
        self.notifications.push(entry);
        if self.overlay.is::<NotificationsPopover>() {
            self.notifications.mark_seen();
        }
    }

    /// The 🔔: its popover opens with the keyboard, and everything in it counts as seen.
    pub(crate) fn open_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.overlay.open(NotificationsPopover { focus });
        self.notifications.mark_seen();
        cx.notify();
    }

    /// Escape or a click outside: the popover goes and the typing returns to the focused tab.
    pub(crate) fn dismiss_notifications(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take::<NotificationsPopover>().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// A click on an entry: the popover goes and terminal `sN` is shown (its workspace, pane
    /// and tab) with the keyboard, as ⇧⌘U shows one. Nothing more if it has closed since.
    pub(crate) fn jump_to_notification(
        &mut self,
        terminal: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.overlay.take::<NotificationsPopover>();
        if let Some(index) = self.index_of(terminal) {
            self.select(index, window, cx);
        }
        // Already the active one: it still takes the keyboard back from the popover.
        self.focus_active(window, cx);
        cx.notify();
    }

    /// The open popover, with its click-away backdrop: this run's notifications, newest first, or
    /// a line saying there are none yet. Above the footer's 🔔 with the sidebar shown; dropped
    /// down from the band's 🔔 with it hidden (M11m).
    fn render_notifications(
        &self,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let focus = &self.overlay.get::<NotificationsPopover>()?.focus;
        let viewport = window.viewport_size();
        let (width, height) = (viewport.width.as_f32(), viewport.height.as_f32());
        // From the collapsed band's 🔔 it drops down; from the footer's it opens upward.
        let from_band = self.sidebar.hidden;
        let bar = status_bar_room(cx);
        let (panel_width, list_room) = if from_band {
            (band_popover_width(width), band_list_room(height, bar))
        } else {
            (popover_width(self.sidebar.width), list_room(height, bar))
        };
        let now = Instant::now();
        let rows: Vec<AnyElement> = self
            .notifications
            .shown(|id| self.index_of(id).is_some())
            .into_iter()
            .enumerate()
            .map(|(i, (entry, open))| self.render_notification(i, entry, open, now, ui, cx))
            .collect();
        let header = div()
            .flex()
            .items_center()
            .h(px(HEADER))
            .px(px(8.0))
            .text_size(px(text::META))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(hsla(ui.text_dim))
            .child("Notifications");
        let body = if rows.is_empty() {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .px(px(8.0))
                .pb(px(8.0))
                .child(
                    div()
                        .text_color(hsla(ui.text_dim))
                        .child("No notifications yet"),
                )
                .child(
                    div()
                        .text_size(px(text::META))
                        .text_color(hsla(ui.text_faint))
                        .child(
                            "A terminal that finishes or needs your input while you aren\u{2019}t \
                             looking shows up here.",
                        ),
                )
                .into_any_element()
        } else {
            // Up to the top band (down to the status bar from the band), at most `LIST_MAX`;
            // the rest scrolls.
            div()
                .id("notifications-list")
                .flex()
                .flex_col()
                .gap(px(ENTRY_GAP))
                .max_h(px(list_room))
                .overflow_y_scroll()
                .children(rows)
                .into_any_element()
        };
        let panel = overlay_panel::shell(&ui, panel_width)
            .p(px(PADDING))
            .gap(px(PADDING))
            .track_focus(focus)
            .key_context("TabMenu")
            .on_action(
                cx.listener(|this, _: &Dismiss, window, cx| this.dismiss_notifications(window, cx)),
            )
            // Its own clicks don't reach the backdrop under it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_mouse_down(MouseButton::Right, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .child(header)
            .child(body);
        let (anchor, (x, y)) = if from_band {
            (Anchor::TopLeft, band_popover_anchor(window.is_fullscreen()))
        } else {
            (
                Anchor::BottomLeft,
                popover_anchor(self.sidebar.width, height, bar),
            )
        };
        Some(
            popup::backdrop(
                "notifications-backdrop",
                Buttons::LeftAndRight,
                false,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.dismiss_notifications(window, cx)
                }),
            )
            .child(popup::placed(
                Placement::at(point(px(x), px(y)))
                    .anchor(anchor)
                    .snap(px(EDGE_MARGIN)),
                panel,
            ))
            .into_any_element(),
        )
    }

    /// One entry: its mark, its workspace's name (a script's: its title) and how long ago, and
    /// what it said under them. One whose terminal has closed is greyed (an idle mark, faint
    /// text, "closed") and can't be clicked; a script's from outside fuxx's terminals has
    /// nowhere to go, so it can't be clicked either.
    fn render_notification(
        &self,
        i: usize,
        entry: &Entry,
        open: bool,
        now: Instant,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let closed = entry.terminal.is_some() && !open;
        let mark = match (entry.status, closed) {
            (_, true) => status_mark(Status::Idle, ui),
            (Some(status), false) => status_mark(status, ui),
            // A script's: a plain dot.
            (None, false) => div()
                .size(px(SCRIPT_DOT))
                .rounded_full()
                .bg(hsla(ui.text_dim))
                .into_any_element(),
        };
        // A status's: the name of the workspace its terminal is in now (renamed, or the
        // terminal moved), while it's open; else as it was. A script's: its own title.
        let name = entry
            .status
            .and(entry.terminal)
            .and_then(|id| self.index_of(id))
            .and_then(|i| self.workspace_of(i))
            .map_or_else(|| entry.title.clone(), |ws| self.workspace_label(ws).into());
        let age = status::age_label(now.saturating_duration_since(entry.at));
        let age = if closed {
            format!("closed \u{b7} {age}")
        } else {
            age
        };
        let line = div()
            .flex()
            .items_center()
            .h(px(LINE))
            .gap(px(8.0))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .when(!closed, |name| name.font_weight(FontWeight::SEMIBOLD))
                    .text_color(hsla(if closed { ui.text_faint } else { ui.text }))
                    .child(name),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(text::META))
                    .font_features(tabular())
                    .text_color(hsla(ui.text_faint))
                    .child(age),
            );
        let message = div()
            .h(px(SUB))
            .line_height(px(SUB))
            .min_w(px(0.0))
            .truncate()
            .text_size(px(text::META))
            .text_color(hsla(message_ink(entry.failed, closed, &ui)))
            .child(entry.message.clone());
        let hover = ui.panel_hover;
        div()
            .id(("notification", i))
            .flex_none()
            .flex()
            .items_start()
            .gap(px(8.0))
            .h(px(ENTRY))
            .px(px(8.0))
            .py(px(ENTRY_PAD))
            .rounded(px(6.0))
            .child(
                div()
                    .flex_none()
                    .pt(px((LINE - MARK_SLOT) / 2.0))
                    .child(mark_slot(mark)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(line)
                    .child(message),
            )
            .when_some(entry.terminal.filter(|_| open), |row, terminal| {
                row.cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.jump_to_notification(terminal, window, cx)
                    }))
            })
            .into_any_element()
    }

    /// The app's title for the open sidebar's band: centred on the band's full width (the
    /// sidebar's middle), on the window's line, never cut; `None` where it doesn't fit
    /// (`shows_title`). It takes no clicks, so the band under it still drags the window and a
    /// double-click still zooms.
    pub(crate) fn render_app_title(&self, ui: UiColors, window: &Window) -> Option<AnyElement> {
        let width = window.viewport_size().width.as_f32();
        if !shows_title(self.sidebar.width, width, window.is_fullscreen()) {
            return None;
        }
        Some(
            // Centred on the window's line (`CHROME_LINE`, below the band's middle): the box
            // runs from as far above the line as the band's bottom is below it.
            div()
                .absolute()
                .top(px(2.0 * CHROME_LINE - TOP_BAND))
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_size(px(TITLE_TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(hsla(ui.text_dim))
                        .child(TITLE),
                )
                .into_any_element(),
        )
    }

    /// The title area (M11p's title part): the collapsed sidebar's buttons, in a full-width
    /// `TOP_BAND` box at the window's top left (its holder places it). Empty while the sidebar
    /// is shown (its band has them). The box takes no clicks: what is under it gets them,
    /// except on the buttons.
    pub(crate) fn render_title(
        &mut self,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        crate::chrome_cache::bump(crate::chrome_cache::Counted::Title);
        div()
            .relative()
            .size_full()
            .children(self.render_band_buttons(ui, window, cx))
            .into_any_element()
    }

    /// The collapsed sidebar's buttons (M11m): [sidebar] [🔔] [⚙] by the traffic lights
    /// (2026-11-20), at `band_buttons`, in the sidebar button's look. The 🔔 opens the notifications popover (lit
    /// on its fill while that shows, with the unseen dot while some are unseen), the ⚙ opens
    /// Preferences (as ⌘,), the sidebar button shows the sidebar. Each one's press is its own: it
    /// never drags the window. `None` while the sidebar is shown (its footer has the 🔔 and ⚙,
    /// its band the sidebar button).
    pub(crate) fn render_band_buttons(
        &self,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.sidebar.hidden {
            return None;
        }
        let [sidebar_x, bell_x, gear_x] = band_buttons(window.is_fullscreen());
        let popover = self.overlay.is::<NotificationsPopover>();
        let unseen = self.notifications.unseen() > 0;
        let bell = band_button("band-notifications", BAND_BELL_GROUP, bell_x, ui)
            .when(popover, |b| b.bg(hsla(ui.panel_hover)))
            .child(footer_icon(Icon::Bell, ui, BAND_BELL_GROUP, popover))
            .when(unseen, |b| b.child(unseen_dot(ui, ui.card, DOT_INSET)))
            .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip(NOTIFICATIONS_TIP.into())).into() })
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.open_notifications(window, cx)),
            );
        let gear = band_button("band-preferences", BAND_PREFERENCES_GROUP, gear_x, ui)
            .child(footer_icon(Icon::Gear, ui, BAND_PREFERENCES_GROUP, false))
            .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip(PREFERENCES_TIP.into())).into() })
            .on_click(|_: &ClickEvent, _, cx| preferences::open_or_activate(cx));
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(TOP_BAND))
                .child(bell)
                .child(gear)
                // The sidebar button by the lights only once a hide slide has ended (the
                // sliding sidebar carries its own past that spot until then).
                .when(self.slide.is_none(), |band| {
                    band.child(self.render_sidebar_button(ui, sidebar_x, cx))
                })
                .into_any_element(),
        )
    }
}

/// The colour of an entry's message line (M11q): faint for a closed terminal's, a failed
/// command's in the failure colour held to text contrast on the popover's fill, else `text_dim`.
/// Chosen from the entry's data when the popover's content is built.
pub(crate) fn message_ink(failed: bool, closed: bool, ui: &UiColors) -> Rgb {
    if closed {
        ui.text_faint
    } else if failed {
        ensure_contrast(ui.block_failed, ui.panel, TEXT_MIN)
    } else {
        ui.text_dim
    }
}

/// `status`'s mark, still, on the popover.
fn status_mark(status: Status, ui: UiColors) -> AnyElement {
    marks::mark_on(status, &ui, 0.0, None, px(mark_size(status)), ui.panel).into_any_element()
}

/// One of the footer's icons (`kind`: the +, the 🔔 or the gear), a line icon in the tab bars'
/// way: the dim text colour, the full one on hover of `group` (or while `lit`: its menu or
/// popover is open). A drawn path can't take a hover colour, so a dim copy and a full one are
/// stacked and the group shows one.
pub(crate) fn footer_icon(kind: Icon, ui: UiColors, group: &'static str, lit: bool) -> Div {
    let dim = if lit { ui.text } else { ui.text_dim };
    div()
        .relative()
        .size(px(ICON))
        .child(
            glyph_sized(kind, dim, ICON)
                .absolute()
                .group_hover(group, |s| s.invisible()),
        )
        .child(
            glyph_sized(kind, ui.text, ICON)
                .absolute()
                .invisible()
                .group_hover(group, |s| s.visible()),
        )
}

/// The unseen dot for the 🔔's top right, `inset` in its box, ringed in `ring`, the colour under
/// it (the sidebar's in its footer, the card's by the lights).
pub(crate) fn unseen_dot(ui: UiColors, ring: Rgb, inset: f32) -> Div {
    div()
        .absolute()
        .top(px(inset))
        .right(px(inset))
        .size(px(DOT))
        .rounded_full()
        .border_2()
        .border_color(hsla(ring))
        .bg(hsla(ui.accent))
}

#[cfg(test)]
#[path = "title_area_tests.rs"]
mod tests;
