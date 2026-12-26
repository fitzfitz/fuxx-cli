//! Preferences (File > Preferences..., cmd-,): animations and the tips card, theme, font, size
//! and ligatures with a live preview of a terminal, how sessions are kept, the browser tabs, and
//! the sounds.
//!
//! Every click changes one line of fuxx's settings file and reloads the appearance, so it applies
//! at once to every session and is still there next time. The choices and the lines written come
//! from the tested pure functions in `prefs` and `settings`; this file is only the GPUI wiring.
//!
//! Since M11x a panel over the fuxx window (a workspace overlay, `PreferencesOverlay`), not a
//! window of its own: the sections down the left, and each section a page (a title, a line under
//! it, then its groups, each a card of rows: a setting's name and a short explanation at the
//! left, its control at the right). The pages are one table (`Section::groups`), which the ⌘K
//! palette's settings list reads too. It opens on the section last used in this run.

use fuxx_ui::components::festive::Festive;
use fuxx_ui::components::list::{self};
use fuxx_ui::theme::ActiveTheme;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use alacritty_terminal::vte::ansi::Rgb;
use fuxx_ui::components::popup::{self, Placement};
use gpui::{
    Anchor, AnyElement, App, BoxShadow, ClickEvent, Context, DismissEvent, Div, ElementId,
    EventEmitter, FocusHandle, Focusable, FontWeight, Global, Hsla, KeyDownEvent, MouseButton,
    MouseDownEvent, ScrollHandle, SharedString, Stateful, Subscription, WeakEntity, Window, canvas,
    div, font, point, prelude::*, px,
};

use crate::agent_updates;
use crate::appearance::{self, Appearance, OpenLinksIn};
use crate::fonts;
use crate::plugins;
use crate::preferences_plugins;
use crate::prefs::{self, DEFAULT_CHOICE};
use crate::restore::RestoreMode;
use crate::terminal_view::paint_fixed_screen;
use crate::workspace::{CloseSession, Workspace};
use fuxx_agent::providers::Protocol;
use fuxx_base::config as settings;
use fuxx_plugins::settings as plugin_settings;
use fuxx_term::grid::{self, GridSnapshot};
use fuxx_term::term_dims::TermDims;
use fuxx_ui::components::cursor_prefs::{CursorFun, CursorPrefs, CursorShapeSetting};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::platform::sounds::{self, SoundKey};
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{Theme, UiColors};

/// The panel (M11x): this size, or the window less `PANEL_MARGIN` each side when it's smaller.
const PANEL_WIDTH: f32 = 880.0;
const PANEL_HEIGHT: f32 = 580.0;
const PANEL_MARGIN: f32 = 24.0;
const PANEL_RADIUS: f32 = 22.0;
/// How dark the scrim over the window is behind the panel (the window's shadow colour).
pub(crate) const SCRIM_ALPHA: f32 = 0.5;
/// The section list down the left.
const NAV_WIDTH: f32 = 200.0;
const NAV_ROW: f32 = 32.0;
/// The page: around its content, and its words' sizes.
const PAGE_PAD_X: f32 = 44.0;
const PAGE_PAD_TOP: f32 = 34.0;
const TITLE_SIZE: f32 = 26.0;
const LEDE_SIZE: f32 = 14.0;
const GROUP_TITLE_SIZE: f32 = 15.0;
const ROW_NAME_SIZE: f32 = 14.0;
const EXPLANATION_SIZE: f32 = 12.5;
/// A group's card.
const CARD_RADIUS: f32 = 14.0;
/// The close button at the panel's top right.
const CLOSE: f32 = 28.0;
/// The on/off switch: its track and knob.
const TOGGLE_WIDTH: f32 = 38.0;
const TOGGLE_HEIGHT: f32 = 22.0;
const TOGGLE_KNOB: f32 = 16.0;
/// The theme tiles: four to a row, each with a small screen this tall.
const TILES_PER_ROW: usize = 4;
const TILE_SCREEN: f32 = 46.0;
/// The preview across the top of Appearance.
const PREVIEW_HEIGHT: f32 = 190.0;
/// The font dropdown, and its list (at most `FONT_MENU_ROWS` rows show, then it scrolls).
const DROPDOWN_WIDTH: f32 = 200.0;
const FONT_MENU_WIDTH: f32 = 260.0;
const FONT_MENU_ROW: f32 = 28.0;
const FONT_MENU_ROWS: f32 = 8.0;
/// A sound row's link field.
const SOUND_FIELD: f32 = 200.0;
/// A row's name and explanation never narrower than this; the control wraps under them.
const WORDS_MIN: f32 = 200.0;
/// The size row's square buttons, and the tips card's button.
const SIZE_ROW: f32 = 28.0;
/// A segmented control: options 24 px tall inside 2 px of padding and a 1 px border.
const SWITCH: f32 = 30.0;
const SWITCH_INSET: f32 = 2.0;
/// The size the monospace test measures glyphs at; any size gives the same answer.
const MEASURE_SIZE: f32 = 13.0;

/// Explanations shared with the tests.
const ANIMATIONS_NOTE: &str = "Also off when macOS Reduce motion is on.";
const CHECK_UPDATES_NOTE: &str = "Asks GitHub once a day whether a newer fuxx is out.";
const KEEP_NOTE: &str = "Takes effect the next time fuxx starts.";
const COMMAND_BLOCKS_NOTE: &str = "Marks each command in zsh. New terminals only.";
const SHELL_CARDS_NOTE: &str = "Shows each finished command as a card. Needs Command blocks.";
const CURSOR_NOTE: &str =
    "Programs that set their own cursor (vim, for example) still choose their shape.";

/// A part of Preferences, shown on its own beside the section list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    General,
    /// Each agent's accounts (M11aw).
    Agents,
    Appearance,
    Sessions,
    /// What fuxx and its agents keep on disk (M11be).
    Storage,
    Browser,
    /// Key sounds (M11s).
    Sound,
    /// Agent tabs from Telegram (M11bh).
    Remote,
    /// Plugins from GitHub (M11y).
    Plugins,
}

impl Section {
    /// In the list's order, top to bottom.
    pub(crate) const ALL: [Section; 9] = [
        Section::General,
        Section::Agents,
        Section::Appearance,
        Section::Sessions,
        Section::Storage,
        Section::Browser,
        Section::Sound,
        Section::Remote,
        Section::Plugins,
    ];

    /// Its icon in the list (the icons chore, 2026-12-04).
    pub(crate) fn icon(self) -> fuxx_ui::icons::Icon {
        use fuxx_ui::icons::Icon;
        match self {
            Section::General => Icon::Gear,
            Section::Agents => Icon::Bot,
            Section::Appearance => Icon::Palette,
            Section::Sessions => Icon::Layers,
            Section::Storage => Icon::HardDrive,
            Section::Browser => Icon::Globe,
            Section::Sound => Icon::Volume,
            Section::Plugins => Icon::Puzzle,
            Section::Remote => Icon::Link,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::General => "General",
            Section::Agents => "Agents",
            Section::Appearance => "Appearance",
            Section::Sessions => "Sessions",
            Section::Storage => "Storage",
            Section::Browser => "Browser",
            Section::Sound => "Sound",
            Section::Plugins => "Plugins",
            Section::Remote => "Remote",
        }
    }

    /// The line under the page's title (M11x, note 75).
    pub(crate) fn lede(self) -> &'static str {
        match self {
            Section::General => "How fuxx looks around your terminals and keeps itself up to date.",
            Section::Agents => {
                "How agent tabs work, and your logins for each agent. fuxx keeps no passwords or keys."
            }
            Section::Appearance => "Colours, type and the cursor in every terminal.",
            Section::Sessions => "What fuxx keeps when you quit and opens when you come back.",
            Section::Storage => "What fuxx and your agents keep on this Mac.",
            Section::Browser => "The browser tabs inside your panes.",
            Section::Sound => {
                "A sound file or web link for each moment; leave it empty for silence."
            }
            Section::Plugins => {
                "Add themes and helper programs from a GitHub link. Uninstalling removes everything a plugin added."
            }
            Section::Remote => {
                "Reach agent tabs from Telegram or Discord on your phone, through a bot of your own."
            }
        }
    }

    /// The page's groups, top to bottom, each a card of rows (M11x). Each control is in exactly
    /// one group of one section.
    pub(crate) fn groups(self) -> &'static [Group] {
        use Control::*;
        match self {
            Section::General => &[
                Group {
                    title: "Interface",
                    rows: &[
                        Switch(OnOff::Animations),
                        Switch(OnOff::ConfirmClose),
                        Switch(OnOff::StatusBar),
                        TipsCard,
                    ],
                },
                Group {
                    title: "Updates",
                    rows: &[Switch(OnOff::CheckUpdates)],
                },
                Group {
                    title: "Usage ping",
                    rows: &[Switch(OnOff::UsagePing), UsagePingShow],
                },
            ],
            // The agent rows left General for here (the agent settings chore, 2026-12-05).
            Section::Agents => &[
                Group {
                    title: "Agent tabs",
                    rows: &[
                        Agents,
                        Switch(OnOff::AgentSuggestions),
                        Switch(OnOff::AgentSweep),
                    ],
                },
                Group {
                    title: "Updates",
                    rows: &[Switch(OnOff::AgentUpdates), AgentUpdates],
                },
                Group {
                    title: "Accounts",
                    rows: &[AgentAccounts],
                },
                Group {
                    title: "Sessions fuxx started",
                    rows: &[AgentSessions, AgentSessionsKeep],
                },
            ],
            Section::Appearance => &[
                Group {
                    title: "Theme",
                    rows: &[Theme],
                },
                Group {
                    title: "Text",
                    rows: &[Font, Size, Ligatures],
                },
                Group {
                    title: "Cursor",
                    rows: &[
                        CursorStyle,
                        Switch(OnOff::CursorGlide),
                        Switch(OnOff::CursorGlow),
                        Switch(OnOff::CursorColor),
                        CursorFun,
                    ],
                },
                Group {
                    title: "Festive",
                    rows: &[Switch(OnOff::Festive)],
                },
            ],
            Section::Sessions => &[
                Group {
                    title: "Quitting and reopening",
                    rows: &[Restore, Switch(OnOff::KeepRunning)],
                },
                Group {
                    title: "Terminal",
                    rows: &[Switch(OnOff::CommandBlocks), Switch(OnOff::ShellCards)],
                },
            ],
            // The temp files' group moved here from General (M11be), above the measure.
            Section::Storage => &[
                Group {
                    title: "Temp files",
                    rows: &[TempFiles, TempKeep],
                },
                Group {
                    title: "On this Mac",
                    rows: &[Storage],
                },
            ],
            Section::Browser => &[Group {
                title: "Browsing",
                rows: &[
                    OpenLinks,
                    Switch(OnOff::AddressBar),
                    Switch(OnOff::KeepData),
                ],
            }],
            Section::Sound => &[
                Group {
                    title: "Keys",
                    rows: &[Sound(SoundKey::Enter), Sound(SoundKey::CtrlC)],
                },
                Group {
                    title: "Notifications",
                    rows: &[Sound(SoundKey::Banner)],
                },
            ],
            Section::Plugins => &[
                Group {
                    title: "Install",
                    rows: &[PluginInstall],
                },
                Group {
                    title: "Installed",
                    rows: &[PluginList],
                },
            ],
            Section::Remote => &[Group {
                title: "Your bot",
                rows: &[RemoteChat],
            }],
        }
    }

    /// The section's controls, top to bottom, its groups' rows in order.
    fn controls(self) -> Vec<Control> {
        self.groups()
            .iter()
            .flat_map(|g| g.rows.iter().copied())
            .collect()
    }

    /// The next section down (`down`) or up the list; the ends stay put.
    fn step(self, down: bool) -> Section {
        let i = Section::ALL.iter().position(|&s| s == self).unwrap_or(0);
        let i = list::step(
            Some(i),
            Section::ALL.len(),
            if down { 1 } else { -1 },
            &list::CLAMP,
        );
        Section::ALL[i.unwrap_or(0)]
    }
}

