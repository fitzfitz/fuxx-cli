//! What the Chromium plugin's helper and fuxx tell each other about a Chrome (Browser 3): those found on this Mac, how far a
//! download is, and why one didn't finish. The helper writes it, fuxx reads it; one JSON object a line.
//! Must not: download anything, or know what a tab shows but these words.

use serde::{Deserialize, Serialize};

/// A Chrome this Mac has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub name: String,
    /// The program in it.
    pub path: String,
    pub version: String,
    /// Too old for what fuxx needs.
    pub old: bool,
}

/// What `find` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finds {
    pub found: Vec<Found>,
}

/// What `newest` answers: the newest version there is to download.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Newest {
    pub version: String,
}

/// Whether `newest` is a newer major version than `version`: the smaller ones aren't worth 200 MB.
pub fn is_due(version: &str, newest: &str) -> bool {
    let major = |version: &str| version.split('.').next()?.parse::<u64>().ok();
    major(version)
        .zip(major(newest))
        .is_some_and(|(has, newest)| newest > has)
}

/// A Chrome that was downloaded, and ran.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ready {
    pub path: String,
    pub version: String,
}

/// One line of `get`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Line {
    At { at: u64, of: u64 },
    Ready { ready: Ready },
    Failed { failed: Failed },
}

/// Why a download didn't finish.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failed {
    /// No internet, or it dropped.
    Lost {
        at: u64,
        of: Option<u64>,
    },
    /// The server answered with this error.
    Server(u16),
    NoRoom {
        free: u64,
    },
    DiskFull,
    Damaged,
    WontStart,
}

impl Failed {
    /// Whether the part that came is kept, to carry on from.
    pub fn keeps_part(&self) -> bool {
        matches!(self, Failed::Lost { .. } | Failed::Server(_))
    }

    /// As it follows `Chromium didn't download:`.
    pub fn why(&self) -> String {
        match self {
            Failed::Lost { at, of: Some(of) } if *at > 0 => {
                format!("the connection was lost at {}", part(*at, *of))
            }
            Failed::Lost { .. } => "the connection was lost".to_string(),
            Failed::Server(code) => format!("the server answered with an error ({code})"),
            Failed::NoRoom { free } => {
                let free = *free as f64 / 1e9;
                format!("it needs about 1 GB free, and there is {free:.1} GB")
            }
            Failed::DiskFull => "the disk is full".to_string(),
            Failed::Damaged => "the download was damaged".to_string(),
            Failed::WontStart => "Chromium couldn't start".to_string(),
        }
    }
}

/// `84 of 202 MB`.
pub fn part(at: u64, of: u64) -> String {
    let mb = |bytes: u64| (bytes as f64 / 1e6).round() as u64;
    format!("{} of {} MB", mb(at), mb(of))
}

#[cfg(test)]
#[path = "getting_tests.rs"]
mod tests;
