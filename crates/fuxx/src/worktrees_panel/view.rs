//! The panel as drawn: its header, the two sections (the one scrolled through keeps its header on top), and the foot
//! (`row_view`: their rows).
//!
//! Must not: ask git or the disk, or change what the panel keeps.

use std::collections::HashMap;
use std::time::Instant;

use fuxx_base::temp_files::model::size_label;
use fuxx_ui::components::fold_group::{
    self, FoldGroup, HEAD, RADIUS, fold_header, group_box, stuck,
};
use fuxx_ui::components::panel_kit::{
    HEADER, HEADER_PAD_RIGHT, SECTION_SIDE, SMALL, TITLE, header_row,
};
use fuxx_ui::marks::badge_mark;
use fuxx_ui::theme::tokens::size::HAIRLINE;
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use fuxx_workspace::panel::PanelRoom;
use gpui::{AnyElement, App, ClickEvent, Context, Div, FontWeight, Stateful, div, prelude::*, px};

use super::delete::cleanable;
use super::detail::{Detail, detail};
use super::new_view::no_worktrees;
use super::row_view::{Inks, ROW, tip, worktree_row};
use super::rows::{Known, Section, Seen, count, sections};
use crate::workspace::Workspace;
use crate::worktrees::Seat;

/// The list's room above, beside and below its groups.
const LIST_TOP: f32 = 2.0;
const LIST_SIDE: f32 = 10.0;
const LIST_BELOW: f32 = 12.0;
const ROW_GAP: f32 = 1.0;
/// Beside a group's rows, and under the last.
const ROWS_PAD: f32 = 4.0;
const FOOT: f32 = 40.0;
const CLEAN_UP: f32 = 24.0;

/// A section with what its open row shows, and the heights the fold and the pinned header need.
struct Shown {
    section: Section,
    group: FoldGroup,
    open: Option<Detail>,
}

impl Workspace {
    /// The last pass's tabs as they are now: this window's read again, another window's as last seen; none: closed.
    fn live_seats(&self, known: &Known, cx: &App) -> Vec<Option<Seat>> {
        let own = self.worktree_seats(None, cx);
        let now = |seat: &Seat| match seat.window {
            Some(_) => Some(seat.clone()),
            None => own.iter().find(|s| s.tab == seat.tab).cloned(),
        };
        known.seats.iter().map(now).collect()
    }

    fn worktree_sections(&self, known: &Known, live: &[Option<Seat>]) -> Vec<Section> {
        let panel = &self.panels.worktrees;
        let sizes = panel.sizes.iter();
        let sizes: HashMap<_, _> = sizes.map(|(path, (n, _))| (path.clone(), *n)).collect();
        sections(&Seen {
            known,
            live,
            sizes: &sizes,
            deleting: &panel.deleting,
            now: Instant::now(),
            wall: fuxx_base::clock::now(),
        })
    }

    /// The rows as they are now, for a question.
    pub(super) fn worktrees_now(&self, cx: &App) -> Vec<Section> {
        let known = self.panels.worktrees.known.as_ref();
        known.map_or_else(Vec::new, |known| {
            self.worktree_sections(known, &self.live_seats(known, cx))
        })
    }

