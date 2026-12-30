//! M11ak: the agent box's scenes. As the agent tab's (`agent.rs`), no process runs: the tab is
//! made with `AgentTab::for_shots`, fed decoded events through `shot_feed`, and what it would
//! write to its agent is read back with `shot_written`.

use fuxx_ui::theme::ActiveTheme;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    AnyWindowHandle, AppContext, Bounds, Context, Entity, Focusable, IntoElement, Modifiers,
    Pixels, VisualTestAppContext, div, prelude::*, px, size,
};

use super::{
    Kind, Scene, Themes, adjust, frame_fresh, install_shot, render_with, shoot_with, shot_theme,
    shot_themes,
};
use crate::agent_box::{
    AtRow, BoxMenu, CHECKING, Change, ModeRow, ModelRow, PLACEHOLDER, SlashRow, UsageRow,
};
use crate::agent_catalog::{Catalogs, Lookup};
use crate::agent_settings::AgentSettings;
use crate::agent_tab::{AgentTab, AgentTabEvent, Attachment};
use crate::code_ask::{CodeLines, CodeRef};
use crate::folder_picker::{KnownFolders, PickerRow};
use fuxx_agent::agent_conversation::Item;
use fuxx_agent::providers::agy::AGY;
use fuxx_agent::providers::claude::CLAUDE;
use fuxx_agent::providers::{
    Catalog, ChangeKind, EffortChoice, Event, LimitState, ModelChoice, Provider, RateLimit, Reset,
    Start, UsageGroup, UsageLimit,
};
use fuxx_term::status::Status;
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use fuxx_ui::platform::reduce_motion::Motion;

/// This file, as `file!()` gives it: `registry::AREAS` pairs it with `SCENES`.
pub(super) const FILE: &str = file!();

/// The files a box change goes through: the tab, the box's rules, the conversation, the
/// providers that say how a change applies and write it.
const BOX: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx/src/agent_box/folder_menu.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
    "crates/fuxx-agent/src/providers/fixtures/agy-text.jsonl",
];

/// The files the box is drawn from: the change files, the composer inside it, the catalog its
/// chips read, and the menu panel's look.
const LAYOUT: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
];

/// The files the attach menu and its chips are made of: the box's, the composer (a paste), the
/// menu panel's look, and the providers that say how an image is sent.
const ATTACH: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
    "crates/fuxx/src/agent_tab/paste.rs",
];

/// The files ⌘V in the box goes through: the attach files, the path pills Finder's files become
/// and the PNG encoder a TIFF or BMP goes through.
const PASTE: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx/src/agent_tab/paste.rs",
    "crates/fuxx/src/agent_tab/pills.rs",
];

/// The files the folder picker is made of: the box's, the picker's lists, its search box, and
/// the version and folder lists the providers read.
pub(super) const FOLDER: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/folder_picker.rs",
    "crates/fuxx-ui/src/components/name_input/mod.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
];

/// The files the model menu is made of: the box's, the catalog it lists, and the providers that
/// say each model's efforts and how a change applies.
const MODEL: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
];

/// The files the mode menu is made of: the model menu's (the same menu code and catalog).
const MODE: &[&str] = MODEL;

/// The files View Usage is made of: the model menu's, and the usage the providers read.
const USAGE: &[&str] = MODEL;

/// The files the branch chip is made of: the box's, and the branch look-up and switcher it
/// opens.
const BRANCH: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx/src/workspace_git.rs",
    "crates/fuxx-git/src/run.rs",
    "crates/fuxx/src/branch_switcher/",
    "crates/fuxx/src/workspace_agent.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
];

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "agent-box-empty",
        run: agent_box_empty,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-working",
        run: agent_box_working,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-bottom-row",
        run: agent_box_bottom_row,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-suggestion",
        run: agent_box_suggestion,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-suggestion-tab-takes",
        run: agent_box_suggestion_tab_takes,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-suggestion-stale",
        run: agent_box_suggestion_stale,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-suggestion-flags",
        run: agent_box_suggestion_flags,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-history",
        run: agent_box_history,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-history-folder",
        run: agent_box_history_folder,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SUGGEST,
    },
    Scene {
        name: "agent-box-attachment",
        run: agent_box_attachment,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-attach-menu",
        run: agent_box_attach_menu,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-file-chip",
        run: agent_box_file_chip,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-code-chip",
        run: agent_box_code_chip,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-image-chip",
        run: agent_box_image_chip,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-image-view",
        run: agent_box_image_view,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-image-agy",
        run: agent_box_image_agy,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-image-too-big",
        run: agent_box_image_too_big,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: ATTACH,
    },
    Scene {
        name: "agent-box-paste",
        run: agent_box_paste,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: PASTE,
    },
    Scene {
        name: "agent-box-long-text",
        run: agent_box_long_text,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-folder-picker",
        run: agent_box_folder_picker,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
    Scene {
        name: "agent-box-folder-search",
        run: agent_box_folder_search,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
    Scene {
        name: "agent-box-folder-locked",
        run: agent_box_folder_locked,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
    Scene {
        name: "agent-box-folder-before-first",
        run: agent_box_folder_before_first,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: FOLDER,
    },
    Scene {
        name: "agent-box-change-waits",
        run: agent_box_change_waits,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-mode-waits",
        run: agent_box_mode_waits,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-code-pill",
        run: agent_box_code_pill,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: BOX,
    },
    Scene {
        name: "agent-box-send-notch",
        run: agent_box_send_notch,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-terminal-text",
        run: agent_box_terminal_text,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-shell-keys",
        run: agent_box_shell_keys,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-change-restart",
        run: agent_box_change_restart,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-restart-keeps-queued-text",
        run: agent_box_restart_keeps_queued_text,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BOX,
    },
    Scene {
        name: "agent-box-model-menu",
        run: agent_box_model_menu,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-effort-list",
        run: agent_box_effort_list,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-agy",
        run: agent_box_model_agy,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-loading",
        run: agent_box_model_loading,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-failed",
        run: agent_box_model_failed,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-fallback",
        run: agent_box_model_fallback,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-choose-sends-nothing",
        run: agent_box_model_choose_sends_nothing,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-model-effort-composes",
        run: agent_box_model_effort_composes,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-usage-claude",
        run: agent_box_usage_claude,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-usage-agy",
        run: agent_box_usage_agy,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-usage-checking",
        run: agent_box_usage_checking,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-usage-text-line",
        run: agent_box_usage_text_line,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-usage-limit-close",
        run: agent_box_usage_limit_close,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-usage-cached",
        run: agent_box_usage_cached,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: USAGE,
    },
    Scene {
        name: "agent-box-slash",
        run: agent_box_slash,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-slash-failed-return-sends",
        run: agent_box_slash_failed_return_sends,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-slash-filtered",
        run: agent_box_slash_filtered,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-slash-tab-completes",
        run: agent_box_slash_tab_completes,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-slash-usage-opens-menu",
        run: agent_box_slash_usage_opens_menu,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-at-sections",
        run: agent_box_at_sections,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SLASH,
    },
    Scene {
        name: "agent-box-card",
        run: agent_box_card,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: LAYOUT,
    },
    Scene {
        name: "agent-box-model-waiting-no-efforts",
        run: agent_box_model_waiting_no_efforts,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: MODEL,
    },
    Scene {
        name: "agent-box-mode-menu",
        run: agent_box_mode_menu,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODE,
    },
    Scene {
        name: "agent-box-mode-agy-after-message",
        run: agent_box_mode_agy_after_message,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODE,
    },
    Scene {
        name: "agent-box-mode-reported",
        run: agent_box_mode_reported,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: MODE,
    },
    Scene {
        name: "agent-box-mode-follows-claude",
        run: agent_box_mode_follows_claude,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: MODE,
    },
    Scene {
        name: "agent-box-branch",
        run: agent_box_branch,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: BRANCH,
    },
    Scene {
        name: "agent-box-branch-opens-switcher",
        run: agent_box_branch_opens_switcher,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: BRANCH,
    },
];

type Slot = Rc<RefCell<Option<Entity<AgentTab>>>>;
/// The settings the tab told (`AgentTabEvent::Settings`): model, effort, mode.
type Told = Rc<RefCell<Vec<(Option<String>, Option<String>, Option<String>)>>>;

/// A folder under your home (`~/code/my-app`); nothing is read from it.
fn cwd() -> PathBuf {
    fuxx_base::paths::home()
        .unwrap_or_else(|| PathBuf::from("/home/me"))
        .join("code/my-app")
}

pub(super) fn start(mode: Option<&str>, model: Option<&str>) -> Start {
    Start {
        tools: None,
        env: Vec::new(),
        cwd: cwd(),
        resume: None,
        new_id: None,
        mode: mode.map(String::from),
        model: model.map(String::from),
        effort: None,
        extra_args: Vec::new(),
        branch: None,
    }
}

pub(super) fn feed(
    cx: &mut VisualTestAppContext,
    tab: &Entity<AgentTab>,
    f: impl FnOnce(&mut AgentTab, &mut Context<AgentTab>),
) {
    cx.update(|cx| tab.update(cx, f));
    cx.run_until_parked();
}

/// Checks only: a `provider` tab with no process, `start` given, its history in (its process
/// "started": `shot_last_argv` is what it would run); the settings it tells are kept.
pub(super) fn run_scene(
    name: &str,
    provider: &'static dyn Provider,
    start: Start,
    act: impl FnOnce(&str, &mut VisualTestAppContext, &Entity<AgentTab>, &Told) + 'static,
) {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let keep = slot.clone();
    let told: Told = Rc::default();
    let heard = told.clone();
    let n = name.to_string();
    render_with(
        &theme,
        size(px(720.), px(640.)),
        move |window, cx| {
            install_shot(theme, cx);
            let tab = cx.new(|cx| AgentTab::for_shots(provider, start, window, cx));
            cx.subscribe(&tab, move |_, e: &AgentTabEvent, _| {
                if let AgentTabEvent::Settings {
                    model,
                    effort,
                    mode,
                } = e
                {
                    heard
                        .borrow_mut()
                        .push((model.clone(), effort.clone(), mode.clone()));
                }
            })
            .detach();
            *keep.borrow_mut() = Some(tab.clone());
            tab.into()
        },
        move |cx, _| {
            let tab = slot.borrow().clone().expect("the agent tab");
            feed(cx, &tab, |t, cx| t.shot_history(Vec::new(), cx));
            act(&n, cx, &tab, &told);
            slot.borrow_mut().take();
        },
    );
}

pub(super) fn written(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<serde_json::Value> {
    cx.read(|cx| tab.read(cx).shot_written())
        .iter()
        .map(|l| serde_json::from_str(l).expect("a JSON line"))
        .collect()
}

pub(super) fn argv(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| tab.read(cx).shot_last_argv())
}

/// The word after `flag` in the last command line.
pub(super) fn flag(argv: &[String], flag: &str) -> Option<String> {
    argv.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}

pub(super) fn notices(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| {
        tab.read(cx)
            .shot_items()
            .iter()
            .filter_map(|i| match i {
                Item::Notice(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    })
}

pub(super) fn said(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| {
        tab.read(cx)
            .shot_items()
            .iter()
            .filter_map(|i| match i {
                Item::You { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    })
}

pub(super) fn turn_done() -> Event {
    Event::TurnDone {
        ok: true,
        message: None,
    }
}

pub(super) fn agy_text() -> Vec<Event> {
    let mut t = AGY.translator();
    include_str!("../../../fuxx-agent/src/providers/fixtures/agy-text.jsonl")
        .lines()
        .flat_map(|l| t.decode(l))
        .collect()
}

/// The conversation agy's text recording started.
pub(super) fn agy_conversation() -> String {
    agy_text()
        .iter()
        .find_map(|e| match e {
            Event::Started { conversation, .. } => Some(conversation.clone()),
            _ => None,
        })
        .expect("agy-text starts a conversation")
}

/// Your words: "can you make the button on the bottom right to be like this? its outside but we
/// play radius on the inner box on the bottom right". The designer's details: send a 34 circle
/// 3 in from the outer box's inside right and bottom, its centre level with the controls'; the
/// mode pill ends 14 before it (the cut 6 round the circle: "add gap between chatbox with button"); the notch stays at the bottom-right as the box grows.
/// Chore 44: text between backticks in the box is a pill. With the caret past it, the pill's
/// fill shows where its opening backtick is (hidden, as an atom's bracket); with the caret
/// inside, the backtick is drawn there; at the end again, hidden.
pub(super) fn agent_box_code_pill() {
    layout_scene("agent-box-code-pill", |n, cx, window, tab| {
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.insert("run `npm test` now", cx))
        });
        let fill_rgb = cx.read(|cx| {
            let theme = *cx.theme();
            fuxx_ui::theme::mix(theme.ui().composer_inner, theme.foreground, 0.12)
        });
        let (cell, _) = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_cell());
        let tick_shows = |cx: &mut VisualTestAppContext| {
            let shot = frame_fresh(cx, window);
            let pills = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_code_pills());
            assert_eq!(pills.len(), 1, "{n}: one code pill: {pills:?}");
            // The opening backtick's cell, inside the pill (a backtick is a small mark near the
            // cell's top, so the whole cell is searched for ink).
            let tick = Bounds::new(
                pills[0].origin + gpui::point(px(1.), px(1.)),
                size(cell - px(2.), pills[0].size.height - px(2.)),
            );
            let bg = [fill_rgb.r, fill_rgb.g, fill_rgb.b];
            let ink = super::ink_in(&shot, size(px(DIMS.0), px(DIMS.1)), tick, bg);
            !super::near_by(ink, fill_rgb, 12)
        };
        assert!(
            !tick_shows(cx),
            "{n}: caret past it: the backtick is hidden"
        );
        cx.simulate_keystrokes(window, "left left left left left left left");
        assert!(tick_shows(cx), "{n}: caret inside: the backtick shows");
        cx.simulate_keystrokes(window, "cmd-right");
        assert!(!tick_shows(cx), "{n}: caret past it again: hidden");
        // The review of chores 43–45: selected, the pill doesn't cover the selection's shade:
        // nowhere over the pill is its own fill left (the shade, or the text's ink, instead).
        cx.simulate_keystrokes(window, "cmd-a");
        let shot = frame_fresh(cx, window);
        let pill = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_code_pills())[0];
        let dims = size(px(DIMS.0), px(DIMS.1));
        let mut x = f32::from(pill.left()) + 2.0;
        while x < f32::from(pill.right()) - 2.0 {
            let mut y = f32::from(pill.top()) + 1.0;
            while y < f32::from(pill.bottom()) - 1.0 {
                let p = super::pixel_at(&shot, dims, x, y);
                assert!(
                    !super::near_by(p, fill_rgb, 4),
                    "{n}: the pill's fill shows through the selection at ({x:.0}, {y:.0})"
                );
                y += 1.0;
            }
            x += 1.0;
        }
        cx.simulate_keystrokes(window, "cmd-right");
        // An empty pair is no pill.
        cx.simulate_keystrokes(window, "cmd-a backspace");
        cx.simulate_input(window, "empty `` here");
        let _ = frame_fresh(cx, window);
        let pills = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_code_pills());
        assert!(pills.is_empty(), "{n}: `` is no pill: {pills:?}");
        // What is sent keeps the backticks (the pills are only drawn).
        cx.simulate_keystrokes(window, "cmd-a backspace");
        cx.simulate_input(window, "run `npm test` now");
        let text = cx.read(|cx| tab.read(cx).shot_composer().read(cx).text().to_string());
        assert_eq!(text, "run `npm test` now", "{n}");
    });
}

pub(super) fn agent_box_send_notch() {
    layout_scene("agent-box-send-notch", |n, cx, window, tab| {
        let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(0.5);
        let check = |cx: &mut VisualTestAppContext, when: &str| {
            let (outer, send) = (part(cx, tab, n, "outer"), part(cx, tab, n, "send"));
            let (attach, mode) = (part(cx, tab, n, "attach"), part(cx, tab, n, "mode"));
            assert_eq!(send.size, size(px(34.), px(34.)), "{n} {when}: 34 across");
            // The box's gap in (`OUTER_INSET`), as the inner box is laid out (chore 33: it was
            // 1 pt further in, off its notch and the controls' line by 1 pt).
            let inset = px(fuxx_ui::components::folder_tab::OUTER_INSET);
            assert!(
                near(outer.right() - send.right(), inset),
                "{n} {when}: right {outer:?} {send:?}"
            );
            assert!(
                near(outer.bottom() - send.bottom(), inset),
                "{n} {when}: bottom"
            );
            // (Within a pixel: layout lands on whole pixels.)
            assert!(
                (send.center().y - attach.center().y).abs() <= px(1.),
                "{n} {when}: level with the controls ({:?} {:?})",
                send.center().y,
                attach.center().y
            );
            assert!(
                // 8 before the cut, which is 8 round the circle (2026-11-22): 16.
                (send.left() - mode.right() - px(16.)).abs() <= px(1.),
                "{n} {when}: the mode pill 16 before it ({:?} {:?})",
                send.left(),
                mode.right()
            );
        };
        check(cx, "empty");
        let line = "Please read src/rsvp.ts and the failing test, then explain why past dates \
                    are accepted. ";
        cx.simulate_input(window, &line.repeat(3));
        let _ = frame_fresh(cx, window);
        let (rows, _, _) = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_rows());
        assert!(rows > 1, "{n}: the box grew ({rows} rows)");
        check(cx, "grown");
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// Your words: "Because right now, you see the differences? also the cursor is very different"
/// (the agent box beside the shell box). The designer's details: the typing in the terminal's
/// font, size and cell height; the caret the terminal's cursor (the setting's shape, one cell,
/// hollow without focus); a `❯` 14 in from the box's left, the typing two cells after it, the
/// first line 12 down; the placeholder from the caret's own cell (no gap: your words, 2026-11-22).
pub(super) fn agent_box_terminal_text() {
    use fuxx_ui::components::cursor_look::PaintShape;
    use fuxx_ui::components::cursor_prefs::CursorShapeSetting;
    use fuxx_ui::typeface::Typeface;
    layout_scene("agent-box-terminal-text", |n, cx, window, tab| {
        // Positions first, without motion (the glide would catch the caret mid-way).
        cx.update(|cx| {
            adjust(cx, |c: &mut CursorPrefs| {
                c.shape = CursorShapeSetting::Block
            });
            adjust(cx, |m: &mut Motion| m.animations = false);
        });
        let composer = cx.read(|cx| tab.read(cx).shot_composer());
        cx.update(|cx| composer.update(cx, |c, _| c.shot_be_key()));
        let text = composer_bounds(cx, tab);
        cx.simulate_click(window, text.center(), Modifiers::none());
        cx.run_until_parked();
        let _ = frame_fresh(cx, window);
        let font_size = cx.read(|cx| Typeface::get(cx).size);
        let (cell_w, line_h) = cx.read(|cx| composer.read(cx).shot_cell());
        assert_eq!(
            f32::from(line_h),
            (font_size * 1.3).round(),
            "{n}: the terminal's cell height"
        );
        let text = composer_bounds(cx, tab);
        assert_eq!(text.size.height, line_h, "{n}: one row, a cell tall");
        let caret = |cx: &VisualTestAppContext| cx.read(|cx| composer.read(cx).shot_caret());
        let (shape, at) = caret(cx).unwrap_or_else(|| panic!("{n}: no caret"));
        assert_eq!(shape, PaintShape::Block, "{n}: the setting's shape");
        assert_eq!(
            (at.size.width, at.size.height),
            (cell_w, line_h),
            "{n}: one cell"
        );
        assert_eq!(at.left(), text.left(), "{n}: at the start");
        let (words, spot) = cx
            .read(|cx| composer.read(cx).shot_placeholder())
            .unwrap_or_else(|| panic!("{n}: no placeholder"));
        assert!(
            PLACEHOLDER.starts_with(words.trim_end_matches('\u{2026}')),
            "{n}: {words}"
        );
        assert_eq!(spot.left(), text.left(), "{n}: from the caret's cell");
        // A beam sits just before the placeholder, never over its first letter (the lead
        // designer, 2026-11-23: "Send your answers…" read like "$end"), as a macOS field's caret
        // does: the words start the beam's width and 1 pt to its right, focused or not (they
        // don't move); without focus the hollow cell moves with them.
        cx.update(|cx| adjust(cx, |c: &mut CursorPrefs| c.shape = CursorShapeSetting::Bar));
        let _ = frame_fresh(cx, window);
        let (shape, beam) = caret(cx).unwrap_or_else(|| panic!("{n}: no caret"));
        assert_eq!(shape, PaintShape::Bar, "{n}: a beam");
        assert_eq!(beam.left(), text.left(), "{n}: the beam at the start");
        let (_, spot) = cx
            .read(|cx| composer.read(cx).shot_placeholder())
            .unwrap_or_else(|| panic!("{n}: no placeholder"));
        assert_eq!(
            spot.left(),
            beam.right() + px(1.),
            "{n}: the placeholder clear of the beam"
        );
        cx.update(|cx| composer.update(cx, |c, _| c.shot_not_key()));
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        let _ = frame_fresh(cx, window);
        let (shape, cell) = caret(cx).unwrap_or_else(|| panic!("{n}: no caret"));
        assert_eq!(shape, PaintShape::Hollow, "{n}: hollow, not key");
        let (_, still) = cx
            .read(|cx| composer.read(cx).shot_placeholder())
            .unwrap_or_else(|| panic!("{n}: no placeholder"));
        assert_eq!(still.left(), spot.left(), "{n}: the words don't move");
        assert_eq!(
            cell.left(),
            spot.left(),
            "{n}: the hollow cell on the first letter"
        );
        cx.update(|cx| {
            composer.update(cx, |c, _| c.shot_be_key());
            adjust(cx, |c: &mut CursorPrefs| {
                c.shape = CursorShapeSetting::Block
            })
        });
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        let _ = frame_fresh(cx, window);
        // No mark before the typing (your words, 2026-11-22: "I don't think we need the icon,
        // remove it … so that the chat box loosen"): the typing 14 in.
        let the_box = part(cx, tab, n, "box");
        assert!(
            cx.read(|cx| tab.read(cx).shot_part("mark")).is_none(),
            "{n}: no mark"
        );
        // (Layout lands on whole pixels; the cells are fractional.)
        let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(0.5);
        let inset = text.left() - the_box.left();
        assert!(near(inset, px(14.)), "{n}: the typing 14 in ({inset:?})");
        assert_eq!(
            text.top() - the_box.top(),
            px(12.),
            "{n}: the first line 12 down"
        );
        cx.simulate_input(window, "hi");
        let _ = frame_fresh(cx, window);
        let (_, at) = caret(cx).unwrap_or_else(|| panic!("{n}: no caret"));
        assert_eq!(
            at.left(),
            text.left() + cell_w * 2.,
            "{n}: after two letters"
        );
        // The cursor setting changed: the box redraws with it (your words: "it doesn't respect
        // the cursor setting").
        cx.update(|cx| {
            adjust(cx, |c: &mut CursorPrefs| {
                c.shape = CursorShapeSetting::Underline
            })
        });
        let _ = frame_fresh(cx, window);
        assert_eq!(
            caret(cx).map(|c| c.0),
            Some(PaintShape::Underline),
            "{n}: the new setting's shape"
        );
        // With motion on, a typed letter glides the caret over, frame by frame, as in a pane
        // (your words: "it doesnt glow and smooth like terminal tab").
        super::harness::with_motion(cx);
        cx.update(|cx| {
            adjust(cx, |m: &mut Motion| m.animations = true);
            adjust(cx, |c: &mut CursorPrefs| c.glide = true)
        });
        let _ = frame_fresh(cx, window);
        cx.simulate_input(window, "!");
        let _ = frame_fresh(cx, window);
        assert_eq!(
            cx.read(|cx| composer.read(cx).shot_frames()),
            fuxx_ui::components::cursor_look::Frames::EveryFrame,
            "{n}: gliding"
        );
        cx.update(|cx| composer.update(cx, |c, _| c.shot_not_key()));
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        let _ = frame_fresh(cx, window);
        assert_eq!(
            caret(cx).map(|c| c.0),
            Some(PaintShape::Hollow),
            "{n}: hollow, not key"
        );
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// Your words: "make sure the font the textbox nature like cursor move with keyboard, delete
/// text/sentences,etc same as terminal textbox": real keystrokes edit the box as they edit the
/// shell's line (⌥⌫, ⌃W, ⌃A, ⌃F, ⌃K, ⌃B, ⌃H, ⌃D, ⌃E, ⌃U).
pub(super) fn agent_box_shell_keys() {
    layout_scene("agent-box-shell-keys", |n, cx, window, tab| {
        cx.simulate_input(window, "git commit -m fix it");
        let _ = frame_fresh(cx, window);
        press(cx, window, "alt-backspace");
        assert_eq!(
            box_text(cx, tab),
            "git commit -m fix ",
            "{n}: \u{2325}\u{232b}"
        );
        press(cx, window, "ctrl-w");
        assert_eq!(box_text(cx, tab), "git commit -m ", "{n}: \u{2303}W");
        press(cx, window, "ctrl-a ctrl-f ctrl-f ctrl-f ctrl-f ctrl-k");
        assert_eq!(
            box_text(cx, tab),
            "git ",
            "{n}: \u{2303}A, \u{2303}F, \u{2303}K"
        );
        press(cx, window, "ctrl-b ctrl-h");
        assert_eq!(box_text(cx, tab), "gi ", "{n}: \u{2303}B, \u{2303}H");
        press(cx, window, "ctrl-d");
        assert_eq!(box_text(cx, tab), "gi", "{n}: \u{2303}D");
        press(cx, window, "ctrl-a ctrl-e");
        cx.simulate_input(window, "t");
        assert_eq!(box_text(cx, tab), "git", "{n}: \u{2303}E to the end");
        press(cx, window, "ctrl-u");
        assert_eq!(box_text(cx, tab), "", "{n}: \u{2303}U");
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// Your words: "Make sure I can choose mode mid run and the next prompt will pick up my chosen
/// mode. same goes model": a mode chosen while Claude works shows at once on the chip and in the
/// menu, and (chore 27) is asked for at once, mid-turn, so the turn's next tool call and the
/// next message both run in it; nothing more is asked when the turn ends.
pub(super) fn agent_box_mode_waits() {
    run_scene(
        "agent-box-mode-waits",
        &CLAUDE,
        start(None, Some("opus")),
        |n, cx, tab, _told| {
            feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            let before = written(cx, tab).len();
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_box(cx)).mode.as_deref(),
                Some("Plan"),
                "{n}: the chip shows the mode chosen, at once"
            );
            let asked: Vec<_> = written(cx, tab).split_off(before);
            assert_eq!(asked.len(), 1, "{n}: asked mid-turn: {asked:?}");
            assert_eq!(asked[0]["request"]["subtype"], "set_permission_mode", "{n}");
            assert_eq!(asked[0]["request"]["mode"], "plan", "{n}");
            let before = written(cx, tab).len();
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            feed(cx, tab, |t, cx| t.send("Now plan the rest".into(), cx));
            let lines = written(cx, tab);
            let after: Vec<_> = lines[before..].iter().collect();
            assert!(
                after
                    .iter()
                    .all(|l| l["request"]["subtype"] != "set_permission_mode"),
                "{n}: nothing more asked after the turn: {after:?}"
            );
            assert!(
                after.iter().any(|l| l["type"] == "user"),
                "{n}: the next message: {after:?}"
            );
        },
    );
}

/// Review Focus #1: a change chosen while Claude works waits — nothing is written mid-turn; a note
/// typed meanwhile goes at once and takes it with it: the set request at the turn's end (M11ba;
/// choosing never sends a message); the chip's start flags change only when Claude confirms; a
/// refusal is a notice and changes nothing. An effort alone is asked as an effort, a model with an
/// effort as both.
pub(super) fn agent_box_change_waits() {
    run_scene(
        "agent-box-change-waits",
        &CLAUDE,
        start(None, Some("opus")),
        |n, cx, tab, told| {
            feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            let before = written(cx, tab).len();
            let sonnet = Change::Model {
                id: "sonnet".into(),
                effort: None,
            };
            let chosen = sonnet.clone();
            feed(cx, tab, |t, cx| t.choose(chosen, cx));
            assert_eq!(
                written(cx, tab).len(),
                before,
                "{n}: nothing written mid-turn"
            );
            assert_eq!(
                cx.read(|cx| tab.read(cx).waiting_change().cloned()),
                Some(sonnet),
                "{n}: it waits"
            );
            let argv_before = argv(cx, tab);
            // A live change holds nothing back (R5): a note goes at once, and the turn it
            // starts is waited for too.
            feed(cx, tab, |t, cx| t.send("Also check todo.txt".into(), cx));
            let lines = written(cx, tab);
            assert_eq!(lines.len(), before + 1, "{n}: the note is written at once");
            assert_eq!(lines[before]["type"], "user", "{n}");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_pending()),
                0,
                "{n}: not held"
            );
            let before = lines.len();
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            assert_eq!(
                written(cx, tab).len(),
                before,
                "{n}: the note's turn is still to run"
            );
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            // M11ba review: the note typed meanwhile takes the change with it — asked at the
            // turn's end, with no message more.
            let lines = written(cx, tab);
            let subtype =
                |l: &serde_json::Value| l["request"]["subtype"].as_str().map(String::from);
            let asked: Vec<_> = lines[before..].iter().filter_map(subtype).collect();
            assert_eq!(asked, ["set_model"], "{n}: asked at the turn's end");
            // Your message (then its turn's end): the set request first, then the message.
            let asks = |cx: &mut VisualTestAppContext, text: &str| {
                let before = written(cx, tab).len();
                feed(cx, tab, |t, cx| t.send(text.into(), cx));
                feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
                let lines = written(cx, tab);
                let (last, asked) = lines[before..].split_last().expect("lines");
                assert_eq!(last["type"], "user", "{text}: the message last");
                let subtype =
                    |l: &serde_json::Value| l["request"]["subtype"].as_str().map(String::from);
                asked
                    .iter()
                    .map(|l| subtype(l).unwrap_or_default())
                    .collect::<Vec<_>>()
            };
            let line = lines
                .iter()
                .rev()
                .find(|l| l["type"] == "control_request")
                .expect("asked");
            assert_eq!(line["request"]["model"], "sonnet", "{n}");
            assert_eq!(argv(cx, tab), argv_before, "{n}: live, not a restart");
            assert_eq!(cx.read(|cx| tab.read(cx).waiting_change().cloned()), None);
            assert!(told.borrow().is_empty(), "{n}: not until Claude confirms");
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Applied {
                        kind: ChangeKind::Model,
                        value: "claude-sonnet-5-5".into(),
                        ok: true,
                    }],
                    cx,
                )
            });
            assert_eq!(
                told.borrow().last().cloned(),
                Some((Some("sonnet".into()), None, None)),
                "{n}: confirmed, the tab starts with it from now on"
            );
            assert!(
                notices(cx, tab).is_empty(),
                "{n}: a live switch leaves no row"
            );

            // A refusal: one notice, nothing changes.
            let haiku = Change::Model {
                id: "haiku".into(),
                effort: None,
            };
            feed(cx, tab, |t, cx| t.choose(haiku, cx));
            asks(cx, "Try haiku");
            let told_before = told.borrow().len();
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Applied {
                        kind: ChangeKind::Model,
                        value: "Unknown model".into(),
                        ok: false,
                    }],
                    cx,
                )
            });
            assert_eq!(notices(cx, tab), ["Couldn't switch: Unknown model"], "{n}");
            assert_eq!(told.borrow().len(), told_before, "{n}: nothing saved");

            // Between turns: an effort alone is asked as an effort; a new model with an effort as
            // both — each with your next message.
            let model = |id: &str, effort: &str| Change::Model {
                id: id.into(),
                effort: Some(effort.into()),
            };
            feed(cx, tab, |t, cx| t.choose(model("sonnet", "low"), cx));
            let asked = asks(cx, "Lower effort");
            assert_eq!(asked, ["apply_flag_settings", "get_settings"], "{n}");
            feed(cx, tab, |t, cx| t.choose(model("opus", "max"), cx));
            let asked = asks(cx, "Bigger");
            let want = ["set_model", "apply_flag_settings", "get_settings"];
            assert_eq!(asked, want, "{n}");
        },
    );
}

