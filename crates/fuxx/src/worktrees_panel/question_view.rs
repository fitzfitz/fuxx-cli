//! The question under the list, as drawn: what goes or what stands in the way, and its answers.
//!
//! Must not: decide what may go (`delete`), or run anything (`delete_run`).

use fuxx_base::temp_files::model::size_label;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::panel_kit::{SECTION_SIDE, TEXT, TITLE};
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use gpui::{ClickEvent, Context, Div, FontWeight, SharedString, div, prelude::*, px};

use super::buttons::{button_shape, plain_button};
use super::delete::{Question, Way, clean_up_words};
use super::rows::{Row, name};
use crate::changes_panel::bar_inks;
use crate::workspace::Workspace;
use crate::worktrees::Seat;

const GAP: f32 = 9.0;
/// How tall Clean up's list grows before it scrolls.
const LIST: f32 = 132.0;

impl Workspace {
    /// The question that stands, if any; `rows`: those shown.
    pub(super) fn worktrees_question<'a>(
        &self,
        mut rows: impl Iterator<Item = &'a Row>,
        live: &[Option<Seat>],
        cx: &Context<Self>,
    ) -> Option<Div> {
        let question = self.panels.worktrees.question.as_ref()?;
        let ui = cx.theme().ui();
        let red = |label: SharedString| {
            let (_, _, bad) = bar_inks(cx.theme());
            button_shape("worktrees-go")
                .bg(hsla(bad))
                .border_color(hsla(bad))
                .text_color(hsla(ui.panel))
                .font_weight(FontWeight::SEMIBOLD)
                .hover(|s| s.opacity(0.85))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.delete_asked(cx)))
                .child(label)
        };
        let way = plain_button("worktrees-way", &ui);
        let (title, body, close, answer) = match question {
            Question::Delete {
                asked, words, go, ..
            } => {
                let answer = match words.way {
                    _ if *go => Some(red("Delete".into())),
                    Some(Way::Changes) => {
                        let at = asked.path.clone();
                        let show = cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.show_worktree_files(&at, cx)
                        });
                        Some(way.on_click(show).child("Show the changes"))
                    }
                    Some(Way::Tab) => {
                        let row = rows.find(|r| r.path == asked.path);
                        let seat = row.and_then(|r| live.get(*r.seats.first()?)?.clone());
                        seat.map(|seat| {
                            let go = cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.go_to_seat(&seat, window, cx)
                            });
                            way.on_click(go).child("Go to tab")
                        })
                    }
                    Some(Way::Finder) | None => None,
                };
                let close = if *go { "Cancel" } else { "Close" };
                (words.title.clone(), lines(&words.body, &ui), close, answer)
            }
            Question::CleanUp { at, kept } => {
                let sizes = &self.panels.worktrees.sizes;
                let each = at.iter().map(|at| {
                    let size = sizes.get(&at.path).map(|(bytes, _)| size_label(*bytes));
                    listed(name(at), size, &ui)
                });
                let list = div()
                    .id("worktrees-clean-up-list")
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .max_h(px(LIST))
                    .overflow_y_scroll()
                    .children(each);
                let (title, kept) = clean_up_words(at.len(), *kept);
                let body = column()
                    .text_size(px(TEXT))
                    .text_color(hsla(ui.text_dim))
                    .child(list)
                    .children(kept);
                let go = red(format!("Delete {}", at.len()).into());
                (title, body, "Cancel", Some(go))
            }
            Question::Refused { words, left } => {
                let answer = left.clone().map(|left| {
                    let show = cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.reveal_in_finder(left.clone(), cx)
                    });
                    way.on_click(show).child("Show in Finder")
                });
                (
                    words.title.clone(),
                    lines(&words.body, &ui),
                    "Close",
                    answer,
                )
            }
        };
        let close = button_shape("worktrees-close")
            .border_color(gpui::transparent_black())
            .text_color(hsla(ui.text_dim))
            .hover(move |s| s.text_color(hsla(ui.text)))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.close_question(cx)))
            .child(close);
        let answers = div().flex().justify_end().gap(px(6.0)).pt(px(3.0));
        let asked = column()
            .flex_none()
            .w_full()
            .pt(px(14.0))
            .pb(px(14.0))
            .pl(px(SECTION_SIDE))
            .pr(px(16.0))
            .border_t_1()
            .border_color(hsla(ui.card_border))
            .child(
                div()
                    .text_size(px(TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ui.text))
                    .child(title),
            )
            .child(body)
            .child(answers.child(close).children(answer));
        Some(asked)
    }
}

fn column() -> Div {
    div().flex().flex_col().gap(px(GAP))
}

/// A line each, wrapped.
fn lines(text: &str, ui: &UiColors) -> Div {
    column()
        .gap(px(3.0))
        .text_size(px(TEXT))
        .text_color(hsla(ui.text_dim))
        .children(text.lines().map(|line| div().child(line.to_string())))
}

/// One that Clean up takes.
fn listed(name: String, size: Option<String>, ui: &UiColors) -> Div {
    let name = div()
        .min_w(px(0.0))
        .truncate()
        .text_color(hsla(ui.text))
        .child(name);
    div()
        .flex_none()
        .flex()
        .justify_between()
        .gap(px(10.0))
        .font_features(tabular())
        .child(name)
        .children(size.map(|size| div().flex_none().child(size)))
}
