//! A branch's row: its icon, its name over its last commit, and its one mark; and the card of the branch you are on.
//!
//! Must not: decide what a row does, or place it.

use std::ops::Range;
use std::time::Duration;

use fuxx_term::status::{Status, age_label};
use fuxx_text::fuzzy::byte_ranges;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tab_color::TabColor;
use fuxx_ui::theme::tokens::{TEXT_MIN, ensure_contrast, text};
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyElement, Div, FontWeight, HighlightStyle, Hsla, IntoElement, StyledText, div, prelude::*, px,
};

use super::act::Mark;

pub(super) const HERE: &str = "You are here";
const NAME_LINE: f32 = 20.0;
const ABOUT_LINE: f32 = 17.0;
const ICON: f32 = 16.0;
const GAP: f32 = 12.0;
const PAD_X: f32 = 12.0;
/// The room at the right, where the lit row's menu button is.
const RIGHT: f32 = 26.0;
pub(super) const RADIUS: f32 = 8.0;
const NAME_WEIGHT: FontWeight = FontWeight(450.0);

/// How long before `now` it was, as short as it is told.
pub(super) fn since(date: i64, now: i64) -> String {
    const DAY: u64 = 86_400;
    let ago = u64::try_from(now - date).unwrap_or(0);
    match ago / DAY {
        0 if ago < 60 => "now".into(),
        0..14 => age_label(Duration::from_secs(ago)),
        days @ 14..60 => format!("{}w", days / 7),
        days @ 60..730 => format!("{}mo", days / 30),
        days => format!("{}y", days / 365),
    }
}

/// The line under a branch's name: who (on origin), its last commit, when. `date` 0: it has none.
pub(super) fn about(author: Option<&str>, subject: &str, date: i64, now: i64) -> String {
    let when = (date > 0).then(|| since(date, now));
    let all = [
        author.unwrap_or_default(),
        subject,
        when.as_deref().unwrap_or_default(),
    ];
    let said: Vec<&str> = all.into_iter().filter(|part| !part.is_empty()).collect();
    said.join(" \u{b7} ")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Up to the last `/`.
    Folder,
    /// What the box's text matched.
    Typed,
}

/// The parts of `name` that don't look like the rest; `matched`: the letters found, by their place.
pub(super) fn parts(name: &str, matched: &[usize]) -> Vec<(Range<usize>, Part)> {
    let folder = name.rfind('/').map_or(0, |at| at + 1);
    let mut all = Vec::new();
    let mut at = 0;
    for typed in byte_ranges(name, matched) {
        if at < typed.start.min(folder) {
            all.push((at..typed.start.min(folder), Part::Folder));
        }
        at = typed.end;
        all.push((typed, Part::Typed));
    }
    if at < folder {
        all.push((at..folder, Part::Folder));
    }
    all
}

/// `name` with its parts told apart.
pub(super) fn name_text(name: &str, matched: &[usize], ui: &UiColors) -> StyledText {
    let look = |part| match part {
        Part::Folder => HighlightStyle {
            color: Some(hsla(ui.text_dim)),
            ..Default::default()
        },
        Part::Typed => HighlightStyle {
            color: Some(hsla(ui.accent)),
            font_weight: Some(FontWeight::SEMIBOLD),
            ..Default::default()
        },
    };
    let parts = parts(name, matched).into_iter();
    StyledText::new(name.to_string())
        .with_highlights(parts.map(|(range, part)| (range, look(part))))
}

/// `color` as it reads on the popup.
fn ink(ui: &UiColors, color: TabColor) -> Hsla {
    hsla(ensure_contrast(ui.tab(color), ui.panel, TEXT_MIN))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    Lit,
    /// The branch you are on.
    Here,
}

/// What a row shows.
pub(super) struct Look {
    pub icon: Icon,
    pub name: AnyElement,
    pub about: String,
    pub tone: Tone,
    /// Its second line says why something can't be.
    pub refused: bool,
    /// It makes something new.
    pub fresh: bool,
    /// Its name is a box, which reaches out at the left.
    pub editing: bool,
}