    pub(super) fn render_worktrees(
        &self,
        PanelRoom { ui, width }: PanelRoom,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cx = &*cx;
        let panel = &self.panels.worktrees;
        let column = div()
            .id("worktrees-panel")
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .child(self.worktrees_header(&ui, cx))
            .children(self.worktree_form(width, cx));
        let Some(known) = &panel.known else {
            return column.into_any_element();
        };
        let inks = Inks::of(cx.theme());
        let live = self.live_seats(known, cx);
        let shown: Vec<Shown> = self
            .worktree_sections(known, &live)
            .into_iter()
            .map(|section| self.shown(section, known, row_room(width)))
            .collect();
        // Nothing but the main folder: a word on what a worktree is, in place of the foot.
        let alone = panel.makes_in().is_some()
            && panel.form_shown().is_none()
            && known.listed.iter().all(|l| l.main);
        let list = div()
            .id("worktrees-list")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&panel.scroll)
            .flex()
            .flex_col()
            .gap(px(fold_group::GAP))
            .pt(px(LIST_TOP))
            .px(px(LIST_SIDE))
            .pb(px(LIST_BELOW))
            .children(
                shown
                    .iter()
                    .map(|s| self.worktrees_group(s, &live, &inks, cx)),
            )
            .children(alone.then(|| no_worktrees(panel.being_made().is_some(), &ui, cx)));
        let room = div()
            .relative()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .overflow_hidden()
            .child(list)
            .children(self.pinned_header(&shown, &live, &ui, cx));
        let rows = shown.iter().flat_map(|s| &s.section.rows);
        let question = self.worktrees_question(rows, &live, cx);
        column
            .child(room)
            .children(question)
            .children((!alone).then(|| self.worktrees_foot(known, &ui)))
            .into_any_element()
    }

    fn worktrees_header(&self, ui: &UiColors, cx: &Context<Self>) -> Div {
        let panel = &self.panels.worktrees;
        let main = panel.listed().find(|l| l.main).map(|l| &l.path);
        let name = main.or(panel.project.as_ref()).and_then(|p| p.file_name());
        let title = div()
            .flex_none()
            .text_size(px(TITLE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(hsla(ui.text))
            .child("Worktrees");
        let name = name.map(|name| {
            div()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(SMALL))
                .text_color(hsla(ui.text_dim))
                .child(name.to_string_lossy().into_owned())
        });
        header_row(HEADER)
            .pl(px(SECTION_SIDE))
            .child(title)
            .children(name)
            .children(self.new_worktree_button(ui, cx))
    }

    /// How many linked worktrees there are, and what they take once each is measured (a sum that still grows says
    /// nothing).
    fn worktrees_foot(&self, known: &Known, ui: &UiColors) -> Div {
        let sizes = &self.panels.worktrees.sizes;
        let linked = || known.listed.iter().filter(|l| !l.main);
        let words = match linked().count() {
            0 => "No worktrees yet".to_string(),
            n => count(n, "worktree"),
        };
        let all: Option<u64> = linked().map(|l| Some(sizes.get(&l.path)?.0)).sum();
        let all = all.filter(|&bytes| bytes > 0);
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .h(px(FOOT))
            .w_full()
            .pl(px(SECTION_SIDE))
            .pr(px(HEADER_PAD_RIGHT + LIST_SIDE))
            .border_t_1()
            .border_color(hsla(ui.card_border))
            .text_size(px(SMALL))
            .text_color(hsla(ui.text_dim))
            .child(words)
            .children(all.map(|bytes| format!("{} on disk", size_label(bytes))))
    }

    fn shown(&self, section: Section, known: &Known, room: f32) -> Shown {
        let panel = &self.panels.worktrees;
        let open = section.rows.iter().find(|r| panel.opened(&r.path));
        let open = open.map(|row| detail(row, known, panel.whole, room));
        let rows = section.rows.len() as f32;
        let turned = panel.turned[usize::from(!section.used)];
        let (id, title) = if section.used {
            ("worktrees-used", "In use")
        } else {
            ("worktrees-unused", "Not in use")
        };
        let group = FoldGroup {
            id,
            title,
            count: section.rows.len(),
            open: !panel.folded(section.used),
            turned: (turned > 0).then_some(turned),
            height: rows * ROW
                + (rows - 1.0) * ROW_GAP
                + open.as_ref().map_or(0.0, Detail::height)
                + ROWS_PAD,
        };
        Shown {
            section,
            group,
            open,
        }
    }

    fn worktrees_group(
        &self,
        shown: &Shown,
        live: &[Option<Seat>],
        inks: &Inks,
        cx: &Context<Self>,
    ) -> Div {
        let Shown {
            section,
            group,
            open,
        } = shown;
        let rows = section.rows.iter().enumerate().map(|(i, row)| {
            let open = open
                .clone()
                .filter(|_| self.panels.worktrees.opened(&row.path));
            let row = worktree_row(row, open, live, inks, cx);
            div()
                .flex_none()
                .px(px(ROWS_PAD))
                .when(i > 0, |d| d.pt(px(ROW_GAP)))
                .child(row)
                .into_any_element()
        });
        let end = section_end(section, group.open, live, &inks.ui, cx);
        let used = section.used;
        let toggle = cx.listener(move |this, _: &ClickEvent, _, cx| this.fold_worktrees(used, cx));
        fold_group::fold_group(*group, inks.ui, end, rows.collect(), toggle)
    }

    /// The header of the section the list is scrolled into, over the list's top.
    fn pinned_header(
        &self,
        shown: &[Shown],
        live: &[Option<Seat>],
        ui: &UiColors,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let heights: Vec<f32> = shown.iter().map(|s| s.group.total()).collect();
        let scrolled = -f32::from(self.panels.worktrees.scroll.offset().y) - LIST_TOP;
        let (i, up) = stuck(scrolled, &heights)?;
        let Shown { section, group, .. } = &shown[i];
        let still = FoldGroup {
            turned: None,
            ..*group
        };
        let used = section.used;
        let toggle = cx.listener(move |this, _: &ClickEvent, _, cx| this.fold_worktrees(used, cx));
        let end = section_end(section, group.open, live, ui, cx);
        let head = group_box(ui)
            .h_full()
            .rounded_b(px(0.0))
            .rounded_t(px(RADIUS))
            .child(fold_header(&still, ui, end, toggle));
        // The panel's own fill behind the round corners: rows scroll under it unseen.
        let pinned = div()
            .id("worktrees-pinned")
            .absolute()
            .top(px(up))
            .left(px(LIST_SIDE))
            .right(px(LIST_SIDE))
            .h(px(HEAD + 2.0))
            .bg(hsla(ui.side))
            .occlude()
            .child(head);
        Some(pinned)
    }
}

