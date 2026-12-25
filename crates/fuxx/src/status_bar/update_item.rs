//! The update pill in the status bar (M11e; moved here from above the sidebar's footer): what the updater offers or does, its
//! version while there is room. Must not: look for updates (`updater` does).

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    ClickEvent, Context, FontWeight, HighlightStyle, StyledText, Window, div, prelude::*, px,
};

use super::text_width;
use crate::tab_bar::{Glyph, glyph};
use crate::updater::{self, UpdateButton};
use crate::workspace::Workspace;
use fuxx_ui::theme::hsla;
use fuxx_workspace::status::{Form, Side, StatusItem, StatusPiece};

/// The update pill: its height, corners, package glyph, the glyph's space before the words,
/// and the room at each end inside it.
pub const PILL: f32 = 16.0;
pub const PILL_RADIUS: f32 = 8.0;
pub const PILL_ICON: f32 = 12.0;
pub const PILL_GAP: f32 = 6.0;
pub const PILL_PAD: f32 = 8.0;
/// Its colours, fixed whatever the theme (M11e's blue, as asked): the fill, hovered, and its
/// words; the version part (` · v0.3.2`) is the words' white at this opacity.
pub(crate) const UPDATE_FILL: Rgb = Rgb {
    r: 0x1F,
    g: 0x6F,
    b: 0xEB,
};
pub(crate) const UPDATE_HOVER: Rgb = Rgb {
    r: 0x1A,
    g: 0x5F,
    b: 0xCC,
};
pub(crate) const UPDATE_TEXT: Rgb = Rgb {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
};
pub(crate) const UPDATE_VERSION_ALPHA: f32 = 0.75;

/// The pill with its version (`wide`), and without (`narrow`): that always shows.
pub(super) fn forms(wide: f32, narrow: f32) -> Vec<Form> {
    vec![Form::until(10, wide), Form::stays(narrow)]
}

pub(super) fn item() -> StatusItem<Workspace> {
    StatusItem {
        piece,
        popover: None,
    }
}

fn piece(
    _: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<StatusPiece<Workspace>> {
    let state = &cx.try_global::<updater::Updates>()?.state;
    let labels = [
        updater::button(state, true)?,
        updater::button(state, false)?,
    ];
    let wide = |label: &UpdateButton| {
        let words = text_width(&label.text(), FontWeight::MEDIUM, false, window);
        PILL_PAD + PILL_ICON + PILL_GAP + words + PILL_PAD
    };
    Some(StatusPiece {
        side: Side::Right,
        forms: forms(wide(&labels[0]), wide(&labels[1])),
        draw: Box::new(move |_, form, _, cx| {
            let [wide, narrow] = labels;
            render_pill(if form == 0 { wide } else { narrow }, cx).into_any_element()
        }),
    })
}

fn render_pill(label: UpdateButton, cx: &mut Context<Workspace>) -> impl IntoElement {
    let clickable = label.clickable;
    let words = label.text();
    // The version in the same white, faded (a highlight's colour is blended over the
    // text's, so white at 75% over white would still be white).
    let faint = label.version.as_ref().map(|v| {
        let start = label.words.len();
        let style = HighlightStyle {
            fade_out: Some(1.0 - UPDATE_VERSION_ALPHA),
            ..Default::default()
        };
        (start..start + v.len(), style)
    });
    div()
        .id("status-update")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(PILL_GAP))
        .h(px(PILL))
        .px(px(PILL_PAD))
        .rounded(px(PILL_RADIUS))
        .bg(hsla(UPDATE_FILL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(hsla(UPDATE_TEXT))
        .child(glyph(Glyph::Package, UPDATE_TEXT))
        .child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .child(StyledText::new(words).with_highlights(faint)),
        )
        .when(clickable, |pill| {
            pill.cursor_pointer()
                .hover(|style| style.bg(hsla(UPDATE_HOVER)))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    updater::show_offer(this, window, cx)
                }))
        })
}