/// A Preferences control as the ⌘K palette lists it (M11j): a name that reads alone, its section,
/// and the words it is found by too (a switch's settings-file key first).
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteSetting {
    pub name: &'static str,
    pub section: Section,
    pub keywords: Vec<&'static str>,
}

/// Every control the palette can open Preferences at, section by section, top to bottom (the
/// Cursor heading isn't one), so a control added later is listed by itself.
pub(crate) fn palette_settings() -> Vec<PaletteSetting> {
    Section::ALL
        .into_iter()
        .flat_map(|section| {
            section.controls().into_iter().filter_map(move |control| {
                Some(PaletteSetting {
                    name: control.palette_name()?,
                    section,
                    keywords: control.keywords(),
                })
            })
        })
        .collect()
}

/// A group on a section's page (M11x): its name over a card of rows.
pub(crate) struct Group {
    pub title: &'static str,
    pub rows: &'static [Control],
}

/// One row of a section's form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Theme,
    Font,
    Size,
    Ligatures,
    Restore,
    /// "Show the tips card again": not a setting, the sidebar's card (`hint_dismissed`).
    TipsCard,
    /// "Show what's sent": the next usage ping's exact data (M11bg).
    UsagePingShow,
    /// The cursor's shape: Bar, Underline, Hollow or Block (`cursor-style`).
    CursorStyle,
    /// Off, Trail or Sparks (`cursor-fun`).
    CursorFun,
    /// Where a clicked link opens (`open-links-in`; batch 3, chore 6).
    OpenLinks,
    /// How new agent tabs talk to their agent: Terminal Agentic or ACP (`agent-protocol`, M11av).
    Agents,
    Switch(OnOff),
    /// A key's sound link (M11s): a field, ▶, and the problem under it.
    Sound(SoundKey),
    /// The GitHub link field and its Install button (M11y).
    PluginInstall,
    /// The installed plugins, each with its buttons (M11y).
    PluginList,
    /// Each installed agent's version and its Update button (M11bk).
    AgentUpdates,
    /// Each agent's accounts, each with its buttons (M11aw).
    AgentAccounts,
    /// The Telegram bot, its pairing and the setup guide (M11bh).
    RemoteChat,
    /// The temp folders' size, Open folder and Clean (the temp-files chore).
    TempFiles,
    /// How long closed tabs' temp folders stay (`temp-files-keep`).
    TempKeep,
    /// The sessions fuxx's agent tabs started, a row per agent (M11az).
    AgentSessions,
    /// What fuxx and its agents keep on disk, measured (M11be).
    Storage,
    /// How long fuxx's sessions stay unused (`agent-sessions-keep`, M11az).
    AgentSessionsKeep,
}

impl Control {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Control::Theme => "Theme",
            Control::Font => "Font",
            Control::Size => "Size",
            Control::Ligatures => "Ligatures",
            Control::Restore => "Restore sessions",
            Control::TipsCard => "Tips card",
            Control::UsagePingShow => "What's sent",
            Control::CursorStyle => "Style",
            Control::CursorFun => "Fun",
            Control::OpenLinks => "Open links in",
            Control::Agents => "Agents",
            Control::TempFiles => "Temp files",
            Control::TempKeep => "Delete closed tabs' files after",
            Control::AgentSessions => "Sessions fuxx started",
            Control::Storage => "On this Mac",
            Control::AgentSessionsKeep => "Delete fuxx's sessions after",
            Control::Sound(key) => key.label(),
            Control::PluginInstall => "Install a plugin",
            Control::PluginList => "Installed plugins",
            Control::AgentUpdates => "Agent versions",
            Control::AgentAccounts => "Agent accounts",
            Control::RemoteChat => "Chat app",
            Control::Switch(OnOff::Animations) => "Animations",
            Control::Switch(OnOff::AgentSweep) => "Agent box sweep",
            Control::Switch(OnOff::Festive) => "Festive",
            Control::Switch(OnOff::AgentSuggestions) => "Prompt suggestions",
            Control::Switch(OnOff::ConfirmClose) => "Ask before closing a tab",
            Control::Switch(OnOff::StatusBar) => "Status Bar",
            Control::Switch(OnOff::AgentUpdates) => "Update agents automatically",
            Control::Switch(OnOff::CheckUpdates) => "Check for updates",
            Control::Switch(OnOff::UsagePing) => "Send a daily usage ping",
            Control::Switch(OnOff::KeepRunning) => "Keep running after quit",
            Control::Switch(OnOff::CommandBlocks) => "Command blocks",
            Control::Switch(OnOff::ShellCards) => "Commands as cards",
            Control::Switch(OnOff::AddressBar) => "Show address bar",
            Control::Switch(OnOff::KeepData) => "Keep history and data",
            Control::Switch(OnOff::CursorGlide) => "Glide",
            Control::Switch(OnOff::CursorGlow) => "Breathing glow",
            Control::Switch(OnOff::CursorColor) => "Colour follows the agent",
        }
    }

    /// The short explanation under its name on the page (M11x, note 75); none for the theme
    /// tiles.
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            Control::Theme => "",
            Control::Font => "Monospaced fonts installed on this Mac.",
            Control::Size => "⌘+ and ⌘− change it too.",
            Control::Ligatures => "Joins pairs like != and => into one sign.",
            Control::Restore => "Reopen your workspaces, and the agents in them, next time.",
            Control::TipsCard => "The welcome tips in the sidebar.",
            Control::UsagePingShow => "The exact data of the next ping.",
            Control::TempFiles => {
                "Scratch files from your terminals and agents, a folder per tab. Clean removes the folders of tabs you've closed."
            }
            Control::TempKeep => "Off keeps them until you press Clean.",
            Control::CursorStyle => CURSOR_NOTE,
            Control::CursorFun => "A little extra as you type.",
            Control::OpenLinks => "Links you click in terminals, files and the agent chat.",
            Control::Agents => "How new agent tabs talk to their agent.",
            Control::Sound(SoundKey::Enter) => "When you press Enter in a terminal.",
            Control::Sound(SoundKey::CtrlC) => "When you press Ctrl + C in a terminal.",
            Control::Sound(SoundKey::Banner) => {
                "Plays when fuxx shows a banner; never for what only goes to the 🔔 list."
            }
            Control::PluginInstall => "Paste a repo link and press Enter.",
            Control::PluginList
            | Control::AgentUpdates
            | Control::AgentAccounts
            | Control::AgentSessions
            | Control::Storage
            | Control::RemoteChat => "",
            Control::AgentSessionsKeep => {
                "Off keeps them until you press Clean. A deleted session can't be resumed."
            }
            Control::Switch(OnOff::Animations) => ANIMATIONS_NOTE,
            Control::Switch(OnOff::AgentSweep) => {
                "A light runs once round the agent box when you open its tab."
            }
            Control::Switch(OnOff::Festive) => "Snow falls behind agent chats from Dec 1 to Jan 6.",
            Control::Switch(OnOff::AgentSuggestions) => {
                "Claude guesses your next message; Tab takes it."
            }
            Control::Switch(OnOff::ConfirmClose) => {
                "An agent or terminal tab asks before it closes."
            }
            Control::Switch(OnOff::StatusBar) => "The line along the window's foot.",
            Control::Switch(OnOff::AgentUpdates) => "When none of an agent's tabs is working.",
            Control::Switch(OnOff::CheckUpdates) => CHECK_UPDATES_NOTE,
            Control::Switch(OnOff::UsagePing) => {
                "One anonymous ping a day so fuxx knows how many people use it."
            }
            Control::Switch(OnOff::KeepRunning) => KEEP_NOTE,
            Control::Switch(OnOff::CommandBlocks) => COMMAND_BLOCKS_NOTE,
            Control::Switch(OnOff::ShellCards) => SHELL_CARDS_NOTE,
            Control::Switch(OnOff::AddressBar) => {
                "The bar with the address, back and reload above each page."
            }
            Control::Switch(OnOff::KeepData) => {
                "Turning this off deletes saved browser data. Applies to browser windows opened after the change."
            }
            Control::Switch(OnOff::CursorGlide) => "Slides to where you type instead of jumping.",
            Control::Switch(OnOff::CursorGlow) => "A soft pulse while the terminal waits.",
            Control::Switch(OnOff::CursorColor) => "Tinted by what the agent is doing.",
        }
    }

    /// Its name in the ⌘K palette, which reads without its section (`Cursor glide`); none for
    /// the Cursor heading, which sets nothing.
    fn palette_name(self) -> Option<&'static str> {
        Some(match self {
            Control::Size => "Font size",
            Control::CursorStyle => "Cursor style",
            Control::CursorFun => "Cursor fun",
            Control::Switch(OnOff::CursorGlide) => "Cursor glide",
            Control::Switch(OnOff::CursorGlow) => "Cursor breathing glow",
            Control::Switch(OnOff::CursorColor) => "Cursor colour follows the agent",
            Control::Sound(SoundKey::Enter) => "Sound for Enter",
            Control::Sound(SoundKey::CtrlC) => "Sound for Ctrl + C",
            Control::UsagePingShow => "What the usage ping sends",
            other => other.label(),
        })
    }

    /// The words the palette also finds it by: a switch's settings-file key first, then a few
    /// more.
    fn keywords(self) -> Vec<&'static str> {
        let (key, more): (Option<&'static str>, &[&'static str]) = match self {
            Control::Switch(s) => (
                Some(s.key()),
                match s {
                    OnOff::Animations => &["motion"],
                    OnOff::CursorGlow => &["blink"],
                    OnOff::ConfirmClose => &["close", "confirm", "ask"],
                    OnOff::CursorColor => &["color"],
                    OnOff::Festive => &["snow", "christmas", "holiday", "season"],
                    OnOff::UsagePing => &["telemetry", "analytics", "privacy"],
                    _ => &[],
                },
            ),
            Control::Theme => (None, &["theme", "colours", "dark", "light"]),
            Control::Font => (None, &["font-family"]),
            Control::Size => (None, &["font-size"]),
            Control::Ligatures => (None, &["font-feature"]),
            Control::Restore => (None, &["session-restore"]),
            Control::TipsCard => (None, &["tips", "welcome"]),
            Control::UsagePingShow => (None, &["usage ping", "telemetry", "privacy"]),
            Control::TempFiles => (None, &["temp", "tmp", "tmpdir", "scratch", "clean"]),
            Control::TempKeep => (None, &["temp-files-keep", "temp", "tmp", "delete"]),
            Control::AgentSessions => (None, &["sessions", "history", "transcript", "clean"]),
            Control::Storage => (
                None,
                &[
                    "disk", "storage", "space", "size", "worktree", "cache", "clean",
                ],
            ),
            Control::AgentSessionsKeep => (None, &["agent-sessions-keep", "sessions", "delete"]),
            Control::CursorStyle => (None, &["cursor-style", "bar", "block", "underline"]),
            Control::CursorFun => (None, &["cursor-fun", "trail", "sparks"]),
            Control::OpenLinks => (None, &["open-links-in", "link", "url", "split"]),
            Control::Agents => (
                None,
                &["agent-protocol", "native", "terminal agentic", "protocol"],
            ),
            Control::PluginInstall => (None, &["plugin", "github", "theme", "install"]),
            Control::PluginList => (None, &["plugin", "uninstall", "update"]),
            Control::AgentUpdates => (None, &["update", "version", "newest", "npm"]),
            Control::AgentAccounts => (None, &["account", "login", "sign in", "api key"]),
            Control::RemoteChat => (
                None,
                &["telegram", "discord", "remote", "phone", "bot", "flying"],
            ),
            Control::Sound(SoundKey::Banner) => (
                Some(SoundKey::Banner.key()),
                &["sound", "audio", "notification", "banner"],
            ),
            Control::Sound(key) => (Some(key.key()), &["sound", "audio", "key"]),
        };
        let agents = match self {
            Control::AgentUpdates => fuxx_agent::providers::acp::updatable(),
            _ => Vec::new(),
        };
        let agents = agents.into_iter().map(|(agent, _)| agent);
        key.into_iter()
            .chain(more.iter().copied())
            .chain(agents)
            .collect()
    }
}

