//! What the right sidebar's panels share (Files, Changes, Activity, Agents): their sizes, a git mark's colours on their
//! rows, a file's icon, a note in place of rows, and a header's row, buttons and chevron. Must not: know a panel.

use std::f32::consts::TAU;
use std::time::Duration;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{Animation, AnimationExt, AnyElement, AnyView, App, SharedString, div, prelude::*, px};

use crate::components::tip::Tip;
use crate::icons::Icon;
use crate::theme::hsla;
use crate::theme::tokens::MARK_MIN;
use crate::theme::{Theme, UiColors, readable};
use fuxx_git::status::Mark;

/// The folder's name in the Files header is a button padded `TITLE_PAD`, so its words land on
/// the 12 pt `EDGE` (the header row starts `EDGE - TITLE_PAD` in).
pub const TITLE_PAD: f32 = 6.0;
/// A section heading (§6.4): its side padding, the room under its words, its count pill's
/// padding and corners.
pub const SECTION_SIDE: f32 = 20.0;
pub const SECTION_BELOW: f32 = 8.0;
pub const COUNT_PAD_X: f32 = 8.0;
pub const COUNT_PAD_Y: f32 = 1.0;
pub const COUNT_RADIUS: f32 = 10.0;
/// M11v part 4 (note 73): one system for the three panels, Files, Changes and Activity. A
/// row's height; its text and its small text (marks, counts, times); a header's height and
/// its title; an icon; the 12 pt left edge everything lines up on: a row's hover and
/// selection are pills (`PILL_RADIUS` corners) inset `PILL_INSET` from the card's sides, with
/// `PILL_PAD` inside them; a header's icon buttons (`HEADER_BUTTON`, their icons `HEADER_ICON`)
/// and its room right of them.
/// The Files and Activity tabs at the Git tab's sizes (your words, 2026-11-22: "resize the font
/// and icon to match what we have done on git tab"): its rows, names, small text and icons.
pub const TEXT: f32 = 12.0;
/// A row's name (M11al §6.5; the Git tab's since 2026-11-22).
pub const NAME: f32 = 12.0;
pub const SMALL: f32 = 11.0;
/// A panel's header row: plain since the designer's redesign (was the 54 pt repo card).
pub const HEADER: f32 = 36.0;
pub const TITLE: f32 = 14.0;
pub const ICON: f32 = 12.0;
pub const EDGE: f32 = 12.0;
pub const PILL_INSET: f32 = 10.0;
pub const PILL_PAD: f32 = 12.0;
pub const PILL_RADIUS: f32 = 9.0;
pub const HEADER_BUTTON: f32 = 26.0;
pub const HEADER_ICON: f32 = 15.0;
pub const HEADER_PAD_RIGHT: f32 = 8.0;
/// A thin chevron's box (› / ⌄, part 4).
pub const CHEVRON: f32 = 12.0;
/// How long a chevron takes to turn, and what it folds to fold.
pub const CHEVRON_TURN: Duration = Duration::from_millis(120);
pub const NO_FOLDER: &str = "No terminal folder to show.";

/// A mark's colour on the Files tree: the theme's ANSI blue (M), green (A) or red (D), pushed
/// to read as status marks do (`on_rows`).
// (The tree draws from `RowInks`; the tests and the screenshots read it one colour at a time.)
#[cfg(any(test, feature = "ui-shots", feature = "test-support"))]
pub fn mark_color(mark: Mark, theme: &Theme) -> Rgb {
    mark_ink(mark, theme, &theme.ui())
}

/// `mark_color` with the theme's chrome colours (`ui`) already worked out.
pub fn mark_ink(mark: Mark, theme: &Theme, ui: &UiColors) -> Rgb {
    let ansi = match mark {
        Mark::Modified => theme.palette[4],
        Mark::Added => theme.palette[2],
        Mark::Deleted => theme.palette[1],
    };
    on_rows(ansi, ui)
}

/// `colour` pushed (hue kept) to `MARK_MIN` on each fill a Files row has (M11i; M11al §6.5: the panel's
/// `side`, and `side_hover` / `side_selected` under a hovered or selected row, M11al §6.5), so a git mark
/// or a type tint reads on all of them.
fn on_rows(colour: Rgb, ui: &UiColors) -> Rgb {
    readable(
        colour,
        &[ui.side, ui.side_hover, ui.side_selected],
        MARK_MIN,
    )
}