/// agy after a message, between turns (M11ba): a mode picked is held — no restart until your next
/// message, which restarts it on the same conversation with the new `--mode` (one quiet row) and
/// then goes; chosen mid-turn, a model waits past the turn's end for the next message too.
pub(super) fn agent_box_change_restart() {
    run_scene(
        "agent-box-change-restart",
        &AGY,
        start(Some("accept-edits"), None),
        |n, cx, tab, told| {
            let id = agy_conversation();
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            feed(cx, tab, |t, cx| t.shot_feed(agy_text(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Done, "{n}");
            let a = argv(cx, tab);
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            assert_eq!(argv(cx, tab), a, "{n}: held, no restart");
            assert!(notices(cx, tab).is_empty(), "{n}");
            assert_eq!(
                cx.read(|cx| tab.read(cx).mode_chosen().map(str::to_string)),
                Some("plan".into()),
                "{n}: the chip shows the pick"
            );
            feed(cx, tab, |t, cx| t.send("Now fix notes.txt".into(), cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--conversation"), Some(id.clone()), "{n}: {a:?}");
            assert_eq!(flag(&a, "--mode").as_deref(), Some("plan"), "{n}: {a:?}");
            assert_eq!(notices(cx, tab), ["Switched to Plan"], "{n}");
            assert_eq!(
                told.borrow().last().cloned(),
                Some((None, None, Some("plan".into()))),
                "{n}: saved"
            );
            let lines = written(cx, tab);
            let users = lines.iter().filter(|l| l["event"] == "user").count();
            assert_eq!(users, 2, "{n}: your two messages, nothing more");
            assert_eq!(
                lines.last().expect("a line")["message"]["content"],
                "Now fix notes.txt"
            );

            // Mid-turn: the model waits for the turn's end, and then for your next message.
            let a = argv(cx, tab);
            feed(cx, tab, |t, cx| {
                t.choose(
                    Change::Model {
                        id: "gemini-3.8-flash-low".into(),
                        effort: None,
                    },
                    cx,
                )
            });
            assert_eq!(argv(cx, tab), a, "{n}: no restart mid-turn");
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            assert_eq!(argv(cx, tab), a, "{n}: none at the turn's end either");
            feed(cx, tab, |t, cx| t.send("And todo.txt".into(), cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--conversation"), Some(id), "{n}: {a:?}");
            assert_eq!(
                flag(&a, "--model").as_deref(),
                Some("gemini-3.8-flash-low"),
                "{n}: {a:?}"
            );
            assert_eq!(flag(&a, "--mode").as_deref(), Some("plan"), "{n}: kept");
            assert!(
                !a.iter().any(|w| w == "--effort"),
                "{n}: never --effort beside agy's id"
            );
            assert_eq!(
                notices(cx, tab).last().map(String::as_str),
                Some("Switched to gemini-3.8-flash-low"),
                "{n}"
            );
        },
    );
}

/// A restart waiting for the turn, then the mode it runs chosen again: the change is dropped,
/// and what you sent meanwhile still goes when the turn ends (never left waiting).
fn cancelled_change_still_sends() {
    run_scene(
        "agent-box-restart-keeps-queued-text-cancelled",
        &AGY,
        start(Some("accept-edits"), None),
        |n, cx, tab, _| {
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            let mut events = agy_text();
            let done = events
                .iter()
                .position(|e| matches!(e, Event::TurnDone { .. }))
                .expect("a turn end");
            let rest = events.split_off(done);
            feed(cx, tab, |t, cx| t.shot_feed(events, cx));
            let a = argv(cx, tab);
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            feed(cx, tab, |t, cx| t.send("hi".into(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).shot_pending()), 1, "{n}: held");
            feed(cx, tab, |t, cx| {
                t.choose(Change::Mode("accept-edits".into()), cx)
            });
            assert_eq!(cx.read(|cx| tab.read(cx).waiting_change().cloned()), None);
            feed(cx, tab, |t, cx| t.shot_feed(rest, cx));
            assert_eq!(argv(cx, tab), a, "{n}: no restart");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_pending()),
                0,
                "{n}: not stuck"
            );
            let lines = written(cx, tab);
            let last = lines.last().expect("a line");
            assert_eq!(last["message"]["content"], "hi", "{n}: {last}");
        },
    );
}

/// Review Focus #3: a message sent while a restart waits for the turn is held (not written to
/// the process about to end) and sent to the restarted one; if that restart can't start, what
/// was sent stays in the conversation (the tab's bad-resume path) — nothing typed is lost.
pub(super) fn agent_box_restart_keeps_queued_text() {
    run_scene(
        "agent-box-restart-keeps-queued-text",
        &AGY,
        start(Some("accept-edits"), None),
        |n, cx, tab, _| {
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            let mut events = agy_text();
            // The turn's end comes later: it is still working.
            let done = events
                .iter()
                .position(|e| matches!(e, Event::TurnDone { .. }))
                .expect("a turn end");
            let rest = events.split_off(done);
            feed(cx, tab, |t, cx| t.shot_feed(events, cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            let sent = |cx: &VisualTestAppContext| {
                written(cx, tab)
                    .iter()
                    .filter(|l| l["event"] == "user")
                    .count()
            };
            assert_eq!(sent(cx), 1, "{n}");
            feed(cx, tab, |t, cx| t.send("And then this".into(), cx));
            assert_eq!(sent(cx), 1, "{n}: held while the restart waits");
            assert_eq!(cx.read(|cx| tab.read(cx).shot_pending()), 1, "{n}");
            feed(cx, tab, |t, cx| t.shot_feed(rest, cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--mode").as_deref(), Some("plan"), "{n}: {a:?}");
            assert_eq!(cx.read(|cx| tab.read(cx).shot_pending()), 0, "{n}");
            let lines = written(cx, tab);
            let last = lines.last().expect("a line");
            assert_eq!(last["event"], "user", "{n}: {last}");
            assert_eq!(
                last["message"]["content"], "And then this",
                "{n}: sent to the restarted agent"
            );
            assert_eq!(said(cx, tab), ["Say hello in one word", "And then this"]);

            // That restart couldn't start: the tab's bad-resume path; the message stays.
            feed(cx, tab, |t, cx| {
                t.shot_process(
                    fuxx_agent::agent_process::ProcessEvent::Exited {
                        code: Some(1),
                        stderr_tail: "network down".into(),
                    },
                    cx,
                )
            });
            assert!(
                said(cx, tab).iter().any(|s| s == "And then this"),
                "{n}: nothing typed is lost"
            );
        },
    );
    cancelled_change_still_sends();
}

// ---- The box's layout (Task 5) ----

/// The window the layout scenes draw in.
const DIMS: (f32, f32) = (720.0, 640.0);

/// A made-up catalog: one model, `Claude Example 5`, with three efforts; the agent says it runs
/// in its `default` mode.
pub(super) fn example_catalog() -> Catalog {
    Catalog {
        models: vec![ModelChoice {
            id: "example-5".into(),
            label: "Claude Example 5".into(),
            resolves_to: Some("claude-example-5".into()),
            efforts: ["low", "medium", "high"]
                .map(|l| EffortChoice {
                    level: l.into(),
                    model_id: None,
                })
                .to_vec(),
        }],
        mode: Some("default".into()),
        ..Catalog::default()
    }
}

/// Claude, `example-5` at `high` chosen, in `~/code/my-app`.
pub(super) fn example_start() -> Start {
    Start {
        effort: Some("high".into()),
        ..start(None, Some("example-5"))
    }
}

/// Shoot layout scene `name` in both themes: the tab (keys bound, the keyboard in its box) with
/// its history in and the made-up catalog read; `act` sets it up and checks it before the shot.
fn layout_scene(
    name: &str,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>) + Clone + 'static,
) {
    box_scene(
        name,
        &CLAUDE,
        example_start(),
        Lookup::Ready(example_catalog()),
        act,
    );
}

/// `layout_scene` for any agent, its `start` and what its catalog lookup says.
pub(super) fn box_scene(
    name: &str,
    provider: &'static dyn Provider,
    start: Start,
    lookup: Lookup<Catalog>,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>) + Clone + 'static,
) {
    box_scene_on(name, provider, start, lookup, false, act)
}

/// A tab on a red ground (`box_scene_on`).
struct Ground(Entity<AgentTab>);

impl gpui::Render for Ground {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().bg(gpui::red()).child(self.0.clone())
    }
}

/// `box_scene`; with `backdrop` the tab sits on a red ground, so what lies outside its rounded
/// corners shows (the window's own clear colour is the page's).
fn box_scene_on(
    name: &str,
    provider: &'static dyn Provider,
    start: Start,
    lookup: Lookup<Catalog>,
    backdrop: bool,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>) + Clone + 'static,
) {
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::default();
        let keep = slot.clone();
        let n = format!("{name}-{slug}");
        let act = act.clone();
        let (start, lookup) = (start.clone(), lookup.clone());
        let path = shoot_with(
            name,
            slug,
            &theme,
            size(px(DIMS.0), px(DIMS.1)),
            move |window, cx| {
                install_shot(theme, cx);
                cx.bind_keys(crate::key_bindings());
                let tab = cx.new(|cx| AgentTab::for_shots(provider, start, window, cx));
                let focus = tab.read(cx).focus_handle(cx);
                focus.focus(window, cx);
                *keep.borrow_mut() = Some(tab.clone());
                if backdrop {
                    cx.new(|_| Ground(tab)).into()
                } else {
                    tab.into()
                }
            },
            move |cx, window| {
                let tab = slot.borrow().clone().expect("the agent tab");
                feed(cx, &tab, |t, cx| t.shot_history(Vec::new(), cx));
                feed(cx, &tab, |t, cx| t.shot_catalog(lookup, cx));
                let _ = frame_fresh(cx, window);
                act(&n, cx, window, &tab);
                let _ = frame_fresh(cx, window);
                slot.borrow_mut().take();
            },
        );
        println!("ui-shots: {}", path.display());
    }
}

/// Where `part` of the box was drawn (it must have been).
pub(super) fn part(
    cx: &VisualTestAppContext,
    tab: &Entity<AgentTab>,
    n: &str,
    part: &str,
) -> Bounds<Pixels> {
    cx.read(|cx| tab.read(cx).shot_part(part))
        .unwrap_or_else(|| panic!("{n}: the {part} was never drawn"))
}

/// `inner` lies inside `outer`.
pub(super) fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.left() >= outer.left()
        && inner.right() <= outer.right()
        && inner.top() >= outer.top()
        && inner.bottom() <= outer.bottom()
}

/// The composer's text area, as last drawn.
fn composer_bounds(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Bounds<Pixels> {
    cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_rows().2)
        .expect("the composer was drawn")
}

/// §1's box, empty: the folder above it; inside it the placeholder and, along the bottom, `+`,
/// the model chip (`Claude Example 5  High ▾`), then on the right the mode chip and send. A
/// menu opens upward from its chip, one at a time, and Esc closes it (stopping nothing).
pub(super) fn agent_box_empty() {
    layout_scene("agent-box-empty", |n, cx, window, tab| {
        let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
        assert_eq!(texts.folder, "my-app", "{n}");
        assert_eq!(texts.model, "Claude Example 5  High", "{n}");
        assert_eq!(
            texts.mode.as_deref(),
            Some("Ask before edits"),
            "{n}: the mode Claude reports"
        );
        assert_eq!(texts.send, "\u{27a4}", "{n}");
        assert_eq!(texts.usage, None, "{n}: nothing spent yet");
        let placeholder = cx.read(|cx| {
            tab.read(cx)
                .shot_composer()
                .read(cx)
                .placeholder()
                .to_string()
        });
        assert_eq!(placeholder, PLACEHOLDER, "{n}");

        let (folder, the_box) = (part(cx, tab, n, "folder"), part(cx, tab, n, "box"));
        let (attach, model) = (part(cx, tab, n, "attach"), part(cx, tab, n, "model"));
        let (mode, send) = (part(cx, tab, n, "mode"), part(cx, tab, n, "send"));
        let text = composer_bounds(cx, tab);
        assert!(
            folder.bottom() <= the_box.top(),
            "{n}: the folder sits above the box"
        );
        assert!(!inside(folder, the_box), "{n}");
        for (name, b) in [
            ("+", attach),
            ("model", model),
            ("mode", mode),
            ("send", send),
        ] {
            assert!(
                inside(b, the_box),
                "{n}: {name} {b:?} is inside the box {the_box:?}"
            );
            assert!(b.top() >= text.bottom(), "{n}: {name} is under the text");
            assert!(
                (b.center().y - send.center().y).abs() < px(2.0),
                "{n}: {name} is on the bottom row"
            );
        }
        assert!(inside(text, the_box), "{n}: the text is in the box");
        assert!(attach.right() <= model.left(), "{n}: + then the model");
        assert!(model.right() < mode.left(), "{n}: the mode on the right");
        assert!(mode.right() <= send.left(), "{n}: then send, last");
        assert!(
            the_box.right() - send.right() < px(16.0),
            "{n}: send at the box's right edge"
        );
        assert!(
            attach.left() - the_box.left() < px(16.0),
            "{n}: + at its left edge"
        );

        // A menu opens upward from its chip; one at a time; Esc closes it.
        feed(cx, tab, |t, cx| {
            t.open_menu(BoxMenu::Model { efforts_of: None }, cx)
        });
        let _ = frame_fresh(cx, window);
        let menu = part(cx, tab, n, "menu");
        assert!(
            menu.bottom() <= model.top(),
            "{n}: above the model chip {menu:?}"
        );
        assert!(
            (menu.left() - model.left()).abs() < px(1.0),
            "{n}: from the chip's left {menu:?} {model:?}"
        );
        feed(cx, tab, |t, cx| t.open_menu(BoxMenu::Folder, cx));
        let _ = frame_fresh(cx, window);
        assert_eq!(
            cx.read(|cx| tab.read(cx).shot_menu()),
            Some(BoxMenu::Folder),
            "{n}: one at a time"
        );
        let menu = part(cx, tab, n, "menu");
        assert!(
            menu.bottom() <= folder.top(),
            "{n}: above the folder {menu:?}"
        );
        cx.simulate_keystrokes(window, "escape");
        cx.run_until_parked();
        cx.read(|cx| {
            let t = tab.read(cx);
            assert_eq!(t.shot_menu(), None, "{n}: Esc closed it");
            assert_eq!(t.status(), Status::Idle, "{n}");
            assert_eq!(t.shot_stop_label(), None, "{n}: and stopped nothing");
        });
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");

        // The box looks the same with or without the keyboard (the designer's call: no border,
        // no focus ring; the caret shows it); a click on the box's own room (not a chip) gives
        // it the keyboard back.
        let edge_px = |cx: &mut VisualTestAppContext| {
            let shot = frame_fresh(cx, window);
            // Mid-way down the box's left edge (its probe sits just inside it).
            super::pixel_at(
                &shot,
                size(px(DIMS.0), px(DIMS.1)),
                f32::from(the_box.left()) - 0.5,
                f32::from(the_box.center().y),
            )
        };
        let focused_px = edge_px(cx);
        cx.update_window(window, |_, window, _| window.blur())
            .expect("the window");
        cx.run_until_parked();
        assert_eq!(edge_px(cx), focused_px, "{n}: no focus ring");
        let room = gpui::point(the_box.center().x, send.center().y);
        cx.simulate_click(window, room, Modifiers::none());
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| {
            assert!(
                tab.read(cx).focus_handle(cx).is_focused(window),
                "{n}: a click in the box's room focuses its text"
            );
        })
        .expect("the window");
        assert!(written(cx, tab).is_empty(), "{n}: the click sent nothing");
    });
}

/// M11al §8: the box sits `AREA_X` (28) in from the page's sides, where the terminal's text
/// column starts; the conversation's column starts at that same x; and the page is rounded at
/// its bottom corners as the card is (a pixel just outside the curve is not the page's fill).
pub(super) fn agent_box_card() {
    box_scene_on(
        "agent-box-card",
        &CLAUDE,
        example_start(),
        Lookup::Ready(example_catalog()),
        true,
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| t.shot_feed(agy_text(), cx));
            let shot = frame_fresh(cx, window);
            let the_box = part(cx, tab, n, "box");
            let column = part(cx, tab, n, "column");
            // The box (no edge of its own since the designer's details) sits in the outer box
            // (its 1 px edge and `OUTER_INSET`), which is 28 in.
            let inset = fuxx_ui::components::folder_tab::EDGE
                + fuxx_ui::components::folder_tab::OUTER_INSET;
            let (side, edge) = (px(28.0 + inset), px(0.0));
            assert!(
                (the_box.left() - edge - side).abs() < px(0.5),
                "{n}: the box is 28 + {inset} in from the left: {the_box:?}"
            );
            assert!(
                (px(DIMS.0) - the_box.right() - edge - side).abs() < px(0.5),
                "{n}: and from the right: {the_box:?}"
            );
            assert!(
                (column.left() - (the_box.left() - edge - px(inset))).abs() < px(0.5),
                "{n}: the conversation's column starts at the outer box's x: {column:?} {the_box:?}"
            );
            // The page's bottom corners: inside the curve is the page, just outside it is not.
            let page = cx.read(|cx| crate::agent_tab::Colors::of(cx.theme()).page);
            let page = [page.r, page.g, page.b];
            let dims = size(px(DIMS.0), px(DIMS.1));
            let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 4);
            let r = fuxx_ui::theme::tokens::size::CARD_RADIUS;
            let (w, h) = (DIMS.0, DIMS.1);
            for (x, y) in [(0.5, h - 0.5), (w - 0.5, h - 0.5)] {
                let p = super::pixel_at(&shot, dims, x, y);
                assert!(
                    near(p, [255, 0, 0]) && !near(p, page),
                    "{n}: ({x}, {y}) is outside the rounded corner (the ground), not the page: {p:?}"
                );
            }
            for (x, y) in [
                (r + 2.0, h - 0.5),
                (w - r - 2.0, h - 0.5),
                (0.5, h - r - 2.0),
                (w / 2.0, h - 0.5),
            ] {
                let p = super::pixel_at(&shot, dims, x, y);
                assert!(near(p, page), "{n}: ({x}, {y}) is the page: {p:?}");
            }
        },
    );
}

