//! The usage popover's account row (M11aw, note 97): under the hovered agent's name, its accounts as a switcher — the
//! active one filled; a click makes another active (new tabs start on it, and the usage is read from it).

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::accounts::{self, Shown, Store};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

/// `agent`'s accounts as a switcher; none while it has only System (nothing to switch to).
pub(crate) fn popover_row(agent: &'static str, ui: &UiColors, cx: &App) -> Option<AnyElement> {
    let store = cx.try_global::<Store>()?;
    let rows = accounts::rows(store.accounts(), agent, |_| Shown::NotChecked);
    if rows.len() < 2 {
        return None;
    }
    let (active, hover) = (ui.row_active, ui.panel_hover);
    let chips = rows.into_iter().map(|row| {
        let id = row.id.clone();
        div()
            .id(format!("usage-account-{agent}-{}", row.id.as_str()))
            .px(px(8.))
            .h(px(22.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .text_size(px(fuxx_ui::theme::tokens::text::META))
            .when(row.active, |c| c.bg(hsla(active)).text_color(hsla(ui.text)))
            .when(!row.active, |c| {
                c.text_color(hsla(ui.text_dim))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)))
                    .on_click(move |_: &ClickEvent, _, cx: &mut App| {
                        accounts::switch(agent, &id, cx)
                    })
            })
            .child(row.label)
    });
    Some(
        div()
            .px(px(8.))
            .pb(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .child(
                div()
                    .mr(px(4.))
                    .text_size(px(fuxx_ui::theme::tokens::text::META))
                    .text_color(hsla(ui.text_faint))
                    .child("Account"),
            )
            .children(chips)
            .into_any_element(),
    )
}