/// A tree row's icon: the logo of `name` (a folder's open when `open`), else today's outline.
pub fn file_icon(
    name: &str,
    is_dir: bool,
    open: bool,
    size: f32,
    ui: &UiColors,
    cx: &App,
) -> AnyElement {
    use crate::icons::Icon;
    use crate::icons::file_icons::{Entry, file_logo, logo_for};
    let (entry, fallback) = match (is_dir, open) {
        (true, true) => (Entry::Folder { open }, Icon::FolderOpen),
        (true, false) => (Entry::Folder { open }, Icon::Folder),
        (false, _) => (Entry::File, Icon::File),
    };
    file_logo(
        logo_for(name, entry),
        size,
        fallback,
        hsla(ui.text_faint),
        cx,
    )
}

/// A panel's note in place of its rows (an empty state): 13 pt, dim, 12 pt in from the left.
pub fn note(ui: &UiColors, text: &'static str) -> AnyElement {
    div()
        .px(px(EDGE))
        .py(px(8.0))
        .text_size(px(TEXT))
        .text_color(hsla(ui.text_dim))
        .child(text)
        .into_any_element()
}

/// A panel's plain header row (part 4), `height` tall (Activity's own `HEADER`, 42), its content
/// from the 12 pt edge to `HEADER_PAD_RIGHT` from the right (where its icon buttons sit),
/// centred.
pub fn header_row(height: f32) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(height))
        .w_full()
        .pl(px(EDGE))
        .pr(px(HEADER_PAD_RIGHT))
}

/// A header's row round its content (the designer's redesign: plain, no card fill): `height`
/// tall, its content from the 12 pt `EDGE` to `HEADER_PAD_RIGHT` from the right, centred.
pub fn repo_card(height: f32) -> (gpui::Div, gpui::Div) {
    let outer = div().flex_none().flex().w_full().h(px(height));
    let card = div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .items_center()
        .gap(px(8.0))
        .pl(px(EDGE))
        .pr(px(HEADER_PAD_RIGHT));
    (outer, card)
}

/// A header's icon button (part 4): `HEADER_BUTTON` square, its `HEADER_ICON` glyph dim, the
/// text colour and a `side_tab_hover` fill under the pointer (the designer's redesign); `tip` in
/// its tooltip.
pub fn header_button(
    id: &'static str,
    kind: Icon,
    tip: impl Into<SharedString>,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let icon = |ink: Rgb| crate::icons::glyph_sized(kind, ink, HEADER_ICON);
    let tip = tip.into();
    div()
        .id(id)
        // One `group_hover` per element (GPUI keeps the last): one per glyph.
        .group(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .size(px(HEADER_BUTTON))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
        .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone())).into() })
        .child(
            icon(ui.text_dim)
                .absolute()
                .group_hover(id, |s| s.invisible()),
        )
        .child(
            icon(ui.text)
                .absolute()
                .invisible()
                .group_hover(id, |s| s.visible()),
        )
}

/// A thin line chevron (part 4: every ▸ / ▾ that opens or closes something, but the Files
/// tree's): ⌄ while `open`, else ›, in `ink`, in its `CHEVRON` box.
pub fn thin_chevron(open: bool, ink: Rgb) -> gpui::Div {
    let kind = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    crate::icons::glyph_sized(kind, ink, CHEVRON)
}

/// A chevron that turns as it opens or closes something: › closed, ⌄ `open`, in its `CHEVRON` box. `turned`: a number of
/// its own for each turn, which is then drawn once; none: it stands still.
pub fn turning_chevron(open: bool, turned: Option<u64>, ink: Rgb) -> AnyElement {
    let angle = |open: bool| if open { TAU / 4.0 } else { 0.0 };
    let (from, to) = (angle(!open), angle(open));
    let at = move |angle: f32| {
        crate::icons::icon(Icon::ChevronRight, px(CHEVRON), hsla(ink))
            .with_transformation(gpui::Transformation::rotate(gpui::radians(angle)))
    };
    let Some(n) = turned else {
        return at(to).into_any_element();
    };
    let turn = Animation::new(CHEVRON_TURN);
    let slot = div().flex_none().size(px(CHEVRON));
    slot.with_animation(("chevron", n), turn, move |slot, t| {
        slot.child(at(from + (to - from) * t))
    })
    .into_any_element()
}

/// A heading's count (§6.4): `card_lift`-filled, `text_dim`, 1 × 8 pt of padding, rounded. `hide` while `group` is hovered
/// (a button takes its place).
pub fn count_pill(count: usize, group: &'static str, hide: bool, ui: &UiColors) -> gpui::Div {
    let ui = *ui;
    div()
        .flex_none()
        .px(px(COUNT_PAD_X))
        .py(px(COUNT_PAD_Y))
        .rounded(px(COUNT_RADIUS))
        .bg(hsla(ui.card_lift))
        .text_size(px(SMALL))
        .line_height(px(SMALL + 4.0))
        .text_color(hsla(ui.text_dim))
        .when(hide, |p| p.group_hover(group, |s| s.invisible()))
        .child(count.to_string())
}