/// Working: Stop in send's place; what the conversation cost and how full its context is
/// (`$0.21 · context 18%`) behind the clock between the model pill and the gauge (the
/// 2026-11-24 chores: it left the top line), shown after a rest on it.
pub(super) fn agent_box_working() {
    layout_scene("agent-box-working", |n, cx, window, tab| {
        let send = part(cx, tab, n, "send");
        feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
        feed(cx, tab, |t, cx| {
            t.shot_feed(
                vec![Event::Usage {
                    context_pct: Some(18),
                    cost_usd: Some(0.2116),
                }],
                cx,
            )
        });
        let _ = frame_fresh(cx, window);
        let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
        assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
        assert_eq!(
            texts.send, "\u{25a0} Stop  esc",
            "{n}: Stop in send's place"
        );
        assert_eq!(
            texts.usage.as_deref(),
            Some("$0.21 \u{b7} context 18%"),
            "{n}"
        );
        let stop = part(cx, tab, n, "send");
        assert!(
            (stop.right() - send.right()).abs() < px(1.0),
            "{n}: where send was {stop:?} {send:?}"
        );
        assert!(inside(stop, part(cx, tab, n, "box")), "{n}");
        let clock = part(cx, tab, n, "clock-button");
        assert!(
            clock.left() >= part(cx, tab, n, "model").right(),
            "{n}: the clock after the model pill"
        );
        assert!(
            clock.right() <= part(cx, tab, n, "usage-button").left(),
            "{n}: the clock before the gauge"
        );
        rest_on(cx, window, clock);
        assert_eq!(menu(cx, tab), Some(BoxMenu::Clock), "{n}: a rest opens it");
        let context = part(cx, tab, n, "context");
        assert!(context.bottom() <= clock.top(), "{n}: its panel over it");
        // Past 80 % the clock wears the warning dot.
        feed(cx, tab, |t, cx| {
            t.shot_feed(
                vec![Event::Usage {
                    context_pct: Some(85),
                    cost_usd: Some(0.2116),
                }],
                cx,
            )
        });
        let _ = frame_fresh(cx, window);
        let dot = part(cx, tab, n, "context-warning");
        assert!(inside(dot, clock), "{n}: the dot on the clock {dot:?}");
    });
}

/// Chore 33: the box's bottom row, measured (empty, typed, running). `+`, the model pill, the
/// clock, the gauge (its warning badge on), the mode pill and the round button sit on one centre
/// line; the icons' ink on it too, and the left group's ink evenly spaced. The button follows the
/// state: empty a quiet ↑, typed the accent with its arrow, running a solid Stop (the theme's
/// text colour) with its square in the box's colour. The badge wears a 2 pt ring of the box's
/// colour round its dot.
pub(super) fn agent_box_bottom_row() {
    layout_scene("agent-box-bottom-row", |n, cx, window, tab| {
        feed(cx, tab, |t, cx| {
            t.shot_feed(
                vec![
                    Event::Usage {
                        context_pct: Some(18),
                        cost_usd: Some(0.2116),
                    },
                    Event::RateLimit(RateLimit {
                        limit: "Current session".into(),
                        state: LimitState::Close,
                        resets_at: None,
                        used_pct: None,
                    }),
                ],
                cx,
            )
        });
        let c = cx.read(|cx| crate::agent_tab::Colors::of(cx.theme()));
        let dims = size(px(DIMS.0), px(DIMS.1));
        let rgb = |c: alacritty_terminal::vte::ansi::Rgb| [c.r, c.g, c.b];
        let ink = |shot: &super::Shot, b: Bounds<Pixels>| {
            let area = (
                f32::from(b.left()),
                f32::from(b.top()),
                f32::from(b.size.width),
                f32::from(b.size.height),
            );
            super::ink_box(shot, dims, area, rgb(c.box_fill), rgb(c.dim))
                .unwrap_or_else(|| panic!("{n}: no ink in {b:?}"))
        };
        let check = |cx: &mut VisualTestAppContext, when: &str| -> super::Shot {
            let shot = frame_fresh(cx, window);
            let send = part(cx, tab, n, "send");
            let centre = f32::from(send.center().y);
            let names = ["attach", "model", "clock-button", "usage-button", "mode"];
            for name in names {
                let b = part(cx, tab, n, name);
                let got = f32::from(b.center().y);
                assert!(
                    (got - centre).abs() <= 0.5,
                    "{n} {when}: {name}'s centre {got} off the button's {centre}"
                );
            }
            // The icons' ink on the line (the gauge's arc sits high in its own drawing, so the
            // round ones: `+` and the clock).
            for name in ["attach", "clock-button"] {
                let (_, _, y0, y1) = ink(&shot, part(cx, tab, n, name));
                let got = (y0 + y1) / 2.;
                assert!(
                    (got - centre).abs() <= 1.0,
                    "{n} {when}: {name}'s ink centred at {got}, the line at {centre}"
                );
            }
            // The left group's ink evenly spaced: + → model → clock → gauge.
            let inks: Vec<_> = ["attach", "model", "clock-button", "usage-button"]
                .map(|name| ink(&shot, part(cx, tab, n, name)))
                .to_vec();
            let gaps: Vec<f32> = inks.windows(2).map(|w| w[1].0 - w[0].1).collect();
            let (lo, hi) = gaps
                .iter()
                .fold((f32::MAX, f32::MIN), |(lo, hi), &g| (lo.min(g), hi.max(g)));
            assert!(hi - lo <= 1.0, "{n} {when}: uneven gaps {gaps:?}");
            shot
        };

        let shot = check(cx, "empty");
        let send = part(cx, tab, n, "send");
        let at = |b: Bounds<Pixels>, dx: f32| (f32::from(b.left()) + dx, f32::from(b.center().y));
        let (x, y) = at(send, 4.);
        assert!(
            super::gap(super::pixel_at(&shot, dims, x, y), c.send_empty) < 12,
            "{n}: empty, the quiet circle"
        );
        // The badge: its dot in the warning colour, a ring of the box's colour round it.
        let dot = part(cx, tab, n, "limit-warning");
        let gauge = part(cx, tab, n, "usage-button");
        assert!(inside(dot, gauge), "{n}: the badge on the gauge {dot:?}");
        // (The mark is inside the ring: the dot itself.)
        assert_eq!(dot.size, size(px(6.), px(6.)), "{n}: a 6 pt dot");
        let (x, y) = (f32::from(dot.center().x), f32::from(dot.center().y));
        let p = super::pixel_at(&shot, dims, x, y);
        assert!(super::gap(p, c.ask_edge) < 12, "{n}: the dot {p:?}");
        // Its ring all round, 1 pt out from the dot: the box's colour, the gauge's arc cut away
        // under it (without the ring the arc shows there).
        for k in 0..24 {
            let a = k as f32 * std::f32::consts::TAU / 24.;
            let (rx, ry) = (x + 4. * a.cos(), y + 4. * a.sin());
            let p = super::pixel_at(&shot, dims, rx, ry);
            assert!(
                super::gap(p, c.box_fill) < 16,
                "{n}: the ring at {k}/24 {p:?}"
            );
        }

        cx.simulate_input(window, "add a retry to retry.rs");
        let shot = check(cx, "typed");
        let (x, y) = at(part(cx, tab, n, "send"), 4.);
        assert!(
            super::gap(super::pixel_at(&shot, dims, x, y), c.send_fill) < 12,
            "{n}: typed, the accent"
        );
        feed(cx, tab, |t, cx| {
            t.send("Add a retry to retry.rs".into(), cx)
        });
        let shot = check(cx, "running");
        let stop = part(cx, tab, n, "send");
        let (x, y) = at(stop, 4.);
        let p = super::pixel_at(&shot, dims, x, y);
        assert!(
            super::gap(p, c.stop_fill) < 12,
            "{n}: Stop's solid fill {p:?}"
        );
        let (x, y) = (f32::from(stop.center().x), f32::from(stop.center().y));
        let p = super::pixel_at(&shot, dims, x, y);
        assert!(
            super::gap(p, c.stop_square) < 12,
            "{n}: Stop's square {p:?}"
        );
    });
}

/// Rest the pointer on `spot`, coming from elsewhere (a hover starts on arriving), for
/// `hover_delay::OPEN_AFTER`: a hover panel opens then, not before.
fn rest_on(cx: &mut VisualTestAppContext, window: AnyWindowHandle, spot: Bounds<Pixels>) {
    let away = gpui::point(spot.center().x, px(40.));
    cx.simulate_mouse_move(window, away, None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(window, spot.center(), None, Modifiers::none());
    cx.advance_clock(fuxx_ui::components::hover_delay::OPEN_AFTER);
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// A command block attached: its chip inside the box, above the text; its × takes it off
/// (nothing is sent).
pub(super) fn agent_box_attachment() {
    layout_scene("agent-box-attachment", |n, cx, window, tab| {
        let npm = "$ npm test\n(exit 1)\n> app@1.0.0 test\nFAIL src/rsvp.test.ts";
        let done = "$ echo done\n(exit 0)\ndone";
        feed(cx, tab, |t, cx| t.attach(Attachment::Text(done.into()), cx));
        feed(cx, tab, |t, cx| t.attach(Attachment::Text(npm.into()), cx));
        let _ = frame_fresh(cx, window);
        let chips = part(cx, tab, n, "attachments");
        let the_box = part(cx, tab, n, "box");
        assert!(inside(chips, the_box), "{n}: the chips are in the box");
        assert!(
            chips.bottom() <= composer_bounds(cx, tab).top(),
            "{n}: above the text"
        );
        let x = cx
            .read(|cx| tab.read(cx).shot_remove_bounds(0))
            .expect("the first chip's \u{d7}");
        assert!(inside(x, chips), "{n}");
        cx.simulate_click(window, x.center(), Modifiers::none());
        cx.run_until_parked();
        cx.read(|cx| {
            let t = tab.read(cx);
            assert_eq!(
                t.shot_attachments(),
                [Attachment::Text(npm.to_string())],
                "{n}: \u{d7} took it off"
            );
            assert!(t.shot_items().is_empty(), "{n}: nothing sent");
        });
        assert!(written(cx, tab).is_empty(), "{n}");
    });
}

/// A folder of made-up files for the attach scenes, removed when dropped.
struct Files(PathBuf);

impl Files {
    fn new(scene: &str) -> Self {
        let dir = fuxx_base::test_temp::dir(&format!("fuxx-shots-{scene}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the scene's folder");
        Files(dir)
    }

    /// File `name` with `bytes`; its path.
    fn make(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).expect("a made-up file");
        path
    }

    /// File `name` of `len` zero bytes (sparse: it costs nothing to make); its path.
    fn make_sized(&self, name: &str, len: usize) -> PathBuf {
        let path = self.0.join(name);
        let file = std::fs::File::create(&path).expect("a made-up file");
        file.set_len(len as u64).expect("its size");
        path
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A made-up image file's bytes (a PNG's signature, then nothing: no scene decodes it).
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nmade-up";

/// Run until `done` holds: image files are read off the UI thread, so a chip (or a notice)
/// comes a little later. At most five seconds.
fn settle_until(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    what: &str,
    done: impl Fn(&VisualTestAppContext) -> bool,
) {
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            let _ = frame_fresh(cx, window);
            return;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(5),
            "{n}: {what}"
        );
        super::prof::sleep(std::time::Duration::from_millis(10));
    }
}

/// The waiting attachments, as the chips say them (`glyph label`).
fn chips(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| {
        tab.read(cx)
            .shot_attachments()
            .iter()
            .map(|a| format!("{} {}", a.glyph(), a.label()))
            .collect()
    })
}

/// The last user message written to the agent.
fn last_user(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> serde_json::Value {
    written(cx, tab)
        .into_iter()
        .rfind(|l| l["type"] == "user" || l["event"] == "user")
        .expect("a message was written")
}

/// §8: `+` opens a menu over it with `File\u{2026}` and `Image\u{2026}`, one menu at a time (a
/// press on another chip closes it). Choosing a row closes it and opens the file panel (a shot
/// has none: it is cancelled), so nothing is attached or sent. Left open for the shot.
pub(super) fn agent_box_attach_menu() {
    layout_scene("agent-box-attach-menu", |n, cx, window, tab| {
        let plus = part(cx, tab, n, "attach");
        cx.simulate_click(window, plus.center(), Modifiers::none());
        cx.run_until_parked();
        let _ = frame_fresh(cx, window);
        assert_eq!(menu(cx, tab), Some(BoxMenu::Attach), "{n}");
        assert_eq!(labels(cx, tab), ["File\u{2026}", "Image\u{2026}"], "{n}");
        let menu_box = part(cx, tab, n, "menu");
        assert!(plus.top() >= menu_box.bottom(), "{n}: upward from +");
        let at = |l: &str| {
            cx.read(|cx| tab.read(cx).shot_menu_row(l))
                .unwrap_or_else(|| panic!("{n}: no row {l}"))
        };
        let (file, image) = (at("File\u{2026}"), at("Image\u{2026}"));
        assert!(file.bottom() <= image.top(), "{n}: top to bottom");
        assert!(inside(file, menu_box) && inside(image, menu_box), "{n}");
        // + again closes it; a press on another chip closes it and opens nothing, and + does the
        // same to another menu.
        cx.simulate_click(window, plus.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(menu(cx, tab), None, "{n}: + closes it");
        cx.simulate_click(window, plus.center(), Modifiers::none());
        click_model_chip(n, cx, window, tab);
        assert_eq!(menu(cx, tab), None, "{n}: the model chip's press closes it");
        click_model_chip(n, cx, window, tab);
        assert!(matches!(menu(cx, tab), Some(BoxMenu::Model { .. })), "{n}");
        cx.simulate_click(window, plus.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(menu(cx, tab), None, "{n}: +'s press closes the model menu");
        cx.simulate_click(window, plus.center(), Modifiers::none());
        cx.run_until_parked();
        let _ = frame_fresh(cx, window);
        assert_eq!(menu(cx, tab), Some(BoxMenu::Attach), "{n}");
        // Each row closes it; the panel is cancelled here: no chip, nothing sent.
        for row in ["File\u{2026}", "Image\u{2026}"] {
            click_row(n, cx, window, tab, row);
            assert_eq!(menu(cx, tab), None, "{n}: {row} closes it");
            cx.simulate_click(window, plus.center(), Modifiers::none());
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            assert_eq!(menu(cx, tab), Some(BoxMenu::Attach), "{n}");
        }
        assert!(
            chips(cx, tab).is_empty(),
            "{n}: a cancelled panel attaches nothing"
        );
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
        assert!(cx.read(|cx| tab.read(cx).shot_items().is_empty()), "{n}");
    });
}

/// §8: files (from `File\u{2026}`; batch 3 made Finder drops pills) are chips, `\u{1f4ce} name`, in the box above the
/// text; a dropped image file is an image chip instead. A message sends each file as its path
/// after the text, and the conversation lists their names; the \u{d7} takes one off.
pub(super) fn agent_box_file_chip() {
    layout_scene("agent-box-file-chip", |n, cx, window, tab| {
        let files = Files::new("file-chip");
        let notes = files.make("notes.txt", b"made-up");
        let todo = files.make("todo.md", b"made-up");
        let log = files.make("build.log", b"made-up");
        feed(cx, tab, |t, cx| t.attach_files(vec![notes.clone()], cx));
        feed(cx, tab, |t, cx| {
            t.attach_files(vec![todo.clone(), log.clone()], cx)
        });
        let _ = frame_fresh(cx, window);
        assert_eq!(
            chips(cx, tab),
            [
                "\u{1f4ce} notes.txt",
                "\u{1f4ce} todo.md",
                "\u{1f4ce} build.log"
            ],
            "{n}"
        );
        let chip_row = part(cx, tab, n, "attachments");
        assert!(inside(chip_row, part(cx, tab, n, "box")), "{n}: in the box");
        assert!(
            chip_row.bottom() <= composer_bounds(cx, tab).top(),
            "{n}: above the text"
        );
        assert!(written(cx, tab).is_empty(), "{n}: attaching sends nothing");
        // The \u{d7} of the last takes it off.
        let x = cx
            .read(|cx| tab.read(cx).shot_remove_bounds(2))
            .expect("the last chip's \u{d7}");
        cx.simulate_click(window, x.center(), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(chips(cx, tab).len(), 2, "{n}: \u{d7} took one off");
        feed(cx, tab, |t, cx| t.attach_files(vec![log.clone()], cx));
        let _ = frame_fresh(cx, window);
        // Sent: the paths go after the text, as text (not an image block).
        feed(cx, tab, |t, cx| t.send("Read these".into(), cx));
        let sent = last_user(cx, tab);
        assert_eq!(
            sent["message"]["content"],
            format!(
                "Read these\n\n{}\n\n{}\n\n{}",
                notes.display(),
                todo.display(),
                log.display()
            ),
            "{n}"
        );
        assert!(chips(cx, tab).is_empty(), "{n}: the box has none left");
        let said = cx.read(|cx| {
            tab.read(cx).shot_items().iter().find_map(|i| match i {
                Item::You { attachments, .. } => Some(attachments.clone()),
                _ => None,
            })
        });
        assert_eq!(
            said.as_deref(),
            Some(
                &[
                    "notes.txt".to_string(),
                    "todo.md".into(),
                    "build.log".into()
                ][..]
            ),
            "{n}"
        );
        // One more waits for the shot.
        feed(cx, tab, |t, cx| t.attach_files(vec![notes.clone()], cx));
    });
}

/// M11ag: code asked about from a file tab is a chip, `</> workspace.rs:43\u{2013}45`, with the full
/// path on hover; the same code twice is one chip; the \u{d7} takes it off. Attaching writes nothing;
/// the send puts the path (from the agent's folder), lines and a fence after the text.
pub(super) fn agent_box_code_chip() {
    layout_scene("agent-box-code-chip", |n, cx, window, tab| {
        let cwd = cwd();
        let code = || CodeRef {
            path: cwd.join("src/workspace.rs"),
            real: None,
            lines: CodeLines::Lines {
                first: 43,
                last: 45,
            },
            fence: Some("rust".into()),
            body: "if let Some(tab) = pane.find(&path) {\n    return self.show(tab);\n}".into(),
        };
        feed(cx, tab, |t, cx| t.attach(Attachment::Code(code()), cx));
        feed(cx, tab, |t, cx| t.attach(Attachment::Code(code()), cx));
        let _ = frame_fresh(cx, window);
        assert_eq!(
            chips(cx, tab),
            ["</> workspace.rs:43\u{2013}45"],
            "{n}: one chip"
        );
        let tip = cx.read(|cx| tab.read(cx).shot_attachments()[0].tip());
        assert_eq!(
            tip.as_deref(),
            Some(cwd.join("src/workspace.rs").to_str().unwrap()),
            "{n}: hover says the full path"
        );
        let chip_row = part(cx, tab, n, "attachments");
        assert!(inside(chip_row, part(cx, tab, n, "box")), "{n}: in the box");
        assert!(written(cx, tab).is_empty(), "{n}: attaching sends nothing");
        // Hovering it is harmless (the tip is a window overlay).
        let x = cx
            .read(|cx| tab.read(cx).shot_remove_bounds(0))
            .expect("the chip's \u{d7}");
        cx.simulate_mouse_move(window, chip_row.center(), None, Modifiers::none());
        cx.run_until_parked();
        assert!(written(cx, tab).is_empty(), "{n}: hovering sends nothing");
        cx.simulate_click(window, x.center(), Modifiers::none());
        cx.run_until_parked();
        assert!(chips(cx, tab).is_empty(), "{n}: \u{d7} took it off");
        assert!(written(cx, tab).is_empty(), "{n}: removing sends nothing");
        feed(cx, tab, |t, cx| t.attach(Attachment::Code(code()), cx));
        let _ = frame_fresh(cx, window);
        assert!(written(cx, tab).is_empty(), "{n}: nothing before the send");
        feed(cx, tab, |t, cx| t.send("why?".into(), cx));
        assert_eq!(
            last_user(cx, tab)["message"]["content"],
            "why?\n\nsrc/workspace.rs:43-45\n```rust\nif let Some(tab) = pane.find(&path) {\n    return self.show(tab);\n}\n```",
            "{n}"
        );
        assert!(chips(cx, tab).is_empty(), "{n}: sent");
        // One more waits for the shot.
        feed(cx, tab, |t, cx| t.attach(Attachment::Code(code()), cx));
    });
}

/// §8: an image from `Image\u{2026}`, pasted, or dropped is a chip, `\u{1f5bc} name`. Claude takes
/// them in the message: image blocks (base64) before the text, no path in the text; the
/// conversation lists their names.
/// Pasted images are "Image #1", "Image #2" (your words, 2026-11-22), pills in the text where
/// they were pasted ("make it pill inside the chat along with the prompt"), sent with their
/// markers; a pill (in the box or your sent message) opens its image in the viewer over the tab
/// (a 1024 px logo, fitted whole, under the top bar). The picture: your message with two pills
/// above, the box with a third.
pub(super) fn agent_box_image_view() {
    layout_scene("agent-box-image-view", |n, cx, window, tab| {
        const LOGO: &[u8] = include_bytes!("../../../../assets/logo/3d-cyber/fuxx-logo-large.png");
        let paste = |cx: &mut VisualTestAppContext| {
            let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, LOGO.to_vec());
            feed(cx, tab, |t, cx| t.attach_pasted_image(image, cx));
        };
        let typed = |cx: &mut VisualTestAppContext, s: &'static str| {
            feed(cx, tab, |t, cx| {
                t.shot_composer().update(cx, |c, cx| c.insert(s, cx))
            });
        };
        typed(cx, "Compare ");
        paste(cx);
        settle_until(n, cx, window, "the first pill", |cx| {
            chips(cx, tab).len() == 1
        });
        typed(cx, " with ");
        paste(cx);
        settle_until(n, cx, window, "the second pill", |cx| {
            chips(cx, tab).len() == 2
        });
        assert_eq!(
            box_text(cx, tab),
            "Compare [Image #1] with [Image #2]",
            "{n}: numbered in the order pasted, where the caret was"
        );
        // Drawn as pills: no chip row in the box.
        assert!(
            cx.read(|cx| tab.read(cx).shot_part("attachments"))
                .is_none(),
            "{n}: no chips for pasted images"
        );
        let text = box_text(cx, tab);
        feed(cx, tab, |t, cx| t.send(text.clone(), cx));
        let sent = last_user(cx, tab);
        let blocks = sent["message"]["content"].as_array().expect("blocks");
        assert_eq!(
            blocks[0],
            serde_json::json!({"type":"text","text":"[Image #1]"}),
            "{n}: each picture after its marker"
        );
        assert_eq!(blocks[1]["type"], "image", "{n}");
        assert_eq!(
            blocks[2],
            serde_json::json!({"type":"text","text":"[Image #2]"}),
            "{n}"
        );
        assert_eq!(
            blocks[4],
            serde_json::json!({"type":"text","text":"Compare [Image #1] with [Image #2]"}),
            "{n}"
        );
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.set_text(String::new(), cx))
        });
        typed(cx, "and ");
        paste(cx);
        settle_until(n, cx, window, "the third pill", |cx| {
            box_text(cx, tab).contains("[Image #3]")
        });
        feed(cx, tab, |t, cx| t.view_image("nothing by that name", cx));
        assert!(
            cx.read(|cx| tab.read(cx).image_view.is_none()),
            "{n}: an unknown name opens nothing"
        );
        feed(cx, tab, |t, cx| t.close_image(cx));
        feed(cx, tab, |t, cx| t.view_image("Image #1", cx));
        super::settle_frames(cx, window);
        let shown = cx.read(|cx| {
            tab.read(cx)
                .image_view
                .as_ref()
                .map(|(name, _)| name.clone())
        });
        assert_eq!(shown.as_deref(), Some("Image #1"), "{n}: open");
        let view = part(cx, tab, n, "image-view");
        let box_ = part(cx, tab, n, "box");
        assert!(
            view.top() > px(0.0) && view.bottom() >= box_.top(),
            "{n}: over the tab, under its top bar ({view:?})"
        );
        // Closed, then opened again from the sent message's chip (the name is kept for the tab).
        feed(cx, tab, |t, cx| t.close_image(cx));
        assert!(
            cx.read(|cx| tab.read(cx).image_view.is_none()),
            "{n}: closed"
        );
        assert!(
            cx.read(|cx| tab.read(cx).images.contains_key("Image #2")),
            "{n}: kept for a sent message's chip"
        );
        super::settle_frames(cx, window);
    });
}

