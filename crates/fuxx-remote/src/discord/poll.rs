//! `poll` on Discord: the Gateway kept open across polls (a socket and its `Gateway` state), read for up to the poll's
//! window with the heartbeat ticked between reads, and each dispatch read into `Incoming`. A tap or command is
//! answered at once (Discord shows "This interaction failed" after 3 s), before it is handed on. After a fresh
//! session that isn't the first since fuxx started, what was sent meanwhile is caught up over REST. The paired
//! server or channel gone stops remote.

use crate::discord::bot::DiscordBot;
use crate::discord::catch_up::catch_up;
use crate::discord::gateway::{Gateway, GwDo, GwEvent};
use crate::discord::post::no_pings;
use crate::discord::read::{Answer, incoming_of};
use crate::discord::rest::Rest;
use crate::discord::socket::{self, Frame};
use crate::discord::wire::{Channel, GuildCreate, GuildDelete, Snowflake};
use crate::{ChatId, Incoming, Polled, RemoteError};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long one socket read waits (the heartbeat is ticked between reads).
const READ_WAIT: Duration = Duration::from_millis(500);

/// A Gateway connection.
pub(crate) trait Conn: Send {
    fn read(&mut self) -> Result<Option<Frame>, RemoteError>;
    fn send(&mut self, text: &str) -> Result<(), RemoteError>;
}

/// How connections are made (the real socket; a script in tests).
pub(crate) trait Wire: Send + Sync {
    fn open(&self, url: &str) -> Result<Box<dyn Conn>, RemoteError>;
}

/// The real Gateway socket.
pub(crate) struct SocketWire;

impl Conn for socket::Socket {
    fn read(&mut self) -> Result<Option<Frame>, RemoteError> {
        socket::Socket::read(self)
    }

    fn send(&mut self, text: &str) -> Result<(), RemoteError> {
        socket::Socket::send(self, text)
    }
}

impl Wire for SocketWire {
    fn open(&self, url: &str) -> Result<Box<dyn Conn>, RemoteError> {
        Ok(Box::new(socket::open(url, READ_WAIT)?))
    }
}

/// The Gateway between polls.
pub(crate) struct Live {
    pub(crate) gateway: Gateway,
    conn: Option<Box<dyn Conn>>,
    readies: u32,
    started: Instant,
}

