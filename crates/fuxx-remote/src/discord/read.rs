//! What a Discord dispatch means to the core, pure. A message (not a bot's) in the paired channel is for its main
//! place; in a thread of that channel, for that thread's tab; while pairing, any channel's is read (for the code).
//! A button tap and a slash command come with the answer Discord needs within 3 s. Someone joining the paired server
//! is `Joined`; once paired, any other server the bot is in is `AddedElsewhere` (fuxx leaves it).

use crate::discord::wire::{GuildCreate, GuildMemberAdd, Interaction, Message, snowflake_secs};
use crate::{ChatId, Incoming, Kind, ThreadId, UserId, read_tap_data};
use serde_json::Value;
use std::collections::HashMap;

/// What the bot knows when it reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub(crate) paired_channel: Option<u64>,
    pub(crate) paired_guild: Option<u64>,
    pub(crate) bot_user: u64,
    pub(crate) ready_guilds: Vec<u64>,
    /// Each known thread's channel.
    pub(crate) threads: HashMap<u64, u64>,
    /// Now, on Discord's clock (for what carries no time of its own).
    pub(crate) now: u64,
}

/// How an interaction is answered at once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// A button: "the message will be edited later".
    Tap { id: u64, token: String },
    /// A slash command: the command, echoed.
    Command {
        id: u64,
        token: String,
        line: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Read {
    pub(crate) incoming: Incoming,
    pub(crate) answer: Option<Answer>,
}

/// The dispatch `name` with `data`, read; `None` when it means nothing to the core.
pub(crate) fn incoming_of(name: &str, data: &Value, at: &Seen) -> Option<Read> {
    let plain = |incoming| {
        Some(Read {
            incoming,
            answer: None,
        })
    };
    match name {
        "MESSAGE_CREATE" | "MESSAGE_UPDATE" => {
            let m: Message = serde_json::from_value(data.clone())
                .ok()
                .filter(|m: &Message| matches!(m.kind, 0 | 19))?;
            let author = m
                .author
                .as_ref()
                .filter(|a| !a.bot && a.id.0 != at.bot_user)?;
            let kind = match (name, m.content.trim().is_empty()) {
                ("MESSAGE_UPDATE", false) if m.edited_timestamp.is_some() => Kind::Edited,
                ("MESSAGE_UPDATE", _) => return None,
                (_, false) => Kind::Text(m.content.clone()),
                (_, true) if !m.attachments.is_empty() || !m.sticker_items.is_empty() => {
                    Kind::NotText
                }
                _ => return None,
            };
            let (chat, thread) = place(m.channel_id.0, at)?;
            plain(incoming(
                chat,
                author.id.0,
                thread,
                snowflake_secs(m.id.0),
                kind,
            ))
        }
        "INTERACTION_CREATE" => interaction(data, at),
        "GUILD_MEMBER_ADD" => {
            let joined: GuildMemberAdd = serde_json::from_value(data.clone()).ok()?;
            let channel = at
                .paired_channel
                .filter(|_| Some(joined.guild_id.0) == at.paired_guild)?;
            (joined.user.id.0 != at.bot_user).then(|| Read {
                incoming: incoming(channel, joined.user.id.0, None, at.now, Kind::Joined),
                answer: None,
            })
        }
        "GUILD_CREATE" => {
            let guild: GuildCreate = serde_json::from_value(data.clone()).ok()?;
            let elsewhere = at.paired_guild.is_some_and(|paired| paired != guild.id.0);
            elsewhere.then(|| Read {
                incoming: incoming(guild.id.0, 0, None, at.now, Kind::AddedElsewhere),
                answer: None,
            })
        }
        _ => None,
    }
}

fn interaction(data: &Value, at: &Seen) -> Option<Read> {
    let i: Interaction = serde_json::from_value(data.clone()).ok()?;
    let user = i.member.as_ref().map(|m| &m.user).or(i.user.as_ref())?;
    let (chat, thread) = place(i.channel_id?.0, at)?;
    let data = i.data.as_ref()?;
    let (kind, answer) = match i.kind {
        3 => {
            let (card, choice) = read_tap_data(data.custom_id.as_deref()?)?;
            let tap = format!("{}:{}", i.id.0, i.token);
            let answer = Answer::Tap {
                id: i.id.0,
                token: i.token.clone(),
            };
            (Kind::Tap { tap, card, choice }, answer)
        }
        2 => {
            let words: Vec<String> = data
                .options
                .iter()
                .filter_map(|o| o.value.as_str().map(str::to_string))
                .collect();
            let line = format!("/{} {}", data.name.as_deref()?, words.join(" "))
                .trim_end()
                .to_string();
            let answer = Answer::Command {
                id: i.id.0,
                token: i.token.clone(),
                line: line.clone(),
            };
            (Kind::Text(line), answer)
        }
        _ => return None,
    };
    Some(Read {
        incoming: incoming(chat, user.id.0, thread, snowflake_secs(i.id.0), kind),
        answer: Some(answer),
    })
}

/// A channel as the core's chat and thread: a known thread is its channel's; while paired, only the paired channel.
fn place(channel: u64, at: &Seen) -> Option<(u64, Option<u64>)> {
    let (chat, thread) = match at.threads.get(&channel) {
        Some(parent) => (*parent, Some(channel)),
        None => (channel, None),
    };
    at.paired_channel
        .is_none_or(|paired| paired == chat)
        .then_some((chat, thread))
}

fn incoming(chat: u64, user: u64, thread: Option<u64>, date: u64, kind: Kind) -> Incoming {
    Incoming {
        chat: ChatId(chat as i64),
        user: UserId(user),
        thread: thread.map(|t| ThreadId(t as i64)),
        date,
        threads_on: true,
        kind,
    }
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