pub(super) fn agent_box_image_chip() {
    layout_scene("agent-box-image-chip", |n, cx, window, tab| {
        let files = Files::new("image-chip");
        let diagram = files.make("diagram.png", PNG);
        let photo = files.make("photo.JPG", b"made-up jpeg");
        feed(cx, tab, |t, cx| t.attach_images(vec![diagram.clone()], cx));
        feed(cx, tab, |t, cx| t.attach_images(vec![photo.clone()], cx));
        let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, b"pasted bytes".to_vec());
        feed(cx, tab, |t, cx| t.attach_pasted_image(image, cx));
        settle_until(n, cx, window, "three image chips", |cx| {
            chips(cx, tab).len() == 3
        });
        let mut got = chips(cx, tab);
        got.sort();
        assert_eq!(
            got,
            [
                "\u{1f5bc} Image #1",
                "\u{1f5bc} diagram.png",
                "\u{1f5bc} photo.JPG"
            ],
            "{n}"
        );
        // The pasted one is a pill in the text: drawn inside the box's typing, in the pill's
        // fill (its hidden bracket's cell shows the fill alone). The pointing hand over it can't
        // be seen by a scene.
        let pills = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_pills());
        assert_eq!(pills.len(), 1, "{n}: one pill, [Image #1]: {pills:?}");
        let typing = composer_bounds(cx, tab);
        let (cell, _) = cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_cell());
        let shot = frame_fresh(cx, window);
        let pill_rgb = cx.read(|cx| {
            let theme = *cx.theme();
            fuxx_ui::theme::mix(theme.ui().composer_inner, theme.foreground, 0.12)
        });
        for pill in &pills {
            assert!(
                pill.left() >= typing.left()
                    && pill.right() <= typing.right()
                    && pill.top() >= typing.top()
                    && pill.bottom() <= typing.bottom(),
                "{n}: the pill {pill:?} is in the typing {typing:?}"
            );
            let p = super::pixel_at(
                &shot,
                size(px(DIMS.0), px(DIMS.1)),
                f32::from(pill.left() + cell / 2.),
                f32::from(pill.center().y),
            );
            assert!(
                super::near(p, pill_rgb),
                "{n}: the pill's fill {pill_rgb:?} at {pill:?}: {p:?}"
            );
        }
        let chip_row = part(cx, tab, n, "attachments");
        assert!(inside(chip_row, part(cx, tab, n, "box")), "{n}: in the box");
        assert!(
            chip_row.bottom() <= composer_bounds(cx, tab).top(),
            "{n}: above the text"
        );
        assert!(written(cx, tab).is_empty(), "{n}: attaching sends nothing");
        // Claude is not told paths: each image is kept as it is, the pasted one has no file.
        cx.read(|cx| {
            for a in tab.read(cx).shot_attachments() {
                let Attachment::Image {
                    name,
                    picture,
                    path,
                    ..
                } = a
                else {
                    panic!("{n}: {a:?}");
                };
                match name.as_str() {
                    "diagram.png" => {
                        assert_eq!(picture.media_type, "image/png", "{n}");
                        assert_eq!(path.as_deref(), Some(diagram.as_path()), "{n}");
                    }
                    "photo.JPG" => assert_eq!(picture.media_type, "image/jpeg", "{n}"),
                    _ => assert_eq!(path, &None, "{n}: nothing written for Claude"),
                }
            }
        });
        feed(cx, tab, |t, cx| {
            t.send("What are these? [Image #1]".into(), cx)
        });
        let sent = last_user(cx, tab);
        let blocks = sent["message"]["content"].as_array().expect("blocks");
        assert_eq!(
            blocks.len(),
            5,
            "{n}: three images (the pasted one after its marker), then the text"
        );
        for b in [&blocks[0], &blocks[1], &blocks[3]] {
            assert_eq!(b["type"], "image", "{n}");
            assert_eq!(b["source"]["type"], "base64", "{n}");
        }
        assert_eq!(blocks[2]["text"], "[Image #1]", "{n}");
        assert_eq!(blocks[0]["source"]["media_type"], "image/png", "{n}");
        assert_eq!(
            blocks[0]["source"]["data"],
            fuxx_agent::providers::base64(PNG),
            "{n}"
        );
        assert_eq!(
            blocks[4],
            serde_json::json!({"type":"text","text":"What are these? [Image #1]"}),
            "{n}"
        );
        assert!(chips(cx, tab).is_empty(), "{n}: the box has none left");
        // Another waits for the shot.
        let again = files.make("sketch.webp", b"made-up webp");
        feed(cx, tab, |t, cx| t.attach_images(vec![again], cx));
        settle_until(n, cx, window, "the chip", |cx| chips(cx, tab).len() == 1);
        assert_eq!(chips(cx, tab), ["\u{1f5bc} sketch.webp"], "{n}");
    });
}

/// §8, agy: it takes no image in the message, so an image goes as its absolute path after the
/// text: a file's own path, and a pasted image's, written first to
/// `$TMPDIR/fuxx-images/<uuid>.png` (off the UI thread).
pub(super) fn agent_box_image_agy() {
    box_scene(
        "agent-box-image-agy",
        &AGY,
        start(Some("accept-edits"), None),
        Lookup::Ready(agy_example_catalog()),
        |n, cx, window, tab| {
            let files = Files::new("image-agy");
            let diagram = files.make("diagram.png", PNG);
            feed(cx, tab, |t, cx| t.attach_images(vec![diagram.clone()], cx));
            let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, b"pasted bytes".to_vec());
            feed(cx, tab, |t, cx| t.attach_pasted_image(image, cx));
            settle_until(n, cx, window, "two chips", |cx| chips(cx, tab).len() == 2);
            let pasted = cx.read(|cx| {
                tab.read(cx)
                    .shot_attachments()
                    .iter()
                    .find_map(|a| match a {
                        Attachment::Image { name, path, .. } if name == "Image #1" => path.clone(),
                        _ => None,
                    })
            });
            let pasted = pasted.expect("a pasted image has a file for agy");
            let folder = std::env::temp_dir().join("fuxx-images");
            assert_eq!(pasted.parent(), Some(folder.as_path()), "{n}");
            assert_eq!(
                pasted.extension().and_then(|e| e.to_str()),
                Some("png"),
                "{n}"
            );
            assert_eq!(
                std::fs::read(&pasted).expect("written"),
                b"pasted bytes",
                "{n}"
            );
            feed(cx, tab, |t, cx| t.send("Look at [Image #1]".into(), cx));
            let sent = last_user(cx, tab);
            assert_eq!(
                sent["message"]["content"],
                format!(
                    "Look at [Image #1]\n\n{}\n\n[Image #1]: {}",
                    diagram.display(),
                    pasted.display()
                ),
                "{n}: the marker names the pasted image's file"
            );
            let _ = std::fs::remove_file(&pasted);
        },
    );
}

/// §8: an image too big for Claude (over 5 MB once in base64: 3.75 MB of file, R8) is refused:
/// no chip, one notice, `Image too big for Claude (3.75 MB max): <name>`, in the conversation; a
/// pasted one likewise. One of exactly 3.75 MB is taken.
pub(super) fn agent_box_image_too_big() {
    layout_scene("agent-box-image-too-big", |n, cx, window, tab| {
        let max = CLAUDE.image_limit().raw_max();
        let files = Files::new("too-big");
        let exact = files.make_sized("exact.png", max);
        let big = files.make_sized("big-scan.png", max + 1);
        feed(cx, tab, |t, cx| t.attach_images(vec![exact.clone()], cx));
        settle_until(n, cx, window, "exactly 3.75 MB is taken", |cx| {
            chips(cx, tab).len() == 1
        });
        assert!(notices(cx, tab).is_empty(), "{n}");
        feed(cx, tab, |t, cx| t.attach_images(vec![big.clone()], cx));
        let pasted = gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![0; max + 1]);
        feed(cx, tab, |t, cx| t.attach_pasted_image(pasted, cx));
        settle_until(n, cx, window, "two notices", |cx| {
            notices(cx, tab).len() == 2
        });
        let mut got = notices(cx, tab);
        got.sort();
        assert_eq!(
            got,
            [
                "Image too big for Claude (3.75 MB max): Image #1",
                "Image too big for Claude (3.75 MB max): big-scan.png"
            ],
            "{n}"
        );
        assert_eq!(
            chips(cx, tab),
            ["\u{1f5bc} exact.png"],
            "{n}: no chip for the others"
        );
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// ⌘V in the box (chore after M11ar, 2026-11-24), the clipboard fed through the scene's own
/// (never the real one): nothing usable leaves "Nothing to paste: …"; a TIFF is made PNG (an
/// image pill, its picture a PNG); an SVG is refused by name and an unreadable TIFF says so;
/// files copied in Finder come in as a drop (path pills, an image pill), not as the names Finder
/// puts beside them; text still goes in as text. Nothing is sent.
pub(super) fn agent_box_paste() {
    use crate::agent_tab::paste::{NOTHING_TO_PASTE, UNREADABLE_IMAGE, cant_paste, tiff_3x2};
    use gpui::{ClipboardEntry, ClipboardItem, ExternalPaths, Image, ImageFormat};
    layout_scene("agent-box-paste", |n, cx, window, tab| {
        let composer = cx.read(|cx| tab.read(cx).shot_composer());
        let text = |cx: &VisualTestAppContext| cx.read(|cx| composer.read(cx).text().to_string());
        let paste = |cx: &mut VisualTestAppContext, entries: Vec<ClipboardEntry>| {
            cx.write_to_clipboard(ClipboardItem { entries });
            cx.simulate_keystrokes(window, "cmd-v");
        };
        let image =
            |format, bytes: Vec<u8>| ClipboardEntry::Image(Image::from_bytes(format, bytes));
        // Nothing on it the box can use.
        paste(cx, Vec::new());
        settle_until(n, cx, window, "the empty notice", |cx| {
            notices(cx, tab).len() == 1
        });
        assert_eq!(notices(cx, tab), [NOTHING_TO_PASTE], "{n}");
        // A TIFF (as some apps copy a picture): an image pill, sent as PNG.
        paste(cx, vec![image(ImageFormat::Tiff, tiff_3x2())]);
        settle_until(n, cx, window, "the TIFF's pill", |cx| {
            text(cx).contains("[Image #1]")
        });
        let picture = cx.read(|cx| {
            tab.read(cx)
                .shot_attachments()
                .iter()
                .find_map(|a| match a {
                    Attachment::Image { name, picture, .. } if name == "Image #1" => {
                        Some(picture.clone())
                    }
                    _ => None,
                })
                .expect("the TIFF attached")
        });
        assert_eq!(picture.media_type, "image/png", "{n}");
        assert_eq!(
            fuxx_ui::platform::png::png_size(&picture.bytes),
            Some((3, 2)),
            "{n}: a PNG of the TIFF's size"
        );
        // An SVG is refused by name; a TIFF that isn't one says it couldn't be read.
        paste(cx, vec![image(ImageFormat::Svg, b"<svg/>".to_vec())]);
        paste(cx, vec![image(ImageFormat::Tiff, b"not a tiff".to_vec())]);
        settle_until(n, cx, window, "three notices", |cx| {
            notices(cx, tab).len() == 3
        });
        assert_eq!(
            notices(cx, tab)[1..],
            [cant_paste("SVG"), UNREADABLE_IMAGE.to_string()],
            "{n}"
        );
        // Files copied in Finder: a drop's pills, not their names as text.
        let files = Files::new("paste");
        let notes = files.make("notes.txt", b"made-up");
        let shot = files.make("shot.png", PNG);
        let docs = files.0.join("docs");
        std::fs::create_dir_all(&docs).expect("the folder");
        let finder = ExternalPaths(vec![notes.clone(), docs.clone(), shot.clone()].into());
        paste(
            cx,
            vec![
                ClipboardEntry::ExternalPaths(finder),
                ClipboardEntry::String(gpui::ClipboardString::new(
                    "notes.txt\rdocs\rshot.png".into(),
                )),
            ],
        );
        let pills = format!("{} {}/ ", notes.display(), docs.display());
        settle_until(n, cx, window, "Finder's files as pills", |cx| {
            text(cx).contains(&pills) && text(cx).contains("[Image #3]")
        });
        assert!(!text(cx).contains("notes.txt\r"), "{n}: not the names");
        let drawn = cx.read(|cx| composer.read(cx).shot_pills().len());
        assert!(
            drawn >= 4,
            "{n}: the image pills and path pills drawn: {drawn}"
        );
        // Text is still text.
        paste(
            cx,
            vec![ClipboardEntry::String(gpui::ClipboardString::new(
                " plain words".into(),
            ))],
        );
        settle_until(n, cx, window, "the text", |cx| {
            text(cx).ends_with(" plain words")
        });
        assert_eq!(notices(cx, tab).len(), 3, "{n}: no more notices");
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// A long message: the box grows to 8 rows, then scrolls; the chips above and below the text
/// stay put as more is typed.
pub(super) fn agent_box_long_text() {
    layout_scene("agent-box-long-text", |n, cx, window, tab| {
        let line = "Please read src/rsvp.ts and the failing test, then explain why past dates \
                    are accepted and fix the comparison without changing today() at all. ";
        cx.simulate_input(window, "Fix it");
        let _ = frame_fresh(cx, window);
        let one = composer_bounds(cx, tab);
        cx.simulate_input(window, &line.repeat(6));
        let _ = frame_fresh(cx, window);
        let composer = cx.read(|cx| tab.read(cx).shot_composer());
        let (rows, first, _) = cx.read(|cx| composer.read(cx).shot_rows());
        assert!(rows > 8, "{n}: more rows than shown ({rows})");
        assert!(first > 0, "{n}: scrolled to the caret");
        let eight = composer_bounds(cx, tab);
        let ratio = eight.size.height / one.size.height;
        assert!(
            (7.5..8.5).contains(&ratio),
            "{n}: eight rows tall ({ratio})"
        );
        let parts = |cx: &VisualTestAppContext| {
            ["folder", "box", "attach", "model", "mode", "send"].map(|p| part(cx, tab, n, p))
        };
        let before = parts(cx);
        assert!(inside(eight, before[1]), "{n}: the text stays in the box");
        assert!(
            before[0].bottom() <= before[1].top(),
            "{n}: the folder above"
        );
        assert!(before[0].top() >= px(0.0), "{n}: still in the window");
        cx.simulate_input(window, &line.repeat(3));
        let _ = frame_fresh(cx, window);
        assert_eq!(parts(cx), before, "{n}: the chips stay put");
        assert_eq!(
            composer_bounds(cx, tab),
            eight,
            "{n}: no taller than 8 rows"
        );
    });
}

// ---- The folder chip and picker (Task 6) ----

/// A made-up folder under your home (`~/code/<name>`); nothing is read from it.
pub(super) fn folder(name: &str) -> PathBuf {
    cwd().with_file_name(name)
}

/// What the tab told of its folder: `Folder`, and `NewConversationIn` (as `true`).
pub(super) type Moves = Rc<RefCell<Vec<(PathBuf, bool)>>>;

/// Shoot folder scene `name` in both themes: the layout scenes' Claude tab in `~/code/my-app`,
/// fuxx knowing (made-up) `~/code/my-app` and `~/code/scratch` as Recent and as projects, Claude
/// knowing `~/code/scratch`, and Claude's version `version` read; what it tells of its folder is
/// kept. The picker is left as `act` leaves it for the shot.
fn folder_scene(
    name: &str,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>, &Moves)
    + Clone
    + 'static,
) {
    folder_scene_of(name, &["my-app", "scratch"], DIMS.1, act)
}

/// `folder_scene` with `recent` as Recent's folders, in a window `height` tall.
pub(super) fn folder_scene_of(
    name: &str,
    recent: &[&str],
    height: f32,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>, &Moves)
    + Clone
    + 'static,
) {
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::default();
        let keep = slot.clone();
        let all: Vec<PathBuf> = recent.iter().map(|name| folder(name)).collect();
        let moves: Moves = Rc::default();
        let heard = moves.clone();
        let n = format!("{name}-{slug}");
        let act = act.clone();
        let path = shoot_with(
            name,
            slug,
            &theme,
            size(px(DIMS.0), px(height)),
            move |window, cx| {
                install_shot(theme, cx);
                cx.bind_keys(crate::key_bindings());
                let both = all;
                cx.set_global(KnownFolders {
                    recent: both.clone(),
                    projects: both,
                });
                let catalogs = cx.default_global::<Catalogs>();
                catalogs.set_known_folders("claude", Lookup::Ready(vec![folder("scratch")]));
                let tab = cx.new(|cx| AgentTab::for_shots(&CLAUDE, example_start(), window, cx));
                cx.subscribe(&tab, move |_, e: &AgentTabEvent, _| match e {
                    AgentTabEvent::Folder(f) => heard.borrow_mut().push((f.clone(), false)),
                    AgentTabEvent::NewConversationIn(f) => {
                        heard.borrow_mut().push((f.clone(), true))
                    }
                    _ => {}
                })
                .detach();
                let focus = tab.read(cx).focus_handle(cx);
                focus.focus(window, cx);
                *keep.borrow_mut() = Some(tab.clone());
                tab.into()
            },
            move |cx, window| {
                let tab = slot.borrow().clone().expect("the agent tab");
                feed(cx, &tab, |t, cx| t.shot_history(Vec::new(), cx));
                feed(cx, &tab, |t, cx| {
                    t.shot_catalog(Lookup::Ready(example_catalog()), cx)
                });
                let _ = frame_fresh(cx, window);
                act(&n, cx, window, &tab, &moves);
                let _ = frame_fresh(cx, window);
                slot.borrow_mut().take();
            },
        );
        println!("ui-shots: {}", path.display());
    }
}

/// Click the folder chip (a real click), and draw what opened.
pub(super) fn click_folder_chip(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    let chip = part(cx, tab, n, "folder");
    cx.simulate_click(window, chip.center(), Modifiers::none());
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// Click the open menu's row saying `label` (a real click), and draw what follows.
fn click_row(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    label: &str,
) {
    let row = menu_row(n, cx, tab, label);
    cx.simulate_click(window, row.center(), Modifiers::none());
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// Where the open menu's row `label` was drawn.
pub(super) fn menu_row(
    n: &str,
    cx: &VisualTestAppContext,
    tab: &Entity<AgentTab>,
    label: &str,
) -> Bounds<Pixels> {
    cx.read(|cx| tab.read(cx).shot_menu_row(label))
        .unwrap_or_else(|| panic!("{n}: no row {label} was drawn"))
}

pub(super) fn rows(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<PickerRow> {
    cx.read(|cx| tab.read(cx).shot_picker_rows())
}

fn folder_row_of(name: &str, current: bool, shortcut: Option<u8>) -> PickerRow {
    PickerRow::Folder {
        path: folder(name),
        shown: format!("~/code/{name}"),
        name: name.into(),
        place: "~/code".into(),
        current,
        shortcut,
    }
}

fn menu(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<BoxMenu> {
    cx.read(|cx| tab.read(cx).shot_menu())
}

fn labels(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    cx.read(|cx| tab.read(cx).shot_menu_labels())
}

fn tab_cwd(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> PathBuf {
    cx.read(|cx| tab.read(cx).shot_cwd())
}

/// Whether the keyboard is in `focus`'s view.
fn has_keys(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    focus: impl Fn(&gpui::App) -> gpui::FocusHandle,
) -> bool {
    cx.update_window(window, |_, window, cx| focus(cx).is_focused(window))
        .expect("the window")
}

/// The search box has the keyboard.
fn search_has_keys(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) -> bool {
    let tab = tab.clone();
    has_keys(cx, window, move |cx| {
        let search = tab.read(cx).shot_search().expect("the search box");
        search.read(cx).focus_handle(cx)
    })
}

/// The conversation's first message has gone and Claude said it started (under the id fuxx
/// chose): after this, the picker asks before it moves anything.
fn first_message(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) -> String {
    let id = flag(&argv(cx, tab), "--session-id").expect("a new conversation's id");
    feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
    let started = Event::Started {
        conversation: id.clone(),
        model: None,
    };
    feed(cx, tab, |t, cx| t.shot_feed(vec![started, turn_done()], cx));
    id
}

/// §2's picker from the chip (a click): its search on top, with the keyboard; Recent (✓ on the
/// folder the agent is in); This Computer ▸, which opens fuxx's and Claude's folders beside it;
/// New Project; No Project. Opening it chooses nothing.
pub(super) fn agent_box_folder_picker() {
    folder_scene("agent-box-folder-picker", |n, cx, window, tab, moves| {
        let before = argv(cx, tab);
        click_folder_chip(n, cx, window, tab);
        assert_eq!(
            menu(cx, tab),
            Some(BoxMenu::Folder),
            "{n}: the chip opens it"
        );
        assert!(
            search_has_keys(cx, window, tab),
            "{n}: the search has the keyboard"
        );
        assert_eq!(
            rows(cx, tab),
            [
                PickerRow::Heading("Recent"),
                folder_row_of("my-app", true, Some(1)),
                folder_row_of("scratch", false, Some(2)),
                PickerRow::ThisComputer,
                PickerRow::NewProject,
                PickerRow::NoProject,
            ],
            "{n}"
        );
        assert_eq!(
            labels(cx, tab),
            [
                "~/code/my-app",
                "~/code/scratch",
                "This Computer",
                "New Project",
                "No Project"
            ],
            "{n}: drawn top to bottom"
        );
        let (the_menu, chip) = (part(cx, tab, n, "menu"), part(cx, tab, n, "folder"));
        assert!(
            the_menu.bottom() <= chip.top(),
            "{n}: it opens up from the chip"
        );
        click_row(n, cx, window, tab, "This Computer");
        assert_eq!(
            cx.read(|cx| tab.read(cx).shot_computer_rows()),
            Some(vec![
                folder_row_of("my-app", true, None),
                folder_row_of("scratch", false, None)
            ]),
            "{n}: fuxx's and Claude's folders, each once"
        );
        let beside = part(cx, tab, n, "computer");
        assert!(
            beside.left() >= the_menu.right(),
            "{n}: beside the picker {beside:?} {the_menu:?}"
        );
        assert_eq!(menu(cx, tab), Some(BoxMenu::Folder), "{n}: still open");
        // The chip pressed while it is open closes it (not closed and opened again); the
        // next press opens it.
        click_folder_chip(n, cx, window, tab);
        assert_eq!(menu(cx, tab), None, "{n}: the chip closes it");
        click_folder_chip(n, cx, window, tab);
        assert_eq!(
            menu(cx, tab),
            Some(BoxMenu::Folder),
            "{n}: and opens it again"
        );
        click_row(n, cx, window, tab, "This Computer");
        assert!(
            cx.read(|cx| tab.read(cx).shot_computer_rows()).is_some(),
            "{n}"
        );
        assert_eq!(argv(cx, tab), before, "{n}: nothing restarted");
        assert!(moves.borrow().is_empty(), "{n}: nothing chosen");
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// The search filters every section as you type (`scr` leaves `~/code/scratch`); Esc closes the
/// picker and gives the keyboard back to the box (stopping nothing).
pub(super) fn agent_box_folder_search() {
    folder_scene("agent-box-folder-search", |n, cx, window, tab, moves| {
        click_folder_chip(n, cx, window, tab);
        cx.simulate_keystrokes(window, "escape");
        cx.run_until_parked();
        assert_eq!(menu(cx, tab), None, "{n}: Esc closed it");
        let composer = cx.read(|cx| tab.read(cx).shot_composer());
        assert!(
            has_keys(cx, window, move |cx| composer.read(cx).focus_handle(cx)),
            "{n}: the keyboard is back in the box"
        );
        assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Idle, "{n}");

        click_folder_chip(n, cx, window, tab);
        cx.simulate_input(window, "scr");
        cx.run_until_parked();
        let _ = frame_fresh(cx, window);
        assert_eq!(
            rows(cx, tab),
            [
                PickerRow::Heading("Recent"),
                folder_row_of("scratch", false, Some(1))
            ],
            "{n}"
        );
        assert_eq!(labels(cx, tab), ["~/code/scratch"], "{n}: drawn so");
        // ↓ moves onto the first row you can pick, past the heading (the 2026-11-25 chores).
        cx.simulate_keystrokes(window, "down");
        cx.run_until_parked();
        assert_eq!(
            cx.read(|cx| tab.read(cx).shot_picker_selected()),
            Some(1),
            "{n}: ↓ lights the first folder"
        );
        assert!(moves.borrow().is_empty(), "{n}: typing chooses nothing");
        assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
    });
}

/// After the first message the folder is fixed (chores, your words: "when we already make a
/// prompt, disabled the change project/folder"): a click on its pill opens nothing, asking for
/// the picker another way is refused, the conversation stays where it is and nothing is sent.
pub(super) fn agent_box_folder_locked() {
    folder_scene("agent-box-folder-locked", |n, cx, window, tab, moves| {
        first_message(cx, tab);
        let before = argv(cx, tab);
        let chip = part(cx, tab, n, "folder");
        cx.simulate_click(window, chip.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        assert_eq!(menu(cx, tab), None, "{n}: the pill opens nothing");
        cx.update_window(window, |_, window, cx| {
            tab.update(cx, |t, cx| t.open_folder_picker(window, cx))
        })
        .expect("window");
        assert_eq!(menu(cx, tab), None, "{n}: nor the picker asked for");
        assert_eq!(tab_cwd(cx, tab), folder("my-app"), "{n}: it stays");
        assert_eq!(argv(cx, tab), before, "{n}: not restarted");
        assert!(moves.borrow().is_empty(), "{n}: nothing saved");
    });
}

/// Before the first message a folder chosen just changes where the agent starts: the idle
/// process starts again there on a new conversation (no `--resume`, no row), the folder saved;
/// Return in the search picks its first folder.
pub(super) fn agent_box_folder_before_first() {
    folder_scene(
        "agent-box-folder-before-first",
        |n, cx, window, tab, moves| {
            let first = flag(&argv(cx, tab), "--session-id").expect("a new conversation");
            // Chosen from This Computer's list, beside the picker.
            click_folder_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "This Computer");
            click_row(n, cx, window, tab, "This Computer \u{25b8} ~/code/scratch");
            assert_eq!(menu(cx, tab), None, "{n}: chosen, it closes");
            assert_eq!(tab_cwd(cx, tab), folder("scratch"), "{n}: it starts there");
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--resume"), None, "{n}: nothing to resume {a:?}");
            let fresh = flag(&a, "--session-id").expect("a new conversation");
            assert_ne!(fresh, first, "{n}: started again");
            assert!(
                notices(cx, tab).is_empty(),
                "{n}: no row before a conversation"
            );
            assert_eq!(*moves.borrow(), [(folder("scratch"), false)], "{n}: saved");
            assert!(written(cx, tab).is_empty(), "{n}: nothing sent");
            assert_eq!(
                cx.read(|cx| cx
                    .global::<Catalogs>()
                    .catalog("claude", &folder("scratch"))
                    .cloned()),
                Some(Lookup::Loading),
                "{n}: the lists are read for it"
            );
            let composer = cx.read(|cx| tab.read(cx).shot_composer());
            assert!(
                has_keys(cx, window, move |cx| composer.read(cx).focus_handle(cx)),
                "{n}: the keyboard is back in the box"
            );

            // Return in the search picks the first folder listed.
            click_folder_chip(n, cx, window, tab);
            cx.simulate_input(window, "my-app");
            cx.simulate_keystrokes(window, "enter");
            cx.run_until_parked();
            assert_eq!(tab_cwd(cx, tab), folder("my-app"), "{n}: Return chose it");
            assert_eq!(menu(cx, tab), None, "{n}");
            assert!(written(cx, tab).is_empty(), "{n}: and sent nothing");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_box(cx)).folder,
                "my-app",
                "{n}"
            );
        },
    );
}

// ---- The model menu (Task 8) ----

/// A made-up Claude list: `Claude Example 5` (five efforts, `high` running in the scenes),
/// `Claude Example 4` (three) and `Claude Tiny` (none).
pub(super) fn model_catalog() -> Catalog {
    let levels = |ls: &[&str]| {
        ls.iter()
            .map(|l| EffortChoice {
                level: l.to_string(),
                model_id: None,
            })
            .collect::<Vec<_>>()
    };
    let model = |id: &str, label: &str, ls: &[&str]| ModelChoice {
        id: id.into(),
        label: label.into(),
        resolves_to: None,
        efforts: levels(ls),
    };
    Catalog {
        models: vec![
            model(
                "example-5",
                "Claude Example 5",
                &["low", "medium", "high", "xhigh", "max"],
            ),
            model("example-4", "Claude Example 4", &["low", "medium", "high"]),
            model("tiny", "Claude Tiny", &[]),
        ],
        mode: Some("default".into()),
        ..Catalog::default()
    }
}

/// A made-up agy list: the effort is in each level's id (`example-pro-high`).
fn agy_example_catalog() -> Catalog {
    let model = |id: &str, label: &str, ls: &[&str]| ModelChoice {
        id: id.into(),
        label: label.into(),
        resolves_to: None,
        efforts: ls
            .iter()
            .map(|l| EffortChoice {
                level: l.to_string(),
                model_id: Some(format!("{id}-{l}")),
            })
            .collect(),
    };
    Catalog {
        models: vec![
            model("example-pro", "Example Pro", &["low", "medium", "high"]),
            model("example-flash", "Example Flash", &["low", "high"]),
        ],
        ..Catalog::default()
    }
}

/// Claude on `example-5` at `high`, with the made-up list.
fn model_scene(
    name: &str,
    lookup: Lookup<Catalog>,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>) + Clone + 'static,
) {
    box_scene(name, &CLAUDE, example_start(), lookup, act);
}

/// Click the model chip (a real click), and draw what opened.
fn click_model_chip(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    let chip = part(cx, tab, n, "model");
    cx.simulate_click(window, chip.center(), Modifiers::none());
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// Click the `▸` of the model row `label` (the row's right end), and draw what opened.
fn click_more(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    label: &str,
) {
    let row = cx
        .read(|cx| tab.read(cx).shot_menu_row(label))
        .unwrap_or_else(|| panic!("{n}: no row {label} was drawn"));
    let at = gpui::point(row.right() - px(12.), row.center().y);
    cx.simulate_click(window, at, Modifiers::none());
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// Where the effort list's row `level` was drawn (none: not listed).
fn effort_row(
    cx: &VisualTestAppContext,
    tab: &Entity<AgentTab>,
    level: &str,
) -> Option<Bounds<Pixels>> {
    cx.read(|cx| {
        tab.read(cx)
            .shot_menu_row(&format!("Effort \u{25b8} {level}"))
    })
}

pub(super) fn model_rows_of(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<ModelRow> {
    cx.read(|cx| tab.read(cx).shot_model_rows(cx))
}

/// The words of the model rows that are models, in order.
fn model_names(rows: &[ModelRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            ModelRow::Model { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}

/// §4's menu from the chip (a click): the `Model` heading, the models (✓ and the effort, in
/// grey, on the running one; `▸` on those with efforts), a divider and `View Usage ▸`. Opening
/// it chooses nothing; a press on the chip again closes it, and a press on another chip
/// (folder, branch) closes it too.
pub(super) fn agent_box_model_menu() {
    model_scene(
        "agent-box-model-menu",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            assert_eq!(
                menu(cx, tab),
                Some(BoxMenu::Model { efforts_of: None }),
                "{n}"
            );
            let rows = model_rows_of(cx, tab);
            assert_eq!(
                rows[1],
                ModelRow::Model {
                    ix: 0,
                    label: "Claude Example 5".into(),
                    effort: Some("high".into()),
                    current: true,
                    has_efforts: true,
                    new: false,
                },
                "{n}: ✓ and the effort on the running one"
            );
            assert_eq!(
                model_names(&rows),
                ["Claude Example 5", "Claude Example 4", "Claude Tiny"],
                "{n}"
            );
            assert!(
                matches!(
                    rows[3],
                    ModelRow::Model {
                        has_efforts: false,
                        ..
                    }
                ),
                "{n}"
            );
            // Rows, top to bottom; no Usage row (it is its own button beside the pill).
            let at = |l: &str| {
                cx.read(|cx| tab.read(cx).shot_menu_row(l))
                    .unwrap_or_else(|| panic!("{n}: no row {l}"))
            };
            let (a, b, t) = (
                at("Claude Example 5"),
                at("Claude Example 4"),
                at("Claude Tiny"),
            );
            assert!(a.bottom() <= b.top() && b.bottom() <= t.top(), "{n}");
            assert!(
                cx.read(|cx| tab.read(cx).shot_menu_row("Usage")).is_none(),
                "{n}: no Usage row in the menu"
            );
            let menu_box = part(cx, tab, n, "menu");
            assert!(inside(t, menu_box), "{n}: inside the menu");
            assert!(
                part(cx, tab, n, "model").top() >= menu_box.bottom(),
                "{n}: upward"
            );
            assert!(written(cx, tab).is_empty(), "{n}: opening chooses nothing");

            // The chip again closes it (the press is no reopening).
            click_model_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), None, "{n}: the chip closes it");
            // A press on another chip while a menu is open closes it (and opens nothing).
            click_folder_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), Some(BoxMenu::Folder), "{n}");
            click_model_chip(n, cx, window, tab);
            assert_eq!(
                menu(cx, tab),
                None,
                "{n}: the model chip's press closes the picker"
            );
            click_model_chip(n, cx, window, tab);
            assert!(matches!(menu(cx, tab), Some(BoxMenu::Model { .. })), "{n}");
            // The folder chip where the open menu leaves it showing (M11al: `text::META` 12.5
            // widened the chip, its middle now under the menu's left edge).
            let (chip, open) = (part(cx, tab, n, "folder"), part(cx, tab, n, "menu"));
            assert!(
                chip.left() + px(8.) < open.left(),
                "{n}: the chip's left shows"
            );
            let at = gpui::point(chip.left() + px(4.), chip.center().y);
            cx.simulate_click(window, at, Modifiers::none());
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            assert_eq!(
                menu(cx, tab),
                None,
                "{n}: and the folder chip's, the model menu"
            );
            click_model_chip(n, cx, window, tab);
            assert!(matches!(menu(cx, tab), Some(BoxMenu::Model { .. })), "{n}");
            // And the branch chip's press closes an open menu too.
            feed(cx, tab, |t, cx| {
                t.shot_place(folder("my-app"), Some("master".into()), cx)
            });
            let _ = frame_fresh(cx, window);
            let branch = part(cx, tab, n, "branch");
            cx.simulate_click(window, branch.center(), Modifiers::none());
            cx.run_until_parked();
            assert_eq!(menu(cx, tab), None, "{n}: the branch chip closes the menu");
            // Leave it open for the shot.
            click_model_chip(n, cx, window, tab);
            assert!(menu(cx, tab).is_some(), "{n}");
        },
    );
}

/// Click the mode chip (a real click), and draw what opened.
fn click_mode_chip(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    let chip = part(cx, tab, n, "mode");
    cx.simulate_click(window, chip.center(), Modifiers::none());
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

fn mode_rows_of(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<ModeRow> {
    cx.read(|cx| tab.read(cx).shot_mode_rows(cx))
}

/// §6's menu from the chip (a click): the `Mode` heading and Claude's four modes, each with its
/// one-line description under it, the one in force ticked. Opening chooses nothing; the chip
/// again closes it, and a press on another chip closes it (and opens nothing). Choosing closes
/// the menu and is held for your message (M11ba), which asks Claude live (`set_permission_mode`).
pub(super) fn agent_box_mode_menu() {
    box_scene(
        "agent-box-mode-menu",
        &CLAUDE,
        start(Some("acceptEdits"), Some("example-5")),
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            click_mode_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), Some(BoxMenu::Mode), "{n}");
            let rows = mode_rows_of(cx, tab);
            let ticked: Vec<&str> = rows
                .iter()
                .filter_map(|r| match r {
                    ModeRow::Mode {
                        label,
                        current: true,
                        ..
                    } => Some(*label),
                    _ => None,
                })
                .collect();
            assert_eq!(ticked, ["Accept edits"], "{n}");
            assert_eq!(rows.len(), 5, "{n}: the heading and four modes");
            let at = |l: &str| {
                cx.read(|cx| tab.read(cx).shot_menu_row(l))
                    .unwrap_or_else(|| panic!("{n}: no row {l}"))
            };
            let (a, b, c, d) = (
                at("Ask before edits"),
                at("Accept edits"),
                at("Plan"),
                at("Auto"),
            );
            assert!(
                a.bottom() <= b.top() && b.bottom() <= c.top() && c.bottom() <= d.top(),
                "{n}: top to bottom"
            );
            let menu_box = part(cx, tab, n, "menu");
            assert!(inside(d, menu_box), "{n}: inside the menu");
            assert!(
                part(cx, tab, n, "mode").top() >= menu_box.bottom(),
                "{n}: upward"
            );
            assert!(written(cx, tab).is_empty(), "{n}: opening chooses nothing");
            // The chip again closes it; a press on another chip closes it and opens nothing.
            click_mode_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), None, "{n}: the chip closes it");
            click_model_chip(n, cx, window, tab);
            assert!(matches!(menu(cx, tab), Some(BoxMenu::Model { .. })), "{n}");
            click_mode_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), None, "{n}: the mode chip's press closes it");
            click_mode_chip(n, cx, window, tab);
            click_folder_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), None, "{n}: and the folder chip's, this one");
            // Choosing: held for your first message (M11ba), nothing written.
            let chosen = |cx: &VisualTestAppContext| {
                cx.read(|cx| tab.read(cx).mode_chosen().map(str::to_string))
            };
            click_mode_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Plan");
            assert_eq!(menu(cx, tab), None, "{n}: chosen, it closes");
            assert!(written(cx, tab).is_empty(), "{n}: held, nothing written");
            assert_eq!(chosen(cx).as_deref(), Some("plan"), "{n}");
            // ⇧Tab (a chore after M11ar): the next mode after the one chosen, then wrapping to
            // the first; each held, nothing written.
            cx.simulate_keystrokes(window, "shift-tab");
            assert_eq!(chosen(cx).as_deref(), Some("auto"), "{n}");
            cx.simulate_keystrokes(window, "shift-tab");
            assert_eq!(chosen(cx).as_deref(), Some("default"), "{n}");
            assert!(written(cx, tab).is_empty(), "{n}: nothing written");
            // Your message: the last one chosen is asked live, then the message.
            feed(cx, tab, |t, cx| t.send("Go".into(), cx));
            let sent = written(cx, tab);
            let asks: Vec<&serde_json::Value> = sent
                .iter()
                .filter(|l| l["type"] == "control_request")
                .collect();
            assert_eq!(asks.len(), 1, "{n}: {sent:?}");
            assert_eq!(asks[0]["request"]["subtype"], "set_permission_mode", "{n}");
            assert_eq!(asks[0]["request"]["mode"], "default", "{n}");
            assert_eq!(
                sent.last().expect("a line")["type"],
                "user",
                "{n}: then the message"
            );
            // Left open for the shot.
            click_mode_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), Some(BoxMenu::Mode), "{n}");
        },
    );
}

