//! The Welcome card's login lines (M11aw, note 97): beside an agent found on your PATH, whether its active account is
//! logged in — "Not logged in" with Log in, or "Logged in as …" with Accounts…. The card's rules are
//! `welcome_items::login_line`; the card wires the buttons.

use gpui::{
    AnyElement, App, ClickEvent, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::accounts::{self, ACCOUNTS, LOG_IN, Login, Shown, Store, login_line};
use crate::agent_detect::Found;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The agent preset `command` runs, if it can have accounts, and its active account's status.
pub(crate) fn active_status(command: &str, cx: &App) -> Option<(&'static str, Shown)> {
    let agent = accounts::agent_of_command(command)?;
    let store = cx.try_global::<Store>()?;
    let id = store.accounts().active_for(agent);
    Some((agent, store.shown(agent, &id)))
}

/// Detection answered: the status of each found agent's active account is read (once per app run).
pub(crate) fn check_found<'a>(found: impl Iterator<Item = (&'a str, Found)>, cx: &mut App) {
    for (command, found) in found {
        let Some(agent) = accounts::agent_of_command(command) else {
            continue;
        };
        let Some(store) = cx.try_global::<Store>() else {
            return;
        };
        let id = store.accounts().active_for(agent);
        if found == Found::Yes && store.shown(agent, &id) == Shown::NotChecked {
            accounts::refresh(agent, &id, cx);
        }
    }
}

/// Preset `i`'s login line, with its button: None when it says nothing (the row keeps its status word).
/// Its words go through `say` (the card's: the UI screenshots read what it drew).
pub(crate) fn login_beside(
    i: usize,
    found: Found,
    shown: Option<&Shown>,
    ui: &UiColors,
    say: &mut dyn FnMut(String) -> gpui::SharedString,
    on_log_in: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    on_accounts: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<AnyElement> {
    let (words, button, id, click): (String, &str, &str, OnClick) = match login_line(found, shown) {
        Login::Nothing => return None,
        Login::NotLoggedIn => (
            "Not logged in".into(),
            LOG_IN,
            "welcome-log-in",
            Box::new(on_log_in),
        ),
        Login::LoggedIn(words) => (words, ACCOUNTS, "welcome-accounts", Box::new(on_accounts)),
    };
    let hover = ui.panel_hover;
    Some(
        div()
            .flex_1()
            .min_w(px(0.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .ml(px(8.0))
            .mr(px(8.0))
            .text_size(px(fuxx_ui::theme::tokens::text::META))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .truncate()
                    .text_color(hsla(ui.text_faint))
                    .child(say(words)),
            )
            .child(
                div()
                    .id((id, i))
                    .flex_none()
                    .px(px(6.0))
                    .line_height(px(18.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(hsla(ui.panel_border))
                    .text_color(hsla(ui.text_dim))
                    .hover(move |s| s.bg(hsla(hover)))
                    .cursor_pointer()
                    // Only the button: the row under it must not be chosen.
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        click(event, window, cx)
                    })
                    .child(say(button.into())),
            )
            .into_any_element(),
    )
}