/// The settings that are an On / Off switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OnOff {
    Animations,
    /// `agent-sweep`: a light runs once round the agent box when its tab is shown.
    AgentSweep,
    /// `agent-suggestions`: Claude guesses your next message (applies to agents started after).
    AgentSuggestions,
    /// `festive`: snow behind agent chats in season (a chore after M11ba).
    Festive,
    /// Closing an agent or terminal tab asks first (the 2026-11-24 chores).
    ConfirmClose,
    /// `status-bar`: the bar at the window's bottom (M11v part 3).
    StatusBar,
    /// `agent-updates`: fuxx updates your agents by itself (M11bk).
    AgentUpdates,
    CheckUpdates,
    /// `usage-ping`: the anonymous daily usage ping (M11bg).
    UsagePing,
    KeepRunning,
    /// `command-blocks`: new terminals' zsh gets fuxx's integration (M11l).
    CommandBlocks,
    /// `shell-cards`: finished commands as cards (M11ab); needs `CommandBlocks`.
    ShellCards,
    AddressBar,
    KeepData,
    CursorGlide,
    CursorGlow,
    /// "Colour follows the agent": on is `cursor-color = status` (the default).
    CursorColor,
}

impl OnOff {
    /// The settings line it writes.
    fn key(self) -> &'static str {
        match self {
            OnOff::Animations => "animations",
            OnOff::AgentSweep => "agent-sweep",
            OnOff::Festive => "festive",
            OnOff::AgentSuggestions => "agent-suggestions",
            OnOff::ConfirmClose => "confirm-close",
            OnOff::StatusBar => "status-bar",
            OnOff::AgentUpdates => "agent-updates",
            OnOff::CheckUpdates => "check-updates",
            OnOff::UsagePing => "usage-ping",
            OnOff::KeepRunning => "persistent-sessions",
            OnOff::CommandBlocks => "command-blocks",
            OnOff::ShellCards => "shell-cards",
            OnOff::AddressBar => "browser-address-bar",
            OnOff::KeepData => "browser-keep-data",
            OnOff::CursorGlide => "cursor-glide",
            OnOff::CursorGlow => "cursor-glow",
            OnOff::CursorColor => "cursor-color",
        }
    }

    /// The values to write for `on`: none for the default, which removes the line.
    fn values(self, on: bool) -> Vec<String> {
        match self {
            OnOff::Animations => prefs::animations_values(on),
            OnOff::AgentSweep => prefs::agent_sweep_values(on),
            OnOff::Festive => prefs::festive_values(on),
            OnOff::AgentSuggestions => prefs::agent_suggestions_values(on),
            OnOff::ConfirmClose => prefs::confirm_close_values(on),
            OnOff::StatusBar => prefs::status_bar_values(on),
            OnOff::AgentUpdates => prefs::agent_updates_values(on),
            OnOff::CheckUpdates => prefs::check_updates_values(on),
            OnOff::UsagePing => prefs::usage_ping_values(on),
            OnOff::KeepRunning => prefs::persistence_values(on),
            OnOff::CommandBlocks => prefs::command_blocks_values(on),
            OnOff::ShellCards => prefs::shell_cards_values(on),
            OnOff::AddressBar => prefs::browser_address_bar_values(on),
            OnOff::KeepData => prefs::browser_keep_data_values(on),
            OnOff::CursorGlide => prefs::cursor_glide_values(on),
            OnOff::CursorGlow => prefs::cursor_glow_values(on),
            OnOff::CursorColor => prefs::cursor_color_values(on),
        }
    }

    /// Whether it is on now.
    fn current(self, cx: &App) -> bool {
        let a = cx.global::<Appearance>();
        match self {
            OnOff::Animations => fuxx_ui::platform::reduce_motion::Motion::get(cx).animations,
            OnOff::AgentSweep => a.agent_sweep,
            OnOff::Festive => Festive::get(cx).0,
            OnOff::AgentSuggestions => a.agent_suggestions,
            OnOff::ConfirmClose => a.confirm_close,
            OnOff::StatusBar => a.status_bar,
            OnOff::AgentUpdates => a.agent_updates,
            OnOff::CheckUpdates => a.check_updates,
            OnOff::UsagePing => a.usage_ping,
            OnOff::KeepRunning => a.persistent,
            OnOff::CommandBlocks => a.command_blocks,
            // Shown off while Command blocks is off (there are no marks to card).
            OnOff::ShellCards => a.shell_cards && a.command_blocks,
            OnOff::AddressBar => a.browser_address_bar,
            OnOff::KeepData => a.browser_keep_data,
            OnOff::CursorGlide => CursorPrefs::get(cx).glide,
            OnOff::CursorGlow => CursorPrefs::get(cx).glow,
            OnOff::CursorColor => CursorPrefs::get(cx).follows_status,
        }
    }
}

/// The section last shown, so Preferences opens on it again for the rest of the run.
#[derive(Default)]
struct LastSection(Section);

impl Global for LastSection {}

/// ⌘, (and File › Preferences…, the sidebar's gear, the title bar's button): in the fuxx window
/// in front, open the panel or close it; from another window (a browser window), bring the
/// first fuxx window forward and open it there.
pub fn open_or_activate(cx: &mut App) {
    // Action handlers run while the active window is checked out of the app, and a window that is
    // checked out can't be updated: deferred, this runs once the current update is over.
    cx.defer(|cx| {
        if let Some(front) = cx.active_window().and_then(|w| w.downcast::<Workspace>()) {
            let _ = front.update(cx, |ws, window, cx| ws.toggle_preferences(window, cx));
            return;
        }
        let first = cx
            .windows()
            .into_iter()
            .find_map(|w| w.downcast::<Workspace>());
        if let Some(first) = first {
            let _ = first.update(cx, |ws, window, cx| {
                window.activate_window();
                ws.open_preferences_at(last_section(cx), window, cx);
            });
        }
    });
}

/// The section Preferences opens on next: the one last shown in this run, else General.
pub(crate) fn last_section(cx: &App) -> Section {
    cx.try_global::<LastSection>()
        .map_or_else(Section::default, |l| l.0)
}

/// The panel's size in a `width` × `height` window (M11x): 880 × 580 pt, or the window less 24 pt
/// each side when that's smaller (never below nothing).
pub(crate) fn panel_size(width: f32, height: f32) -> (f32, f32) {
    (
        (width - 2.0 * PANEL_MARGIN).clamp(0.0, PANEL_WIDTH),
        (height - 2.0 * PANEL_MARGIN).clamp(0.0, PANEL_HEIGHT),
    )
}

/// The sound fields (by index) whose text, trimmed, isn't the saved link: what closing the panel
/// saves.
pub(crate) fn unsaved_fields(texts: &[String], saved: &[String]) -> Vec<usize> {
    texts
        .iter()
        .zip(saved)
        .enumerate()
        .filter(|(_, (text, saved))| text.trim() != saved.as_str())
        .map(|(i, _)| i)
        .collect()
}