/// agy after a message is no longer locked (M11aa's lock goes): the chip opens the menu, and
/// choosing `plan` is held for your next message (M11ba: no restart, no row, no message), the
/// chip and the menu showing it. agy's own `init` says `request-review` whatever it runs, so the
/// chip shows what was chosen.
pub(super) fn agent_box_mode_agy_after_message() {
    box_scene(
        "agent-box-mode-agy-after-message",
        &AGY,
        start(Some("accept-edits"), None),
        Lookup::Ready(agy_example_catalog()),
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            feed(cx, tab, |t, cx| t.shot_feed(agy_text(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Done, "{n}");
            let sent = written(cx, tab).len();
            click_mode_chip(n, cx, window, tab);
            assert_eq!(menu(cx, tab), Some(BoxMenu::Mode), "{n}: not locked");
            assert_eq!(
                labels(cx, tab),
                ["Accept edits", "Auto", "Plan"],
                "{n}: agy's three"
            );
            let before = argv(cx, tab);
            click_row(n, cx, window, tab, "Plan");
            assert_eq!(menu(cx, tab), None, "{n}: chosen, it closes");
            assert_eq!(argv(cx, tab), before, "{n}: held, no restart");
            assert!(notices(cx, tab).is_empty(), "{n}: no row yet");
            assert_eq!(written(cx, tab).len(), sent, "{n}: nothing sent");
            let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
            assert_eq!(texts.mode.as_deref(), Some("Plan"), "{n}");
            // Left open, on the new mode, for the shot.
            click_mode_chip(n, cx, window, tab);
            let rows = mode_rows_of(cx, tab);
            assert!(
                rows.iter().any(|r| matches!(
                    r,
                    ModeRow::Mode {
                        id: "plan",
                        current: true,
                        ..
                    }
                )),
                "{n}: {rows:?}"
            );
        },
    );
}

/// Claude with no mode chosen shows the one its catalog reports: `default` as `Ask before
/// edits`, ticked in the menu.
pub(super) fn agent_box_mode_reported() {
    let list = Catalog {
        mode: Some("default".into()),
        ..model_catalog()
    };
    box_scene(
        "agent-box-mode-reported",
        &CLAUDE,
        start(None, Some("example-5")),
        Lookup::Ready(list),
        |n, cx, window, tab| {
            let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
            assert_eq!(texts.mode.as_deref(), Some("Ask before edits"), "{n}");
            click_mode_chip(n, cx, window, tab);
            let rows = mode_rows_of(cx, tab);
            assert!(
                rows.iter().any(|r| matches!(
                    r,
                    ModeRow::Mode {
                        id: "default",
                        current: true,
                        ..
                    }
                )),
                "{n}: {rows:?}"
            );
        },
    );
}

/// R9: Claude leaving plan mode by itself (a plan approved) is followed: the chip, the menu's ✓
/// and the saved mode say the mode it reports, so choosing Plan again asks for it (and a
/// restart doesn't resume a stale plan mode). While a change of yours is pending (asked), what
/// Claude reports is not taken: yours is what it runs next. A mode chosen mid-turn is asked at
/// once (chore 27).
pub(super) fn agent_box_mode_follows_claude() {
    run_scene(
        "agent-box-mode-follows-claude",
        &CLAUDE,
        start(Some("plan"), Some("opus")),
        |n, cx, tab, told| {
            let chip = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_box(cx).mode);
            let mode =
                |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).mode().map(str::to_string));
            feed(cx, tab, |t, cx| t.send("Plan the fix".into(), cx));
            // The plan is approved: Claude says it runs in acceptEdits now.
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![Event::Mode("acceptEdits".into())], cx)
            });
            assert_eq!(mode(cx).as_deref(), Some("acceptEdits"), "{n}");
            assert_eq!(
                chip(cx).as_deref(),
                Some("Accept edits"),
                "{n}: the chip follows"
            );
            assert_eq!(
                told.borrow().last().cloned(),
                Some((Some("opus".into()), None, Some("acceptEdits".into()))),
                "{n}: saved"
            );
            let saved = told.borrow().len();
            // The same mode again changes nothing (nothing told).
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![Event::Mode("acceptEdits".into())], cx)
            });
            assert_eq!(told.borrow().len(), saved, "{n}: nothing new to save");
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Done, "{n}");

            // Plan chosen again is held (M11ba), then asked with your message (it isn't "already
            // plan").
            let before = written(cx, tab).len();
            feed(cx, tab, |t, cx| t.choose(Change::Mode("plan".into()), cx));
            assert_eq!(written(cx, tab).len(), before, "{n}: held");
            feed(cx, tab, |t, cx| t.send("Now plan the rest".into(), cx));
            let mut asks = written(cx, tab).split_off(before);
            let message = asks.pop().expect("your message");
            assert_eq!(message["type"], "user", "{n}: last");
            assert_eq!(asks.len(), 1, "{n}: {asks:?}");
            assert_eq!(asks[0]["request"]["subtype"], "set_permission_mode", "{n}");
            assert_eq!(asks[0]["request"]["mode"], "plan", "{n}");
            assert!(asks.iter().all(|l| l["type"] != "user"), "{n}: no message");
            // Asked and not yet answered: a mode Claude reports meanwhile is not taken.
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![Event::Mode("default".into())], cx)
            });
            assert_eq!(mode(cx).as_deref(), Some("acceptEdits"), "{n}: ignored");
            assert_eq!(told.borrow().len(), saved, "{n}: nothing saved");
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Applied {
                        kind: ChangeKind::Mode,
                        value: "plan".into(),
                        ok: true,
                    }],
                    cx,
                )
            });
            assert_eq!(mode(cx).as_deref(), Some("plan"), "{n}: yours, confirmed");
            let saved = told.borrow().len();

            // Chore 27: chosen while the turn runs, it is asked at once (Claude takes a mode
            // mid-turn: its next tool call is asked in it), nothing waits for the turn; what
            // Claude reports before it answers is not taken.
            feed(cx, tab, |t, cx| t.send("Go on".into(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            let before = written(cx, tab).len();
            feed(cx, tab, |t, cx| t.choose(Change::Mode("auto".into()), cx));
            let asks = written(cx, tab).split_off(before);
            assert_eq!(asks.len(), 1, "{n}: asked mid-turn: {asks:?}");
            assert_eq!(asks[0]["request"]["subtype"], "set_permission_mode", "{n}");
            assert_eq!(asks[0]["request"]["mode"], "auto", "{n}");
            assert_eq!(
                cx.read(|cx| tab.read(cx).waiting_change().cloned()),
                None,
                "{n}: nothing waits for the turn"
            );
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![Event::Mode("default".into())], cx)
            });
            assert_eq!(
                mode(cx).as_deref(),
                Some("plan"),
                "{n}: ignored while asked"
            );
            assert_eq!(told.borrow().len(), saved, "{n}: nothing saved");
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Applied {
                        kind: ChangeKind::Mode,
                        value: "auto".into(),
                        ok: true,
                    }],
                    cx,
                )
            });
            assert_eq!(mode(cx).as_deref(), Some("auto"), "{n}: in force mid-turn");
            assert_eq!(chip(cx).as_deref(), Some("Auto"), "{n}");
        },
    );
}

/// `▸` on a model opens its effort list beside the menu: only that model's levels, the running
/// one ticked on the running model; the list follows the `▸` pressed; a model without efforts has
/// no `▸`. A press outside both closes them; one on the effort list is a pick, not outside.
pub(super) fn agent_box_effort_list() {
    model_scene(
        "agent-box-effort-list",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            // Your words (2026-11-22): hovering a model that has efforts shows them beside it,
            // no click.
            let row = cx
                .read(|cx| tab.read(cx).shot_menu_row("Claude Example 4"))
                .expect("its row");
            cx.simulate_mouse_move(window, row.center(), None, Modifiers::none());
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            assert_eq!(
                menu(cx, tab),
                Some(BoxMenu::Model {
                    efforts_of: Some(1)
                }),
                "{n}: hovering opens its efforts"
            );
            // Beside the hovered row, its first level at the row's top (your words,
            // 2026-11-22: "the effort is always appear on the bottom, this is wrong").
            let low = effort_row(cx, tab, "Low").expect("its first level");
            assert!(
                (low.top() - row.top()).abs() <= px(1.),
                "{n}: the first level at the hovered row's top ({:?} {:?})",
                low.top(),
                row.top()
            );
            click_more(n, cx, window, tab, "Claude Example 4");
            assert_eq!(
                menu(cx, tab),
                Some(BoxMenu::Model {
                    efforts_of: Some(1)
                }),
                "{n}"
            );
            assert!(
                effort_row(cx, tab, "Low").is_some() && effort_row(cx, tab, "High").is_some(),
                "{n}"
            );
            assert!(
                effort_row(cx, tab, "XHigh").is_none(),
                "{n}: Example 4 has three levels only"
            );
            click_more(n, cx, window, tab, "Claude Example 5");
            let levels = ["Low", "Medium", "High", "XHigh", "Max"];
            let spots: Vec<_> = levels.iter().map(|l| effort_row(cx, tab, l)).collect();
            assert!(
                spots.iter().all(Option::is_some),
                "{n}: Low … Max {spots:?}"
            );
            let tops: Vec<_> = spots.iter().map(|b| b.unwrap().top()).collect();
            assert!(
                tops.windows(2).all(|w| w[0] < w[1]),
                "{n}: in order {tops:?}"
            );
            let side = part(cx, tab, n, "effort");
            let menu_box = part(cx, tab, n, "menu");
            assert!(side.left() >= menu_box.right(), "{n}: beside the menu");
            assert!(inside(spots[0].unwrap(), side), "{n}");
            assert!(written(cx, tab).is_empty(), "{n}: opening chooses nothing");
            // A model with no efforts has no ▸: its right end picks it.
            assert!(
                !matches!(
                    model_rows_of(cx, tab)[3],
                    ModelRow::Model {
                        has_efforts: true,
                        ..
                    }
                ),
                "{n}"
            );
            // A press outside closes both.
            cx.simulate_click(window, gpui::point(px(30.), px(120.)), Modifiers::none());
            cx.run_until_parked();
            assert_eq!(menu(cx, tab), None, "{n}: outside closes");
            // Reopened, the effort list is open on the first model for the shot.
            click_model_chip(n, cx, window, tab);
            click_more(n, cx, window, tab, "Claude Example 5");
            assert!(effort_row(cx, tab, "Max").is_some(), "{n}");
        },
    );
}

