//! The settings page's sections, their groups and rows: one table, which the ⌘K palette's settings list reads too. A
//! row's texts and what it sets are its feature's (`SettingRow`, `OwnRow`); what is on which page, and in what order,
//! is here. Must not: draw.

use fuxx_ui::components::cursor_rows as cursor;
use fuxx_ui::components::festive::FESTIVE;
use fuxx_ui::components::list;
use fuxx_ui::platform::reduce_motion::ANIMATIONS;
use fuxx_ui::settings::row::SettingRow;

use super::engine_rows;
use super::own_rows::{self as own, OwnRow};
use crate::agent_settings as agents;
use crate::session_settings as sessions;
use crate::temp_files::TEMP_KEEP;
use crate::update_settings::CHECK_UPDATES;
use crate::usage_ping::USAGE_PING;
use crate::window_settings as window;
use fuxx_browser_ui::settings as browser;
use fuxx_terminal_ui::settings as terminal;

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

    /// The page's groups, top to bottom, each a card of rows (M11x). Each row is in exactly one group of one section.
    pub(crate) fn groups(self) -> &'static [Group] {
        use Row::{Own, Set};
        match self {
            Section::General => &[
                Group {
                    title: "Interface",
                    rows: &[
                        Set(&ANIMATIONS),
                        Set(&window::CONFIRM_CLOSE),
                        Set(&window::STATUS_BAR),
                        Own(&own::TIPS_CARD),
                    ],
                },
                Group {
                    title: "Updates",
                    rows: &[Set(&CHECK_UPDATES)],
                },
                Group {
                    title: "Usage ping",
                    rows: &[Set(&USAGE_PING), Own(&own::USAGE_PING_SENT)],
                },
            ],
            // The agent rows left General for here (the agent settings chore, 2026-12-05).
            Section::Agents => &[
                Group {
                    title: "Agent tabs",
                    rows: &[
                        Set(&agents::PROTOCOL),
                        Set(&agents::SUGGESTIONS),
                        Set(&agents::SWEEP),
                    ],
                },
                Group {
                    title: "Updates",
                    rows: &[Set(&agents::UPDATES), Own(&own::AGENT_VERSIONS)],
                },
                Group {
                    title: "Accounts",
                    rows: &[Own(&own::ACCOUNTS)],
                },
                Group {
                    title: "Sessions fuxx started",
                    rows: &[Own(&own::AGENT_SESSIONS), Set(&agents::SESSIONS_KEEP)],
                },
            ],
            Section::Appearance => &[
                Group {
                    title: "Theme",
                    rows: &[Own(&own::THEME)],
                },
                Group {
                    title: "Text",
                    rows: &[Own(&own::FONT), Own(&own::SIZE), Own(&own::LIGATURES)],
                },
                Group {
                    title: "Cursor",
                    rows: &[
                        Set(&cursor::STYLE),
                        Set(&cursor::GLIDE),
                        Set(&cursor::GLOW),
                        Set(&cursor::COLOR),
                        Set(&cursor::FUN),
                    ],
                },
                Group {
                    title: "Festive",
                    rows: &[Set(&FESTIVE)],
                },
            ],
            Section::Sessions => &[
                Group {
                    title: "Quitting and reopening",
                    rows: &[Set(&sessions::RESTORE), Set(&sessions::KEEP_RUNNING)],
                },
                Group {
                    title: "Terminal",
                    rows: &[Set(&terminal::COMMAND_BLOCKS), Set(&terminal::SHELL_CARDS)],
                },
            ],
            // The temp files' group moved here from General (M11be), above the measure.
            Section::Storage => &[
                Group {
                    title: "Temp files",
                    rows: &[Own(&own::TEMP_FILES), Set(&TEMP_KEEP)],
                },
                Group {
                    title: "On this Mac",
                    rows: &[Own(&own::STORAGE)],
                },
            ],
            Section::Browser => &[
                Group {
                    title: "Engine",
                    rows: &[
                        Set(&browser::ENGINE),
                        Own(&engine_rows::CHROMIUM),
                        Own(&engine_rows::BROWSER),
                    ],
                },
                Group {
                    title: "Browsing",
                    rows: &[
                        Set(&browser::OPEN_LINKS),
                        Set(&browser::ADDRESS_BAR),
                        Set(&browser::KEEP_DATA),
                    ],
                },
                Group {
                    title: "Agents",
                    rows: &[Set(&browser::AGENT_TOOLS)],
                },
            ],
            Section::Sound => &[
                Group {
                    title: "Keys",
                    rows: &[Own(&own::SOUND_ENTER), Own(&own::SOUND_CTRL_C)],
                },
                Group {
                    title: "Notifications",
                    rows: &[Own(&own::SOUND_BANNER)],
                },
            ],
            Section::Plugins => &[
                Group {
                    title: "Install",
                    rows: &[Own(&own::PLUGIN_INSTALL)],
                },
                Group {
                    title: "Installed",
                    rows: &[Own(&own::PLUGIN_LIST)],
                },
            ],
            Section::Remote => &[Group {
                title: "Your bot",
                rows: &[Own(&own::REMOTE)],
            }],
        }
    }

    /// The section's rows, top to bottom, through its groups.
    pub(super) fn rows(self) -> Vec<Row> {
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

/// A row as the ⌘K palette lists it (M11j): a name that reads alone, its section,
/// and the words it is found by too (its settings-file key first).
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteSetting {
    pub name: &'static str,
    pub section: Section,
    pub keywords: Vec<&'static str>,
}

/// Every row, for the palette to open Preferences at, section by section, top to bottom: a row added later is
/// listed by itself.
pub(crate) fn palette_settings() -> Vec<PaletteSetting> {
    let of = |section: Section| {
        section.rows().into_iter().map(move |row| PaletteSetting {
            name: row.palette_name(),
            section,
            keywords: row.keywords(),
        })
    };
    Section::ALL.into_iter().flat_map(of).collect()
}

/// A group on a section's page (M11x): its name over a card of rows.
pub(crate) struct Group {
    pub title: &'static str,
    pub rows: &'static [Row],
}

/// One row of a section's page.
#[derive(Clone, Copy)]
pub(crate) enum Row {
    /// A switch or a choice, as its feature describes it.
    Set(&'static SettingRow),
    /// One the page draws by its own function.
    Own(&'static OwnRow),
}

impl Row {
    /// Whether the page has it now; the palette always does.
    pub(super) fn is_shown(self, cx: &gpui::App) -> bool {
        match self {
            Row::Set(_) => true,
            Row::Own(row) => (row.shown)(cx),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Row::Set(row) => row.label,
            Row::Own(row) => row.label,
        }
    }

    /// The short line under its name on the page (M11x, note 75); may be empty.
    pub(crate) fn explanation(self) -> &'static str {
        match self {
            Row::Set(row) => row.explanation,
            Row::Own(row) => row.explanation,
        }
    }

    /// Its name in the ⌘K palette, which reads without its section (`Cursor glide`).
    pub(super) fn palette_name(self) -> &'static str {
        match self {
            Row::Set(row) => row.palette_name,
            Row::Own(row) => row.palette_name,
        }
    }

    /// The words the palette also finds it by: its settings-file key first, then a few more.
    pub(super) fn keywords(self) -> Vec<&'static str> {
        match self {
            Row::Set(row) => [&[row.key], row.words].concat(),
            Row::Own(row) => (row.words)(),
        }
    }
}
