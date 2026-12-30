//! A step of the popup, which stands in the list's place: the question before a switch, the files in its way, the question
//! before a branch goes; and what all of them are built of.
//!
//! Must not: run git, or decide what an answer does.

use fuxx_git::branch_list::FileState;
use fuxx_ui::components::panel_edge::washes;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{ClickEvent, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};

use super::BranchSwitcher;
use super::act::files;
use super::edit::Delete;
use super::foot::Said;
use super::subject::Subject;
use super::switch::{Ask, Fact, Way};
use super::view::{bounds_of, headline};

pub(super) const CANCEL: &str = "Cancel";
const TITLE: f32 = 17.0;
const TITLE_LINE: f32 = 24.0;
const BUTTON: f32 = 32.0;
/// A file's line, and how many are seen before they scroll.
pub(super) const FILE: f32 = 23.0;
const FILES: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Plain,
    Go,
    Danger,
}

/// The answer Enter gives.
pub(super) struct Yes {
    pub label: &'static str,
    pub keys: &'static str,
    pub look: Look,
    pub enabled: bool,
}

fn button(yes: &Yes, ui: &UiColors) -> Stateful<Div> {
    let w = washes(ui);
    let danger = hsla(ui.menu_danger);
    div()
        .id(yes.label)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.0))
        .h(px(BUTTON))
        .px(px(14.0))
        .rounded(px(8.0))
        .text_size(px(text::UI))
        .map(|b| match (yes.look, yes.enabled) {
            (_, false) => b.bg(w.soft).text_color(hsla(ui.text_faint)),
            (Look::Go, true) => b
                .bg(hsla(ui.accent))
                .font_weight(FontWeight::MEDIUM)
                .text_color(hsla(ui.on_accent)),
            (Look::Danger, true) => b
                .bg(danger.opacity(0.15))
                .font_weight(FontWeight::MEDIUM)
                .text_color(danger)
                .hover(move |s| s.bg(danger.opacity(0.22))),
            (Look::Plain, true) => b
                .bg(w.soft)
                .text_color(hsla(ui.text))
                .hover(move |s| s.bg(w.pick)),
        })
        .when(yes.enabled, |b| b.cursor_pointer())
        .child(yes.label)
        .child(div().opacity(0.75).child(yes.keys))
}

/// What a step is in.
pub(super) fn step() -> Div {
    div()
        .flex()
        .flex_col()
        .px(px(24.0))
        .pt(px(24.0))
        .pb(px(20.0))
}

pub(super) fn title(words: String) -> Div {
    div()
        .truncate()
        .text_size(px(TITLE))
        .line_height(px(TITLE_LINE))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words)
}

/// The words under a title.
pub(super) fn sub(words: String, ui: &UiColors) -> Div {
    div().mt(px(3.0)).text_color(hsla(ui.text_dim)).child(words)
}

pub(super) fn state_word(state: FileState) -> &'static str {
    match state {
        FileState::Modified => "modified",
        FileState::Staged => "staged",
        FileState::Deleted => "deleted",
        FileState::New => "new",
    }
}

pub(super) fn way_title(way: &Way) -> String {
    let n = way.files.len();
    let are = if n == 1 { "is" } else { "are" };
    format!("{} {are} in the way of {}", files(n), way.subject.name())
}

/// A line of the question with its icon.
fn fact_line(fact: &Fact, ui: &UiColors) -> Div {
    let hot = matches!(fact, Fact::Runs(_));
    let (sign, sign_ink) = match fact {
        Fact::New(_) => (Icon::Plus, ui.text_dim),
        Fact::Runs(_) => (Icon::Alert, ui.ring_working),
        Fact::Carried(_) => (Icon::File, ui.text_dim),
        Fact::Orphans(_) => (Icon::Clock, ui.text_dim),
    };
    let sign = icon(sign, px(16.0), hsla(sign_ink));
    div()
        .flex()
        .gap(px(10.0))
        .text_color(hsla(if hot { ui.text } else { ui.text_dim }))
        .child(div().flex_none().mt(px(2.0)).child(sign))
        .child(div().flex_1().min_w(px(0.0)).child(fact.words()))
}