/// Esc: a text field's own when it has the keys (it puts back what was saved), else it closes
/// the panel.
pub(crate) fn dismiss_on_escape(field_focused: bool) -> bool {
    !field_focused
}

/// `Default` and every theme, the plugin each came from, and each one's swatch: what the
/// Appearance page lists, read from the current appearance.
fn theme_lists(cx: &App) -> (Vec<String>, Vec<Option<String>>, Vec<[Rgb; 8]>) {
    let appearance = cx.global::<Appearance>();
    let user_dir = appearance.user_theme_dir.clone();
    let plugin_themes = appearance.plugin_themes.clone();
    let plugin_names: Vec<String> = plugin_themes.iter().map(|t| t.name.clone()).collect();
    let themes = prefs::theme_choices(
        &crate::appearance::user_theme_names(user_dir.as_deref()),
        &plugin_names,
    );
    // The plugin behind each plugin theme, in the order of `themes`.
    let theme_plugins = themes
        .iter()
        .map(|n| {
            plugin_themes
                .iter()
                .find(|t| &t.name == n)
                .map(|t| t.plugin.clone())
        })
        .collect();
    // As the app reads a theme name (`appearance::read_theme_text`).
    let read_theme =
        |name: &str| crate::appearance::read_theme_text(name, user_dir.as_deref(), &plugin_themes);
    let swatches = themes
        .iter()
        .map(|name| prefs::swatch(&prefs::choice_theme(name, &read_theme)))
        .collect();
    (themes, theme_plugins, swatches)
}

pub struct PreferencesView {
    focus_handle: FocusHandle,
    /// The section shown beside the list.
    section: Section,
    /// `Default`, then every theme (built-in and the user's), worked out once.
    themes: Vec<String>,
    /// The display name of the plugin each theme came from (`None` for built-in and the user's),
    /// in the order of `themes`.
    theme_plugins: Vec<Option<String>>,
    /// Each theme's swatch (`prefs::swatch`: background, foreground, palette 1-6), in the order
    /// of `themes`.
    swatches: Vec<[Rgb; 8]>,
    /// `Default`, then the installed fixed-width families, worked out once (measuring is slow).
    fonts: Vec<String>,
    /// Every installed family, to tell which configured family is really in use.
    installed: Vec<String>,
    /// The family `Default` stands for, to draw that row in it.
    default_family: SharedString,
    /// The preview's screen, kept between redraws.
    preview: Rc<PreviewScreen>,
    /// The workspace the panel is over, whose sidebar has the tips card.
    workspace: WeakEntity<Workspace>,
    /// Whether the tips card is dismissed, kept in step with the workspace.
    tips_dismissed: bool,
    /// The font dropdown's list is open.
    font_menu: bool,
    /// The page's scroll (back to the top on a section change).
    scroll: ScrollHandle,
    /// Re-renders the highlighted rows and the colors when the appearance changes.
    _appearance: Subscription,
    /// Keeps `tips_dismissed` in step with the workspace.
    _workspace: Option<Subscription>,
    /// Each sound's link field (M11s, M11x; `SoundKey::ALL` order).
    sound_inputs: Vec<gpui::Entity<NameInput>>,
    /// Saves a field on Enter or as it loses focus; redraws when a sound loads or fails.
    _sounds: Vec<Subscription>,
    /// The Plugins page's GitHub link field; Enter installs.
    pub(crate) plugin_link: gpui::Entity<NameInput>,
    /// Enter in the link field; the Plugins global changing redraws and rebuilds the theme lists.
    _plugins: Vec<Subscription>,
    /// A field for each number setting of the installed plugins (M11au), made as the Plugins
    /// page draws and dropped when its plugin or setting goes.
    plugin_fields: Vec<PluginField>,
    /// Settings → Agents' versions (M11bk).
    agent_updates: gpui::Entity<agent_updates::UpdatesGroup>,
    /// Settings → Agents (M11aw); its sign-ins open in the workspace.
    agents_page: gpui::Entity<crate::accounts::AgentsPage>,
    /// The temp files' size and buttons (the temp-files chore), measured as Settings opens.
    temp_files: gpui::Entity<crate::temp_files::TempFilesRow>,
    /// Settings → Agents' sessions (M11az).
    pub(crate) agent_sessions: gpui::Entity<crate::agent_sessions::SessionsGroup>,
    /// Settings → Remote (M11bh).
    remote_page: gpui::Entity<crate::flying_fuxx::RemotePage>,
    /// Settings → Storage (M11be): measured the first time it's drawn.
    pub(crate) storage: gpui::Entity<crate::storage::StoragePage>,
}

/// One plugin number setting's field and what saves it.
struct PluginField {
    plugin: String,
    name: String,
    input: gpui::Entity<NameInput>,
    /// The text the page last put in the field: leaving it unchanged saves nothing.
    shown: String,
    _save: Subscription,
}

impl EventEmitter<DismissEvent> for PreferencesView {}

impl Focusable for PreferencesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// `section` is shown. Only on arriving: a look costs network requests, and GitHub's limit is small.
fn arrived(section: Section, cx: &mut App) {
    match section {
        Section::Plugins => plugins::check_updates(cx),
        Section::Agents => agent_updates::check(agent_updates::Why::PageOpened, cx),
        _ => {}
    }
}

impl PreferencesView {
    /// The panel over `workspace` (it opens it, so it is being updated: it passes the tips card's
    /// state, `tips_dismissed`, rather than be read here).
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        tips_dismissed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let appearance_sub = cx.observe_global::<Appearance>(|_, cx| cx.notify());
        let section = last_section(cx);
        // Reopening on a section is arriving there too.
        arrived(section, cx);

        // The tips card lives in the workspace's sidebar. Its workspace notifies often, so
        // redraw only when the card comes or goes.
        let workspace_sub = workspace.upgrade().map(|w| {
            cx.observe(&w, |this, workspace, cx| {
                let dismissed = workspace.read(cx).sidebar.hint_dismissed;
                if dismissed != this.tips_dismissed {
                    this.tips_dismissed = dismissed;
                    cx.notify();
                }
            })
        });

        let (themes, theme_plugins, swatches) = theme_lists(cx);
        let families = cx.global::<Appearance>().font_settings.families.clone();

        let text_system = cx.text_system().clone();
        let installed = text_system.all_font_names();
        // Monospace: a narrow "i" advances as far as a wide "m". A missing glyph means "not mono".
        let is_mono = |name: &str| {
            let id = text_system.resolve_font(&font(SharedString::from(name.to_string())));
            let size = px(MEASURE_SIZE);
            match (
                text_system.advance(id, size, 'i'),
                text_system.advance(id, size, 'm'),
            ) {
                (Ok(i), Ok(m)) => prefs::is_monospace(i.width.into(), m.width.into()),
                _ => false,
            }
        };
        let current = current_font(&families, &installed);
        let fonts = prefs::font_choices(&installed, &is_mono, current);
        let default_family = fonts::gpui_font(&fonts::from_entries(&[]), &installed).family;

        // The sound fields: saved on Enter, and as they lose focus; Escape puts back what was
        // saved (M11s).
        let links = fuxx_ui::platform::sounds::SoundPrefs::get(cx).links.clone();
        let sound_inputs: Vec<gpui::Entity<NameInput>> = SoundKey::ALL
            .iter()
            .map(|&key| {
                let text = links[key as usize].clone();
                cx.new(|cx| NameInput::new(text, window, cx))
            })
            .collect();
        let mut sound_subs: Vec<Subscription> = SoundKey::ALL
            .iter()
            .zip(&sound_inputs)
            .map(|(&key, input)| {
                cx.subscribe_in(input, window, move |_, input, event, window, cx| {
                    let saved =
                        fuxx_ui::platform::sounds::SoundPrefs::get(cx).links[key as usize].clone();
                    let text = match event {
                        NameInputEvent::Confirm(text) => text.clone(),
                        // Escape (the box still has focus): back to what was saved.
                        NameInputEvent::Cancel
                            if gpui::Focusable::focus_handle(input.read(cx), cx)
                                .is_focused(window) =>
                        {
                            input.update(cx, |input, cx| {
                                input.set_text(saved);
                                cx.notify();
                            });
                            return;
                        }
                        NameInputEvent::Cancel => input.read(cx).text().to_string(),
                    };
                    if text.trim() != saved {
                        apply(cx, key.key(), &sounds::values(&text));
                    }
                })
            })
            .collect();
        sound_subs.push(cx.observe_global::<sounds::Sounds>(|_, cx| cx.notify()));
        // However the panel closes (✕, Esc, ⌘W, ⌘,, a click outside, another box), a link typed
        // but not yet saved is kept.
        sound_subs.push(cx.on_release(|this, cx| this.save_fields(cx)));

