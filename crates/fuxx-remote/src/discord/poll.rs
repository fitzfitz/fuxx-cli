//! `poll` on Discord: the Gateway kept open across polls (a socket and its `Gateway` state), read for up to the poll's
//! window with the heartbeat ticked between reads, and each dispatch read into `Incoming`. A tap or command is
//! answered at once (Discord shows "This interaction failed" after 3 s), before it is handed on. After a fresh
//! session that isn't the first since fuxx started, what was sent meanwhile is caught up over REST, from the newest id
//! seen (at first, the moment fuxx connected). A fresh identify waits Discord's 1–5 s, and closes in a row back off. What a
//! failed poll read comes with the next. The paired server or channel gone stops remote.

use crate::discord::bot::DiscordBot;
use crate::discord::catch_up::catch_up;
use crate::discord::gateway::{Gateway, GwDo, GwEvent};
use crate::discord::post::no_pings;
use crate::discord::read::{Answer, incoming_of};
use crate::discord::rest::Rest;
use crate::discord::socket::{self, Frame};
use crate::discord::wire::{Channel, DISCORD_EPOCH_MS, GuildCreate, GuildDelete, Snowflake};
use crate::{ChatId, Incoming, Polled, RemoteError};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long one socket read waits (the heartbeat is ticked between reads).
const READ_WAIT: Duration = Duration::from_millis(500);
/// How long connecting (TCP, TLS and the WebSocket handshake) may take.
const HANDSHAKE_WAIT: Duration = Duration::from_secs(10);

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
        Ok(Box::new(socket::open(url, READ_WAIT, HANDSHAKE_WAIT)?))
    }
}

/// The Gateway between polls.
pub(crate) struct Live {
    pub(crate) gateway: Gateway,
    conn: Option<Box<dyn Conn>>,
    readies: u32,
    started: Instant,
    /// The newest message or interaction id seen; on the first session it starts at that moment, so a catch-up never
    /// reads the channel's whole past.
    cursor: u64,
    /// What a poll had read when it failed, handed on by the next.
    pending: Vec<Incoming>,
    /// A catch-up is due (a fresh session that isn't the first); kept until one succeeds.
    owed: bool,
    /// No new connection before this (ms on `now_ms`): Discord asks for 1–5 s before a fresh identify, and closes
    /// that come one after another back off.
    not_before: u64,
    /// Closes since the last session started (`READY` or `RESUMED`).
    quick_closes: u32,
    /// In [0, 1): where in Discord's 1–5 s a fresh identify waits.
    jitter: f64,
}

