//! What fuxx keeps about agent updates between launches (`agent-updates.json`): the models seen and their news, the last
//! check, the versions that didn't work, the automatic updates that failed and those under way. Must not: touch the disk.

use super::Owner;
use crate::model_news::ModelNews;
use fuxx_base::version::{Version, parse_version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The file's version this fuxx reads and writes.
const FORMAT: u32 = 1;

/// Agent updates' state; agents by their name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UpdatesState {
    pub news: ModelNews,
    /// Unix seconds.
    pub last_check: Option<u64>,
    /// The version of each that didn't work with fuxx: not tried again by itself.
    pub bad: BTreeMap<String, Version>,
    /// The automatic update of each that failed last: not tried again for a day.
    pub failed: BTreeMap<String, Failed>,
    /// The updates begun and not ended: fuxx closed in the middle of one still here at its next start.
    pub begun: BTreeMap<String, Begun>,
}

/// An automatic update that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failed {
    /// Unix seconds.
    pub at: u64,
    /// The version it was to go to.
    pub to: Option<Version>,
    /// The line to show.
    pub why: String,
}

/// What it takes to check an update, or undo it, after fuxx closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Begun {
    pub from: Option<Version>,
    pub to: Option<Version>,
    pub owner: Owner,
}

/// Why the file can't be used.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StateError {
    #[error("the agent updates file can't be read: {0}")]
    Bad(String),
    #[error("the agent updates file is version {0}, from another fuxx")]
    OtherVersion(u32),
}

/// The file.
#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    #[serde(default)]
    last_check: Option<u64>,
    #[serde(default)]
    bad: BTreeMap<String, String>,
    #[serde(default)]
    failed: BTreeMap<String, FailedText>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    begun: BTreeMap<String, BegunText>,
    models: ModelNews,
}

#[derive(Serialize, Deserialize)]
struct FailedText {
    at: u64,
    to: Option<String>,
    why: String,
}

#[derive(Serialize, Deserialize)]
struct BegunText {
    from: Option<String>,
    to: Option<String>,
    owner: Owner,
}

/// Read first: another fuxx's file may hold anything else.
#[derive(Deserialize)]
struct Format {
    version: u32,
}

impl UpdatesState {
    pub fn to_json(&self) -> String {
        let said = |v: Option<Version>| v.map(|v| v.to_string());
        let bad = self.bad.iter().map(|(a, v)| (a.clone(), v.to_string()));
        let failed = self.failed.iter().map(|(agent, f)| {
            let text = FailedText {
                at: f.at,
                to: said(f.to),
                why: f.why.clone(),
            };
            (agent.clone(), text)
        });
        let begun = self.begun.iter().map(|(agent, b)| {
            let text = BegunText {
                from: said(b.from),
                to: said(b.to),
                owner: b.owner.clone(),
            };
            (agent.clone(), text)
        });
        let file = File {
            version: FORMAT,
            last_check: self.last_check,
            bad: bad.collect(),
            failed: failed.collect(),
            begun: begun.collect(),
            models: self.news.clone(),
        };
        serde_json::to_string(&file).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, StateError> {
        let bad = |e: serde_json::Error| StateError::Bad(e.to_string());
        let format: Format = serde_json::from_str(text).map_err(bad)?;
        if format.version != FORMAT {
            return Err(StateError::OtherVersion(format.version));
        }
        let file: File = serde_json::from_str(text).map_err(bad)?;
        let versions = file.bad.into_iter();
        let read = |v: Option<String>| v.as_deref().and_then(parse_version);
        let failed = file.failed.into_iter().map(|(agent, f)| {
            let failed = Failed {
                at: f.at,
                to: read(f.to),
                why: f.why,
            };
            (agent, failed)
        });
        let begun = file.begun.into_iter().map(|(agent, b)| {
            let begun = Begun {
                from: read(b.from),
                to: read(b.to),
                owner: b.owner,
            };
            (agent, begun)
        });
        Ok(Self {
            news: file.models,
            last_check: file.last_check,
            bad: versions
                .filter_map(|(a, v)| Some((a, parse_version(&v)?)))
                .collect(),
            failed: failed.collect(),
            begun: begun.collect(),
        })
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
