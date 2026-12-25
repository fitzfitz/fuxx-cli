//! Settings → Remote's chat app (M11bi): a Telegram | Discord switch above the bot row; while paired, choosing the
//! other one asks first ("Unpair from … to use …?"); and each app's own words on the page.

use super::Flying;
use super::app_choice::{self, AppChoice};
use super::page::{RemotePage, button};
use crate::accounts::{quiet, row_box};
use crate::preferences::{option, switch};
use fuxx_remote::ChatKind;
use fuxx_ui::theme::UiColors;
use gpui::{ClickEvent, Context, Div, div, prelude::*, px};

const APPS: [ChatKind; 2] = [ChatKind::Telegram, ChatKind::Discord];

/// The page's lines for one app.
pub(super) struct Words {
    pub(super) no_token: &'static str,
    pub(super) unpaired: &'static str,
    pub(super) reach: &'static str,
    pub(super) guide: &'static str,
}

pub(super) fn words_of(app: ChatKind) -> Words {
    match app {
        ChatKind::Telegram => Words {
            no_token: "Not set. Make a bot with @BotFather and copy its token.",
            unpaired: "Its token is in your Keychain. Pair it with your group next.",
            reach: "Type /flying-fuxx in an agent tab to reach it from Telegram.",
            guide: "Making the bot and the group, step by step.",
        },
        ChatKind::Discord => Words {
            no_token: "Not set. Make a bot in the Discord Developer Portal and copy its token.",
            unpaired: "Its token is in your Keychain. Pair it with your server next.",
            reach: "Type /flying-fuxx in an agent tab to reach it from Discord.",
            guide: "Making the bot and your server, step by step.",
        },
    }
}

/// The switch, and under it the question while one is open.
pub(super) fn app_row(f: &Flying, ui: UiColors, cx: &Context<RemotePage>) -> Div {
    let now = f.kind();
    let choices = switch(ui).children(APPS.iter().copied().enumerate().map(|(i, app)| {
        option(("remote-app", i), app == now, ui)
            .child(app.label())
            .on_click(cx.listener(
                move |_: &mut RemotePage,
                      _: &ClickEvent,
                      _: &mut gpui::Window,
                      cx: &mut Context<RemotePage>| {
                    app_choice::choose_app(app, cx);
                },
            ))
    }));
    let row = row_box(
        div()
            .flex_1()
            .min_w(px(200.0))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(14.0)).child("Chat app"))
            .child(quiet("Where your agent tabs reach you. One at a time.", ui)),
        choices,
    );
    let question =
        f.asking.and_then(
            |wanted| match app_choice::app_choice(&f.state, now, wanted, f.busy) {
                AppChoice::Ask(question) => Some(question),
                AppChoice::Same | AppChoice::Switch | AppChoice::Wait => None,
            },
        );
    let Some(question) = question else {
        return row;
    };
    let answer = |yes: bool| {
        move |_: &mut RemotePage,
              _: &ClickEvent,
              _: &mut gpui::Window,
              cx: &mut Context<RemotePage>| {
            app_choice::answer_app_question(yes, cx);
        }
    };
    let buttons = div()
        .flex()
        .gap(px(6.0))
        .child(button("Unpair", true, "remote-app-unpair", ui).on_click(cx.listener(answer(true))))
        .child(
            button("Cancel", true, "remote-app-cancel", ui).on_click(cx.listener(answer(false))),
        );
    div()
        .flex()
        .flex_col()
        .child(row)
        .child(row_box(quiet(question, ui).flex_1(), buttons))
}