impl Live {
    pub(crate) fn new(gateway: Gateway, jitter: f64) -> Live {
        Live {
            gateway,
            conn: None,
            readies: 0,
            started: Instant::now(),
            cursor: 0,
            pending: Vec::new(),
            owed: false,
            not_before: 0,
            quick_closes: 0,
            jitter,
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn wait_at_least(&mut self, ms: u64) {
        self.not_before = self.not_before.max(self.now_ms().saturating_add(ms));
    }

    /// The socket closed: a second close (and on) without a session between waits 1 s, doubling to a minute.
    fn closed(&mut self) {
        self.conn = None;
        self.quick_closes += 1;
        if let Some(doubled) = self.quick_closes.checked_sub(2) {
            self.wait_at_least((1000u64 << doubled.min(6)).min(60_000));
        }
    }
}

/// What one poll gathers.
struct Got {
    incoming: Vec<Incoming>,
}

impl<R: Rest> DiscordBot<R> {
    /// Reads the Gateway for up to the window (returning early once something came), from `cursor` (the newest
    /// message id seen). What a failed poll had read comes with the next.
    pub(crate) fn poll_gateway(
        &self,
        cursor: i64,
        paired: Option<ChatId>,
    ) -> Result<Polled, RemoteError> {
        self.follow_pairing(paired);
        let mut live = self.live.lock().map_err(|_| poisoned())?;
        live.cursor = live.cursor.max(u64::try_from(cursor).unwrap_or(0));
        let mut got = Got {
            incoming: std::mem::take(&mut live.pending),
        };
        if let Err(e) = self.read_window(&mut live, &mut got) {
            live.pending = got.incoming;
            return Err(e);
        }
        let clock_offset = self.rest.clock_offset();
        Ok(Polled {
            incoming: got.incoming,
            next: i64::try_from(live.cursor).unwrap_or(i64::MAX),
            clock_offset,
        })
    }

    fn read_window(&self, live: &mut Live, got: &mut Got) -> Result<(), RemoteError> {
        let deadline = Instant::now() + self.window;
        loop {
            got.incoming.extend(self.take_handed_back());
            let now = live.now_ms();
            if live.conn.is_none() && now < live.not_before {
                if !got.incoming.is_empty() {
                    return Ok(());
                }
                let left = deadline.saturating_duration_since(Instant::now());
                std::thread::sleep(
                    left.min(READ_WAIT)
                        .min(Duration::from_millis(live.not_before - now)),
                );
            } else {
                if live.conn.is_none() {
                    live.conn = Some(self.wire.open(&live.gateway.url())?);
                    let dos = live.gateway.opened(live.now_ms());
                    self.act(live, dos, got)?;
                }
                let dos = live.gateway.tick(live.now_ms());
                self.act(live, dos, got)?;
                if live.owed {
                    self.catch_up_now(live, got)?;
                }
                let read = match live.conn.as_mut() {
                    Some(conn) => conn.read()?,
                    None => continue,
                };
                let now = live.now_ms();
                match read {
                    Some(Frame::Text(text)) => {
                        let dos = live.gateway.frame(&text, now);
                        self.act(live, dos, got)?;
                    }
                    Some(Frame::Closed(code)) => {
                        live.closed();
                        let dos = live.gateway.closed(code);
                        self.act(live, dos, got)?;
                    }
                    None if !got.incoming.is_empty() => return Ok(()),
                    None => {}
                }
            }
            if Instant::now() >= deadline {
                return Ok(());
            }
        }
    }

    /// Reads what was sent in the paired channel and its threads since the cursor.
    fn catch_up_now(&self, live: &mut Live, got: &mut Got) -> Result<(), RemoteError> {
        let seen = self.with_seen(|seen| seen.clone());
        let Some(paired) = seen.paired_channel else {
            live.owed = false;
            return Ok(());
        };
        let mut places = vec![paired as i64];
        places.extend(
            seen.threads
                .iter()
                .filter(|(_, p)| **p == paired)
                .map(|(t, _)| *t as i64),
        );
        places.sort_unstable();
        for (id, incoming) in catch_up(&self.rest, &places, live.cursor, &seen)? {
            live.cursor = live.cursor.max(id);
            got.incoming.push(incoming);
        }
        live.owed = false;
        Ok(())
    }

    /// What a replaced link's poll read, handed to the next poll.
    pub(super) fn keep_unread(&self, incoming: Vec<Incoming>) {
        if let Ok(mut kept) = self.handed_back.lock() {
            kept.extend(incoming);
        }
    }

    fn take_handed_back(&self) -> Vec<Incoming> {
        self.handed_back
            .lock()
            .map(|mut kept| std::mem::take(&mut *kept))
            .unwrap_or_default()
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
                GwDo::Reconnect { resume } => {
                    live.conn = None;
                    if !resume {
                        live.wait_at_least(1000 + (4000.0 * live.jitter) as u64);
                    }
                }
                GwDo::Stop(e) => return Err(e),
                GwDo::Event(GwEvent::Ready { user, guilds, .. }) => {
                    live.readies += 1;
                    live.quick_closes = 0;
                    self.with_seen(|seen| (seen.bot_user, seen.ready_guilds) = (user, guilds));
                    if live.cursor == 0 {
                        live.cursor =
                            (self.discord_now() * 1000).saturating_sub(DISCORD_EPOCH_MS) << 22;
                    }
                    live.owed |= live.readies > 1;
                }
                GwDo::Event(GwEvent::Resumed) => live.quick_closes = 0,
                GwDo::Event(GwEvent::Dispatch { name, data }) => {
                    self.dispatch(&name, &data, live, got)?
                }
            }
        }
        Ok(())
    }

    fn dispatch(
        &self,
        name: &str,
        data: &Value,
        live: &mut Live,
        got: &mut Got,
    ) -> Result<(), RemoteError> {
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
        if matches!(name, "MESSAGE_CREATE" | "INTERACTION_CREATE")
            && let Some(seen_id) = id(&data["id"])
        {
            live.cursor = live.cursor.max(seen_id);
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
