//! What fuxx keeps about agent updates between launches (`agent-updates.json`): the models seen and their news, the last
//! check, the versions that didn't work and when an automatic update failed. Must not: touch the disk.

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
    /// When an automatic update of each last failed (Unix seconds): not tried again for a day.
    pub failed_at: BTreeMap<String, u64>,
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
    failed_at: BTreeMap<String, u64>,
    models: ModelNews,
}

/// Read first: another fuxx's file may hold anything else.
#[derive(Deserialize)]
struct Format {
    version: u32,
}

impl UpdatesState {
    pub fn to_json(&self) -> String {
        let bad = self.bad.iter().map(|(a, v)| (a.clone(), v.to_string()));
        let file = File {
            version: FORMAT,
            last_check: self.last_check,
            bad: bad.collect(),
            failed_at: self.failed_at.clone(),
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
        Ok(Self {
            news: file.models,
            last_check: file.last_check,
            bad: versions
                .filter_map(|(a, v)| Some((a, parse_version(&v)?)))
                .collect(),
            failed_at: file.failed_at,
        })
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