        let plugin_link = cx.new(|cx| NameInput::new(String::new(), window, cx));
        let at = workspace.clone();
        let agent_sessions = cx.new(|cx| crate::agent_sessions::SessionsGroup::new(at, cx));
        sound_subs.push(cx.observe(&agent_sessions, |_, _, cx| cx.notify()));
        let sessions = agent_sessions.clone();
        let at = workspace.clone();
        let storage = cx.new(|cx| crate::storage::StoragePage::new(at, sessions, cx));
        // Its "Manage →": Settings → Agents, at that agent's sessions.
        sound_subs.push(cx.subscribe(
            &storage,
            |this, _, crate::storage::ManageSessions(agent), cx| {
                this.select(Section::Agents, cx);
                (this.agent_sessions).update(cx, |group, cx| group.show_list(agent, cx));
            },
        ));
        let asked = workspace.clone();
        let agents_page = cx.new(|cx| {
            crate::accounts::AgentsPage::new(
                move |ask, window, cx| {
                    let _ = asked.update(cx, |w, cx| w.sign_in_asked(ask, window, cx));
                },
                cx,
            )
        });
        let plugin_subs = vec![
            // A plugin installed or removed changes the theme list, so the Appearance page
            // is rebuilt without reopening the panel.
            cx.observe_global::<plugins::Plugins>(|this, cx| {
                (this.themes, this.theme_plugins, this.swatches) = theme_lists(cx);
                cx.notify();
            }),
            cx.subscribe_in(&plugin_link, window, |_, input, event, window, cx| {
                if let NameInputEvent::Confirm(text) = event {
                    // Enter with focus in the box is Install; a blur is not.
                    if gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window) {
                        plugins::install(text, window, cx);
                    }
                }
            }),
        ];

        Self {
            focus_handle,
            section,
            themes,
            theme_plugins,
            swatches,
            fonts,
            installed,
            default_family,
            preview: Rc::default(),
            workspace,
            tips_dismissed,
            font_menu: false,
            scroll: ScrollHandle::new(),
            _appearance: appearance_sub,
            _workspace: workspace_sub,
            sound_inputs,
            _sounds: sound_subs,
            plugin_link,
            _plugins: plugin_subs,
            plugin_fields: Vec::new(),
            agent_updates: cx.new(agent_updates::UpdatesGroup::new),
            agents_page,
            temp_files: cx.new(crate::temp_files::TempFilesRow::new),
            agent_sessions,
            storage,
            remote_page: cx.new(crate::flying_fuxx::RemotePage::new),
        }
    }

    /// The field of plugin `plugin`'s number setting `name`, once the page has made it.
    pub(crate) fn plugin_field(&self, plugin: &str, name: &str) -> Option<gpui::Entity<NameInput>> {
        self.plugin_fields
            .iter()
            .find(|f| f.plugin == plugin && f.name == name)
            .map(|f| f.input.clone())
    }

    /// Make a field for each installed plugin's number setting that has none, and drop the fields
    /// of settings that are gone. A field the user isn't in takes a kept value that changed (a
    /// plugin update can move a default). Enter, or leaving a field whose text the user changed,
    /// keeps a new number; anything else (and Escape) puts the kept value back.
    fn sync_plugin_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted: Vec<(String, plugin_settings::Setting)> = cx
            .try_global::<plugins::Plugins>()
            .map(|p| {
                p.records
                    .iter()
                    .flat_map(|r| {
                        r.settings
                            .iter()
                            .filter(|s| s.kind == plugin_settings::Kind::Number)
                            .map(|s| (r.id.clone(), s.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.plugin_fields.retain(|f| {
            wanted
                .iter()
                .any(|(plugin, s)| *plugin == f.plugin && s.name == f.name)
        });
        for (plugin, setting) in wanted {
            let now = plugin_settings::current(
                &cx.global::<Appearance>().plugin_values,
                &plugin,
                &setting,
            );
            if let Some(field) = self
                .plugin_fields
                .iter_mut()
                .find(|f| f.plugin == plugin && f.name == setting.name)
            {
                let focused =
                    gpui::Focusable::focus_handle(field.input.read(cx), cx).is_focused(window);
                if let Some(text) = preferences_plugins::field_refresh(&field.shown, &now, focused)
                {
                    field.input.update(cx, |input, cx| {
                        input.set_text(text.clone());
                        cx.notify();
                    });
                    field.shown = text;
                }
                continue;
            }
            let input = cx.new(|cx| NameInput::new(now.clone(), window, cx));
            let (id, name) = (plugin.clone(), setting.name.clone());
            let save = cx.subscribe_in(&input, window, move |this, input, event, window, cx| {
                // The setting as installed now, not as it was when the field was made.
                let Some(s) = plugins::declared_setting(cx, &id, &name) else {
                    return;
                };
                let kept =
                    plugin_settings::current(&cx.global::<Appearance>().plugin_values, &id, &s);
                let Some(field) = this
                    .plugin_fields
                    .iter_mut()
                    .find(|f| f.plugin == id && f.name == name)
                else {
                    return;
                };
                let edit = match event {
                    NameInputEvent::Confirm(text) => preferences_plugins::number_edit(text, &kept),
                    // Escape (the box still has focus): back to what was kept.
                    NameInputEvent::Cancel
                        if gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window) =>
                    {
                        preferences_plugins::NumberEdit::Revert
                    }
                    // Left: as Enter, if the user typed anything.
                    NameInputEvent::Cancel => {
                        preferences_plugins::number_left(input.read(cx).text(), &field.shown, &kept)
                    }
                };
                match edit {
                    preferences_plugins::NumberEdit::Save(value) => {
                        field.shown = value.clone();
                        plugins::set_setting(&id, &s, &value, cx)
                    }
                    _ => {
                        field.shown = kept.clone();
                        input.update(cx, |input, cx| {
                            input.set_text(kept);
                            cx.notify();
                        })
                    }
                }
            });
            self.plugin_fields.push(PluginField {
                plugin,
                name: setting.name,
                input,
                shown: now,
                _save: save,
            });
        }
    }

    #[cfg(feature = "ui-shots")]
    pub(crate) fn agents_page(&self) -> gpui::Entity<crate::accounts::AgentsPage> {
        self.agents_page.clone()
    }

    /// The section shown.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn section(&self) -> Section {
        self.section
    }

    /// For the screenshots: show `section`, with the tips card dismissed or not.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shown_as(&mut self, section: Section, tips_dismissed: bool) {
        self.section = section;
        self.tips_dismissed = tips_dismissed;
    }

    /// For the screenshots: the page's scroll.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn scroll_for_shots(&self) -> ScrollHandle {
        self.scroll.clone()
    }

    /// Show `section` from its top, and open on it next time in this run.
    pub(crate) fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        if section != self.section {
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            arrived(section, cx);
        }
        self.section = section;
        self.font_menu = false;
        cx.set_global(LastSection(section));
        cx.notify();
    }

    /// Save each sound field whose text isn't its saved link.
    fn save_fields(&self, cx: &mut App) {
        let texts: Vec<String> = self
            .sound_inputs
            .iter()
            .map(|input| input.read(cx).text().to_string())
            .collect();
        let saved = fuxx_ui::platform::sounds::SoundPrefs::get(cx).links.clone();
        for i in unsaved_fields(&texts, &saved) {
            let key = SoundKey::ALL[i];
            apply(cx, key.key(), &sounds::values(&texts[i]));
        }
    }

    /// A sound's link field has the keys.
    fn field_focused(&self, window: &Window, cx: &App) -> bool {
        self.sound_inputs
            .iter()
            .chain(std::iter::once(&self.plugin_link))
            .chain(self.plugin_fields.iter().map(|f| &f.input))
            .any(|input| input.focus_handle(cx).contains_focused(window, cx))
    }

    /// Esc closes the font list, else the panel (not while a field has the keys: it's the
    /// field's); up and down move through the sections.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.font_menu {
                self.font_menu = false;
                cx.notify();
                cx.stop_propagation();
            } else if dismiss_on_escape(self.field_focused(window, cx)) {
                cx.emit(DismissEvent);
                cx.stop_propagation();
            }
            return;
        }
        if self.field_focused(window, cx) {
            return;
        }
        let down = match key {
            "down" => true,
            "up" => false,
            _ => return,
        };
        self.select(self.section.step(down), cx);
        cx.stop_propagation();
    }

    /// "Show again": the sidebar shows the tips card, and remembers that.
    fn show_tips_card(&mut self, cx: &mut Context<Self>) {
        if let Some(workspace) = self.workspace.upgrade() {
            workspace.update(cx, |workspace, cx| workspace.show_hint(cx));
        }
    }

    fn current_theme(&self, a: &Appearance) -> String {
        a.theme_name
            .clone()
            .unwrap_or_else(|| DEFAULT_CHOICE.to_string())
    }

    fn current_font(&self, a: &Appearance) -> String {
        current_font(&a.font_settings.families, &self.installed)
            .unwrap_or(DEFAULT_CHOICE)
            .to_string()
    }

    /// The family a font choice is drawn in (`Default`: the one it stands for).
    fn family_of(&self, name: &str) -> SharedString {
        if name == DEFAULT_CHOICE {
            self.default_family.clone()
        } else {
            SharedString::from(name.to_string())
        }
    }

    /// The sections down the left: "Settings", the sections (a soft fill on the one shown), and
    /// fuxx's version at the foot.
    fn nav(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .w(px(NAV_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(10.0))
            .pt(px(18.0))
            .pb(px(14.0))
            .rounded_l(px(PANEL_RADIUS))
            .bg(hsla(ui.sidebar_background))
            .border_r_1()
            .border_color(hsla(ui.divider))
            .child(
                div()
                    .pl(px(10.0))
                    .pb(px(6.0))
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_faint))
                    .child("Settings"),
            )
            .children(Section::ALL.iter().enumerate().map(|(i, &section)| {
                let current = section == self.section;
                let ink = if current { ui.text } else { ui.text_dim };
                div()
                    .id(("section", i))
                    .h(px(NAV_ROW))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .rounded(px(9.0))
                    .text_size(px(ROW_NAME_SIZE))
                    .text_color(hsla(ink))
                    .when(current, |r| r.bg(hsla(ui.row_active)))
                    .when(!current, |r| r.hover(|s| s.bg(hsla(ui.row_hover))))
                    .cursor_pointer()
                    .child(fuxx_ui::icons::icon(section.icon(), px(14.0), hsla(ink)))
                    .child(section.title())
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.select(section, cx)),
                    )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .px(px(10.0))
                    .text_size(px(EXPLANATION_SIZE))
                    .text_color(hsla(ui.text_faint))
                    .child(format!("fuxx {}", env!("CARGO_PKG_VERSION"))),
            )
    }

    /// The page: its title, the line under it, (Appearance) the preview, then its groups.
    fn page(&self, theme: Theme, ui: UiColors, cx: &Context<Self>) -> impl IntoElement {
        let section = self.section;
        let page = div()
            .id("preferences-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(PAGE_PAD_X))
            .pt(px(PAGE_PAD_TOP))
            .pb(px(PAGE_PAD_X))
            .flex()
            .flex_col();
        // Show sessions (M11az): an agent's list in place of the page.
        if section == Section::Agents && self.agent_sessions.read(cx).listing() {
            return page.child(self.agent_sessions.clone());
        }
        page.child(
            div()
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(section.title()),
        )
        .child(
            div()
                .mt(px(6.0))
                .mb(px(24.0))
                .text_size(px(LEDE_SIZE))
                .text_color(hsla(ui.text_dim))
                .child(section.lede()),
        )
        .when(section == Section::Appearance, |page| {
            page.child(self.preview(theme, ui))
        })
        .children(section.groups().iter().map(|group| {
            div()
                .flex()
                .flex_col()
                .mb(px(24.0))
                .child(
                    div()
                        .mb(px(10.0))
                        .text_size(px(GROUP_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(group.title),
                )
                .child(if group.rows == [Control::Theme] {
                    self.theme_tiles(ui, cx).into_any_element()
                } else {
                    self.card(group, ui, cx).into_any_element()
                })
        }))
    }

    /// A group's card: its rows, split by hairlines.
    fn card(&self, group: &Group, ui: UiColors, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(ui.card))
            .children(group.rows.iter().enumerate().map(|(i, &control)| {
                self.row(control, ui, cx)
                    .when(i > 0, |r| r.border_t_1().border_color(hsla(ui.divider)))
            }))
    }

    /// One row: the setting's name and its explanation (and a sound's problem) at the left, its
    /// control at the right.
    fn row(&self, control: Control, ui: UiColors, cx: &Context<Self>) -> Div {
        // The list draws its own rows, each with its buttons.
        if control == Control::PluginList {
            return preferences_plugins::plugin_cards(self, ui, cx);
        }
        if control == Control::AgentUpdates {
            return div().child(self.agent_updates.clone());
        }
        if control == Control::AgentAccounts {
            return div().child(self.agents_page.clone());
        }
        if control == Control::AgentSessions {
            return div().child(self.agent_sessions.clone());
        }
        if control == Control::Storage {
            return div().child(self.storage.clone());
        }
        if control == Control::RemoteChat {
            return div().child(self.remote_page.clone());
        }
        let problem = match control {
            Control::Sound(key) => sounds::problem(key, cx),
            _ => None,
        };
        // At least `WORDS_MIN` wide: in a narrow panel the control goes under the words.
        let words = div()
            .flex_1()
            .min_w(px(WORDS_MIN))
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(div().text_size(px(ROW_NAME_SIZE)).child(control.label()))
            .when(!control.explanation().is_empty(), |w| {
                w.child(
                    div()
                        .text_size(px(EXPLANATION_SIZE))
                        .text_color(hsla(ui.text_dim))
                        .child(control.explanation()),
                )
            })
            .children(problem.map(|problem| {
                div()
                    .text_size(px(EXPLANATION_SIZE))
                    .text_color(hsla(match problem {
                        sounds::DOWNLOADING => ui.text_faint,
                        _ => ui.ring_waiting,
                    }))
                    .child(problem)
            }));
        let element = match control {
            Control::Theme => div().into_any_element(),
            Control::Font => self.font_dropdown(ui, cx).into_any_element(),
            Control::Size => size_row(ui, cx).into_any_element(),
            Control::Ligatures => ligature_switch(ui, cx).into_any_element(),
            Control::Restore => restore_switch(ui, cx).into_any_element(),
            Control::TipsCard => self.tips_card_button(ui, cx).into_any_element(),
            Control::UsagePingShow => crate::usage_ping::show_button(ui).into_any_element(),
            Control::CursorStyle => cursor_style_switch(ui, cx).into_any_element(),
            Control::CursorFun => cursor_fun_switch(ui, cx).into_any_element(),
            Control::OpenLinks => open_links_switch(ui, cx).into_any_element(),
            Control::Agents => agents_switch(ui, cx).into_any_element(),
            Control::TempFiles => self.temp_files.clone().into_any_element(),
            Control::TempKeep => crate::temp_files::keep_switch(ui, cx).into_any_element(),
            Control::AgentSessionsKeep => {
                crate::agent_sessions::keep_switch(ui, cx).into_any_element()
            }
            Control::Switch(s) => on_off_switch(s, ui, cx).into_any_element(),
            Control::Sound(key) => self.sound_control(key, ui, cx).into_any_element(),
            Control::PluginInstall => {
                preferences_plugins::install_card(self, ui, cx).into_any_element()
            }
            Control::PluginList
            | Control::AgentUpdates
            | Control::AgentAccounts
            | Control::AgentSessions
            | Control::Storage
            | Control::RemoteChat => div().into_any_element(),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(16.0))
            .gap_y(px(10.0))
            .px(px(16.0))
            .py(px(12.0))
            .child(words)
            .child(div().flex_none().ml_auto().child(element))
    }

    /// The themes as tiles, four to a row: each a small screen in its colours and its name; the
    /// one in use outlined in the accent colour, with a ✓.
    fn theme_tiles(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let selected = self.current_theme(cx.global::<Appearance>());
        let blank = [Rgb { r: 0, g: 0, b: 0 }; 8];
        let tiles: Vec<AnyElement> = self
            .themes
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let current = name.eq_ignore_ascii_case(&selected);
                let colours = self.swatches.get(i).copied().unwrap_or(blank);
                let values: Vec<String> = if name == DEFAULT_CHOICE {
                    vec![]
                } else {
                    vec![name.clone()]
                };
                let screen = div()
                    .h(px(TILE_SCREEN))
                    .rounded(px(7.0))
                    .bg(hsla(colours[0]))
                    .px(px(8.0))
                    .py(px(7.0))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .child(
                        div()
                            .w(px(46.0))
                            .h(px(4.0))
                            .rounded(px(2.0))
                            .bg(hsla(colours[1])),
                    )
                    .child(
                        div().flex().gap(px(3.0)).children(
                            colours[2..7]
                                .iter()
                                .map(|&c| div().size(px(9.0)).rounded(px(3.0)).bg(hsla(c))),
                        ),
                    );
                div()
                    .id(("theme-tile", i))
                    .flex_1()
                    .min_w(px(0.0))
                    .p(px(8.0))
                    .rounded(px(12.0))
                    .bg(hsla(ui.card))
                    .border_1()
                    .border_color(hsla(if current { ui.accent } else { ui.card_border }))
                    .when(!current, |t| t.hover(|s| s.bg(hsla(ui.card_hover))))
                    .cursor_pointer()
                    .child(screen)
                    .child(
                        div()
                            .mt(px(7.0))
                            .flex()
                            .justify_between()
                            .gap(px(4.0))
                            .text_size(px(EXPLANATION_SIZE))
                            .child(div().min_w(px(0.0)).truncate().child(name.clone()))
                            .when(current, |n| {
                                n.child(div().text_color(hsla(ui.accent)).child("\u{2713}"))
                            }),
                    )
                    .children(self.theme_plugins.get(i).cloned().flatten().map(|plugin| {
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(EXPLANATION_SIZE))
                            .text_color(hsla(ui.text_faint))
                            .child(plugin)
                    }))
                    .on_click(
                        cx.listener(move |_, _: &ClickEvent, _, cx| apply(cx, "theme", &values)),
                    )
                    .into_any_element()
            })
            .collect();
        let mut rows = div().flex().flex_col().gap(px(10.0));
        let mut tiles = tiles.into_iter().peekable();
        while tiles.peek().is_some() {
            let mut row = div().flex().gap(px(10.0));
            for _ in 0..TILES_PER_ROW {
                row = row.child(match tiles.next() {
                    Some(tile) => tile,
                    // The last row's empty places, sized as a tile is (its padding and
                    // border), keep the tiles their width.
                    None => div()
                        .flex_1()
                        .min_w(px(0.0))
                        .p(px(8.0))
                        .border_1()
                        .border_color(gpui::transparent_black())
                        .into_any_element(),
                });
            }
            rows = rows.child(row);
        }
        rows
    }

    /// The font: a pill with the font in use (in its face); a click opens the list under it.
    fn font_dropdown(&self, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let current = self.current_font(cx.global::<Appearance>());
        div()
            .id("font-dropdown")
            .relative()
            .w(px(DROPDOWN_WIDTH))
            .h(px(SIZE_ROW + 2.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .rounded(px(9.0))
            .bg(hsla(ui.row_active))
            .hover(|s| s.bg(hsla(ui.row_hover)))
            .cursor_pointer()
            .text_size(px(13.0))
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .font_family(self.family_of(&current))
                    .child(current),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(hsla(ui.text_dim))
                    .child("\u{2304}"),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.font_menu = !this.font_menu;
                cx.notify();
            }))
            .when(self.font_menu, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(SIZE_ROW + 6.0))
                        .right_0()
                        .child(popup::placed(
                            Placement::here()
                                .anchor(Anchor::TopRight)
                                .snap(px(8.0))
                                .over(),
                            self.font_menu_list(ui, cx),
                        )),
                )
            })
    }

    /// The font list: Default first, each name in its own face; a pick closes it.
    fn font_menu_list(&self, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let selected = self.current_font(cx.global::<Appearance>());
        div()
            .id("font-menu")
            .occlude()
            .w(px(FONT_MENU_WIDTH))
            .max_h(px(FONT_MENU_ROWS * FONT_MENU_ROW + 10.0))
            .overflow_y_scroll()
            .p(px(4.0))
            .rounded(px(10.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![raised(ui)])
            .text_size(px(13.0))
            .text_color(hsla(ui.text))
            .children(self.fonts.iter().enumerate().map(|(i, name)| {
                let current = name.eq_ignore_ascii_case(&selected);
                let values: Vec<String> = if name == DEFAULT_CHOICE {
                    vec![]
                } else {
                    vec![name.clone()]
                };
                div()
                    .id(("font", i))
                    .h(px(FONT_MENU_ROW))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .when(current, |r| r.bg(hsla(ui.row_active)))
                    .hover(|s| s.bg(hsla(ui.row_hover)))
                    .cursor_pointer()
                    .child(
                        div()
                            .min_w(px(0.0))
                            .truncate()
                            .font_family(self.family_of(name))
                            .child(name.clone()),
                    )
                    .when(current, |r| {
                        r.child(div().text_color(hsla(ui.accent)).child("\u{2713}"))
                    })
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.font_menu = false;
                        cx.notify();
                        apply(cx, "font-family", &values);
                    }))
            }))
    }

    /// A sound's control (M11s, M11x): its switch, its link's field and ▶ (plays it).
    fn sound_control(&self, key: SoundKey, ui: UiColors, cx: &Context<Self>) -> Div {
        let input = self.sound_inputs[key as usize].clone();
        let on_now = fuxx_ui::platform::sounds::SoundPrefs::get(cx).on[key as usize];
        // Empty: what goes in it, faint, until it's typed in.
        let empty = input.read(cx).text().is_empty();
        // The field is the input's own box; while it's empty, what goes in it lies over it, faint.
        let field = div()
            .relative()
            .w(px(SOUND_FIELD))
            .h(px(SWITCH))
            .flex()
            .items_center()
            .text_size(px(EXPLANATION_SIZE))
            .child(input)
            .when(empty, |f| {
                f.child(
                    div()
                        .absolute()
                        .left(px(10.0))
                        .top_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .text_color(hsla(ui.text_faint))
                        .child(sounds::HINT),
                )
            });
        let play = div()
            .id(("sound-play", key as usize))
            .flex_none()
            .size(px(SWITCH))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.0))
            .bg(hsla(ui.row_active))
            .text_size(px(11.0))
            .text_color(hsla(ui.text_dim))
            .cursor_pointer()
            .hover(|s| s.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
            .child("\u{25b6}")
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| sounds::play(key, cx)));
        // On / Off (2026-11-11, your call): off silences it and keeps its link.
        let toggle = toggle((key.switch_key(), 0usize), on_now, ui).on_click(cx.listener(
            move |_, _: &ClickEvent, _, cx| {
                let on = !fuxx_ui::platform::sounds::SoundPrefs::get(cx).on[key as usize];
                apply(cx, key.switch_key(), &sounds::switch_values(on));
            },
        ));
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(toggle)
            .child(field)
            .child(play)
    }

    /// "Show again"; greyed, with "Shown" beside it, while the card shows.
    fn tips_card_button(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        let dismissed = self.tips_dismissed;
        let button = row_button("tips-card", "Show again", ui)
            .text_color(hsla(if dismissed { ui.text } else { ui.text_faint }))
            .when(dismissed, |b| {
                b.hover(|s| s.bg(hsla(ui.row_hover)))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.show_tips_card(cx)))
            });
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_3()
            .when(!dismissed, |row| {
                row.child(
                    div()
                        .text_size(px(text::META))
                        .text_color(hsla(ui.text_faint))
                        .child("Shown"),
                )
            })
            .child(button)
    }

    /// The live preview across the page: a terminal screen in the current theme, font, size and
    /// ligatures, with its caption.
    fn preview(&self, theme: Theme, ui: UiColors) -> Div {
        let kept = self.preview.clone();
        let screen = div()
            .w_full()
            .h(px(PREVIEW_HEIGHT))
            // Inside the border, clear of its rounded corners: the screen is painted square.
            .p(px(8.0))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(hsla(ui.card_border))
            .bg(hsla(theme.background))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        let theme = &theme;
                        paint_fixed_screen(theme, bounds, window, cx, |dims| {
                            kept.get(theme, dims, || {
                                grid::fixed_screen(
                                    &preview_text_for(dims.cols, dims.rows),
                                    dims,
                                    &theme.term_colors(),
                                )
                            })
                        })
                    },
                )
                .size_full(),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .mb(px(24.0))
            .child(screen)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_faint))
                    .child("Preview \u{2014} changes as you pick."),
            )
    }
}

