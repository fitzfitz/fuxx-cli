//! The Discord bot as the host's `ChatApp`. Sends are Discord's REST calls (`rest`); what comes in is read off the
//! Gateway (`poll`). Each tab's thread is a public thread in the paired channel, which you are added to (so your phone
//! is told of its posts); a closed one is archived and locked, and reopened (you added again) on remote again or when
//! a post finds Discord archived it for quiet. Pairing is refused unless the channel is a text channel in a server of
//! only you and the bot, the bot is in no other server, and it has every permission fuxx needs there.

use crate::discord::gateway::Gateway;
use crate::discord::perms::{first_missing, in_channel};
use crate::discord::poll::{Live, SocketWire, Wire};
use crate::discord::post::{fit, message, no_pings};
use crate::discord::read::Seen;
use crate::discord::rest::{ARCHIVED, Rest, code_of, json_of};
use crate::discord::wire::{Channel, GuildCreate};
use crate::outgoing::Outgoing;
use crate::{
    CardId, ChatApp, ChatId, ChatKind, Done, Incoming, MessageId, Out, Pairing, Place, Polled,
    RemoteError, Sent, ThreadId, Token,
};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

/// How long a poll reads the Gateway when nothing comes.
const POLL_WINDOW: Duration = Duration::from_secs(25);
/// A week: Discord archives a quiet thread after this.
const ARCHIVE_AFTER_MIN: u32 = 10_080;

/// The bot.
pub struct DiscordBot<R: Rest> {
    pub(super) rest: R,
    pub(super) wire: Box<dyn Wire>,
    token: Token,
    outgoing: Outgoing,
    pub(super) window: Duration,
    seen: Mutex<Seen>,
    pub(super) live: Mutex<Live>,
    /// What a replaced link's poll read (not under `live`, which a running poll holds).
    pub(super) handed_back: Mutex<Vec<Incoming>>,
    /// You (added to each thread).
    you: Mutex<Option<u64>>,
    /// Each channel's server, as learned.
    servers: Mutex<HashMap<u64, u64>>,
}

impl<R: Rest> DiscordBot<R> {
    /// `scratch` is a folder of fuxx's own for files on their way out.
    pub fn new(rest: R, token: Token, scratch: PathBuf) -> DiscordBot<R> {
        DiscordBot::with_wire(rest, SocketWire, token, scratch, POLL_WINDOW)
    }

    pub(crate) fn with_wire(
        rest: R,
        wire: impl Wire + 'static,
        token: Token,
        scratch: PathBuf,
        window: Duration,
    ) -> DiscordBot<R> {
        let jitter = f64::from(fuxx_base::os::random_bytes::<1>().map_or(128, |[b]| b)) / 256.0;
        DiscordBot {
            rest,
            wire: Box::new(wire),
            outgoing: Outgoing::new(scratch),
            window,
            seen: Mutex::new(Seen {
                bot_user: token.bot_id(),
                ..Seen::default()
            }),
            live: Mutex::new(Live::new(Gateway::new(token.clone(), jitter), jitter)),
            handed_back: Mutex::default(),
            token,
            you: Mutex::new(None),
            servers: Mutex::new(HashMap::new()),
        }
    }

    #[cfg(test)]
    pub(crate) fn rest(&self) -> &R {
        &self.rest
    }

