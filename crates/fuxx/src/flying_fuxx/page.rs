//! Settings → Remote (M11bh): the Telegram bot and its group. No token: Paste token. A token: Pair (a one-time code
//! to send in the group) and Forget token. Paired: the group's name, Unpair. Stopped (the token revoked, the bot
//! removed, another program reading it): why, and Pair again. A setup guide beside it. The token is never shown.

use super::{Flying, PairingState, guide, host, pairing};
use crate::accounts::{quiet, row_box};
use crate::appearance::Appearance;
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use gpui::{App, ClickEvent, Context, Div, Subscription, Window, div, prelude::*, px};

const APP_ONLY: &str = "Flying fuxx works in the installed fuxx app.";
const NO_TOKEN: &str = "Not set. Make a bot with @BotFather and copy its token.";
const UNPAIRED: &str = "Its token is in your Keychain. Pair it with your group next.";
const REACH: &str = "Type /flying-fuxx in an agent tab to reach it from Telegram.";
const GUIDE_LINE: &str = "Making the bot and the group, step by step.";

/// The Remote page's card.
pub(crate) struct RemotePage {
    _watch: Option<Subscription>,
}

impl RemotePage {
    pub(crate) fn new(cx: &mut Context<Self>) -> RemotePage {
        let watch = cx
            .has_global::<Flying>()
            .then(|| cx.observe_global::<Flying>(|_, cx| cx.notify()));
        RemotePage { _watch: watch }
    }

    fn bot_row(&self, state: &PairingState, busy: bool, ui: UiColors, cx: &Context<Self>) -> Div {
        let go = |f: fn(&mut App)| {
            move |_: &mut RemotePage,
                  _: &ClickEvent,
                  _: &mut Window,
                  cx: &mut Context<RemotePage>| f(cx)
        };
        let forget = button("Forget token", !busy, "remote-forget", ui)
            .on_click(cx.listener(go(host::forget_token)));
        let buttons = div().flex().flex_wrap().items_center().gap(px(6.0));
        let (title, line, buttons) = match state {
            PairingState::NoToken => {
                let label = if busy { "Checking…" } else { "Paste token" };
                let paste = button(label, !busy, "remote-paste", ui)
                    .on_click(cx.listener(go(host::paste_token)));
                (
                    "Bot token".to_string(),
                    NO_TOKEN.to_string(),
                    buttons.child(paste),
                )
            }
            PairingState::Unpaired { bot } => {
                let pair = button("Pair", !busy, "remote-pair", ui)
                    .on_click(cx.listener(go(pairing::pair)));
                (
                    handle(bot),
                    UNPAIRED.to_string(),
                    buttons.child(pair).child(forget),
                )
            }
            PairingState::Pairing { bot, code, .. } => {
                let line = pair_hint(&code.text());
                let label = if busy { "Checking…" } else { "Cancel" };
                let cancel = button(label, !busy, "remote-cancel", ui)
                    .on_click(cx.listener(go(pairing::cancel_pairing)));
                (handle(bot), line, buttons.child(cancel))
            }
            PairingState::Paired { bot, group } => {
                let unpair = button("Unpair", true, "remote-unpair", ui)
                    .on_click(cx.listener(go(host::unpair)));
                let line = format!("{} · {REACH}", handle(bot));
                (
                    format!("Paired with {group}"),
                    line,
                    buttons.child(unpair).child(forget),
                )
            }
            PairingState::Trouble { bot, .. } => {
                let again = button("Pair again", !busy, "remote-again", ui)
                    .on_click(cx.listener(go(pairing::pair)));
                (
                    format!("{} stopped", handle(bot)),
                    String::new(),
                    buttons.child(again).child(forget),
                )
            }
        };
        row_box(words(title, line, ui), buttons)
    }
}

/// One of the page's buttons.
fn button(label: &str, enabled: bool, id: &'static str, ui: UiColors) -> gpui::Stateful<Div> {
    action(label.into(), enabled, id.into(), ui)
}

fn words(title: String, line: String, ui: UiColors) -> Div {
    div()
        .flex_1()
        .min_w(px(200.0))
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(div().text_size(px(14.0)).child(title))
        .child(quiet(line, ui))
}

/// `@name`, or the name as it is when it isn't a username.
fn handle(bot: &str) -> String {
    if bot.contains(' ') || bot.is_empty() {
        bot.to_string()
    } else {
        format!("@{bot}")
    }
}

/// The line under the pair code: where it goes, and for how long.
pub(super) fn pair_hint(code: &str) -> String {
    format!(
        "In Telegram, send {code} as a message in your group's General topic. The code works for 10 minutes."
    )
}

/// A problem, in the waiting colour.
fn problem(text: String, ui: UiColors) -> Div {
    div()
        .px(px(16.0))
        .pb(px(10.0))
        .text_size(px(12.0))
        .text_color(hsla(ui.ring_waiting))
        .child(text)
}

impl Render for RemotePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.global::<Appearance>().theme.ui();
        let guide_button = button("Setup guide", true, "remote-guide", ui)
            .on_click(cx.listener(|_, _: &ClickEvent, window, cx| guide::show(window, cx)));
        let guide_row = row_box(
            words("Setup guide".into(), GUIDE_LINE.into(), ui),
            div().child(guide_button),
        );
        let Some(f) = cx.try_global::<Flying>() else {
            let app_only = row_box(words("Telegram".into(), APP_ONLY.into(), ui), div());
            return div().flex().flex_col().child(app_only).child(guide_row);
        };
        let (state, busy, note) = (f.state.clone(), f.busy, f.note.clone());
        let trouble = match &state {
            PairingState::Pairing {
                problem: Some(p), ..
            } => Some(p.clone()),
            PairingState::Trouble { why, .. } => Some(why.clone()),
            _ => note,
        };
        div()
            .flex()
            .flex_col()
            .child(self.bot_row(&state, busy, ui, cx))
            .children(trouble.map(|t| problem(t, ui)))
            .child(guide_row.border_t_1().border_color(hsla(ui.divider)))
    }
}