impl BranchSwitcher {
    /// From the branch you are on to the one asked about, what that means, and the two answers.
    pub(super) fn ask_view(&self, ask: &Ask, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let from = self.rows.first().map(|row| row.label.clone());
        let name = |words: String| div().min_w(px(0.0)).truncate().child(words);
        let title = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .text_size(px(TITLE))
            .line_height(px(TITLE_LINE))
            .child(name(from.unwrap_or_default()).text_color(hsla(ui.text_dim)))
            .child(icon(Icon::ArrowRight, px(18.0), hsla(ui.accent)))
            .child(name(ask.subject.name().to_string()).font_weight(FontWeight::SEMIBOLD));
        let facts = ask.facts.iter().map(|fact| fact_line(fact, ui));
        let facts = div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            .mt(px(16.0))
            .children(facts);
        let yes = self.yes(ask_word(&ask.subject), Look::Go);
        step()
            .child(title)
            .when(!ask.facts.is_empty(), |d| d.child(facts))
            .child(self.answers(CANCEL, yes, ui, cx))
    }

    /// The files in the way, and the way round them. `mono`: the terminal's font.
    pub(super) fn way_view(
        &self,
        way: &Way,
        mono: SharedString,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let lines = way.files.iter().map(|(path, state)| {
            let state = div()
                .flex_none()
                .text_color(hsla(ui.text_faint))
                .child(state_word(*state));
            let path = div()
                .flex_1()
                .min_w(px(0.0))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_start()
                .child(path.display().to_string());
            div()
                .flex_none()
                .flex()
                .gap(px(16.0))
                .h(px(FILE))
                .child(path)
                .child(state)
        });
        let list = div()
            .id("branch-way")
            .max_h(px(FILES * FILE))
            .overflow_y_scroll()
            .track_scroll(&self.way_scroll)
            .flex()
            .flex_col()
            .children(lines);
        let list = div()
            .mt(px(14.0))
            .px(px(14.0))
            .py(px(8.0))
            .rounded(px(9.0))
            .bg(washes(ui).soft)
            .font_family(mono)
            .text_size(px(12.5))
            .line_height(px(FILE))
            .child(list);
        let words = "You changed them here, and that branch has other versions. Commit them first, or open the branch \
                     in a folder of its own.";
        let yes = Yes {
            keys: "\u{2318}\u{21b5}",
            ..self.yes("Open in a worktree", Look::Go)
        };
        step()
            .child(title(way_title(way)))
            .child(sub(words.into(), ui))
            .child(list)
            .children(self.step_note(ui))
            .child(self.answers("Back", yes, ui, cx))
    }

    pub(super) fn delete_view(&self, ask: &Delete, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let words = format!(
            "Everything in it is in {}. If it is on origin too, it stays there.",
            ask.main
        );
        let yes = self.yes("Delete", Look::Danger);
        step()
            .child(title(format!("Delete {}?", ask.name)))
            .child(sub(words, ui))
            .child(self.answers(CANCEL, yes, ui, cx))
    }

    fn yes(&self, label: &'static str, look: Look) -> Yes {
        Yes {
            label,
            keys: "\u{21b5}",
            look,
            enabled: self.busy.is_none(),
        }
    }

    /// Why nothing came of the last answer, over the next.
    pub(super) fn step_note(&self, ui: &UiColors) -> Option<Div> {
        let Some(Said::Refused(why)) = &self.note else {
            return None;
        };
        let note = div()
            .relative()
            .mt(px(14.0))
            .text_color(hsla(ui.menu_danger));
        Some(
            note.child(why.clone())
                .child(bounds_of(self.note_bounds.clone())),
        )
    }

    /// The row the two answers go in, what is being done at its left. Each does what its key does.
    pub(super) fn answers(
        &self,
        no: &'static str,
        yes: Yes,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let idle = self.busy.is_none();
        let doing = headline(self.doing().unwrap_or_default()).text_color(hsla(ui.text_faint));
        let no = Yes {
            label: no,
            keys: "esc",
            look: Look::Plain,
            enabled: idle,
        };
        let no = button(&no, ui)
            .child(bounds_of(self.cancel_bounds.clone()))
            .when(idle, |b| {
                b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.escape(false, cx)))
            });
        let yes = button(&yes, ui)
            .child(bounds_of(self.switch_bounds.clone()))
            .when(yes.enabled, |b| {
                b.on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| this.enter(false, window, cx)),
                )
            });
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .mt(px(22.0))
            .child(doing)
            .child(no)
            .child(yes)
    }
}

/// What the question's answer is called.
pub(super) fn ask_word(subject: &Subject) -> &'static str {
    match subject {
        Subject::There(_) => "Switch",
        Subject::New { .. } => "Create",
    }
}