    pub(super) fn with_seen<T>(&self, f: impl FnOnce(&mut Seen) -> T) -> T {
        let mut seen = self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut seen)
    }

    /// Now on Discord's clock (its REST answers' `Date`), else the Mac's.
    pub(super) fn discord_now(&self) -> u64 {
        fuxx_base::clock::now_unix().saturating_add_signed(self.rest.clock_offset().unwrap_or(0))
    }

    /// The paired channel as each poll gives it, and its server once known.
    pub(super) fn follow_pairing(&self, paired: Option<ChatId>) {
        let channel = paired.map(|c| c.0 as u64);
        let server = channel.and_then(|c| self.server_known(c));
        self.with_seen(|seen| {
            seen.paired_channel = channel;
            seen.paired_guild = server.or(seen.paired_guild.filter(|_| channel.is_some()));
        });
    }

    fn server_known(&self, channel: u64) -> Option<u64> {
        self.servers.lock().ok()?.get(&channel).copied()
    }

    /// A server's channels and threads, as `GUILD_CREATE` lists them.
    pub(super) fn learn_guild(&self, guild: &GuildCreate) {
        if let Ok(mut servers) = self.servers.lock() {
            for channel in guild.channels.iter().chain(&guild.threads) {
                servers.insert(channel.id.0, guild.id.0);
            }
        }
        self.with_seen(|seen| {
            for thread in &guild.threads {
                if let Some(parent) = thread.parent_id {
                    seen.threads.insert(thread.id.0, parent.0);
                }
            }
            if seen
                .paired_channel
                .is_some_and(|c| guild.channels.iter().any(|ch| ch.id.0 == c))
            {
                seen.paired_guild = Some(guild.id.0);
            }
        });
    }

    pub(super) fn learn_thread(&self, thread: &Channel) {
        if let Some(parent) = thread.parent_id {
            self.with_seen(|seen| seen.threads.insert(thread.id.0, parent.0));
        }
    }

    /// `chat`'s server: as learned, else asked.
    fn server_of(&self, chat: ChatId) -> Result<u64, RemoteError> {
        if let Some(server) = self.server_known(chat.0 as u64) {
            return Ok(server);
        }
        let channel = self.get(&format!("/channels/{}", chat.0), "View Channel")?;
        self.server_from(chat, &channel)
    }

    fn server_from(&self, chat: ChatId, channel: &Value) -> Result<u64, RemoteError> {
        let server = channel["guild_id"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .ok_or(RemoteError::NotTextChannel)?;
        if let Ok(mut servers) = self.servers.lock() {
            servers.insert(chat.0 as u64, server);
        }
        Ok(server)
    }

    /// The server a post's thread links open in (looked up only when it has one).
    fn link_server(&self, chat: ChatId, buttons: &[Vec<crate::Button>]) -> u64 {
        let links = buttons
            .iter()
            .flatten()
            .any(|b| matches!(b, crate::Button::Thread { .. }));
        if links {
            self.server_of(chat).unwrap_or(0)
        } else {
            0
        }
    }

    fn get(&self, path: &str, needs: &str) -> Result<Value, RemoteError> {
        json_of(self.rest.call("GET", path, None, None)?, needs)
    }

    fn send(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        needs: &str,
    ) -> Result<Value, RemoteError> {
        json_of(self.rest.call(method, path, body, None)?, needs)
    }

    fn app(&self) -> u64 {
        self.token.bot_id()
    }

    /// You, added to `thread` (so its posts reach your phone).
    fn add_you(&self, thread: ThreadId) -> Result<(), RemoteError> {
        let you = self.you.lock().ok().and_then(|y| *y);
        match you {
            Some(you) => self
                .send(
                    "PUT",
                    &format!("/channels/{}/thread-members/{you}", thread.0),
                    None,
                    "Send Messages in Threads",
                )
                .map(drop),
            None => Ok(()),
        }
    }

    fn reopen(&self, thread: ThreadId) -> Result<(), RemoteError> {
        let open = json!({"archived": false, "locked": false});
        self.send(
            "PATCH",
            &format!("/channels/{}", thread.0),
            Some(&open),
            "Manage Threads",
        )?;
        self.add_you(thread)
    }

    /// A call in `to`; when Discord archived that thread for quiet, it is reopened and the call made again.
    fn call_in(
        &self,
        to: Place,
        method: &str,
        path: &str,
        body: &Value,
        attach: Option<(&str, &std::path::Path)>,
    ) -> Result<(u16, String), RemoteError> {
        let answer = self.rest.call(method, path, Some(body), attach)?;
        match to {
            Place::Thread(thread) if answer.0 == 400 && code_of(&answer.1) == Some(ARCHIVED) => {
                self.reopen(thread)?;
                self.rest.call(method, path, Some(body), attach)
            }
            _ => Ok(answer),
        }
    }

    /// A post (a file attached when there is one); a thread Discord archived for quiet is reopened and posted again.
    fn post(
        &self,
        chat: ChatId,
        to: Place,
        mut body: Value,
        file: Option<&(String, String)>,
    ) -> Result<Sent, RemoteError> {
        let channel = match to {
            Place::Main => chat.0,
            Place::Thread(thread) => thread.0,
        };
        let path = format!("/channels/{channel}/messages");
        let written = match file {
            Some((name, text)) => {
                body["attachments"] =
                    json!([{"id": 0, "filename": crate::outgoing::file_name(name)}]);
                Some((
                    crate::outgoing::file_name(name),
                    self.outgoing.file(name, text)?,
                ))
            }
            None => None,
        };
        let attach = written
            .as_ref()
            .map(|(name, f)| (name.as_str(), f.path.as_path()));
        let needs = if attach.is_some() {
            "Attach Files"
        } else {
            "Send Messages"
        };
        let answer = self.call_in(to, "POST", &path, &body, attach)?;
        let sent = json_of(answer, needs).map_err(|e| match (e, to) {
            (RemoteError::ThreadGone, Place::Main) => RemoteError::ChannelGone,
            (e, _) => e,
        })?;
        let message = sent["id"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        Ok(Sent {
            message: MessageId(message),
            file: written.is_some(),
            to,
        })
    }

    /// The server's slash commands (`commands`: the menu, or none).
    fn put_commands(&self, chat: ChatId, commands: Value) -> Result<(), RemoteError> {
        let path = format!(
            "/applications/{}/guilds/{}/commands",
            self.app(),
            self.server_of(chat)?
        );
        self.send("PUT", &path, Some(&commands), "Use Application Commands")
            .map(drop)
    }
}

/// The phone commands as slash commands; `model` and `mode` take an optional name.
fn menu() -> Value {
    let commands: Vec<Value> = crate::MENU
        .iter()
        .map(|(name, about)| {
            let mut command = json!({"name": name, "description": about, "type": 1});
            if matches!(*name, "model" | "mode") {
                command["options"] = json!([{"type": 3, "name": "name", "description": "Which one", "required": false}]);
            }
            command
        })
        .collect();
    Value::Array(commands)
}

impl<R: Rest> ChatApp for DiscordBot<R> {
    fn kind(&self) -> ChatKind {
        ChatKind::Discord
    }

    fn me(&self) -> Result<(u64, String), RemoteError> {
        let me = self.get("/users/@me", "View Channel")?;
        let id = me["id"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| self.app());
        Ok((id, me["username"].as_str().unwrap_or_default().into()))
    }

    fn set_pairing(&self, pairing: Option<Pairing>) -> Result<(), RemoteError> {
        if let Ok(mut you) = self.you.lock() {
            *you = pairing.map(|p| p.user.0);
        }
        self.follow_pairing(pairing.map(|p| p.chat));
        Ok(())
    }

    fn check_place(&self, chat: ChatId) -> Result<(), RemoteError> {
        let channel = self.get(&format!("/channels/{}", chat.0), "View Channel")?;
        if channel["type"].as_u64() != Some(0) {
            return Err(RemoteError::NotTextChannel);
        }
        let server = self.server_from(chat, &channel)?;
        let guild = self.get(
            &format!("/guilds/{server}?with_counts=true"),
            "View Channel",
        )?;
        if guild["approximate_member_count"].as_u64() != Some(2) {
            return Err(RemoteError::NotAlone);
        }
        let others: Vec<String> = self
            .get("/users/@me/guilds", "View Channel")?
            .as_array()
            .into_iter()
            .flatten()
            .filter(|g| g["id"].as_str() != Some(server.to_string().as_str()))
            .map(|g| g["name"].as_str().unwrap_or("a server").to_string())
            .collect();
        if !others.is_empty() {
            return Err(RemoteError::OtherServers(others));
        }
        let member = self.get(
            &format!("/guilds/{server}/members/{}", self.app()),
            "View Channel",
        )?;
        let roles: Vec<String> = member["roles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str().map(str::to_string))
            .collect();
        let overwrites = channel["permission_overwrites"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        match first_missing(in_channel(&guild, self.app(), &roles, &overwrites)) {
            Some(missing) => Err(RemoteError::MissingPermission(missing.into())),
            None => Ok(()),
        }
    }

    fn place_name(&self, chat: ChatId) -> Result<String, RemoteError> {
        let guild = self.get(
            &format!("/guilds/{}?with_counts=true", self.server_of(chat)?),
            "View Channel",
        )?;
        Ok(guild["name"].as_str().unwrap_or_default().into())
    }

    fn leave(&self, chat: ChatId) -> Result<(), RemoteError> {
        self.send(
            "DELETE",
            &format!("/users/@me/guilds/{}", chat.0),
            None,
            "View Channel",
        )
        .map(drop)
    }

    fn set_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        self.put_commands(chat, menu())
    }

    fn clear_commands(&self, chat: ChatId) -> Result<(), RemoteError> {
        self.put_commands(chat, json!([]))
    }

    /// Nothing waits on Discord while fuxx is away (the Gateway only replays a resumed session).
    fn drop_waiting(&self) -> Result<(), RemoteError> {
        Ok(())
    }

    fn poll(&self, cursor: i64, paired: Option<ChatId>) -> Result<Polled, RemoteError> {
        self.poll_gateway(cursor, paired)
    }

    fn unread(&self, incoming: Vec<Incoming>) {
        self.keep_unread(incoming);
    }

    fn run(
        &self,
        chat: ChatId,
        out: &Out,
        sent_of: &dyn Fn(CardId) -> Option<Sent>,
    ) -> Result<Done, RemoteError> {
        let thread_path = |t: &ThreadId| format!("/channels/{}", t.0);
        match out {
            Out::MakeThread { name, .. } => {
                let body = json!({"name": fit(name, 100), "type": 11, "auto_archive_duration": ARCHIVE_AFTER_MIN});
                let made = self.send(
                    "POST",
                    &format!("/channels/{}/threads", chat.0),
                    Some(&body),
                    "Create Public Threads",
                )?;
                let thread = ThreadId(
                    made["id"]
                        .as_str()
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(0),
                );
                self.with_seen(|seen| seen.threads.insert(thread.0 as u64, chat.0 as u64));
                self.add_you(thread)?;
                Ok(Done::ThreadMade(thread))
            }
            Out::RenameThread { thread, name } => {
                self.send(
                    "PATCH",
                    &thread_path(thread),
                    Some(&json!({"name": fit(name, 100)})),
                    "Manage Threads",
                )?;
                Ok(Done::Nothing)
            }
            Out::CloseThread { thread } => {
                let shut = json!({"archived": true, "locked": true});
                self.send("PATCH", &thread_path(thread), Some(&shut), "Manage Threads")?;
                Ok(Done::Nothing)
            }
            Out::ReopenThread { thread } => self.reopen(*thread).map(|()| Done::Nothing),
            Out::Post {
                to,
                text,
                file,
                buttons,
                card,
            } => {
                let body = message(text, buttons, self.link_server(chat, buttons));
                let sent = self.post(chat, *to, body, file.as_ref())?;
                Ok(Done::Posted(*card, sent))
            }
            Out::EditCard {
                card,
                text,
                buttons,
            } => {
                let Some(sent) = sent_of(*card) else {
                    return Ok(Done::Nothing);
                };
                let channel = match sent.to {
                    Place::Main => chat.0,
                    Place::Thread(thread) => thread.0,
                };
                let path = format!("/channels/{channel}/messages/{}", sent.message.0);
                let body = message(text, buttons, self.link_server(chat, buttons));
                json_of(
                    self.call_in(sent.to, "PATCH", &path, &body, None)?,
                    "Send Messages",
                )?;
                Ok(Done::Nothing)
            }
            Out::Ack { tap, text } => {
                let (Some(text), Some((_, token))) = (text, tap.split_once(':')) else {
                    return Ok(Done::Nothing);
                };
                let body = json!({"content": fit(text, 2000), "flags": 64, "allowed_mentions": no_pings()});
                self.send(
                    "POST",
                    &format!("/webhooks/{}/{token}", self.app()),
                    Some(&body),
                    "Send Messages",
                )?;
                Ok(Done::Nothing)
            }
            Out::Leave { chat } => self.leave(*chat).map(|()| Done::Nothing),
            Out::Typing { thread } => {
                self.send(
                    "POST",
                    &format!("/channels/{}/typing", thread.0),
                    None,
                    "Send Messages",
                )?;
                Ok(Done::Nothing)
            }
        }
    }
}

#[cfg(test)]
#[path = "bot_tests.rs"]
mod tests;
