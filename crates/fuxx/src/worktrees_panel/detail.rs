//! What an open row shows under itself: its tabs, the commits the default branch doesn't have, the files not committed,
//! and its buttons. How tall it is, is known before it is drawn.
//!
//! Must not: read git, or decide what a click does (`actions`).

use std::path::PathBuf;

use fuxx_git::status::Change;
use fuxx_git::worktrees::Line;
use fuxx_ui::components::panel_kit::{SMALL, TEXT};
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, SharedString, Stateful, div,
    prelude::*, px,
};

use super::Whole;
use super::row_view::{Inks, age, still_mark, tip};
use super::rows::{Known, Row, files};
use super::seats::Seat;
use crate::changes_panel::{CountsLabel, counts_label, mark_letter, opens_diff, split_path};
use crate::workspace::Workspace;

/// Lines a list shows before `⟨n⟩ more`.
const FEW: usize = 3;
const LINE: f32 = 24.0;
const HEADING: f32 = 28.0;
const BUTTON: f32 = 26.0;
const BUTTON_GAP: f32 = 6.0;
/// Beside what is under the row.
const LEFT: f32 = 11.0;
const RIGHT: f32 = 9.0;
/// Above the buttons, and above (its line included) and below the whole.
const BUTTONS_ABOVE: f32 = 10.0;
const ABOVE: f32 = 7.0;
const BELOW: f32 = 10.0;
/// A line's mark column, and a commit's dot in it.
const MARK: f32 = 11.0;
const DOT: f32 = 7.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Detail {
    /// Places in `Known::seats`.
    pub tabs: Vec<usize>,
    /// The default branch's name, and what it doesn't have.
    pub base: String,
    pub commits: Vec<Line>,
    pub more_commits: usize,
    pub files: Vec<Change>,
    pub more_files: usize,
    /// In place of both lists when there is neither.
    pub none: Option<String>,
    /// A line each; none for one on its way out.
    pub buttons: Vec<Vec<Offer>>,
}

/// A button under an open row, always as wide, so where the lines break is known before they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Offer {
    Agent,
    Terminal,
    Delete,
}

impl Offer {
    fn width(self) -> f32 {
        match self {
            Offer::Agent => 104.0,
            Offer::Terminal => 92.0,
            Offer::Delete => 88.0,
        }
    }
}

/// `row`'s buttons, those that don't fit in `room` on the next line.
fn offers(row: &Row, room: f32) -> Vec<Vec<Offer>> {
    let mut lines: Vec<Vec<Offer>> = Vec::new();
    if row.deleting {
        return lines;
    }
    let delete = row.may_be_asked().then_some(Offer::Delete);
    let mut left = 0.0;
    for offer in [Offer::Agent, Offer::Terminal].into_iter().chain(delete) {
        let takes = BUTTON_GAP + offer.width();
        match lines.last_mut() {
            Some(line) if takes <= left => {
                line.push(offer);
                left -= takes;
            }
            _ => {
                lines.push(vec![offer]);
                left = room - offer.width();
            }
        }
    }
    lines
}

/// `row`'s; `whole`: the lists that show all they have; `room`: how wide a row is.
pub(super) fn detail(row: &Row, known: &Known, whole: Whole, room: f32) -> Detail {
    let room = room - LEFT - RIGHT;
    let base = known.base.as_ref().map(|b| b.name.clone());
    let holds = known.holds.get(&row.path).and_then(Option::as_ref);
    let (mut commits, mut changes) = (Vec::new(), Vec::new());
    let (mut all_commits, mut all_files) = (0, 0);
    if let Some(holds) = holds {
        commits.clone_from(&holds.commits);
        all_commits = holds.ahead.unwrap_or(0) as usize;
        changes = files(holds);
        all_files = holds.files();
    }
    if !whole.commits {
        commits.truncate(FEW);
    }
    if !whole.files {
        changes.truncate(FEW);
    }
    let none = holds.filter(|_| all_commits == 0 && all_files == 0);
    Detail {
        tabs: row.seats.clone(),
        none: none.map(|_| match &base {
            Some(base) => format!("No changes, and {base} has every commit"),
            None => "No changes".into(),
        }),
        base: base.unwrap_or_default(),
        more_commits: all_commits.saturating_sub(commits.len()),
        commits,
        more_files: all_files.saturating_sub(changes.len()),
        files: changes,
        buttons: offers(row, room),
    }
}

impl Detail {
    fn buttons_height(&self) -> f32 {
        match self.buttons.len() as f32 {
            0.0 => 0.0,
            n => BUTTONS_ABOVE + n * BUTTON + (n - 1.0) * BUTTON_GAP,
        }
    }