/// agy's models grouped by name, the effort in each id: `▸` lists that model's levels. Choosing
/// before the first message is held (M11ba); your message starts agy with `--model <id with the
/// effort>` and no `--effort`.
pub(super) fn agent_box_model_agy() {
    box_scene(
        "agent-box-model-agy",
        &AGY,
        start(None, Some("example-pro-high")),
        Lookup::Ready(agy_example_catalog()),
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            let rows = model_rows_of(cx, tab);
            assert_eq!(model_names(&rows), ["Example Pro", "Example Flash"], "{n}");
            assert!(
                matches!(&rows[1], ModelRow::Model { current: true, effort: Some(e), .. } if e == "high"),
                "{n}: the effort rides in the id: {rows:?}"
            );
            click_more(n, cx, window, tab, "Example Flash");
            assert!(
                cx.read(|cx| tab.read(cx).shot_menu_row("Effort \u{25b8} Medium"))
                    .is_none(),
                "{n}: Example Flash has no medium"
            );
            click_more(n, cx, window, tab, "Example Pro");
            let before = argv(cx, tab);
            click_row(n, cx, window, tab, "Effort \u{25b8} Low");
            assert_eq!(menu(cx, tab), None, "{n}: chosen, it closes");
            assert_eq!(argv(cx, tab), before, "{n}: held, no restart");
            // Another model: its id with the effort it keeps (low: Flash has it).
            click_model_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Example Flash");
            assert_eq!(argv(cx, tab), before, "{n}: held");
            feed(cx, tab, |t, cx| t.send("Say hello in one word".into(), cx));
            let a = argv(cx, tab);
            assert_eq!(flag(&a, "--effort"), None, "{n}: never --effort {a:?}");
            assert_eq!(
                flag(&a, "--model").as_deref(),
                Some("example-flash-low"),
                "{n}: {a:?}"
            );
            // Left open, on the effort list, for the shot.
            click_model_chip(n, cx, window, tab);
            click_more(n, cx, window, tab, "Example Pro");
            assert!(
                cx.read(|cx| tab.read(cx).shot_menu_row("Effort \u{25b8} High"))
                    .is_some(),
                "{n}"
            );
        },
    );
}

/// While the list is read the menu says `Loading…` (the divider and View Usage stay).
pub(super) fn agent_box_model_loading() {
    model_scene(
        "agent-box-model-loading",
        Lookup::Loading,
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            assert_eq!(
                model_rows_of(cx, tab),
                [ModelRow::Heading, ModelRow::Note("Loading\u{2026}"),],
                "{n}"
            );
        },
    );
}

/// A list that could not be read says so; no models are made up.
pub(super) fn agent_box_model_failed() {
    model_scene(
        "agent-box-model-failed",
        Lookup::Failed("claude: not found".into()),
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            assert_eq!(
                model_rows_of(cx, tab),
                [
                    ModelRow::Heading,
                    ModelRow::Note("Couldn't read the model list"),
                ],
                "{n}"
            );
        },
    );
}

/// The agent's own aliases stand in when it lists none: marked `(default list)`; Haiku (which
/// takes no effort) has no `▸`.
pub(super) fn agent_box_model_fallback() {
    let list = Catalog {
        models: CLAUDE.fallback_models(),
        fallback_models: true,
        ..Catalog::default()
    };
    box_scene(
        "agent-box-model-fallback",
        &CLAUDE,
        start(None, None),
        Lookup::Ready(list),
        |n, cx, window, tab| {
            click_model_chip(n, cx, window, tab);
            let rows = model_rows_of(cx, tab);
            assert_eq!(rows[1], ModelRow::Note("(default list)"), "{n}");
            assert_eq!(
                model_names(&rows),
                ["Opus", "Sonnet", "Haiku", "Fable"],
                "{n}"
            );
            let efforts = |label: &str| {
                rows.iter().find_map(|r| match r {
                    ModelRow::Model {
                        label: l,
                        has_efforts,
                        ..
                    } if l == label => Some(*has_efforts),
                    _ => None,
                })
            };
            assert_eq!(efforts("Haiku"), Some(false), "{n}: Haiku takes no effort");
            assert_eq!(efforts("Opus"), Some(true), "{n}");
            assert!(written(cx, tab).is_empty(), "{n}");
        },
    );
}

/// Choosing never sends a message (M11ba: nor asks anything): the pick is held, the menu closes
/// and the keyboard is back in the box; your message then writes the set request (a model, then
/// an effort of the running model: an effort alone) before it.
pub(super) fn agent_box_model_choose_sends_nothing() {
    model_scene(
        "agent-box-model-choose-sends-nothing",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            let lines = |cx: &VisualTestAppContext| written(cx, tab).len();
            // Your message: the requests asked before it (it comes last), then its turn's end.
            let asked = |cx: &mut VisualTestAppContext, text: &str| -> Vec<String> {
                let from = written(cx, tab).len();
                feed(cx, tab, |t, cx| t.send(text.into(), cx));
                feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
                let sent = written(cx, tab);
                let (last, asks) = sent[from..].split_last().expect("lines");
                assert_eq!(last["type"], "user", "{text}: the message last");
                let subtype =
                    |l: &serde_json::Value| l["request"]["subtype"].as_str().map(String::from);
                asks.iter()
                    .map(|l| subtype(l).unwrap_or_default())
                    .collect()
            };
            // A model: held, then asked as a model change (its effort is kept where it has it).
            let before = lines(cx);
            click_model_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Claude Example 4");
            assert_eq!(menu(cx, tab), None, "{n}: chosen, it closes");
            assert_eq!(lines(cx), before, "{n}: held, nothing written");
            assert_eq!(asked(cx, "Hi"), ["set_model"], "{n}");
            assert_eq!(
                written(cx, tab)[before]["request"]["model"],
                "example-4",
                "{n}"
            );
            // Claude confirms: the chip follows.
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Applied {
                        kind: ChangeKind::Model,
                        value: "example-4".into(),
                        ok: true,
                    }],
                    cx,
                )
            });
            let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
            assert_eq!(texts.model, "Claude Example 4  High", "{n}: {texts:?}");
            // An effort of the running model alone: an effort request.
            click_model_chip(n, cx, window, tab);
            click_more(n, cx, window, tab, "Claude Example 4");
            let before = lines(cx);
            click_row(n, cx, window, tab, "Effort \u{25b8} Low");
            assert_eq!(lines(cx), before, "{n}: held");
            let want = ["apply_flag_settings", "get_settings"];
            assert_eq!(asked(cx, "Again"), want, "{n}");
            // A model with no efforts: the model alone.
            click_model_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Claude Tiny");
            let composer = cx.read(|cx| tab.read(cx).shot_composer());
            assert!(
                has_keys(cx, window, move |cx| composer.read(cx).focus_handle(cx)),
                "{n}: the keyboard is back in the box"
            );
            assert_eq!(asked(cx, "Small now"), ["set_model"], "{n}");
        },
    );
}

/// While Claude works, a model picked waits for the turn; an effort picked meanwhile belongs to
/// that picked model (the menu shows it as current): they compose into one change, never one
/// replacing the other. An effort of the model that runs, picked while a model waits, is a
/// choice of that model again: the waiting change is dropped.
pub(super) fn agent_box_model_effort_composes() {
    model_scene(
        "agent-box-model-effort-composes",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
            assert_eq!(cx.read(|cx| tab.read(cx).status()), Status::Working, "{n}");
            let before = written(cx, tab).len();
            let waiting =
                |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).waiting_change().cloned());
            click_model_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Claude Example 4");
            assert_eq!(
                waiting(cx),
                Some(Change::Model {
                    id: "example-4".into(),
                    effort: Some("high".into())
                }),
                "{n}: waits, keeping the effort it has"
            );
            // Example 4 now shows as current (✓), with its effort.
            click_model_chip(n, cx, window, tab);
            let rows = model_rows_of(cx, tab);
            assert!(
                matches!(&rows[2], ModelRow::Model { current: true, effort: Some(e), .. } if e == "high"),
                "{n}: the picked model is the current one: {rows:?}"
            );
            assert!(
                matches!(&rows[1], ModelRow::Model { current: false, .. }),
                "{n}"
            );
            // An effort of it: the same model, the new effort, in one waiting change.
            click_more(n, cx, window, tab, "Claude Example 4");
            click_row(n, cx, window, tab, "Effort \u{25b8} Low");
            assert_eq!(
                waiting(cx),
                Some(Change::Model {
                    id: "example-4".into(),
                    effort: Some("low".into())
                }),
                "{n}: model and effort together"
            );
            assert_eq!(
                written(cx, tab).len(),
                before,
                "{n}: nothing written mid-turn"
            );
            // After the turn: held (M11ba); with your next message, the model, then the effort,
            // once.
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            assert_eq!(written(cx, tab).len(), before, "{n}: held after the turn");
            feed(cx, tab, |t, cx| t.send("Go on".into(), cx));
            let mut lines = written(cx, tab);
            assert_eq!(
                lines.pop().expect("a line")["type"],
                "user",
                "{n}: then yours"
            );
            let subtypes: Vec<&str> = lines[before..]
                .iter()
                .map(|l| l["request"]["subtype"].as_str().unwrap_or(""))
                .collect();
            assert_eq!(
                subtypes,
                ["set_model", "apply_flag_settings", "get_settings"],
                "{n}"
            );
            assert_eq!(lines[before]["request"]["model"], "example-4", "{n}");
            assert!(
                lines.iter().filter(|l| l["type"] == "user").count() == 1,
                "{n}: only yours (the first; the second popped above)"
            );
        },
    );
}

// ---- View Usage (Task 9) ----

/// A limit read, Claude's way: the agent's own words for when it resets.
fn claude_limit(name: &str, left_pct: u8, resets: &str) -> UsageLimit {
    UsageLimit::Read {
        name: name.into(),
        left_pct,
        resets: Some(Reset::Words(resets.into())),
    }
}

fn claude_usage() -> Lookup<Vec<UsageGroup>> {
    Lookup::Ready(vec![UsageGroup {
        name: String::new(),
        about: None,
        limits: vec![
            claude_limit("Current session", 100, "Nov 17 at 8:10pm"),
            claude_limit("Current week (all models)", 63, "Nov 22 at 10pm"),
        ],
    }])
}

/// Rest the pointer on the usage button beside the model pill: its panel opens over it after
/// `hover_delay::OPEN_AFTER` (the 2026-11-24 chores: hover, not click), not before.
pub(super) fn open_usage(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) {
    use fuxx_ui::components::hover_delay::OPEN_AFTER;
    let button = part(cx, tab, n, "usage-button");
    // The pointer comes from elsewhere (a hover starts on arriving).
    let away = gpui::point(button.center().x, px(40.));
    cx.simulate_mouse_move(window, away, None, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(window, button.center(), None, Modifiers::none());
    cx.advance_clock(OPEN_AFTER - std::time::Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(menu(cx, tab), None, "{n}: not before the rest");
    cx.advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
    assert_eq!(menu(cx, tab), Some(BoxMenu::Usage), "{n}");
}

pub(super) fn usage_rows_of(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<UsageRow> {
    cx.read(|cx| tab.read(cx).shot_usage_rows(cx))
}

fn limit_row(name: &str, left: Option<u8>, resets: Option<&str>, note: Option<&str>) -> UsageRow {
    UsageRow::Limit {
        name: name.into(),
        used_pct: left.map(|l| 100 - l),
        resets: resets.map(String::from),
        note: note.map(String::from),
    }
}

/// The usage panel is drawn beside the model menu, each of `names` has its row in it, top to
/// bottom.
fn assert_usage_panel(n: &str, cx: &VisualTestAppContext, tab: &Entity<AgentTab>, names: &[&str]) {
    // Over its button, beside the model pill (your word, 2026-11-21).
    let side = part(cx, tab, n, "usage");
    let button = part(cx, tab, n, "usage-button");
    assert!(side.bottom() <= button.top(), "{n}: over its button");
    let spots: Vec<Bounds<Pixels>> = names
        .iter()
        .map(|name| {
            cx.read(|cx| {
                tab.read(cx)
                    .shot_menu_row(&format!("Usage \u{25b8} {name}"))
            })
            .unwrap_or_else(|| panic!("{n}: no usage row {name}"))
        })
        .collect();
    assert!(spots.iter().all(|r| inside(*r, side)), "{n}: {spots:?}");
    assert!(
        spots.windows(2).all(|w| w[0].bottom() <= w[1].top()),
        "{n}: in order {spots:?}"
    );
}

/// §5, Claude: `View Usage ▸` opens the panel beside the menu: each limit's name, `N% left` with
/// its ring, and `Resets …` in Claude's own words. Opening reads nothing from the screen.
pub(super) fn agent_box_usage_claude() {
    model_scene(
        "agent-box-usage-claude",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| {
                t.shot_usage(claude_usage(), Vec::new(), cx)
            });
            open_usage(n, cx, window, tab);
            assert_eq!(
                usage_rows_of(cx, tab),
                [
                    limit_row(
                        "Current session",
                        Some(100),
                        Some("Resets Nov 17 at 8:10pm"),
                        None
                    ),
                    limit_row(
                        "Current week (all models)",
                        Some(63),
                        Some("Resets Nov 22 at 10pm"),
                        None
                    ),
                ],
                "{n}"
            );
            assert_usage_panel(
                n,
                cx,
                tab,
                &["Current session", "Current week (all models)"],
            );
            assert!(
                written(cx, tab).is_empty(),
                "{n}: nothing sent to the agent"
            );
            // The pointer leaving the button and its panel closes it.
            let button = part(cx, tab, n, "usage-button");
            let away = gpui::point(button.center().x, px(40.));
            cx.simulate_mouse_move(window, away, None, Modifiers::none());
            cx.advance_clock(fuxx_ui::components::hover_delay::CLOSE_GRACE);
            cx.run_until_parked();
            assert_eq!(menu(cx, tab), None, "{n}: leaving closes it");
            // And the panel is back for the shot.
            open_usage(n, cx, window, tab);
            assert_usage_panel(n, cx, tab, &["Current session"]);
        },
    );
}

/// §5, agy: two groups, each named, each limit with its ring; a reset moment counts down.
pub(super) fn agent_box_usage_agy() {
    box_scene(
        "agent-box-usage-agy",
        &AGY,
        start(None, Some("example-pro-high")),
        Lookup::Ready(agy_example_catalog()),
        |n, cx, window, tab| {
            let at = |secs: i64| Some(Reset::At((fuxx_base::clock::now_unix() as i64) + secs + 30));
            let read = |name: &str, left: u8, resets| UsageLimit::Read {
                name: name.into(),
                left_pct: left,
                resets,
            };
            let found = Lookup::Ready(vec![
                UsageGroup {
                    name: "Example Pro".into(),
                    about: None,
                    limits: vec![
                        read("5 hour", 23, at(2 * 3600 + 5 * 60)),
                        read("Weekly", 78, at(3 * 86_400 + 16 * 3600)),
                    ],
                },
                UsageGroup {
                    name: "Example Flash".into(),
                    about: None,
                    limits: vec![read("Daily", 100, at(59 * 60)), read("Weekly", 0, None)],
                },
            ]);
            feed(cx, tab, |t, cx| t.shot_usage(found, Vec::new(), cx));
            open_usage(n, cx, window, tab);
            assert_eq!(
                usage_rows_of(cx, tab),
                [
                    UsageRow::Heading("Example Pro".into()),
                    limit_row("5 hour", Some(23), Some("Resets in 2h 5m"), None),
                    limit_row("Weekly", Some(78), Some("Resets in 3d 16h"), None),
                    UsageRow::Heading("Example Flash".into()),
                    limit_row("Daily", Some(100), Some("Resets in 59m"), None),
                    limit_row("Weekly", Some(0), None, None),
                ],
                "{n}"
            );
            let side = part(cx, tab, n, "usage");
            assert!(
                side.right() <= px(DIMS.0),
                "{n}: the panel is on screen {side:?}"
            );
        },
    );
}

/// While the reading is made the panel says `Checking…`; opening asks for it (the scene tab runs
/// no process: it marks the reading loading).
pub(super) fn agent_box_usage_checking() {
    model_scene(
        "agent-box-usage-checking",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_usage_lookup(cx)),
                None,
                "{n}"
            );
            open_usage(n, cx, window, tab);
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_usage_lookup(cx)),
                Some(Lookup::Loading),
                "{n}: opening asked"
            );
            assert_eq!(
                usage_rows_of(cx, tab),
                [UsageRow::Quiet(CHECKING.into())],
                "{n}"
            );
            // The answer fills the panel in (no reopening).
            feed(cx, tab, |t, cx| {
                t.shot_usage(claude_usage(), Vec::new(), cx)
            });
            let _ = frame_fresh(cx, window);
            assert_eq!(usage_rows_of(cx, tab).len(), 2, "{n}");
            // A later reading that failed keeps the numbers it had (M11ap: they never blank out;
            // the status bar's popover says "Couldn't refresh").
            feed(cx, tab, |t, cx| {
                t.shot_usage(Lookup::Failed("exit 1".into()), Vec::new(), cx)
            });
            let _ = frame_fresh(cx, window);
            let rows = usage_rows_of(cx, tab);
            assert_eq!(rows.len(), 3, "{n}: kept, and said to be old");
            assert_eq!(
                rows[2],
                UsageRow::Quiet("Couldn't refresh \u{b7} updated just now".into()),
                "{n}"
            );
            // And the shot is of it reading again: the numbers stay (M11ap), not "Checking…".
            feed(cx, tab, |t, cx| {
                t.shot_usage(Lookup::Loading, Vec::new(), cx)
            });
            let _ = frame_fresh(cx, window);
            assert_eq!(usage_rows_of(cx, tab).len(), 2, "{n}: kept while it reads");
        },
    );
}

/// A line fuxx couldn't read is shown as the agent wrote it, beside the limits it could.
pub(super) fn agent_box_usage_text_line() {
    model_scene(
        "agent-box-usage-text-line",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            let found = Lookup::Ready(vec![UsageGroup {
                name: String::new(),
                about: None,
                limits: vec![
                    claude_limit("Current session", 87, "Nov 17 at 8:10pm"),
                    UsageLimit::Text("Extra usage: off".into()),
                ],
            }]);
            feed(cx, tab, |t, cx| t.shot_usage(found, Vec::new(), cx));
            open_usage(n, cx, window, tab);
            assert_eq!(
                usage_rows_of(cx, tab),
                [
                    limit_row(
                        "Current session",
                        Some(87),
                        Some("Resets Nov 17 at 8:10pm"),
                        None
                    ),
                    UsageRow::Text("Extra usage: off".into()),
                ],
                "{n}"
            );
        },
    );
}

/// A limit the agent says is close: the model chip carries a warning dot, the limit says
/// `Close to limit`; when it is back to fine the dot goes (the state comes in as the agent's
/// own `rate_limit_event`).
pub(super) fn agent_box_usage_limit_close() {
    model_scene(
        "agent-box-usage-limit-close",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            let said = |state| {
                vec![Event::RateLimit(RateLimit {
                    limit: "Current session".into(),
                    state,
                    resets_at: None,
                    used_pct: None,
                })]
            };
            let warning =
                |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_box(cx).limit_warning);
            feed(cx, tab, |t, cx| {
                t.shot_usage(claude_usage(), Vec::new(), cx)
            });
            let _ = frame_fresh(cx, window);
            assert!(!warning(cx), "{n}: fine: no dot");
            assert!(
                cx.read(|cx| tab.read(cx).shot_part("limit-warning"))
                    .is_none(),
                "{n}"
            );
            feed(cx, tab, |t, cx| t.shot_feed(said(LimitState::Close), cx));
            let _ = frame_fresh(cx, window);
            assert!(warning(cx), "{n}: close: the dot");
            // On the usage button, where usage is now (beside the model pill).
            let chip = part(cx, tab, n, "usage-button");
            let dot = part(cx, tab, n, "limit-warning");
            assert!(inside(dot, chip), "{n}: on the button {dot:?} {chip:?}");
            assert!(
                chip.left() >= part(cx, tab, n, "model").right(),
                "{n}: the button after the model pill"
            );
            // Back to fine.
            feed(cx, tab, |t, cx| t.shot_feed(said(LimitState::Fine), cx));
            assert!(!warning(cx), "{n}: fine again");
            feed(cx, tab, |t, cx| t.shot_feed(said(LimitState::Close), cx));
            open_usage(n, cx, window, tab);
            assert_eq!(
                usage_rows_of(cx, tab)[0],
                limit_row(
                    "Current session",
                    Some(100),
                    Some("Resets Nov 17 at 8:10pm"),
                    Some("Close to limit")
                ),
                "{n}"
            );
            // Reached, with its moment: the line says when.
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::RateLimit(RateLimit {
                        limit: "Current session".into(),
                        state: LimitState::Reached,
                        resets_at: Some((fuxx_base::clock::now_unix() as i64) + 3600),
                        used_pct: None,
                    })],
                    cx,
                )
            });
            let _ = frame_fresh(cx, window);
            let UsageRow::Limit {
                note: Some(note), ..
            } = &usage_rows_of(cx, tab)[0]
            else {
                panic!("{n}: a note under the limit");
            };
            assert!(
                note.starts_with("Limit reached \u{b7} resets "),
                "{n}: {note}"
            );
            // Leave it close for the shot.
            feed(cx, tab, |t, cx| t.shot_feed(said(LimitState::Close), cx));
            let _ = frame_fresh(cx, window);
        },
    );
}

/// Opening the panel again within a minute starts no new reading (and shows the one it has).
pub(super) fn agent_box_usage_cached() {
    model_scene(
        "agent-box-usage-cached",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| {
                t.shot_usage(claude_usage(), Vec::new(), cx)
            });
            let ready = Some(claude_usage());
            for round in 0..2 {
                open_usage(n, cx, window, tab);
                assert_eq!(
                    cx.read(|cx| tab.read(cx).shot_usage_lookup(cx)),
                    ready,
                    "{n}: round {round}: no new reading was begun"
                );
                assert_eq!(usage_rows_of(cx, tab).len(), 2, "{n}");
                feed(cx, tab, |t, cx| t.close_menu(cx));
            }
            // A minute on, the reading is stale (a reopening would read again) but the open
            // panel keeps its numbers, not `Checking…`.
            open_usage(n, cx, window, tab);
            feed(cx, tab, |t, cx| t.shot_age_usage(61, cx));
            let _ = frame_fresh(cx, window);
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_usage_lookup(cx)),
                None,
                "{n}: stale"
            );
            assert_eq!(usage_rows_of(cx, tab).len(), 2, "{n}: the numbers stay");
        },
    );
}

