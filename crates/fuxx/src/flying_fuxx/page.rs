//! Settings → Remote (M11bh; Discord since M11bi, `page_app`): the chat app's bot and where it is paired. No token: Paste token. A token: Pair (a one-time code
//! to send in the group) and Forget token. Paired: the group's name, Unpair. Stopped (the token revoked, the bot
//! removed, another program reading it): why, and Pair again. A setup guide beside it. The token is never shown.

use super::page_app::{app_row, words_of};
use super::{Flying, PairingState, guide, host, pairing};
use crate::accounts::{quiet, row_box};
use crate::appearance::Appearance;
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use fuxx_remote::ChatKind;
use gpui::{App, ClickEvent, Context, Div, Subscription, Window, div, prelude::*, px};

const APP_ONLY: &str = "Flying fuxx works in the installed fuxx app.";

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

    fn bot_row(
        &self,
        state: &PairingState,
        busy: bool,
        app: ChatKind,
        ui: UiColors,
        cx: &Context<Self>,
    ) -> Div {
        let words_of = words_of(app);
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
                    words_of.no_token.to_string(),
                    buttons.child(paste),
                )
            }
            PairingState::Unpaired { bot } => {
                let pair = button("Pair", !busy, "remote-pair", ui)
                    .on_click(cx.listener(go(pairing::pair)));
                (
                    handle(bot),
                    words_of.unpaired.to_string(),
                    buttons.child(pair).child(forget),
                )
            }
            PairingState::Pairing { bot, code, .. } => {
                let line = pair_hint(&code.text(), app);
                let label = if busy { "Checking…" } else { "Cancel" };
                let cancel = button(label, !busy, "remote-cancel", ui)
                    .on_click(cx.listener(go(pairing::cancel_pairing)));
                (handle(bot), line, buttons.child(cancel))
            }
            PairingState::Paired { bot, group } => {
                let unpair = button("Unpair", true, "remote-unpair", ui)
                    .on_click(cx.listener(go(host::unpair)));
                let line = format!("{} · {}", handle(bot), words_of.reach);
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
pub(super) fn button(
    label: &str,
    enabled: bool,
    id: &'static str,
    ui: UiColors,
) -> gpui::Stateful<Div> {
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
pub(super) fn pair_hint(code: &str, app: ChatKind) -> String {
    let place = match app {
        ChatKind::Telegram => "in your group's General topic",
        ChatKind::Discord => "in your server's channel for fuxx",
    };
    format!(
        "In {}, send {code} as a message {place}. The code works for 10 minutes.",
        app.label()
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
        let app = cx
            .try_global::<Flying>()
            .map_or(ChatKind::Telegram, Flying::kind);
        let guide_button = button("Setup guide", true, "remote-guide", ui).on_click(
            cx.listener(move |_, _: &ClickEvent, window, cx| guide::show(app, window, cx)),
        );
        let guide_row = row_box(
            words("Setup guide".into(), words_of(app).guide.into(), ui),
            div().child(guide_button),
        );
        let Some(f) = cx.try_global::<Flying>() else {
            let app_only = row_box(words(app.label().into(), APP_ONLY.into(), ui), div());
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
        let switch = app_row(f, ui, cx);
        div()
            .flex()
            .flex_col()
            .child(switch)
            .child(
                self.bot_row(&state, busy, app, ui, cx)
                    .border_t_1()
                    .border_color(hsla(ui.divider)),
            )
            .children(trouble.map(|t| problem(t, ui)))
            .child(guide_row.border_t_1().border_color(hsla(ui.divider)))
    }
}
