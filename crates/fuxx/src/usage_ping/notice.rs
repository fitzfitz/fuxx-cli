//! The usage ping's two sheets: the one-time notice (on the main window, never over the welcome), and "Show
//! what's sent" (the next ping's exact body).

use crate::usage_ping::UsagePingSettings;
use crate::welcome::Welcome;
use gpui::Entity;
use std::path::PathBuf;

use gpui::{App, PromptLevel};

use super::{host, schedule};
use crate::preferences::Section;

pub const NOTICE_TITLE: &str = "fuxx sends an anonymous daily ping";
pub const NOTICE_TEXT: &str = "So we know how many people use fuxx. It sends a random ID made on this Mac, the fuxx \
version, the macOS version, and the days fuxx was open. Nothing about your files, commands, agents or you. Turn it \
off in Settings › General › Usage ping.";
const NOTICE_BUTTONS: [&str; 2] = ["OK", "Settings…"];
const SETTINGS_BUTTON: usize = 1;

const SHOW_TITLE: &str = "The next usage ping";
const NOTHING_WAITING: &str = "Nothing waiting to send.";
const SWITCHED_OFF: &str = "The usage ping is off.";

/// The notice, once: shown on the main window unless its welcome is up (then the next send tick tries again).
/// It counts as seen once you answer it (OK or Settings…), remembered in the state file; a sheet never answered
/// (fuxx quit first) shows again. Settings… opens Preferences on General.
pub fn show_notice(dir: PathBuf, cx: &mut App) {
    crate::with_help_window(cx, move |workspace, _, window, cx| {
        if workspace.overlay.is::<Entity<Welcome>>() {
            return;
        }
        let answer = window.prompt(
            PromptLevel::Info,
            NOTICE_TITLE,
            Some(NOTICE_TEXT),
            &NOTICE_BUTTONS,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(answer) = answer.await else {
                return;
            };
            cx.background_executor()
                .spawn(async move { host::mark_notice_shown(&dir) })
                .detach();
            if answer == SETTINGS_BUTTON {
                this.update_in(cx, |workspace, window, cx| {
                    workspace.open_preferences_at(Section::General, window, cx)
                })
                .ok();
            }
        })
        .detach();
    });
}

/// "Show what's sent": the next ping's exact body, read off the UI thread, in a sheet.
pub fn show_what_is_sent(cx: &mut App) {
    let on = cx.try_global::<UsagePingSettings>().is_some_and(|a| a.on);
    let dir = host::state_dir();
    let read = cx.background_executor().spawn(async move {
        if !on {
            return SWITCHED_OFF.to_string();
        }
        let (app, macos) = schedule::versions();
        dir.and_then(|dir| host::preview(&dir, schedule::today(), &app, &macos))
            .unwrap_or_else(|| NOTHING_WAITING.to_string())
    });
    cx.spawn(async move |cx| {
        let detail = read.await;
        cx.update(|cx| {
            crate::with_help_window(cx, move |_, _, window, cx| {
                let _answer =
                    window.prompt(PromptLevel::Info, SHOW_TITLE, Some(&detail), &["OK"], cx);
            })
        });
    })
    .detach();
}