    pub(super) fn height(&self) -> f32 {
        let list = |shown: usize, more: usize| match (shown, more) {
            (0, 0) => 0.0,
            (n, more) => HEADING + LINE * (n + usize::from(more > 0)) as f32,
        };
        ABOVE
            + LINE * self.tabs.len() as f32
            + list(self.commits.len(), self.more_commits)
            + list(self.files.len(), self.more_files)
            + if self.none.is_some() { HEADING } else { 0.0 }
            + self.buttons_height()
            + BELOW
    }
}

pub(super) fn draw(
    detail: Detail,
    row: &Row,
    seats: &[Option<Seat>],
    inks: &Inks,
    cx: &Context<Workspace>,
) -> Div {
    let ui = inks.ui;
    let height = detail.height();
    let tabs = detail.tabs.iter().filter_map(|&n| seats.get(n)?.clone());
    let tabs = tabs
        .enumerate()
        .map(|(i, seat)| tab_line(i, seat, inks, cx));
    let commits = (detail.commits.len() + detail.more_commits > 0).then(|| {
        let title = format!("Commits not in {}", detail.base);
        let joined = detail.commits.len() + usize::from(detail.more_commits > 0);
        let lines = detail.commits.iter().enumerate();
        div()
            .child(heading(title, &ui))
            .children(lines.map(|(i, c)| commit_line(i, c, i + 1 < joined, inks)))
            .children(more_line("commits", detail.more_commits, inks, cx))
    });
    let files = (detail.files.len() + detail.more_files > 0).then(|| {
        let lines = detail.files.iter().enumerate();
        div()
            .child(heading("Not committed", &ui))
            .children(lines.map(|(i, c)| file_line(i, c, row.path.clone(), inks, cx)))
            .children(more_line("files", detail.more_files, inks, cx))
    });
    let lines = detail.buttons.iter().map(|line| {
        let each = line.iter().map(|&offer| offer_button(offer, row, &ui, cx));
        div().flex().gap(px(BUTTON_GAP)).children(each)
    });
    let buttons = div()
        .flex()
        .flex_col()
        .gap(px(BUTTON_GAP))
        .pt(px(BUTTONS_ABOVE))
        .children(lines);
    div()
        .flex_none()
        .h(px(height))
        .ml(px(LEFT))
        .mr(px(RIGHT))
        .pt(px(ABOVE - 1.0))
        .border_t_1()
        .border_color(hsla(ui.card_border))
        .children(tabs)
        .children(commits)
        .children(files)
        .children(detail.none.map(|text| heading(text, &ui)))
        .child(buttons)
}

fn heading(text: impl Into<SharedString>, ui: &UiColors) -> Div {
    div()
        .h(px(HEADING))
        .pt(px(9.0))
        .text_size(px(SMALL))
        .line_height(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hsla(ui.text_dim))
        .truncate()
        .child(text.into())
}

/// A line of a list, its content 6 pt inside its hover's fill.
fn line(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(LINE))
        .mx(px(-6.0))
        .px(px(6.0))
        .rounded(px(6.0))
        .text_size(px(TEXT))
}

/// A line that does something when clicked.
fn live(line: Stateful<Div>, ui: &UiColors) -> Stateful<Div> {
    let hover = ui.side_hover;
    line.cursor_pointer().hover(move |s| s.bg(hsla(hover)))
}

fn words(text: impl Into<SharedString>, ui: &UiColors) -> Div {
    div()
        .min_w(px(0.0))
        .truncate()
        .text_color(hsla(ui.text))
        .child(text.into())
}

fn small(text: impl Into<SharedString>, ui: &UiColors) -> Div {
    div()
        .flex_none()
        .text_size(px(SMALL))
        .text_color(hsla(ui.text_dim))
        .child(text.into())
}

fn tab_line(i: usize, seat: Seat, inks: &Inks, cx: &Context<Workspace>) -> Stateful<Div> {
    let ui = inks.ui;
    let mark = still_mark(seat.status, MARK, inks.open, &ui);
    live(line(("worktree-tab", i)), &ui)
        .tooltip(tip(seat.title.clone()))
        .child(div().flex_none().w(px(MARK)).child(mark))
        .child(words(seat.title.clone(), &ui).flex_1())
        .children(age(&seat).map(|age| small(age, &ui)))
        .on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| this.go_to_seat(&seat, window, cx)),
        )
}