impl Live {
    pub(crate) fn new(gateway: Gateway) -> Live {
        Live {
            gateway,
            conn: None,
            readies: 0,
            started: Instant::now(),
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

/// What one poll gathers.
struct Got {
    incoming: Vec<Incoming>,
    next: u64,
}

impl<R: Rest> DiscordBot<R> {
    /// Reads the Gateway for up to the window (returning early once something came), from `cursor` (the newest
    /// message id seen).
    pub(crate) fn poll_gateway(
        &self,
        cursor: i64,
        paired: Option<ChatId>,
    ) -> Result<Polled, RemoteError> {
        self.follow_pairing(paired);
        let mut live = self.live.lock().map_err(|_| poisoned())?;
        let deadline = Instant::now() + self.window;
        let mut got = Got {
            incoming: Vec::new(),
            next: u64::try_from(cursor).unwrap_or(0),
        };
        loop {
            if live.conn.is_none() {
                let conn = self.wire.open(&live.gateway.url())?;
                live.conn = Some(conn);
                let now = live.now_ms();
                let dos = live.gateway.opened(now);
                self.act(&mut live, dos, &mut got)?;
            }
            let now = live.now_ms();
            let dos = live.gateway.tick(now);
            self.act(&mut live, dos, &mut got)?;
            let read = match live.conn.as_mut() {
                Some(conn) => conn.read()?,
                None => continue,
            };
            let now = live.now_ms();
            match read {
                Some(Frame::Text(text)) => {
                    let dos = live.gateway.frame(&text, now);
                    self.act(&mut live, dos, &mut got)?;
                }
                Some(Frame::Closed(code)) => {
                    live.conn = None;
                    let dos = live.gateway.closed(code);
                    self.act(&mut live, dos, &mut got)?;
                }
                None if !got.incoming.is_empty() => break,
                None => {}
            }
            if Instant::now() >= deadline {
                break;
            }
        }
        let local = i64::try_from(fuxx_base::clock::now_unix()).unwrap_or(i64::MAX);
        let clock_offset = self
            .rest
            .server_time()
            .and_then(|t| i64::try_from(t).ok())
            .map(|t| t - local);
        Ok(Polled {
            incoming: got.incoming,
            next: i64::try_from(got.next).unwrap_or(i64::MAX),
            clock_offset,
        })
    }

    fn act(&self, live: &mut Live, dos: Vec<GwDo>, got: &mut Got) -> Result<(), RemoteError> {
        for todo in dos {
            match todo {
                GwDo::Send(text) => {
                    if let Some(conn) = live.conn.as_mut()
                        && conn.send(&text).is_err()
                    {
                        live.conn = None;
                    }
                }
                GwDo::Reconnect { .. } => live.conn = None,
                GwDo::Stop(e) => return Err(e),
                GwDo::Event(GwEvent::Ready { user, guilds, .. }) => {
                    live.readies += 1;
                    let seen = self.with_seen(|seen| {
                        (seen.bot_user, seen.ready_guilds) = (user, guilds);
                        seen.clone()
                    });
                    let Some(paired) = seen.paired_channel.filter(|_| live.readies > 1) else {
                        continue;
                    };
                    let mut places = vec![paired as i64];
                    places.extend(
                        seen.threads
                            .iter()
                            .filter(|(_, p)| **p == paired)
                            .map(|(t, _)| *t as i64),
                    );
                    places.sort_unstable();
                    for (id, incoming) in catch_up(&self.rest, &places, got.next, &seen)? {
                        got.next = got.next.max(id);
                        got.incoming.push(incoming);
                    }
                }
                GwDo::Event(GwEvent::Resumed) => {}
                GwDo::Event(GwEvent::Dispatch { name, data }) => {
                    self.dispatch(&name, &data, got)?
                }
            }
        }
        Ok(())
    }

    fn dispatch(&self, name: &str, data: &Value, got: &mut Got) -> Result<(), RemoteError> {
        let id = |v: &Value| {
            serde_json::from_value::<Snowflake>(v.clone())
                .ok()
                .map(|s| s.0)
        };
        match name {
            "GUILD_CREATE" => {
                if let Ok(guild) = serde_json::from_value::<GuildCreate>(data.clone()) {
                    self.learn_guild(&guild);
                }
            }
            "THREAD_CREATE" | "THREAD_UPDATE" => {
                if let Ok(thread) = serde_json::from_value::<Channel>(data.clone()) {
                    self.learn_thread(&thread);
                }
            }
            "GUILD_DELETE" => {
                let gone: Option<GuildDelete> = serde_json::from_value(data.clone()).ok();
                let paired = self.with_seen(|seen| seen.paired_guild);
                if gone.is_some_and(|g| Some(g.id.0) == paired && g.unavailable != Some(true)) {
                    return Err(RemoteError::Kicked);
                }
            }
            "CHANNEL_DELETE" | "THREAD_DELETE" => {
                let gone = id(&data["id"]);
                let paired = self.with_seen(|seen| {
                    if let Some(gone) = gone {
                        seen.threads.remove(&gone);
                    }
                    seen.paired_channel
                });
                if name == "CHANNEL_DELETE" && gone.is_some() && gone == paired {
                    return Err(RemoteError::ChannelGone);
                }
            }
            _ => {}
        }
        let seen = self.with_seen(|seen| {
            seen.now = self.discord_now();
            seen.clone()
        });
        let Some(read) = incoming_of(name, data, &seen) else {
            return Ok(());
        };
        if let Some(answer) = &read.answer {
            self.answer(answer);
        }
        if name == "MESSAGE_CREATE"
            && let Some(message) = id(&data["id"])
        {
            got.next = got.next.max(message);
        }
        got.incoming.push(read.incoming);
        Ok(())
    }

    /// Answers an interaction at once: a tap as "edited later", a command with itself echoed. Best effort: a
    /// failure here shows on the phone, and the core still gets it.
    fn answer(&self, answer: &Answer) {
        let (id, token, body) = match answer {
            Answer::Tap { id, token } => (id, token, json!({"type": 6})),
            Answer::Command { id, token, line } => (
                id,
                token,
                json!({"type": 4, "data": {"content": format!("`{line}`"), "allowed_mentions": no_pings()}}),
            ),
        };
        let path = format!("/interactions/{id}/{token}/callback");
        if let Err(e) = self.rest.call("POST", &path, Some(&body), None) {
            eprintln!("[fuxx] flying fuxx: a Discord answer: {e}");
        }
    }
}

fn poisoned() -> RemoteError {
    RemoteError::Api {
        code: 0,
        about: "the Discord connection's lock broke".into(),
    }
}