impl Look {
    pub fn new(icon: Icon, name: impl IntoElement, about: String, tone: Tone) -> Self {
        Self {
            icon,
            name: name.into_any_element(),
            about,
            tone,
            refused: false,
            fresh: false,
            editing: false,
        }
    }
}

/// Two lines beside their icon; the caller adds what is at the right.
pub(super) fn frame(look: Look, ui: &UiColors) -> Div {
    let (ink, icon_ink, weight) = match look.tone {
        Tone::Plain => (ui.text, ui.text_faint, NAME_WEIGHT),
        Tone::Lit => (ui.text, ui.text, FontWeight::MEDIUM),
        Tone::Here => (ui.text, ui.accent, FontWeight::SEMIBOLD),
    };
    let icon_ink = if look.fresh { ui.accent } else { icon_ink };
    let about_ink = if look.refused {
        ui.menu_danger
    } else {
        ui.text_dim
    };
    let name = div()
        .when(!look.editing, |d| d.truncate())
        .line_height(px(NAME_LINE))
        .font_weight(weight)
        .text_color(hsla(ink))
        .child(look.name);
    let about = div()
        .truncate()
        .line_height(px(ABOUT_LINE))
        .text_size(px(text::META))
        .text_color(hsla(about_ink))
        .child(look.about);
    div()
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .pl(px(PAD_X))
        .pr(px(RIGHT))
        .rounded(px(RADIUS))
        .text_size(px(text::NAME))
        .child(icon(look.icon, px(ICON), hsla(icon_ink)))
        .child(div().flex_1().min_w(px(0.0)).child(name).child(about))
}

/// Beside `HERE`: `dirty` files aren't committed.
pub(super) fn uncommitted(dirty: usize) -> Option<String> {
    (dirty > 0).then(|| format!("\u{b7} {dirty} uncommitted"))
}

/// The branch you are on.
pub(super) fn card(
    name: StyledText,
    about: String,
    dirty: usize,
    narrow: bool,
    ui: &UiColors,
) -> Div {
    let look = Look::new(Icon::Branch, name, about, Tone::Here);
    let here = div()
        .text_color(hsla(ui.accent))
        .font_weight(FontWeight::MEDIUM)
        .child(HERE);
    let side = div()
        .flex_none()
        .flex()
        .gap(px(4.0))
        .whitespace_nowrap()
        .text_size(px(text::META))
        .text_color(hsla(ui.text_dim))
        .child(here)
        .children(uncommitted(dirty).filter(|_| !narrow));
    frame(look, ui)
        .mt(px(8.0))
        .mx(px(8.0))
        .py(px(9.0))
        .bg(hsla(ui.accent).opacity(0.07))
        .child(side)
}

/// A row's mark, as it is drawn.
pub(super) fn mark_view(mark: &Mark, narrow: bool, ui: &UiColors) -> Div {
    let line = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(7.0))
        .whitespace_nowrap()
        .text_size(px(text::META))
        .font_features(tabular())
        .text_color(hsla(ui.text_dim));
    match *mark {
        Mark::Who(_, status) => {
            let dot = match status {
                Status::Working => ui.ring_working,
                Status::Waiting => ui.ring_waiting,
                Status::Done => ui.ring_done,
                Status::Idle => ui.text_faint,
            };
            line.text_color(hsla(ui.text))
                .child(div().size(px(6.0)).rounded_full().bg(hsla(dot)))
                .child(mark.words(narrow))
        }
        Mark::InWay(_) | Mark::Missing => line
            .text_color(hsla(ui.menu_danger))
            .child(mark.words(narrow)),
        Mark::Track { up, down } => {
            let side = |up: u32, down: u32, color| {
                let words = Mark::Track { up, down }.words(narrow);
                (up + down > 0).then(|| div().text_color(ink(ui, color)).child(words))
            };
            line.children(side(up, 0, TabColor::Green))
                .children(side(0, down, TabColor::Blue))
        }
        _ => line.child(mark.words(narrow)),
    }
}

#[cfg(test)]
#[path = "row_view_tests.rs"]
mod tests;
