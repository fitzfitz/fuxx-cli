//! The rules, without the disk: what a recorded session is, the setting, and which sessions an action takes. A
//! session open in a tab, or held by another process, is never taken; Clean and the timer leave your setup's sessions
//! and any used in the last hour.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;

/// Clean and the timer skip a session used this recently (its files changed): another app may be writing it.
pub(crate) const RECENT: u64 = HOUR;

/// One session an agent tab started or resumed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Entry {
    /// The provider's name (`claude`, `codex`, `gemini`, `opencode`).
    pub agent: String,
    /// The agent's own folder for the tab's account (`~/.claude`, an account's folder…): its files are under it.
    pub home: PathBuf,
    /// The tab's account env as it ran (empty: your own login); deleting runs with it.
    #[serde(default)]
    pub env: Vec<(String, String)>,
    pub id: String,
    /// The tab's folder.
    pub project: PathBuf,
    /// The tab's title as last saved.
    #[serde(default)]
    pub title: Option<String>,
    /// Unix seconds.
    pub started: u64,
    /// Unix seconds: when a tab last showed it.
    pub seen: u64,
    /// Resumed by a tab without being one fuxx started: yours, only a tick deletes it.
    #[serde(default)]
    pub from_setup: bool,
}

/// How long fuxx's sessions stay before they go on their own (`agent-sessions-keep`), counted from their last use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Keep {
    #[default]
    Off,
    Day30,
    Day90,
}

impl Keep {
    /// In Settings' order.
    pub(crate) const ALL: [Keep; 3] = [Keep::Off, Keep::Day30, Keep::Day90];

    /// As written in the settings file.
    pub(crate) fn value(self) -> &'static str {
        match self {
            Keep::Off => "off",
            Keep::Day30 => "30d",
            Keep::Day90 => "90d",
        }
    }

    pub(crate) fn from_value(value: &str) -> Option<Keep> {
        Keep::ALL.into_iter().find(|k| k.value() == value)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Keep::Off => "Off",
            Keep::Day30 => "30 days",
            Keep::Day90 => "90 days",
        }
    }

    /// Seconds a session stays after its last use; `None`: until you press Clean.
    pub(crate) fn age(self) -> Option<u64> {
        match self {
            Keep::Off => None,
            Keep::Day30 => Some(30 * DAY),
            Keep::Day90 => Some(90 * DAY),
        }
    }
}

/// Why sessions are going: Clean (an agent's at once), the timer, or the ones you ticked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Why {
    Clean,
    Sweep(Keep),
    Ticked,
}

/// What fuxx knows about a session right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Facts {
    /// A fuxx tab shows it.
    pub open: bool,
    /// Another process has it on its command line (`conversation_holder`).
    pub held: bool,
    /// Unix seconds: the newest of its files' modified times and the record's `seen`.
    pub used: u64,
}

/// Whether `why` deletes `entry`. Without facts (no process list), nothing goes.
pub(crate) fn takes(entry: &Entry, facts: Option<&Facts>, now: u64, why: Why) -> bool {
    let Some(facts) = facts else {
        return false;
    };
    if facts.open || facts.held {
        return false;
    }
    let idle = now.saturating_sub(facts.used);
    match why {
        Why::Ticked => true,
        Why::Clean => !entry.from_setup && idle >= RECENT,
        Why::Sweep(keep) => {
            !entry.from_setup && keep.age().is_some_and(|age| idle >= age.max(RECENT))
        }
    }
}
