//! Flying fuxx's files in `~/Library/Application Support/fuxx/`: `flying-fuxx.json`, who and where fuxx obeys
//! (`{"app":"telegram","chat":…,"user":…,"group":…}`, kept until you unpair), and `flying-topics.json`, the topics open this
//! run (`{"chat":…,"topics":[…]}`), so a fuxx that crashed closes them when it comes back, and `flying-app.json`, the
//! chat app chosen in Settings (`{"app":"discord"}`; Telegram when there is none). All written atomically.
//! The token is never here (the Keychain has it).

use fuxx_remote::{ChatId, ChatKind, Pairing, ThreadId, UserId};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const PAIRING: &str = "flying-fuxx.json";
const TOPICS: &str = "flying-topics.json";
const APP: &str = "flying-app.json";
/// Files on their way out to the chat app (a long output, a plan), each removed once sent.
const OUTGOING: &str = "flying-outgoing";

#[derive(Serialize, Deserialize)]
struct PairingFile {
    app: ChatKind,
    chat: i64,
    user: u64,
    /// The group's name, for Settings.
    group: String,
}

#[derive(Serialize, Deserialize)]
struct TopicsFile {
    chat: i64,
    topics: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
struct AppFile {
    app: ChatKind,
}

pub(super) fn save_app(dir: &Path, app: ChatKind) -> std::io::Result<()> {
    fuxx_base::config::write_atomic(&dir.join(APP), &serde_json::to_string(&AppFile { app })?)
}

/// The chat app chosen in Settings; Telegram until one is.
pub(super) fn load_app(dir: &Path) -> ChatKind {
    std::fs::read_to_string(dir.join(APP))
        .ok()
        .and_then(|text| serde_json::from_str::<AppFile>(&text).ok())
        .map_or(ChatKind::Telegram, |f| f.app)
}

/// fuxx's folder for what it keeps between launches.
pub(super) fn state_dir() -> Option<PathBuf> {
    fuxx_base::paths::home().map(|home| home.join("Library/Application Support/fuxx"))
}

pub(super) fn outgoing(dir: &Path) -> PathBuf {
    dir.join(OUTGOING)
}

pub(super) fn save_pairing(dir: &Path, pairing: &Pairing, group: &str) -> std::io::Result<()> {
    let file = PairingFile {
        app: pairing.app,
        chat: pairing.chat.0,
        user: pairing.user.0,
        group: group.into(),
    };
    fuxx_base::config::write_atomic(&dir.join(PAIRING), &serde_json::to_string(&file)?)
}

pub(super) fn load_pairing(dir: &Path) -> Option<(Pairing, String)> {
    let file: PairingFile =
        serde_json::from_str(&std::fs::read_to_string(dir.join(PAIRING)).ok()?).ok()?;
    let pairing = Pairing {
        chat: ChatId(file.chat),
        user: UserId(file.user),
        app: file.app,
    };
    Some((pairing, file.group))
}

pub(super) fn forget_pairing(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(PAIRING));
}

pub(super) fn save_topics(dir: &Path, chat: ChatId, topics: &[ThreadId]) -> std::io::Result<()> {
    let file = TopicsFile {
        chat: chat.0,
        topics: topics.iter().map(|t| t.0).collect(),
    };
    fuxx_base::config::write_atomic(&dir.join(TOPICS), &serde_json::to_string(&file)?)
}

pub(super) fn load_topics(dir: &Path) -> Option<(ChatId, Vec<ThreadId>)> {
    let file: TopicsFile =
        serde_json::from_str(&std::fs::read_to_string(dir.join(TOPICS)).ok()?).ok()?;
    Some((
        ChatId(file.chat),
        file.topics.into_iter().map(ThreadId).collect(),
    ))
}