/// How wide a row is in a panel this wide: inside the list's sides, a group's edge and its rows' room.
fn row_room(width: f32) -> f32 {
    width - 2.0 * (LIST_SIDE + HAIRLINE + ROWS_PAD) - HAIRLINE
}

/// At a header's end: In use, folded, still shows its agents' marks; Not in use has Clean up… when there is something to.
fn section_end(
    section: &Section,
    open: bool,
    live: &[Option<Seat>],
    ui: &UiColors,
    cx: &Context<Workspace>,
) -> Option<AnyElement> {
    if !section.used {
        let any = section.rows.iter().any(cleanable);
        return any.then(|| clean_up_button(ui, cx).into_any_element());
    }
    if open {
        return None;
    }
    let seats = section.rows.iter().flat_map(|r| &r.seats);
    let agents = seats
        .filter_map(|&n| live.get(n)?.as_ref())
        .filter(|s| s.agent.is_some());
    let marks = agents.map(|s| badge_mark(s.status, true, ui, ui.side_tab_hover));
    let end = div().flex().items_center().gap(px(6.0)).pr(px(6.0));
    Some(end.children(marks).into_any_element())
}

fn clean_up_button(ui: &UiColors, cx: &Context<Workspace>) -> Stateful<Div> {
    let (lit, text) = (ui.side_tab_selected, ui.text);
    div()
        .id("worktrees-clean-up")
        .flex_none()
        .flex()
        .items_center()
        .h(px(CLEAN_UP))
        .px(px(8.0))
        .rounded(px(7.0))
        .text_size(px(SMALL))
        .text_color(hsla(ui.text_dim))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(lit)).text_color(hsla(text)))
        .tooltip(tip("Delete those with nothing to lose".into()))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.ask_clean_up(cx)
        }))
        .child("Clean up\u{2026}")
}
