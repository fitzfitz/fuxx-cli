//! A worktree's row as drawn, folded or open, and the colours the panel's rows share.
//!
//! Must not: ask git or the disk, or decide what a click does (`actions`).

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_agent::providers;
use fuxx_git::status::Mark;
use fuxx_term::status::{Status, age_label};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::panel_kit::{HEADER_BUTTON, SMALL, TEXT, header_button, mark_ink};
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::marks::{STILL_PHASE, mark_on};
use fuxx_ui::theme::tokens::TEXT_MIN;
use fuxx_ui::theme::{Theme, UiColors, hsla, readable};
use gpui::{
    AnyElement, AnyView, App, ClickEvent, Context, Div, FontWeight, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use super::detail::{Detail, draw};
use super::rows::{Row, State, Tile};
use super::seats::Seat;
use crate::workspace::Workspace;

/// A row's height folded, and its corners.
pub(super) const ROW: f32 = 48.0;
const ROW_RADIUS: f32 = 9.0;
const TILE: f32 = 28.0;
const LOGO: f32 = 15.0;
/// The status mark on a tile's corner, and the round it sits in.
const BADGE: f32 = 14.0;
pub(super) const BADGE_MARK: f32 = 10.0;
const ROW_GROUP: &str = "worktree-row";

/// The colours the rows are drawn in, worked out once a frame.
pub(super) struct Inks {
    pub ui: UiColors,
    /// An open row's fill.
    pub open: Rgb,
    added: Rgb,
    removed: Rgb,
    working: Rgb,
    waiting: Rgb,
    safe: Rgb,
    /// M, A, D.
    marks: [Rgb; 3],
}

impl Inks {
    pub(super) fn of(theme: &Theme) -> Self {
        let ui = theme.ui();
        let fills = [ui.side_tab_hover, ui.side_hover, ui.side_tab_selected];
        let ink = |rgb| readable(rgb, &fills, TEXT_MIN);
        Self {
            open: ui.side_tab_selected,
            added: ink(theme.palette[2]),
            removed: ink(theme.palette[1]),
            working: ink(ui.ring_working),
            waiting: ink(ui.ring_waiting),
            safe: ink(ui.ring_done),
            marks: [Mark::Modified, Mark::Added, Mark::Deleted].map(|m| mark_ink(m, theme, &ui)),
            ui,
        }
    }

    pub(super) fn mark(&self, mark: Mark) -> Rgb {
        self.marks[match mark {
            Mark::Modified => 0,
            Mark::Added => 1,
            Mark::Deleted => 2,
        }]
    }

    /// `+12 −3`, either left out.
    pub(super) fn counts(&self, added: Option<String>, removed: Option<String>) -> Div {
        div()
            .flex()
            .flex_none()
            .gap(px(6.0))
            .text_size(px(SMALL))
            .font_features(tabular())
            .children(added.map(|a| div().text_color(hsla(self.added)).child(a)))
            .children(removed.map(|r| div().text_color(hsla(self.removed)).child(r)))
    }
}

pub(super) fn tip(text: SharedString) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// How long `seat`'s agent has been as it is; none for a terminal, and for an agent with nothing to do.
pub(super) fn age(seat: &Seat) -> Option<String> {
    let since = seat.since.filter(|_| seat.agent.is_some())?;
    (seat.status != Status::Idle).then(|| age_label(since.elapsed()))
}

/// A status mark drawn still: the left sidebar's, for the same tab, is the one that moves.
pub(super) fn still_mark(status: Status, size: f32, on: Rgb, ui: &UiColors) -> impl IntoElement {
    mark_on(status, ui, STILL_PHASE, None, px(size), on)
}

/// A worktree's row, with `open` under it.
pub(super) fn worktree_row(
    row: &Row,
    open: Option<Detail>,
    live: &[Option<Seat>],
    inks: &Inks,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    let ui = inks.ui;
    let path = row.path.clone();
    let fill = open.as_ref().map(|_| inks.open);
    let line = div()
        .id("worktree-row")
        .group(ROW_GROUP)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.0))
        .h(px(ROW))
        .w_full()
        .pl(px(7.0))
        .pr(px(9.0))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .when(open.is_none(), |r| {
            r.hover(move |s| s.bg(hsla(ui.side_hover)))
        })
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.open_worktree(&path, cx)))
        .child(tile(row, fill, &ui, cx))
        .child(row_words(row, inks))
        .children(row_buttons(row, live, &ui, cx));
    let whole = if row.main {
        format!("{}, the main folder", row.name)
    } else {
        row.name.clone()
    };
    let id: SharedString = row.path.display().to_string().into();
    div()
        .id(id)
        .w_full()
        .rounded(px(ROW_RADIUS))
        .when(open.is_some(), |r| r.bg(hsla(inks.open)))
        .when(row.deleting, |r| r.opacity(0.5))
        .child(line.tooltip(tip(whole.into())))
        .children(open.map(|open| draw(open, row, live, inks, cx)))
}