/// The panel's raised shadow, and the font list's.
fn raised(ui: UiColors) -> BoxShadow {
    BoxShadow {
        color: Hsla {
            a: 0.45,
            ..hsla(ui.shadow)
        },
        offset: point(px(0.0), px(24.0)),
        blur_radius: px(64.0),
        spread_radius: px(0.0),
        inset: false,
    }
}

impl Render for PreferencesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.section == Section::Plugins {
            self.sync_plugin_fields(window, cx);
        }
        let theme = *cx.theme();
        let ui = theme.ui();
        let close = div()
            .id("preferences-close")
            .absolute()
            .top(px(16.0))
            .right(px(18.0))
            .size(px(CLOSE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .text_size(px(15.0))
            .text_color(hsla(ui.text_dim))
            .hover(|s| s.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
            .cursor_pointer()
            .child("\u{2715}")
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(DismissEvent)));
        // While the font list is open, a click anywhere else on the panel closes it.
        let backdrop = self.font_menu.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.font_menu = false;
                        cx.notify();
                    }),
                )
        });
        div()
            .key_context("Preferences")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &CloseSession, _, cx| cx.emit(DismissEvent)))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .rounded(px(PANEL_RADIUS))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![raised(ui)])
            .text_size(px(ROW_NAME_SIZE))
            .text_color(hsla(ui.text))
            .child(self.nav(ui, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .child(self.page(theme, ui, cx))
                    .child(close),
            )
            .children(backdrop)
    }
}

