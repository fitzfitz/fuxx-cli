//! The settings page's sections, their groups and rows: one table, which the ⌘K palette's settings list reads too. Must
//! not: draw.

use fuxx_ui::components::festive::Festive;
use fuxx_ui::components::list::{self};

use gpui::App;

use super::choices::{self};
use crate::agent_settings::AgentSettings;
use crate::browser_settings::BrowserSettings;
use crate::session_settings::SessionSettings;
use crate::terminal_settings::TerminalSettings;
use crate::update_settings::UpdateSettings;
use crate::usage_ping::UsagePingSettings;
use crate::window_settings::WindowSettings;
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use fuxx_ui::platform::sounds::SoundKey;
use fuxx_ui::settings::Setting;

/// Explanations shared with the tests.
pub(super) const ANIMATIONS_NOTE: &str = "Also off when macOS Reduce motion is on.";
pub(super) const CHECK_UPDATES_NOTE: &str = "Asks GitHub once a day whether a newer fuxx is out.";
pub(super) const KEEP_NOTE: &str = "Takes effect the next time fuxx starts.";
pub(super) const COMMAND_BLOCKS_NOTE: &str = "Marks each command in zsh. New terminals only.";
pub(super) const SHELL_CARDS_NOTE: &str =
    "Shows each finished command as a card. Needs Command blocks.";
pub(super) const CURSOR_NOTE: &str =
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
    pub(super) fn controls(self) -> Vec<Control> {
        self.groups()
            .iter()
            .flat_map(|g| g.rows.iter().copied())
            .collect()
    }

    /// The next section down (`down`) or up the list; the ends stay put.
    pub(super) fn step(self, down: bool) -> Section {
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
    pub(super) fn palette_name(self) -> Option<&'static str> {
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
    pub(super) fn keywords(self) -> Vec<&'static str> {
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
    pub(super) fn key(self) -> &'static str {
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
    pub(super) fn values(self, on: bool) -> Vec<String> {
        match self {
            OnOff::Animations => choices::animations_values(on),
            OnOff::AgentSweep => choices::agent_sweep_values(on),
            OnOff::Festive => choices::festive_values(on),
            OnOff::AgentSuggestions => choices::agent_suggestions_values(on),
            OnOff::ConfirmClose => choices::confirm_close_values(on),
            OnOff::StatusBar => choices::status_bar_values(on),
            OnOff::AgentUpdates => choices::agent_updates_values(on),
            OnOff::CheckUpdates => choices::check_updates_values(on),
            OnOff::UsagePing => choices::usage_ping_values(on),
            OnOff::KeepRunning => choices::persistence_values(on),
            OnOff::CommandBlocks => choices::command_blocks_values(on),
            OnOff::ShellCards => choices::shell_cards_values(on),
            OnOff::AddressBar => choices::browser_address_bar_values(on),
            OnOff::KeepData => choices::browser_keep_data_values(on),
            OnOff::CursorGlide => choices::cursor_glide_values(on),
            OnOff::CursorGlow => choices::cursor_glow_values(on),
            OnOff::CursorColor => choices::cursor_color_values(on),
        }
    }

    /// Whether it is on now.
    pub(super) fn current(self, cx: &App) -> bool {
        let terminal = cx.global::<TerminalSettings>();
        match self {
            OnOff::Animations => fuxx_ui::platform::reduce_motion::Motion::get(cx).animations,
            OnOff::AgentSweep => AgentSettings::get(cx).sweep,
            OnOff::Festive => Festive::get(cx).0,
            OnOff::AgentSuggestions => AgentSettings::get(cx).suggestions,
            OnOff::ConfirmClose => WindowSettings::get(cx).confirm_close,
            OnOff::StatusBar => WindowSettings::get(cx).status_bar,
            OnOff::AgentUpdates => AgentSettings::get(cx).updates,
            OnOff::CheckUpdates => UpdateSettings::get(cx).check,
            OnOff::UsagePing => UsagePingSettings::get(cx).on,
            OnOff::KeepRunning => SessionSettings::get(cx).persistent,
            OnOff::CommandBlocks => terminal.command_blocks,
            // Shown off while Command blocks is off (there are no marks to card).
            OnOff::ShellCards => terminal.shell_cards && terminal.command_blocks,
            OnOff::AddressBar => BrowserSettings::get(cx).address_bar,
            OnOff::KeepData => BrowserSettings::get(cx).keep_data,
            OnOff::CursorGlide => CursorPrefs::get(cx).glide,
            OnOff::CursorGlow => CursorPrefs::get(cx).glow,
            OnOff::CursorColor => CursorPrefs::get(cx).follows_status,
        }
    }
}