/// A model with no efforts, picked mid-turn, shows none in the menu (not the last model's).
pub(super) fn agent_box_model_waiting_no_efforts() {
    model_scene(
        "agent-box-model-waiting-no-efforts",
        Lookup::Ready(model_catalog()),
        |n, cx, window, tab| {
            feed(cx, tab, |t, cx| t.send("Fix notes.txt".into(), cx));
            click_model_chip(n, cx, window, tab);
            click_row(n, cx, window, tab, "Claude Tiny");
            assert_eq!(
                cx.read(|cx| tab.read(cx).waiting_change().cloned()),
                Some(Change::Model {
                    id: "tiny".into(),
                    effort: None
                }),
                "{n}"
            );
            click_model_chip(n, cx, window, tab);
            let rows = model_rows_of(cx, tab);
            assert!(
                matches!(
                    &rows[3],
                    ModelRow::Model {
                        current: true,
                        effort: None,
                        ..
                    }
                ),
                "{n}: Tiny is current with no effort: {rows:?}"
            );
        },
    );
}

// ---- The branch chip (Task 7) ----

/// §3: `⑂ master ▾` beside `📁 my-app ▾` when the folder is in a repo; no chip when it isn't.
pub(super) fn agent_box_branch() {
    layout_scene("agent-box-branch", |n, cx, window, tab| {
        // A folder that isn't in a repo: no chip.
        let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
        assert_eq!(texts.branch, None, "{n}: no branch, no chip");
        feed(cx, tab, |t, cx| t.shot_place(folder("my-app"), None, cx));
        let _ = frame_fresh(cx, window);
        assert_eq!(
            cx.read(|cx| tab.read(cx).shot_part("branch")),
            None,
            "{n}: no chip is drawn"
        );

        feed(cx, tab, |t, cx| {
            t.shot_place(folder("my-app"), Some("master".into()), cx)
        });
        let _ = frame_fresh(cx, window);
        let texts = cx.read(|cx| tab.read(cx).shot_box(cx));
        assert_eq!(texts.branch.as_deref(), Some("master"), "{n}");
        assert_eq!(texts.folder, "my-app", "{n}");
        let (folder_chip, chip) = (part(cx, tab, n, "folder"), part(cx, tab, n, "branch"));
        assert!(
            chip.left() >= folder_chip.right(),
            "{n}: beside the folder chip, after it"
        );
        assert!(
            (chip.center().y - folder_chip.center().y).abs() < px(1.),
            "{n}: on the folder chip's row"
        );
    });
}

/// A click on the chip asks the Workspace to open its branch switcher on the box's folder; the
/// agent's process is not started again.
pub(super) fn agent_box_branch_opens_switcher() {
    use crate::workspace::Workspace;

    let n = "agent-box-branch-opens-switcher";
    let Some(git) = fuxx_git::run::find_git() else {
        println!("ui-shots: {n} skipped (no git on this Mac)");
        return;
    };
    let base = fuxx_base::test_temp::dir("fuxx-ui-shots-box-branch");
    let _ = std::fs::remove_dir_all(&base);
    let repo = base.join("my-app");
    std::fs::create_dir_all(&repo).expect("make the repo");
    let run = |args: &[&str]| super::branch::scratch_git(&git, &repo, args);
    run(&["init", "-q", "-b", "master"]);
    std::fs::write(repo.join("a.txt"), "a\n").unwrap();
    run(&["add", "."]);
    run(&["commit", "-q", "-m", "one"]);

    let theme = shot_theme("Catppuccin Mocha");
    type WsSlot = Rc<RefCell<Option<Entity<Workspace>>>>;
    let slot: WsSlot = Rc::default();
    let keep = slot.clone();
    let at = repo.clone();
    render_with(
        &theme,
        size(px(900.), px(560.)),
        move |window, cx| {
            install_shot(theme, cx);
            cx.bind_keys(crate::key_bindings());
            let ws = cx.new(|cx| {
                let mut ws = Workspace::for_shots(window, cx);
                let project = std::path::Path::new("/Users/me/code/api");
                ws.open_shot_session("api", project, super::SHELL_TEXT, None, window, cx);
                let pane = ws.model.focused_pane().expect("a pane");
                ws.model
                    .add_tab(
                        pane,
                        crate::agent_tab::tab_item::AgentData {
                            provider: "claude".into(),
                            cwd: at.clone(),
                            conversation: None,
                            mode: None,
                            title: None,
                            model: None,
                            effort: None,
                            classic: None,
                            account: None,
                            handle: None,
                            renamed: None,
                            worked: None,
                        }
                        .boxed(),
                    )
                    .expect("an agent tab");
                ws.sync();
                ws
            });
            *keep.borrow_mut() = Some(ws.clone());
            ws.into()
        },
        move |cx, window| {
            let ws = slot.borrow().clone().expect("the workspace");
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            let tab = cx.read(|cx| {
                let ws = ws.read(cx);
                let id = ws.model.focused_tab().expect("a tab");
                ws.agents.slot(id).expect("its view").view.clone()
            });
            feed(cx, &tab, |t, cx| t.shot_history(Vec::new(), cx));
            feed(cx, &tab, |t, cx| {
                t.shot_place(repo.clone(), Some("master".into()), cx)
            });
            let _ = frame_fresh(cx, window);
            let argv_before = argv(cx, &tab);
            assert!(!argv_before.is_empty(), "{n}: it would start the agent");
            assert!(
                cx.read(|cx| ws
                    .read(cx)
                    .overlay
                    .get::<gpui::Entity<crate::branch_switcher::BranchSwitcher>>()
                    .is_none()),
                "{n}: closed to begin with"
            );

            let chip = part(cx, &tab, n, "branch");
            cx.simulate_click(window, chip.center(), Modifiers::none());
            cx.run_until_parked();
            let _ = frame_fresh(cx, window);
            let switcher = cx
                .read(|cx| {
                    ws.read(cx)
                        .overlay
                        .get::<gpui::Entity<crate::branch_switcher::BranchSwitcher>>()
                        .cloned()
                })
                .unwrap_or_else(|| panic!("{n}: the chip opens the switcher"));
            assert!(
                super::branch::settle_until(cx, window, 10, |cx| cx.read(|cx| switcher
                    .read(cx)
                    .repo_name()
                    .as_deref()
                    == Some("my-app"))),
                "{n}: it is on the box's folder: {}",
                cx.read(|cx| format!("{:?}", switcher.read(cx).repo_name()))
            );
            assert_eq!(
                argv(cx, &tab),
                argv_before,
                "{n}: the agent did not restart"
            );
            assert_eq!(tab_cwd(cx, &tab), repo, "{n}: and is where it was");
            slot.borrow_mut().take();
        },
    );
    let _ = std::fs::remove_dir_all(&base);
    println!("ui-shots: {n} ok");
}

// ---- The `/` menu (Task 12) ----

/// The files the `/` list is made of: the box's, the composer it follows, the catalog it lists,
/// the list's name cells and fuzzy match, and the providers that say which commands are the
/// box's own.
const SLASH: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx/src/agent_catalog.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx/src/palette.rs",
    "crates/fuxx-text/src/fuzzy.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
];

/// A made-up list of commands, skills and sub-agents, with the model that has efforts.
pub(super) fn slash_catalog() -> Catalog {
    use fuxx_agent::providers::{AgentCommand, CommandKind};
    let item = |name: &str, about: &str, kind: CommandKind| AgentCommand {
        name: name.into(),
        about: about.into(),
        kind,
        aliases: Vec::new(),
    };
    let command = |name: &str, about: &str| item(name, about, CommandKind::Command);
    let commands = vec![
        command("help", "Show what can be done here"),
        command("clear", "Start over with an empty conversation"),
        command("compact", "Shrink the conversation to a summary"),
        command("export", "Write the conversation out to a file"),
        command("model", "Choose the model"),
        command("effort", "Choose how hard the model thinks"),
        command("usage", "Show how much of the limits is left"),
        item(
            "example-skill",
            "A made-up skill that tidies the notes",
            CommandKind::Skill,
        ),
        item(
            "example-review",
            "A made-up skill that reviews a change",
            CommandKind::Skill,
        ),
        item(
            "example-agent",
            "A made-up sub-agent that looks things up",
            CommandKind::Agent,
        ),
    ];
    Catalog {
        commands,
        ..example_catalog()
    }
}

/// The fuxx section Claude's `/` list opens with (M11ay), loading or not.
const FUXX_ROWS: [&str; 11] = [
    "fuxx",
    "/model",
    "/effort",
    "/usage",
    "/plan",
    "/mode",
    "/new",
    "/clear",
    "/compact",
    "/rename",
    "/flying-fuxx",
];

/// A scene of the `/` list: Claude on `example-5`, the made-up list read.
fn slash_scene(
    name: &str,
    act: impl Fn(&str, &mut VisualTestAppContext, AnyWindowHandle, &Entity<AgentTab>) + Clone + 'static,
) {
    box_scene(
        name,
        &CLAUDE,
        example_start(),
        Lookup::Ready(slash_catalog()),
        act,
    );
}

/// Type `text` into the box (real input), and draw what it opened.
pub(super) fn type_in_box(cx: &mut VisualTestAppContext, window: AnyWindowHandle, text: &str) {
    cx.simulate_input(window, text);
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

/// Press `keys` (real keystrokes), and draw what changed.
pub(super) fn press(cx: &mut VisualTestAppContext, window: AnyWindowHandle, keys: &str) {
    cx.simulate_keystrokes(window, keys);
    cx.run_until_parked();
    let _ = frame_fresh(cx, window);
}

pub(super) fn box_text(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> String {
    cx.read(|cx| tab.read(cx).shot_composer().read(cx).text().to_string())
}

pub(super) fn slash_rows_of(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<SlashRow> {
    cx.read(|cx| tab.read(cx).shot_slash_rows(cx))
}

fn slash_state(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<(String, usize)> {
    cx.read(|cx| tab.read(cx).shot_slash())
}

/// The names of the `/` list's rows as `Heading` or `/name`, in order.
fn slash_names(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    let commands = slash_catalog().commands;
    slash_rows_of(cx, tab)
        .iter()
        .map(|row| match row {
            SlashRow::Heading(section) => section.heading().to_string(),
            SlashRow::Shared { which, .. } => format!("/{}", which.name()),
            SlashRow::Item { ix, .. } => format!("/{}", commands[*ix].name),
        })
        .collect()
}

fn nothing_sent(n: &str, cx: &VisualTestAppContext, tab: &Entity<AgentTab>) {
    assert!(
        written(cx, tab).iter().all(|l| l["type"] != "user"),
        "{n}: no message was written: {:?}",
        written(cx, tab)
    );
    assert_eq!(said(cx, tab), Vec::<String>::new(), "{n}: nothing said");
}

/// §9: a `/` at the start of the box opens a list over it, grouped (Commands, Skills, Agents),
/// each row a name and its one line; the first is selected; ↑ ↓ move (and stop at the ends);
/// nothing is sent. While the list loads it says `Loading…`, and `Couldn't read the list` when
/// it could not be read: no list is made up.
pub(super) fn agent_box_slash() {
    box_scene(
        "agent-box-slash",
        &CLAUDE,
        example_start(),
        Lookup::Loading,
        |n, cx, window, tab| {
            type_in_box(cx, window, "/");
            assert_eq!(slash_state(cx, tab), Some((String::new(), 0)), "{n}");
            // M11ay: fuxx's own commands while the agent's load.
            assert_eq!(
                slash_names(cx, tab),
                FUXX_ROWS,
                "{n}: fuxx's own while it loads"
            );
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_slash_note(cx)),
                Some("Loading\u{2026}"),
                "{n}"
            );
            nothing_sent(n, cx, tab);
            feed(cx, tab, |t, cx| {
                t.shot_catalog(Lookup::Failed("it ended".into()), cx)
            });
            let _ = frame_fresh(cx, window);
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_slash_note(cx)),
                Some("Couldn't read the list"),
                "{n}"
            );
            assert_eq!(slash_names(cx, tab), FUXX_ROWS, "{n}: no made-up list");
            // (Return on a list that couldn't be read sends: agent-box-slash-failed-return-sends.)
            feed(cx, tab, |t, cx| {
                t.shot_catalog(Lookup::Ready(slash_catalog()), cx)
            });
            let _ = frame_fresh(cx, window);
            // The agent's commands that are fuxx's own are hidden (M11ay).
            let mut all = FUXX_ROWS.to_vec();
            all.extend([
                "Commands",
                "/help",
                "/export",
                "Skills",
                "/example-skill",
                "/example-review",
                "Agents",
                "/example-agent",
            ]);
            assert_eq!(slash_names(cx, tab), all, "{n}");
            assert_eq!(cx.read(|cx| tab.read(cx).shot_slash_note(cx)), None, "{n}");
            // Drawn over the box, inside the window, rows top to bottom, in the list's panel.
            let list = part(cx, tab, n, "slash");
            let folder = part(cx, tab, n, "folder");
            assert!(list.bottom() <= folder.top(), "{n}: above the box {list:?}");
            let row = |cx: &VisualTestAppContext, i: usize| {
                cx.read(|cx| tab.read(cx).shot_slash_row(i))
                    .unwrap_or_else(|| panic!("{n}: row {i} was never drawn"))
            };
            let spots: Vec<_> = (0..13).map(|i| row(cx, i)).collect();
            assert!(
                spots.windows(2).all(|w| w[0].bottom() <= w[1].top()),
                "{n}: top to bottom"
            );
            assert!(inside(spots[0], list), "{n}: in the panel");
            // ↓ and ↑ move the selection and stop at the ends.
            press(cx, window, "down down");
            assert_eq!(slash_state(cx, tab), Some((String::new(), 2)), "{n}");
            press(cx, window, "up");
            assert_eq!(slash_state(cx, tab), Some((String::new(), 1)), "{n}");
            press(cx, window, "up up up");
            assert_eq!(slash_state(cx, tab), Some((String::new(), 0)), "{n}");
            // The last: 14 since M11bf's `/rename`.
            press(cx, window, &["down"; 16].join(" "));
            assert_eq!(
                slash_state(cx, tab),
                Some((String::new(), 14)),
                "{n}: the last"
            );
            press(cx, window, &["up"; 14].join(" "));
            assert_eq!(slash_state(cx, tab), Some((String::new(), 0)), "{n}");
            press(cx, window, "down down");
            assert_eq!(box_text(cx, tab), "/", "{n}: the keys moved no caret");
            nothing_sent(n, cx, tab);
        },
    );
}

/// R10: Return blocks only while the `/` list loads; one that couldn't be read is no list to
/// pick from, so Return sends the line as typed (a `/command` Claude may know; not one of fuxx's own).
pub(super) fn agent_box_slash_failed_return_sends() {
    box_scene(
        "agent-box-slash-failed-return-sends",
        &CLAUDE,
        example_start(),
        Lookup::Loading,
        |n, cx, window, tab| {
            type_in_box(cx, window, "/help");
            press(cx, window, "enter");
            assert_eq!(box_text(cx, tab), "/help", "{n}: kept while it loads");
            nothing_sent(n, cx, tab);
            feed(cx, tab, |t, cx| {
                t.shot_catalog(Lookup::Failed("it ended".into()), cx)
            });
            let _ = frame_fresh(cx, window);
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_slash_note(cx)),
                Some("Couldn't read the list"),
                "{n}"
            );
            press(cx, window, "enter");
            assert_eq!(said(cx, tab), ["/help"], "{n}: sent");
            assert_eq!(box_text(cx, tab), "", "{n}: the box is empty");
            assert_eq!(last_user(cx, tab)["message"]["content"], "/help", "{n}");
        },
    );
}

/// §9: the list filters as you type (fuzzy; a group with no match has no heading; the matched
/// letters are marked); Esc closes it and it stays closed until the `/` word is left.
pub(super) fn agent_box_slash_filtered() {
    slash_scene("agent-box-slash-filtered", |n, cx, window, tab| {
        type_in_box(cx, window, "/ex");
        assert_eq!(
            slash_names(cx, tab),
            [
                "Commands",
                "/export",
                "Skills",
                "/example-skill",
                "/example-review",
                "Agents",
                "/example-agent"
            ],
            "{n}"
        );
        assert_eq!(slash_state(cx, tab), Some(("ex".into(), 0)), "{n}");
        // Narrower: the group with nothing left has no heading.
        type_in_box(cx, window, "a");
        assert_eq!(
            slash_names(cx, tab),
            [
                "Skills",
                "/example-skill",
                "/example-review",
                "Agents",
                "/example-agent"
            ],
            "{n}"
        );
        type_in_box(cx, window, "zz");
        assert_eq!(slash_names(cx, tab), Vec::<String>::new(), "{n}");
        assert_eq!(
            cx.read(|cx| tab.read(cx).shot_slash_note(cx)),
            Some("No command matches"),
            "{n}"
        );
        // Esc closes it (stopping nothing) and keeps it closed while typing on.
        press(cx, window, "escape");
        assert_eq!(slash_state(cx, tab), None, "{n}: Esc closed it");
        assert_eq!(box_text(cx, tab), "/exazz", "{n}: the text stays");
        cx.read(|cx| assert_eq!(tab.read(cx).shot_stop_label(), None, "{n}: nothing stopped"));
        press(cx, window, "backspace");
        assert_eq!(slash_state(cx, tab), None, "{n}: still closed");
        // Out of the word and back: it opens again.
        press(
            cx,
            window,
            "backspace backspace backspace backspace backspace backspace",
        );
        assert_eq!(box_text(cx, tab), "", "{n}");
        type_in_box(cx, window, "/ex");
        assert_eq!(
            slash_state(cx, tab),
            Some(("ex".into(), 0)),
            "{n}: opens again"
        );
        press(cx, window, "down");
        assert_eq!(slash_state(cx, tab), Some(("ex".into(), 1)), "{n}");
        // A `/` that isn't at the start opens nothing.
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.set_text("fix /ex".into(), cx))
        });
        let _ = frame_fresh(cx, window);
        assert_eq!(slash_state(cx, tab), None, "{n}: not at the start");
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.set_text(String::new(), cx))
        });
        type_in_box(cx, window, "/ex");
        press(cx, window, "down");
        assert_eq!(slash_state(cx, tab), Some(("ex".into(), 1)), "{n}");
        nothing_sent(n, cx, tab);
    });
}

/// §9: Return picks the selected command (`/name ` goes in the box and nothing is sent), and
/// Return again on the complete line sends it as text. Tab completes the selected row as text.
pub(super) fn agent_box_slash_tab_completes() {
    slash_scene("agent-box-slash-tab-completes", |n, cx, window, tab| {
        // Return picks; the next Return sends the line as text, as it always did.
        type_in_box(cx, window, "/help");
        assert_eq!(slash_names(cx, tab), ["Commands", "/help"], "{n}");
        press(cx, window, "enter");
        assert_eq!(box_text(cx, tab), "/help ", "{n}: picked");
        assert_eq!(slash_state(cx, tab), None, "{n}: closed");
        nothing_sent(n, cx, tab);
        press(cx, window, "enter");
        let sent = last_user(cx, tab);
        assert_eq!(
            sent["message"]["content"].as_str().map(str::trim),
            Some("/help"),
            "{n}: sent as text {sent}"
        );
        assert_eq!(box_text(cx, tab), "", "{n}: the box is clear");
        let sent_lines = written(cx, tab).len();
        // A caret past the first word is out of the list.
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.set_text("/co now".into(), cx))
        });
        let _ = frame_fresh(cx, window);
        assert_eq!(
            slash_state(cx, tab),
            None,
            "{n}: the caret is past the word"
        );
        feed(cx, tab, |t, cx| {
            t.shot_composer()
                .update(cx, |c, cx| c.set_text(String::new(), cx))
        });
        // Tab completes the selected row, not the first.
        type_in_box(cx, window, "/c");
        assert_eq!(slash_names(cx, tab), ["fuxx", "/clear", "/compact"], "{n}");
        press(cx, window, "down");
        press(cx, window, "tab");
        assert_eq!(box_text(cx, tab), "/compact ", "{n}: completed");
        assert_eq!(slash_state(cx, tab), None, "{n}: closed");
        assert_eq!(written(cx, tab).len(), sent_lines, "{n}: Tab sends nothing");
    });
}

/// §9: `/usage`, `/model` and `/effort` open the box's own menus (View Usage, the model list,
/// the running model's efforts) and clear the box: picked from the list, or typed whole and sent.
/// None writes a message.
pub(super) fn agent_box_slash_usage_opens_menu() {
    slash_scene("agent-box-slash-usage-opens-menu", |n, cx, window, tab| {
        feed(cx, tab, |t, cx| {
            t.shot_usage(claude_usage(), Vec::new(), cx)
        });
        let model = |efforts_of| Some(BoxMenu::Model { efforts_of });
        // Picked from the list.
        type_in_box(cx, window, "/model");
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), model(None), "{n}: the model menu");
        assert_eq!(box_text(cx, tab), "", "{n}: the box is clear");
        assert_eq!(slash_state(cx, tab), None, "{n}");
        press(cx, window, "escape");
        assert_eq!(menu(cx, tab), None, "{n}");
        type_in_box(cx, window, "/effort");
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), model(Some(0)), "{n}: the efforts");
        assert!(
            effort_row(cx, tab, "High").is_some(),
            "{n}: its efforts are drawn"
        );
        press(cx, window, "escape");
        // Typed whole and sent (the list is dismissed).
        type_in_box(cx, window, "/effort");
        press(cx, window, "escape");
        press(cx, window, "enter");
        assert_eq!(
            menu(cx, tab),
            model(Some(0)),
            "{n}: sent, it opens the menu"
        );
        assert_eq!(box_text(cx, tab), "", "{n}");
        press(cx, window, "escape");
        // `/usage` with a space (completed by Tab), then Return.
        type_in_box(cx, window, "/us");
        press(cx, window, "tab");
        assert_eq!(box_text(cx, tab), "/usage ", "{n}");
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), Some(BoxMenu::Usage), "{n}: the usage panel");
        assert_eq!(box_text(cx, tab), "", "{n}");
        nothing_sent(n, cx, tab);
        // A command with something after it is not one of these: it goes as text.
        press(cx, window, "escape");
        type_in_box(cx, window, "/usage now");
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), None, "{n}: not the menu");
        assert_eq!(
            last_user(cx, tab)["message"]["content"].as_str(),
            Some("/usage now"),
            "{n}"
        );
        // Picked with the caret inside the first word of a longer line: the name goes in as
        // text, the rest stays, and no menu opens.
        press(cx, window, "escape");
        type_in_box(cx, window, "/model x");
        press(cx, window, "left left left left left");
        assert_eq!(
            slash_state(cx, tab).map(|(q, _)| q),
            Some("mo".into()),
            "{n}: the list follows the caret"
        );
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), None, "{n}: no menu for a longer line");
        assert_eq!(box_text(cx, tab), "/model x", "{n}: the rest stays");
        press(cx, window, "cmd-a backspace");
        // Left for the shot: View Usage, from the list.
        type_in_box(cx, window, "/usage");
        press(cx, window, "enter");
        assert_eq!(menu(cx, tab), Some(BoxMenu::Usage), "{n}");
        assert_eq!(box_text(cx, tab), "", "{n}");
    });
}

/// A made-up list for the `@` menu: the commands, two sub-agents and three skills.
fn at_catalog() -> Catalog {
    use fuxx_agent::providers::{AgentCommand, CommandKind};
    let item = |name: &str, about: &str, kind: CommandKind| AgentCommand {
        name: name.into(),
        about: about.into(),
        kind,
        aliases: Vec::new(),
    };
    Catalog {
        commands: vec![
            item("clear", "Start over", CommandKind::Command),
            item(
                "example-researcher",
                "A made-up sub-agent that looks things up",
                CommandKind::Agent,
            ),
            item(
                "example-reviewer",
                "A made-up sub-agent that reads a change",
                CommandKind::Agent,
            ),
            item(
                "example-release",
                "A made-up skill that cuts a release",
                CommandKind::Skill,
            ),
            item(
                "example-refactor",
                "A made-up skill that tidies a module",
                CommandKind::Skill,
            ),
            item(
                "example-rebase",
                "A made-up skill that replays commits",
                CommandKind::Skill,
            ),
            item(
                "example-notes",
                "A made-up skill that files the notes",
                CommandKind::Skill,
            ),
        ],
        ..example_catalog()
    }
}