/// The size row: smaller, the size, bigger.
fn size_row(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let size_label = format!("{} pt", format_size(cx.global::<Appearance>().font_size));
    let step_button = |id: &'static str, label: &'static str, step: prefs::FontStep| {
        button(id, ui)
            .child(label)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                step_font_size(cx, step);
            }))
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap_3()
        .child(step_button(
            "size-down",
            "\u{2212}",
            prefs::FontStep::Smaller,
        ))
        .child(
            div()
                .min_w(px(56.0))
                .flex()
                .justify_center()
                .font_features(crate::sidebar::tabular())
                .child(size_label),
        )
        .child(step_button("size-up", "+", prefs::FontStep::Bigger))
}

/// Ligatures on / off (a switch): rewrites the `font-feature` lines, keeping every other
/// feature.
fn ligature_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Stateful<Div> {
    let ligatures = prefs::ligatures_on(&cx.global::<Appearance>().font_settings.features);
    toggle("ligatures", ligatures, ui).on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
        let features = cx.global::<Appearance>().font_settings.features.clone();
        let on = !prefs::ligatures_on(&features);
        apply(cx, "font-feature", &prefs::feature_lines(&features, on));
    }))
}

/// Restore sessions: Off, Layout, or Layout + agents.
fn restore_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let restore = cx.global::<Appearance>().restore;
    let restore_option = |id: &'static str, label: &'static str, mode: RestoreMode| {
        option(id, mode == restore, ui)
            .child(label)
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                if cx.global::<Appearance>().restore != mode {
                    // The default (agents) is the absence of the line.
                    let values = if mode == RestoreMode::default() {
                        vec![]
                    } else {
                        vec![mode.as_str().to_string()]
                    };
                    apply(cx, "session-restore", &values);
                }
            }))
    };
    switch(ui)
        .child(restore_option("restore-off", "Off", RestoreMode::Off))
        .child(restore_option(
            "restore-layout",
            "Layout",
            RestoreMode::Layout,
        ))
        .child(restore_option(
            "restore-agents",
            "Layout + agents",
            RestoreMode::Agents,
        ))
}

/// A segmented choice for `key` (the shared shape of the choices below): one option per `all`, the one `read` from
/// the settings in use marked (the app's or the UI kit's); a click on another writes its `values`.
pub(crate) fn choice_switch<T: Copy + PartialEq + 'static>(
    key: &'static str,
    all: &[T],
    label: fn(T) -> &'static str,
    read: fn(&App) -> T,
    values: fn(T) -> Vec<String>,
    ui: UiColors,
    cx: &Context<PreferencesView>,
) -> Div {
    let now = read(cx);
    switch(ui).children(all.iter().copied().enumerate().map(|(i, c)| {
        option((key, i), c == now, ui)
            .child(label(c))
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                // Clicking the option already chosen changes nothing.
                if read(cx) != c {
                    apply(cx, key, &values(c));
                }
            }))
    }))
}

/// The cursor's shape when no program has chosen one: Bar, Underline, Hollow or Block.
fn cursor_style_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| CursorPrefs::get(cx).shape;
    choice_switch(
        "cursor-style",
        &CursorShapeSetting::ALL,
        CursorShapeSetting::label,
        read,
        prefs::cursor_style_values,
        ui,
        cx,
    )
}

/// The cursor's Fun: Off, Trail or Sparks.
fn cursor_fun_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| CursorPrefs::get(cx).fun;
    choice_switch(
        "cursor-fun",
        &CursorFun::ALL,
        CursorFun::label,
        read,
        prefs::cursor_fun_values,
        ui,
        cx,
    )
}

/// Where a clicked link opens: a split on the right, a tab in this pane, the default browser.
fn open_links_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| cx.global::<Appearance>().open_links_in;
    choice_switch(
        "open-links-in",
        &OpenLinksIn::ALL,
        OpenLinksIn::label,
        read,
        prefs::open_links_values,
        ui,
        cx,
    )
}

/// How new agent tabs talk to their agent: Terminal Agentic or ACP (M11av).
fn agents_switch(ui: UiColors, cx: &Context<PreferencesView>) -> Div {
    let read = |cx: &App| cx.global::<Appearance>().agent_protocol;
    choice_switch(
        "agent-protocol",
        &Protocol::ALL,
        Protocol::label,
        read,
        prefs::agent_protocol_values,
        ui,
        cx,
    )
}

/// An on / off switch for `setting` (M11x): a click turns it the other way.
fn on_off_switch(setting: OnOff, ui: UiColors, cx: &Context<PreferencesView>) -> Stateful<Div> {
    let on_now = setting.current(cx);
    if !switch_enabled(setting, cx.global::<Appearance>().command_blocks) {
        // Disabled (M11ab): shown off, faint, no click.
        return toggle(setting.key(), false, ui).opacity(0.5);
    }
    toggle(setting.key(), on_now, ui).on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
        let on = !setting.current(cx);
        apply(cx, setting.key(), &setting.values(on));
        // Off forgets the days waiting at once, not at the next send (M11bg).
        if setting == OnOff::UsagePing && !on {
            crate::usage_ping::forget_days(cx);
        }
    }))
}

/// Whether a switch can be turned (M11ab): "Commands as cards" only while Command blocks is on
/// (`command_blocks`); every other switch always.
fn switch_enabled(setting: OnOff, command_blocks: bool) -> bool {
    setting != OnOff::ShellCards || command_blocks
}

/// A settings row's button ("Show again", "Show what's sent"): the caller adds its text colour and click.
pub(crate) fn row_button(id: &'static str, label: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(SIZE_ROW + 2.0))
        .flex()
        .items_center()
        .px(px(14.0))
        .rounded(px(9.0))
        .bg(hsla(ui.row_active))
        .text_size(px(13.0))
        .child(label)
}

/// A switch (M11x): a 38 × 22 pt track, filled in the accent colour with its knob at the right
/// when on, grey with its knob at the left when off.
pub(crate) fn toggle(id: impl Into<ElementId>, on: bool, ui: UiColors) -> Stateful<Div> {
    let inset = (TOGGLE_HEIGHT - TOGGLE_KNOB) / 2.0;
    div()
        .id(id)
        .flex_none()
        .w(px(TOGGLE_WIDTH))
        .h(px(TOGGLE_HEIGHT))
        .px(px(inset))
        .flex()
        .items_center()
        .when(on, |t| t.justify_end())
        .rounded(px(TOGGLE_HEIGHT / 2.0))
        .bg(hsla(if on { ui.accent } else { ui.divider }))
        .cursor_pointer()
        .child(
            div()
                .size(px(TOGGLE_KNOB))
                .rounded(px(TOGGLE_KNOB / 2.0))
                .bg(hsla(if on { ui.on_accent } else { ui.text_dim })),
        )
}

