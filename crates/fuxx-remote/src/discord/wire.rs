//! The Discord JSON fuxx reads, only the fields it uses: the Gateway's payload (`op`, `d`, `s`, `t`), Hello, Ready,
//! and the dispatches the bot turns into `Incoming` (messages, interactions, servers joined or left, members joining,
//! channels deleted, threads made). Ids (snowflakes) come as strings; each one also tells when it was made.

use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// Discord's epoch (2015-01-01, Unix ms): a snowflake's top 42 bits count ms from it.
const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;

/// A Discord id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Snowflake(pub(crate) u64);

impl<'de> Deserialize<'de> for Snowflake {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Snowflake, D::Error> {
        match Value::deserialize(de)? {
            Value::String(s) => s.parse().map(Snowflake).map_err(serde::de::Error::custom),
            Value::Number(n) => n
                .as_u64()
                .map(Snowflake)
                .ok_or_else(|| serde::de::Error::custom("not an id")),
            _ => Err(serde::de::Error::custom("not an id")),
        }
    }
}

/// When `id` was made (Unix seconds).
pub(crate) fn snowflake_secs(id: u64) -> u64 {
    ((id >> 22) + DISCORD_EPOCH_MS) / 1000
}

/// A Gateway message.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Payload {
    pub(crate) op: u8,
    #[serde(default)]
    pub(crate) d: Value,
    #[serde(default)]
    pub(crate) s: Option<u64>,
    #[serde(default)]
    pub(crate) t: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Hello {
    pub(crate) heartbeat_interval: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Ready {
    pub(crate) user: User,
    pub(crate) guilds: Vec<GuildRef>,
    pub(crate) session_id: String,
    pub(crate) resume_gateway_url: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct User {
    pub(crate) id: Snowflake,
    #[serde(default)]
    pub(crate) username: String,
    #[serde(default)]
    pub(crate) bot: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GuildRef {
    pub(crate) id: Snowflake,
}

/// `MESSAGE_CREATE` and `MESSAGE_UPDATE`.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Message {
    pub(crate) id: Snowflake,
    pub(crate) channel_id: Snowflake,
    #[serde(default)]
    pub(crate) guild_id: Option<Snowflake>,
    #[serde(default)]
    pub(crate) author: Option<User>,
    #[serde(default)]
    pub(crate) content: String,
    #[serde(default)]
    pub(crate) attachments: Vec<Value>,
    #[serde(default)]
    pub(crate) sticker_items: Vec<Value>,
}

/// `INTERACTION_CREATE`: a button tap (type 3) or a slash command (type 2).
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Interaction {
    pub(crate) id: Snowflake,
    pub(crate) application_id: Snowflake,
    #[serde(rename = "type")]
    pub(crate) kind: u8,
    pub(crate) token: String,
    #[serde(default)]
    pub(crate) guild_id: Option<Snowflake>,
    #[serde(default)]
    pub(crate) channel_id: Option<Snowflake>,
    #[serde(default)]
    pub(crate) member: Option<Member>,
    #[serde(default)]
    pub(crate) user: Option<User>,
    #[serde(default)]
    pub(crate) data: Option<InteractionData>,
    #[serde(default)]
    pub(crate) message: Option<MessageRef>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Member {
    pub(crate) user: User,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct InteractionData {
    #[serde(default)]
    pub(crate) custom_id: Option<String>,
    #[serde(default)]
    pub(crate) name: Option<String>,
    #[serde(default)]
    pub(crate) options: Vec<CommandOption>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct CommandOption {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) value: Value,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct MessageRef {
    pub(crate) id: Snowflake,
    pub(crate) channel_id: Snowflake,
}

/// `GUILD_CREATE`: a server the bot is in, at each connection, or one it was just added to.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GuildCreate {
    pub(crate) id: Snowflake,
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) member_count: Option<u64>,
    #[serde(default)]
    pub(crate) channels: Vec<Channel>,
    #[serde(default)]
    pub(crate) threads: Vec<Channel>,
}

/// `GUILD_DELETE`: the bot left or was removed (`unavailable` set: only an outage).
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GuildDelete {
    pub(crate) id: Snowflake,
    #[serde(default)]
    pub(crate) unavailable: Option<bool>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct GuildMemberAdd {
    pub(crate) guild_id: Snowflake,
    pub(crate) user: User,
}

/// A channel or thread (`CHANNEL_DELETE`, `THREAD_CREATE`, and a server's lists): type 0 a text channel, 11 a public
/// thread.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Channel {
    pub(crate) id: Snowflake,
    #[serde(rename = "type")]
    pub(crate) kind: u8,
    #[serde(default)]
    pub(crate) guild_id: Option<Snowflake>,
    #[serde(default)]
    pub(crate) parent_id: Option<Snowflake>,
    #[serde(default)]
    pub(crate) name: Option<String>,
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