/// A commit, joined to the next line as in the GRAPH when `joined`.
fn commit_line(i: usize, commit: &Line, joined: bool, inks: &Inks) -> Stateful<Div> {
    let ui = inks.ui;
    let hash: String = commit.hash.chars().take(7).collect();
    let dot = div()
        .size(px(DOT))
        .ml(px(1.0))
        .rounded_full()
        .border_1()
        .border_color(hsla(ui.accent));
    // From this dot's foot to the next one's top.
    let join = div()
        .absolute()
        .left(px(10.0))
        .top(px((LINE + DOT) / 2.0))
        .w(px(1.0))
        .h(px(LINE - DOT))
        .bg(hsla(ui.accent).opacity(0.55));
    line(("worktree-commit", i))
        .tooltip(tip(commit.subject.clone().into()))
        .child(div().flex_none().w(px(MARK)).child(dot))
        .child(words(commit.subject.clone(), &ui).flex_1())
        .child(small(hash, &ui))
        .when(joined, |l| l.child(join))
}

fn file_line(
    i: usize,
    change: &Change,
    worktree: PathBuf,
    inks: &Inks,
    cx: &Context<Workspace>,
) -> Stateful<Div> {
    let ui = inks.ui;
    let (name, folder) = split_path(&change.path);
    let counts = match counts_label(change.counts) {
        CountsLabel::Lines { added, removed } => inks.counts(added, removed),
        CountsLabel::Binary => small("binary", &ui),
        CountsLabel::Nothing => div(),
    };
    let mark = div()
        .flex_none()
        .w(px(MARK))
        .text_size(px(SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hsla(inks.mark(change.mark)))
        .child(mark_letter(change.mark));
    let folder = div()
        .flex_1()
        .min_w(px(0.0))
        .truncate()
        .text_size(px(SMALL))
        .text_color(hsla(ui.text_dim))
        .child(folder);
    let row = line(("worktree-file", i))
        .tooltip(tip(change.path.display().to_string().into()))
        .child(mark)
        .child(words(name, &ui))
        .child(folder)
        .child(counts);
    if !opens_diff(change) {
        return row;
    }
    let at = worktree.join(&change.path);
    live(row, &ui).on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
        this.open_worktree_file(at.clone(), event.click_count() < 2, window, cx)
    }))
}

/// `⟨n⟩ more`: a click shows them.
fn more_line(
    list: &'static str,
    more: usize,
    inks: &Inks,
    cx: &Context<Workspace>,
) -> Option<AnyElement> {
    let ui = inks.ui;
    let show = cx.listener(move |this, _: &ClickEvent, _, cx| {
        let whole = &mut this.panels.worktrees.whole;
        match list {
            "commits" => whole.commits = true,
            _ => whole.files = true,
        }
        cx.notify();
    });
    (more > 0).then(|| {
        live(line(list), &ui)
            .child(div().flex_none().w(px(MARK)))
            .child(small(format!("{more} more"), &ui))
            .on_click(show)
            .into_any_element()
    })
}

fn offer_button(offer: Offer, row: &Row, ui: &UiColors, cx: &Context<Workspace>) -> Stateful<Div> {
    let at = row.path.clone();
    let button = match offer {
        Offer::Agent => button("worktree-agent", Icon::AddToChat, "New agent", ui).on_click(
            cx.listener(move |this, _: &ClickEvent, _, cx| this.agent_in_worktree(at.clone(), cx)),
        ),
        Offer::Terminal => button("worktree-terminal", Icon::Terminal, "Terminal", ui).on_click(
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.terminal_in_worktree(at.clone(), window, cx)
            }),
        ),
        Offer::Delete => button("worktree-ask", Icon::Trash, "Delete\u{2026}", ui)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_delete(&at, cx))),
    };
    button.w(px(offer.width())).justify_center()
}

/// A bordered button with its icon.
fn button(id: &'static str, icon: Icon, label: &'static str, ui: &UiColors) -> Stateful<Div> {
    plain_button(id, ui)
        .child(glyph_sized(icon, ui.text, 13.0))
        .child(label)
}

/// A bordered button, still empty.
pub(super) fn plain_button(id: &'static str, ui: &UiColors) -> Stateful<Div> {
    let edge = ui.text_dim;
    button_shape(id)
        .border_color(hsla(ui.panel_border))
        .bg(hsla(ui.panel))
        .text_color(hsla(ui.text))
        .hover(move |s| s.border_color(hsla(edge)))
}

/// The panel's buttons without their colours, `BUTTON` tall.
pub(super) fn button_shape(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(BUTTON))
        .px(px(10.0))
        .rounded(px(8.0))
        .border_1()
        .text_size(px(TEXT))
        .cursor_pointer()
}

#[cfg(test)]
#[path = "detail_tests.rs"]
mod tests;