/// The preview's screen, kept between frames: built again only when the theme or the grid
/// (font, size, window) changes, not on every hover redraw.
#[derive(Default)]
struct PreviewScreen(RefCell<Option<(Theme, TermDims, GridSnapshot)>>);

impl PreviewScreen {
    /// The screen for `theme` at `dims`, from `build` unless the last one was for the same.
    fn get(
        &self,
        theme: &Theme,
        dims: TermDims,
        build: impl FnOnce() -> GridSnapshot,
    ) -> GridSnapshot {
        let mut kept = self.0.borrow_mut();
        match &*kept {
            Some((t, d, screen)) if t == theme && *d == dims => screen.clone(),
            _ => {
                let screen = build();
                *kept = Some((*theme, dims, screen.clone()));
                screen
            }
        }
    }
}

/// What the preview shows, for a screen `cols` wide: a prompt, a coloured `ls`, a diff with code
/// that ligatures join (`==`, `!=`, `&&`, `>=`), and an agent asking a question in a box. Every
/// line fits: the `ls` lists what fits, the box is at most 26 columns inside and its text wraps,
/// and below `BOX_MIN_COLS` there is no box. Palette colours only, so it is drawn in the theme's
/// own. The cursor is hidden.
fn preview_text(cols: usize) -> String {
    let prompt = if cols >= 16 {
        "\x1b[34m~/api\x1b[0m $ "
    } else {
        "$ "
    };
    // `ls`: as many entries as fit (at least one), two spaces apart.
    let entries = [
        ("src", "\x1b[1;34m"),
        ("tests", "\x1b[1;34m"),
        ("run.sh", "\x1b[32m"),
        ("Cargo.toml", ""),
    ];
    let mut ls = String::new();
    let mut used = 0;
    for (i, (name, style)) in entries.iter().enumerate() {
        let width = name.len() + if i == 0 { 0 } else { 2 };
        if i > 0 && used + width > cols {
            break;
        }
        let gap = if i == 0 { "" } else { "  " };
        ls.push_str(&format!("{gap}{style}{name}\x1b[0m"));
        used += width;
    }
    let mut lines = vec![
        format!("\x1b[?25l{prompt}ls"),
        ls,
        // 16 lines in all with the box, the rows the preview has at the default size.
        format!("{prompt}git diff"),
        "\x1b[31m- ok = a == b\x1b[0m".to_string(),
        "\x1b[32m+ ok = a != b\x1b[0m".to_string(),
        "\x1b[32m+   && n >= 8\x1b[0m".to_string(),
        format!("{prompt}claude"),
    ];
    if cols >= BOX_MIN_COLS {
        lines.push(String::new());
        lines.extend(agent_box(cols));
    }
    // No newline after the last line: it would take a row, and scroll the first away.
    lines.join("\r\n")
}

/// The preview's text for a `cols` × `rows` screen (M11x): on a short, wide screen (the page's
/// preview) the agent's box goes beside the text, so no line scrolls away; else `preview_text`.
fn preview_text_for(cols: usize, rows: usize) -> String {
    const FULL_ROWS: usize = 16;
    let text: Vec<String> = preview_text(BESIDE_TEXT_COLS)
        .split("\r\n")
        .take_while(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    let boxed = agent_box(BOX_COLS);
    if rows >= FULL_ROWS || cols < BESIDE_TEXT_COLS + BESIDE_GAP + BOX_COLS {
        return preview_text(cols);
    }
    (0..text.len().max(boxed.len()))
        .map(|i| {
            let left = text.get(i).map_or("", String::as_str);
            let pad = (BESIDE_TEXT_COLS + BESIDE_GAP).saturating_sub(visible_width(left));
            format!(
                "{left}{}{}",
                " ".repeat(pad),
                boxed.get(i).map_or("", String::as_str)
            )
        })
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Beside the text (M11x): the text's columns, the gap, and the box's (its widest).
const BESIDE_TEXT_COLS: usize = 30;
const BESIDE_GAP: usize = 4;
const BOX_COLS: usize = 28;

/// How many columns `text` takes on screen: its characters, less its escape sequences.
fn visible_width(text: &str) -> usize {
    let mut width = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            width += 1;
        }
    }
    width
}

/// The narrowest screen the agent's box is drawn on: 11 columns of text ("src/auth.rs"), a
/// space either side and the two borders.
const BOX_MIN_COLS: usize = 15;

/// The agent's question in a box at most `cols` wide (26 columns inside at most), its text
/// wrapped to fit.
fn agent_box(cols: usize) -> Vec<String> {
    let inner = 26.min(cols - 2);
    let width = inner - 2;
    let edge = |l: char, r: char| format!("\x1b[35m{l}{}{r}\x1b[0m", "─".repeat(inner));
    let line = |text: &str, style: &str| {
        let pad = width - text.chars().count();
        format!(
            "\x1b[35m│\x1b[0m {style}{text}\x1b[0m{} \x1b[35m│\x1b[0m",
            " ".repeat(pad)
        )
    };
    let mut lines = vec![edge('╭', '╮')];
    let bold = "\x1b[1m";
    lines.extend(
        wrap("Edit src/auth.rs", width)
            .iter()
            .map(|t| line(t, bold)),
    );
    lines.push(line("", ""));
    let question = "Do you want to make this edit to auth.rs?";
    lines.extend(wrap(question, width).iter().map(|t| line(t, "")));
    lines.extend(
        wrap("\u{276f} 1. Yes", width)
            .iter()
            .map(|t| line(t, "\x1b[36m")),
    );
    lines.extend(wrap("  2. No", width).iter().map(|t| line(t, "")));
    lines.push(edge('╰', '╯'));
    lines
}

/// `text` in lines at most `width` wide, broken between words; a word too long for a line is
/// cut. Leading spaces (the options' indent) are kept on the first line.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let words = text.trim_start();
    let mut lines = Vec::new();
    let mut line = text[..text.len() - words.len()].to_string();
    let mut has_word = false;
    for word in words.split(' ') {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let used = line.chars().count() + usize::from(has_word);
            if used + word.len() <= width {
                if has_word {
                    line.push(' ');
                }
                line.extend(&word);
                has_word = true;
                break;
            }
            if !line.is_empty() {
                // Onto a new line.
                lines.push(std::mem::take(&mut line));
                has_word = false;
                continue;
            }
            let rest = word.split_off(width);
            lines.push(word.into_iter().collect());
            word = rest;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// The box a switch's options sit in, side by side, only as wide as they are.
pub(crate) fn switch(ui: UiColors) -> Div {
    div()
        // The control column would otherwise stretch it to its width.
        .self_start()
        .flex_none()
        .h(px(SWITCH))
        .flex()
        .flex_row()
        .p(px(SWITCH_INSET))
        .gap(px(SWITCH_INSET))
        .rounded(px(6.0))
        .border_1()
        .border_color(hsla(ui.sidebar_border))
}

/// One option of a switch, filled when it is the current choice.
pub(crate) fn option(id: impl Into<ElementId>, current: bool, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(SWITCH - 2.0 * (1.0 + SWITCH_INSET)))
        .flex()
        .items_center()
        .px_3()
        .rounded(px(4.0))
        .text_color(hsla(if current { ui.text } else { ui.text_dim }))
        .when(current, |r| r.bg(hsla(ui.row_active)))
        .hover(|s| s.bg(hsla(ui.row_hover)))
        .cursor_pointer()
}

/// A small square push button (there is no built-in button widget).
fn button(id: &'static str, ui: UiColors) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(SIZE_ROW))
        .rounded_md()
        .border_1()
        .border_color(hsla(ui.sidebar_border))
        .hover(|s| s.bg(hsla(ui.row_hover)))
        .cursor_pointer()
}

/// The font family in use: the first configured one that is installed (as `fonts::gpui_font`
/// picks it), or `None` for the default.
fn current_font<'a>(families: &'a [String], installed: &[String]) -> Option<&'a str> {
    families
        .iter()
        .find(|f| installed.contains(f))
        .map(String::as_str)
}

/// A size as written to the file: whole sizes without a trailing ".0" (14, not 14.0), others as-is.
fn format_size(size: f32) -> String {
    // `Display` for f32 already omits ".0" for whole numbers and keeps the fraction otherwise.
    format!("{size}")
}

/// Change one setting: rewrite only its lines in the settings file, then reload the appearance so
/// every view picks it up. On any failure, log one line and keep the current look.
pub(crate) fn apply(cx: &mut App, key: &str, values: &[String]) {
    let Some(path) = cx.global::<Appearance>().settings_path.clone() else {
        eprintln!("[fuxx] preferences: $HOME is unset, so there is no settings file to change");
        return;
    };
    if let Err(err) = write_setting(&path, key, values) {
        eprintln!("[fuxx] preferences: {err}");
        return;
    }
    appearance::reload(cx);
}

/// Rewrite only `key`'s lines in the settings file at `path` (created if missing).
fn write_setting(path: &Path, key: &str, values: &[String]) -> Result<(), String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => String::new(),
        // Writing anyway would replace the user's file with only this one setting.
        Err(err) => return Err(format!("could not read {}: {err}", path.display())),
    };
    let text = settings::set_key(&text, key, values);
    settings::write_atomic(path, &text)
        .map_err(|err| format!("could not write {}: {err}", path.display()))
}

/// The View menu's Bigger, Smaller and Actual Size: write the new `font-size` as the
/// Preferences window does, so it applies to every session and is kept.
pub fn step_font_size(cx: &mut App, step: prefs::FontStep) {
    let Some(path) = cx.global::<Appearance>().settings_path.clone() else {
        eprintln!("[fuxx] preferences: $HOME is unset, so there is no settings file to change");
        return;
    };
    let size = cx.global::<Appearance>().font_size;
    if let Err(err) = write_font_step(&path, size, step) {
        eprintln!("[fuxx] preferences: {err}");
        return;
    }
    appearance::reload(cx);
}

/// Write the `font-size` that `step` from `size` gives to the settings file at `path`.
fn write_font_step(path: &Path, size: f32, step: prefs::FontStep) -> Result<(), String> {
    let size = prefs::font_size_for(size, step);
    write_setting(path, "font-size", &[format_size(size)])
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