/// Who is there: the agent's logo with its status on the corner, a terminal, or a branch in an outline for nobody.
fn tile(row: &Row, open: Option<Rgb>, ui: &UiColors, cx: &App) -> Div {
    let line = |icon| glyph_sized(icon, ui.text_dim, LOGO).into_any_element();
    let (inside, status) = match row.tile {
        Tile::Agent(name, status) => (agent_logo(name, cx), Some(status)),
        Tile::Terminal(_) => (line(Icon::Terminal), None),
        Tile::Outside => (line(Icon::Terminal), None),
        Tile::Free => (line(Icon::Branch), None),
    };
    let free = row.tile == Tile::Free;
    let fill = open.unwrap_or(ui.side_tab_hover);
    let badge = status.map(|status| {
        let hover = ui.side_hover;
        div()
            .absolute()
            .right(px(-4.0))
            .bottom(px(-4.0))
            .size(px(BADGE))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(fill))
            .when(open.is_none(), |b| {
                b.group_hover(ROW_GROUP, move |s| s.bg(hsla(hover)))
            })
            .child(still_mark(status, BADGE_MARK, fill, ui))
    });
    div()
        .relative()
        .flex_none()
        .size(px(TILE))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .when(free, |t| t.border_1().border_color(hsla(ui.panel_border)))
        .when(!free, |t| t.bg(hsla(ui.text).opacity(0.08)))
        .child(inside)
        .children(badge)
}

fn agent_logo(name: &str, cx: &App) -> AnyElement {
    let logo = providers::by_name(name).and_then(|p| p.info().logo);
    match logo.and_then(|logo| crate::logos::image(logo, LOGO, cx)) {
        Some(image) => gpui::img(image).size(px(LOGO)).into_any_element(),
        None => {
            let (_, badge, rgb) = crate::workspace_agent::provider_look(name);
            crate::workspace_agent::agent_badge(badge, rgb, LOGO).into_any_element()
        }
    }
}

/// The branch and its lines added and removed; under them its state and what it holds. Under the pointer the numbers give
/// way to the buttons.
fn row_words(row: &Row, inks: &Inks) -> Div {
    let ui = inks.ui;
    let side = |n: u64, sign: &str| (n > 0).then(|| format!("{sign}{n}"));
    let counts = inks.counts(side(row.added, "+"), side(row.removed, "\u{2212}"));
    let gone = |d: Div| d.group_hover(ROW_GROUP, |s| s.invisible());
    let name = div()
        .flex()
        .items_center()
        .gap(px(5.0))
        .min_w(px(0.0))
        .when(row.main, |d| {
            d.child(glyph_sized(Icon::House, ui.text_dim, 12.0).flex_none())
        })
        .child(
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(TEXT))
                .font_weight(FontWeight::MEDIUM)
                .text_color(hsla(ui.text))
                .child(row.name.clone()),
        );
    let line = || {
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .min_w(px(0.0))
            .h(px(17.0))
    };
    let facts = div()
        .flex_none()
        .font_features(tabular())
        .child(row.facts.clone());
    let under = line()
        .text_size(px(SMALL))
        .text_color(hsla(ui.text_dim))
        .child(state_words(&row.state, inks))
        .child(gone(facts));
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .child(line().child(name).child(gone(counts)))
        .child(under)
}

fn state_words(state: &State, inks: &Inks) -> Div {
    let words = div().min_w(px(0.0)).truncate();
    match state {
        // Only the word is lit, not its age.
        State::Working(age) => words
            .flex()
            .gap(px(3.0))
            .child(div().text_color(hsla(inks.working)).child("Working"))
            .child(age.clone()),
        State::Waiting => words
            .font_weight(FontWeight::MEDIUM)
            .text_color(hsla(inks.waiting))
            .child(state.words()),
        State::NothingToLose => words.text_color(hsla(inks.safe)).child(state.words()),
        _ => words.child(state.words()),
    }
}

/// In place of the numbers while the pointer is on the row: Go to tab, or with no tab there New agent here and Delete….
fn row_buttons(
    row: &Row,
    live: &[Option<Seat>],
    ui: &UiColors,
    cx: &Context<Workspace>,
) -> Option<Div> {
    if row.deleting {
        return None;
    }
    let lead = row.seats.first().and_then(|&n| live.get(n)?.clone());
    let button = match lead {
        Some(seat) => {
            let go = cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.go_to_seat(&seat, window, cx)
            });
            header_button("worktree-go", Icon::ArrowUpRight, "Go to tab", *ui).on_click(go)
        }
        None => {
            let path = row.path.clone();
            let start = cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.agent_in_worktree(path.clone(), cx)
            });
            header_button("worktree-new", Icon::AddToChat, "New agent here", *ui).on_click(start)
        }
    };
    let buttons = div()
        .absolute()
        .right(px(6.0))
        .top(px((ROW - HEADER_BUTTON) / 2.0))
        .flex()
        .gap(px(2.0))
        .invisible()
        .group_hover(ROW_GROUP, |s| s.visible());
    let delete = row.may_be_asked().then(|| {
        let path = row.path.clone();
        let ask = cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.ask_delete(&path, cx)
        });
        header_button("worktree-delete", Icon::Trash, "Delete\u{2026}", *ui).on_click(ask)
    });
    Some(buttons.child(button).children(delete))
}