pub(super) fn at_rows_of(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<AtRow> {
    cx.read(|cx| tab.read(cx).shot_at_rows(cx))
}

/// The `@` list's rows as `Heading`, a file's path or `@name`, in order.
fn at_names(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Vec<String> {
    let commands = at_catalog().commands;
    let hits = cx.read(|cx| tab.read(cx).shot_at_paths());
    at_rows_of(cx, tab)
        .iter()
        .map(|row| match row {
            AtRow::Heading(h) => h.to_string(),
            AtRow::File(i) => hits[*i].clone(),
            AtRow::Named { ix, .. } => format!("@{}", commands[*ix].name),
            AtRow::Tabs => "@tab:".to_string(),
            AtRow::Tab { ix, .. } => format!("tab {ix}"),
        })
        .collect()
}

/// Open the `@` list over `paths` for `query`, and wait for the files to be ranked.
pub(super) fn open_at_list(
    n: &str,
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    paths: &[&str],
    query: &str,
) {
    let paths: Vec<String> = paths.iter().map(|p| p.to_string()).collect();
    let query = query.to_string();
    feed(cx, tab, |t, cx| {
        t.shot_at(example_start().cwd, paths, &query, cx)
    });
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while cx.read(|cx| tab.read(cx).at_hits()) == 0 {
        assert!(
            std::time::Instant::now() < until,
            "{n}: the files were never ranked"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        cx.run_until_parked();
    }
    let _ = frame_fresh(cx, window);
}

/// §10: `@` opens the file picker with sections: Files (as before), Agents (the sub-agents) and
/// Skills; a section with nothing is left out. A file inserts its path; an agent or skill inserts
/// `@name `; nothing is sent. While the agent's list loads (or could not be read) the files work
/// and the agents and skills say so: none is made up.
pub(super) fn agent_box_at_sections() {
    const FILES: [&str; 5] = [
        "README.md",
        "src/rsvp.ts",
        "src/rsvp_dates.ts",
        "test/rsvp.test.ts",
        "package.json",
    ];
    box_scene(
        "agent-box-at-sections",
        &CLAUDE,
        example_start(),
        Lookup::Loading,
        |n, cx, window, tab| {
            // Loading: the files are there, the agents and skills say Loading.
            open_at_list(n, cx, window, tab, &FILES, "rsvp");
            assert_eq!(
                at_names(cx, tab),
                [
                    "Files",
                    "src/rsvp.ts",
                    "src/rsvp_dates.ts",
                    "test/rsvp.test.ts"
                ],
                "{n}: files only, no made-up list"
            );
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_note(cx)),
                Some("Loading\u{2026}"),
                "{n}"
            );
            feed(cx, tab, |t, cx| {
                t.shot_catalog(Lookup::Failed("it ended".into()), cx)
            });
            let _ = frame_fresh(cx, window);
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_note(cx)),
                Some("Couldn't read the list"),
                "{n}"
            );
            assert_eq!(at_names(cx, tab).len(), 4, "{n}: files still work");
            // Ready: the sections, in order.
            feed(cx, tab, |t, cx| {
                t.shot_catalog(Lookup::Ready(at_catalog()), cx)
            });
            open_at_list(n, cx, window, tab, &FILES, "re");
            assert_eq!(cx.read(|cx| tab.read(cx).shot_at_note(cx)), None, "{n}");
            let names = at_names(cx, tab);
            assert_eq!(names.first().map(String::as_str), Some("Files"), "{n}");
            let at_agents = names.iter().position(|r| r == "Agents").expect("Agents");
            let at_skills = names.iter().position(|r| r == "Skills").expect("Skills");
            assert!(at_agents > 1 && at_skills > at_agents, "{n}: {names:?}");
            assert!(
                names[at_agents + 1..at_skills]
                    .iter()
                    .all(|r| r.starts_with("@example-re")),
                "{n}: {names:?}"
            );
            // Drawn: the panel is above the box, its rows top to bottom.
            let list = part(cx, tab, n, "at");
            let folder = part(cx, tab, n, "folder");
            assert!(list.bottom() <= folder.top(), "{n}: above the box {list:?}");
            // Picking a file inserts its path.
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_selected()),
                Some(0),
                "{n}"
            );
            let second = format!("{} ", names[2]);
            press(cx, window, "down enter");
            assert_eq!(box_text(cx, tab), second, "{n}: the second file's path");
            nothing_sent(n, cx, tab);
            // Picking an agent inserts `@name `: down past the files, to the first agent.
            open_at_list(n, cx, window, tab, &FILES, "re");
            let files = names[1..at_agents].len();
            let keys = vec!["down"; files].join(" ");
            press(cx, window, &keys);
            press(cx, window, "enter");
            assert!(
                box_text(cx, tab).starts_with("@example-re") && box_text(cx, tab).ends_with(' '),
                "{n}: {:?}",
                box_text(cx, tab)
            );
            assert_eq!(cx.read(|cx| tab.read(cx).at_hits()), 0, "{n}: closed");
            nothing_sent(n, cx, tab);
            // A skill: ↓ stops at the last row, which is a skill, written as Claude's `/name` (M11ay).
            open_at_list(n, cx, window, tab, &FILES, "re");
            press(cx, window, &vec!["down"; names.len()].join(" "));
            press(cx, window, "enter");
            let last = names
                .last()
                .cloned()
                .unwrap_or_default()
                .replacen('@', "/", 1);
            assert_eq!(box_text(cx, tab), format!("{last} "), "{n}: the last skill");
            nothing_sent(n, cx, tab);
            // A long list scrolls with ↓; a new query, or a list opened again, starts at the top
            // with the first row selected.
            let many: Vec<String> = (0..8).map(|i| format!("src/re{i}.ts")).collect();
            let many: Vec<&str> = many.iter().map(String::as_str).collect();
            open_at_list(n, cx, window, tab, &many, "re");
            let rows = at_rows_of(cx, tab).len();
            press(cx, window, &vec!["down"; rows].join(" "));
            assert!(
                cx.read(|cx| tab.read(cx).shot_list_scrolled()),
                "{n}: the long list scrolled"
            );
            type_in_box(cx, window, "e");
            assert_eq!(box_text(cx, tab), "@ree", "{n}");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_selected()),
                Some(0),
                "{n}"
            );
            assert!(
                !cx.read(|cx| tab.read(cx).shot_list_scrolled()),
                "{n}: a new query scrolls back to the top"
            );
            // Scrolled again, closed, then `@` typed anew while the files are still being listed:
            // the top, the first row selected, and Return inserts it.
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text("@re".into(), cx))
            });
            let _ = frame_fresh(cx, window);
            press(cx, window, "down down down down down down");
            press(cx, window, "escape");
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text(String::new(), cx))
            });
            type_in_box(cx, window, "@");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_selected()),
                Some(0),
                "{n}"
            );
            assert!(
                !cx.read(|cx| tab.read(cx).shot_list_scrolled()),
                "{n}: opened at the top"
            );
            press(cx, window, "enter");
            assert!(
                box_text(cx, tab).starts_with("@example-researcher "),
                "{n}: Return inserted the first row: {:?}",
                box_text(cx, tab)
            );
            nothing_sent(n, cx, tab);
            // Left open for the shot.
            open_at_list(n, cx, window, tab, &FILES, "re");
        },
    );
}

// ---- Prompt suggestions and history (chores after M11ar) ----

/// The files the agent's guess and the prompt history go through: the box's, the composer that
/// draws the ghost and takes the keys, the history store, the keys, the fixture.
const SUGGEST: &[&str] = &[
    "crates/fuxx/src/agent_tab/mod.rs",
    "crates/fuxx/src/agent_box/mod.rs",
    "crates/fuxx-agent/src/agent_conversation/",
    "crates/fuxx-agent/src/agent_process.rs",
    "crates/fuxx/src/appearance.rs",
    "crates/fuxx/src/composer.rs",
    "crates/fuxx/src/main.rs",
    "crates/fuxx/src/prompt_history.rs",
    "crates/fuxx-agent/src/providers/mod.rs",
    "crates/fuxx-agent/src/providers/event.rs",
    "crates/fuxx-agent/src/providers/claude/",
    "crates/fuxx-agent/src/providers/agy/",
    "crates/fuxx-agent/src/providers/fixtures/claude-prompt-suggestion.jsonl",
];

/// Lines `range` of Claude's recorded suggestion turns, decoded: 0..4 is the first turn and
/// its guess ("go ahead and create it"), 4..7 the second ("and the third step?").
fn suggestion_turn(range: std::ops::Range<usize>) -> Vec<Event> {
    let mut t = CLAUDE.translator();
    let lines: Vec<&str> =
        include_str!("../../../fuxx-agent/src/providers/fixtures/claude-prompt-suggestion.jsonl")
            .lines()
            .collect();
    lines[range].iter().flat_map(|l| t.decode(l)).collect()
}

/// The ghost as last drawn, its text (None: not drawn).
fn ghost(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
) -> Option<String> {
    let _ = frame_fresh(cx, window);
    cx.read(|cx| tab.read(cx).shot_composer().read(cx).shot_ghost())
        .map(|(text, _)| text)
}

fn suggestion(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> Option<String> {
    cx.read(|cx| tab.read(cx).suggestion.clone())
}

/// Ask, and let the first recorded turn answer: the tab idle with Claude's guess.
fn ask_and_answer(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>) {
    feed(cx, tab, |t, cx| {
        t.send("Is there a README in code/my-app?".into(), cx)
    });
    feed(cx, tab, |t, cx| t.shot_feed(suggestion_turn(0..4), cx));
}

/// The user's words: "can I get the agent suggestion on what to type? just like in claude cli,
/// it has prompt suggestions". After a turn Claude's guess shows in the empty box, faint, with
/// a faint "⇥" after it, in place of the placeholder; typing hides it, emptying brings it back.
pub(super) fn agent_box_suggestion() {
    layout_scene("agent-box-suggestion", |n, cx, window, tab| {
        ask_and_answer(cx, tab);
        assert_eq!(
            suggestion(cx, tab).as_deref(),
            Some("go ahead and create it"),
            "{n}: kept, the tab idle"
        );
        assert_eq!(
            ghost(cx, window, tab).as_deref(),
            Some("go ahead and create it"),
            "{n}: drawn"
        );
        let composer = cx.read(|cx| tab.read(cx).shot_composer());
        let (cell, _) = cx.read(|cx| composer.read(cx).shot_cell());
        let (_, at) = cx
            .read(|cx| composer.read(cx).shot_ghost())
            .expect("the ghost");
        let len = "go ahead and create it".chars().count() as f32;
        assert!(
            at.size.width >= cell * (len + 1.5),
            "{n}: \" ⇥\" drawn after it ({:?} for {len} cells of {cell:?})",
            at.size.width
        );
        assert!(
            inside(at, composer_bounds(cx, tab)),
            "{n}: in the typing {at:?}"
        );
        assert_eq!(
            cx.read(|cx| composer.read(cx).shot_placeholder()),
            None,
            "{n}: no placeholder under it"
        );
        type_in_box(cx, window, "x");
        assert_eq!(ghost(cx, window, tab), None, "{n}: typing hides it");
        press(cx, window, "backspace");
        assert_eq!(
            ghost(cx, window, tab).as_deref(),
            Some("go ahead and create it"),
            "{n}: emptied, it is back"
        );
    });
}

/// Tab takes the guess (the caret at its end) and Enter sends it; Enter on the empty box with a
/// guess showing sends nothing; Tab with the `/` list open still completes.
pub(super) fn agent_box_suggestion_tab_takes() {
    box_scene(
        "agent-box-suggestion-tab-takes",
        &CLAUDE,
        example_start(),
        Lookup::Ready(slash_catalog()),
        |n, cx, window, tab| {
            ask_and_answer(cx, tab);
            let sent = written(cx, tab).len();
            press(cx, window, "enter");
            assert_eq!(
                written(cx, tab).len(),
                sent,
                "{n}: Enter never sends the ghost"
            );
            assert_eq!(said(cx, tab).len(), 1, "{n}: nothing said");
            press(cx, window, "tab");
            assert_eq!(box_text(cx, tab), "go ahead and create it", "{n}: taken");
            let caret = cx.read(|cx| tab.read(cx).shot_composer().read(cx).cursor());
            assert_eq!(caret, box_text(cx, tab).len(), "{n}: the caret at its end");
            press(cx, window, "enter");
            assert_eq!(
                said(cx, tab).last().map(String::as_str),
                Some("go ahead and create it"),
                "{n}: Enter sent it"
            );
            assert_eq!(suggestion(cx, tab), None, "{n}: a send clears it");
            assert_eq!(box_text(cx, tab), "", "{n}");
            // The next turn's guess, then the `/` list: its Tab completes, as before.
            feed(cx, tab, |t, cx| t.shot_feed(suggestion_turn(4..7), cx));
            assert_eq!(
                ghost(cx, window, tab).as_deref(),
                Some("and the third step?"),
                "{n}"
            );
            type_in_box(cx, window, "/");
            assert!(slash_state(cx, tab).is_some(), "{n}: the list is open");
            press(cx, window, "tab");
            assert_eq!(
                box_text(cx, tab),
                "/model ",
                "{n}: Tab completed the command (fuxx's own come first)"
            );
        },
    );
}

/// A guess is only for an idle Main: one that comes while it works is dropped, a message read
/// (`Taken`) clears it, a lane view and a waiting permission hide it, a restart clears it.
pub(super) fn agent_box_suggestion_stale() {
    use fuxx_agent::agent_lanes::View;
    use fuxx_agent::providers::LaneControls;
    box_scene(
        "agent-box-suggestion-stale",
        &CLAUDE,
        example_start(),
        Lookup::Ready(example_catalog()),
        |n, cx, window, tab| {
            let guess = |text: &str| vec![Event::Suggestion(text.into())];
            feed(cx, tab, |t, cx| t.send("Look at code/my-app".into(), cx));
            feed(cx, tab, |t, cx| t.shot_feed(guess("too early"), cx));
            assert_eq!(suggestion(cx, tab), None, "{n}: dropped while working");
            // A subagent ran in that turn (its lane stays to look at).
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![
                        Event::ToolStarted {
                            id: "lane-1".into(),
                            name: "Agent".into(),
                            summary: "Read the README".into(),
                            parent: None,
                            detail: None,
                            writes: Vec::new(),
                            texts: Vec::new(),
                        },
                        Event::SubagentStarted {
                            id: "lane-1".into(),
                            parent: None,
                            label: "Read the README".into(),
                            kind: "general-purpose".into(),
                            task: "Read the README, then report".into(),
                            model: None,
                            controls: LaneControls {
                                stop: true,
                                message: true,
                                woken_by_steps: false,
                                without_call: false,
                            },
                        },
                        Event::SubagentEnded {
                            id: "lane-1".into(),
                            end: fuxx_agent::providers::LaneEnd::Done,
                        },
                        Event::ToolFinished {
                            id: "lane-1".into(),
                            ok: true,
                            summary: "Read the README".into(),
                            output: None,
                        },
                        turn_done(),
                    ],
                    cx,
                )
            });
            feed(cx, tab, |t, cx| t.shot_feed(guess("go ahead"), cx));
            assert_eq!(ghost(cx, window, tab).as_deref(), Some("go ahead"), "{n}");
            feed(cx, tab, |t, cx| {
                t.shot_feed(vec![Event::Taken { id: None }], cx)
            });
            assert_eq!(suggestion(cx, tab), None, "{n}: Main read a message");
            assert_eq!(ghost(cx, window, tab), None, "{n}");
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            feed(cx, tab, |t, cx| t.shot_feed(guess("and then?"), cx));
            assert_eq!(ghost(cx, window, tab).as_deref(), Some("and then?"), "{n}");
            feed(cx, tab, |t, cx| {
                t.show_view(View::Lane("lane-1".into()), cx)
            });
            assert_eq!(ghost(cx, window, tab), None, "{n}: not in a lane view");
            feed(cx, tab, |t, cx| t.show_view(View::Main, cx));
            assert_eq!(
                ghost(cx, window, tab).as_deref(),
                Some("and then?"),
                "{n}: Main shows it again"
            );
            feed(cx, tab, |t, cx| {
                t.shot_feed(
                    vec![Event::Permission {
                        id: "p1".into(),
                        tool: "Bash".into(),
                        what: "ls".into(),
                        detail: "ls".into(),
                        always: None,
                        about: None,
                        by: None,
                        plan: None,
                    }],
                    cx,
                )
            });
            assert_eq!(
                ghost(cx, window, tab),
                None,
                "{n}: not with a permission waiting"
            );
            press(cx, window, "enter");
            feed(cx, tab, |t, cx| t.shot_feed(vec![turn_done()], cx));
            feed(cx, tab, |t, cx| t.shot_feed(guess("one more"), cx));
            assert_eq!(suggestion(cx, tab).as_deref(), Some("one more"), "{n}");
            feed(cx, tab, |t, cx| t.shot_respawn(cx));
            assert_eq!(suggestion(cx, tab), None, "{n}: a restart clears it");
            assert_eq!(ghost(cx, window, tab), None, "{n}");
        },
    );
}

/// Claude is started with `--prompt-suggestions true` and its env var while the setting is on,
/// with neither when it is off (from the next start; its file checkpoints' variable either way,
/// batch 3 chore 2); a preset that names the flag wins; agy never has them.
pub(super) fn agent_box_suggestion_flags() {
    use fuxx_agent::providers::Provider;
    let env = || CLAUDE.process_env(true);
    run_scene(
        "agent-box-suggestion-flags",
        &CLAUDE,
        start(None, None),
        move |n, cx, tab, _| {
            let last_env = |cx: &VisualTestAppContext| cx.read(|cx| tab.read(cx).shot_last_env());
            assert_eq!(
                flag(&argv(cx, tab), "--prompt-suggestions").as_deref(),
                Some("true"),
                "{n}: {:?}",
                argv(cx, tab)
            );
            assert_eq!(last_env(cx), env(), "{n}");
            cx.update(|cx| adjust(cx, |a: &mut AgentSettings| a.suggestions = false));
            feed(cx, tab, |t, cx| t.shot_respawn(cx));
            assert!(
                !argv(cx, tab).iter().any(|a| a == "--prompt-suggestions"),
                "{n}: off: {:?}",
                argv(cx, tab)
            );
            assert_eq!(
                last_env(cx),
                CLAUDE.process_env(false),
                "{n}: off, no suggestion env"
            );
            assert!(
                !last_env(cx)
                    .iter()
                    .any(|(k, _)| k == "CLAUDE_CODE_ENABLE_PROMPT_SUGGESTION"),
                "{n}"
            );
        },
    );
    run_scene(
        "agent-box-suggestion-flags",
        &CLAUDE,
        Start {
            extra_args: vec!["--prompt-suggestions".into(), "false".into()],
            ..start(None, None)
        },
        |n, cx, tab, _| {
            let argv = argv(cx, tab);
            let named = argv.iter().filter(|a| *a == "--prompt-suggestions").count();
            assert_eq!(named, 1, "{n}: the preset's flag only: {argv:?}");
            assert_eq!(
                flag(&argv, "--prompt-suggestions").as_deref(),
                Some("false")
            );
        },
    );
    run_scene(
        "agent-box-suggestion-flags",
        &AGY,
        start(None, None),
        |n, cx, tab, _| {
            assert!(
                !argv(cx, tab).iter().any(|a| a.contains("suggestion")),
                "{n}: agy: {:?}",
                argv(cx, tab)
            );
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_last_env()),
                Vec::new(),
                "{n}"
            );
        },
    );
}

fn caret(cx: &VisualTestAppContext, tab: &Entity<AgentTab>) -> usize {
    cx.read(|cx| tab.read(cx).shot_composer().read(cx).cursor())
}

/// The user's words: "when I focus on chatbox, and I hit up or down, can it pick by the prompt
/// history?" ↑ on the first row recalls the newest prompt (caret at its end), walks a
/// multi-line one's rows, then the older; ↓ comes back and past the newest restores the draft.
/// The `@` list keeps ↑; a waiting permission stops recall; an image's marker isn't recalled.
pub(super) fn agent_box_history() {
    const TWO: &str = "first line\nsecond line";
    box_scene(
        "agent-box-history",
        &CLAUDE,
        example_start(),
        Lookup::Ready(at_catalog()),
        |n, cx, window, tab| {
            type_in_box(cx, window, "fix the build in code/my-app");
            press(cx, window, "enter");
            type_in_box(cx, window, "first line");
            press(cx, window, "shift-enter");
            type_in_box(cx, window, "second line");
            press(cx, window, "enter");
            assert_eq!(said(cx, tab), ["fix the build in code/my-app", TWO], "{n}");
            type_in_box(cx, window, "half typed");
            press(cx, window, "up");
            assert_eq!(box_text(cx, tab), TWO, "{n}: the newest");
            assert_eq!(caret(cx, tab), TWO.len(), "{n}: the caret at its end");
            press(cx, window, "up");
            assert_eq!(box_text(cx, tab), TWO, "{n}: ↑ walks its rows first");
            assert!(
                caret(cx, tab) <= "first line".len(),
                "{n}: on its first row"
            );
            press(cx, window, "up");
            assert_eq!(
                box_text(cx, tab),
                "fix the build in code/my-app",
                "{n}: the older"
            );
            press(cx, window, "up");
            assert_eq!(
                box_text(cx, tab),
                "fix the build in code/my-app",
                "{n}: the oldest stays"
            );
            press(cx, window, "down");
            assert_eq!(box_text(cx, tab), TWO, "{n}: ↓ the newer");
            press(cx, window, "down");
            assert_eq!(
                box_text(cx, tab),
                "half typed",
                "{n}: past the newest, the draft"
            );
            press(cx, window, "down");
            assert_eq!(
                box_text(cx, tab),
                "half typed",
                "{n}: not browsing: the caret's"
            );
            // Editing a recalled prompt ends browsing: ↓ is the caret's again.
            press(cx, window, "up");
            type_in_box(cx, window, "!");
            press(cx, window, "down");
            assert_eq!(box_text(cx, tab), format!("{TWO}!"), "{n}: kept as edited");
            // The `@` list keeps ↑ / ↓ while open.
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text(String::new(), cx))
            });
            open_at_list(n, cx, window, tab, &["README.md", "src/rsvp.ts"], "r");
            press(cx, window, "down");
            press(cx, window, "up");
            assert_eq!(
                cx.read(|cx| tab.read(cx).shot_at_selected()),
                Some(0),
                "{n}"
            );
            assert_eq!(
                box_text(cx, tab),
                "@r",
                "{n}: ↑ moved the list, not the history"
            );
            press(cx, window, "escape");
            // A pasted image's marker isn't part of what is recalled.
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text(String::new(), cx));
                t.send("look at [Image #1] here".into(), cx)
            });
            press(cx, window, "up");
            assert_eq!(
                box_text(cx, tab),
                "look at here",
                "{n}: the marker stripped"
            );
            // A recalled `/` prompt doesn't open the `/` list, so ↑ goes on to the older.
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text(String::new(), cx));
                t.send("/example-release".into(), cx)
            });
            press(cx, window, "up");
            assert_eq!(box_text(cx, tab), "/example-release", "{n}: the / prompt");
            assert!(
                !cx.read(|cx| tab.read(cx).slash_has_picks(cx)),
                "{n}: a recalled / prompt leaves the / list shut"
            );
            press(cx, window, "up");
            assert_eq!(
                box_text(cx, tab),
                "look at here",
                "{n}: ↑ went on to the older, not into the list"
            );
            // With a permission waiting, ↑ doesn't recall.
            feed(cx, tab, |t, cx| {
                t.shot_composer()
                    .update(cx, |c, cx| c.set_text(String::new(), cx));
                t.shot_feed(
                    vec![Event::Permission {
                        id: "p1".into(),
                        tool: "Bash".into(),
                        what: "ls".into(),
                        detail: "ls".into(),
                        always: None,
                        about: None,
                        by: None,
                        plan: None,
                    }],
                    cx,
                )
            });
            press(cx, window, "up");
            assert_eq!(
                box_text(cx, tab),
                "",
                "{n}: no recall with a permission waiting"
            );
        },
    );
}

/// The folder's stored prompts come after the tab's own, without repeats (seeded with
/// `set_for_shots`: no file is read or written).
pub(super) fn agent_box_history_folder() {
    box_scene(
        "agent-box-history-folder",
        &CLAUDE,
        example_start(),
        Lookup::Ready(example_catalog()),
        |n, cx, window, tab| {
            let folder = cwd().to_string_lossy().into_owned();
            cx.update(|cx| {
                crate::prompt_history::PromptHistory::set_for_shots(
                    &[(
                        folder.as_str(),
                        &["fix the build in code/my-app", "an older idea"],
                    )],
                    cx,
                )
            });
            type_in_box(cx, window, "fix the build in code/my-app");
            press(cx, window, "enter");
            type_in_box(cx, window, "run the tests");
            press(cx, window, "enter");
            let mut seen = Vec::new();
            for _ in 0..4 {
                press(cx, window, "up");
                seen.push(box_text(cx, tab));
            }
            assert_eq!(
                seen,
                [
                    "run the tests",
                    "fix the build in code/my-app",
                    "an older idea",
                    "an older idea"
                ],
                "{n}: own first, then the folder's, no repeats"
            );
        },
    );
}
