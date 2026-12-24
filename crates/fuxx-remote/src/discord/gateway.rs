//! The Gateway's rules, sans-IO: what to send and do as frames arrive, time passes and the socket closes. Hello
//! (op 10) gives the heartbeat interval: the first heartbeat after `interval × jitter`, then one each interval with
//! the last sequence number; a heartbeat due while the last one wasn't acked (op 11) means the connection is dead, so
//! it reconnects and resumes. A fresh session identifies (op 2, the intents fuxx needs); a kept one resumes (op 6)
//! on Discord's resume URL. Discord's reconnect (op 7) and invalid session (op 9) and each close code are mapped as
//! Discord documents them; the codes no reconnect fixes (a bad token, intents not allowed) stop remote.

use crate::discord::wire::{Hello, Payload, Ready};
use crate::{RemoteError, Token};
use serde_json::{Value, json};

const GATEWAY: &str = "wss://gateway.discord.gg";
const QUERY: &str = "/?v=10&encoding=json";
/// GUILDS (1), GUILD_MEMBERS (2, privileged), GUILD_MESSAGES (512), MESSAGE_CONTENT (32768, privileged).
const INTENTS: u64 = 33_283;

/// What the socket's owner does next.
#[derive(Clone, PartialEq)]
pub(crate) enum GwDo {
    /// A frame to send (an identify or resume holds the token).
    Send(String),
    Event(GwEvent),
    /// Close the socket and open a new one on `url()`.
    Reconnect {
        resume: bool,
    },
    /// Stop for good.
    Stop(RemoteError),
}

impl std::fmt::Debug for GwDo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GwDo::Send(text) => {
                let op = serde_json::from_str::<Value>(text)
                    .ok()
                    .and_then(|v| v["op"].as_u64());
                write!(f, "Send(op {op:?})")
            }
            GwDo::Event(event) => f.debug_tuple("Event").field(event).finish(),
            GwDo::Reconnect { resume } => {
                f.debug_struct("Reconnect").field("resume", resume).finish()
            }
            GwDo::Stop(e) => f.debug_tuple("Stop").field(e).finish(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GwEvent {
    /// A new session: the bot's user id and the servers it is in.
    Ready {
        fresh: bool,
        user: u64,
        guilds: Vec<u64>,
    },
    /// A kept session resumed: what was missed has been replayed.
    Resumed,
    Dispatch {
        name: String,
        data: Value,
    },
}

/// One bot's Gateway session.
#[derive(Debug)]
pub(crate) struct Gateway {
    token: Token,
    jitter: f64,
    session: Option<String>,
    resume_url: Option<String>,
    seq: Option<u64>,
    interval_ms: Option<u64>,
    due_ms: Option<u64>,
    acked: bool,
}

impl Gateway {
    /// `jitter` in [0, 1): how much of the first interval to wait before the first heartbeat.
    pub(crate) fn new(token: Token, jitter: f64) -> Gateway {
        Gateway {
            token,
            jitter: jitter.clamp(0.0, 1.0),
            session: None,
            resume_url: None,
            seq: None,
            interval_ms: None,
            due_ms: None,
            acked: true,
        }
    }

    /// Where to connect: the resume URL while a session is kept, else Discord's.
    pub(crate) fn url(&self) -> String {
        let base = match (&self.session, &self.resume_url) {
            (Some(_), Some(url)) => url.trim_end_matches('/'),
            _ => GATEWAY,
        };
        format!("{base}{QUERY}")
    }

    /// A socket just opened: wait for Hello.
    pub(crate) fn opened(&mut self, _now_ms: u64) -> Vec<GwDo> {
        (self.interval_ms, self.due_ms, self.acked) = (None, None, true);
        Vec::new()
    }

    /// A text frame from Discord.
    pub(crate) fn frame(&mut self, text: &str, now_ms: u64) -> Vec<GwDo> {
        let Ok(payload) = serde_json::from_str::<Payload>(text) else {
            return Vec::new();
        };
        if let Some(s) = payload.s {
            self.seq = Some(s);
        }
        match payload.op {
            0 => self.dispatch(payload),
            1 => vec![self.heartbeat()],
            7 => vec![GwDo::Reconnect { resume: true }],
            9 => {
                let resume = payload.d.as_bool().unwrap_or(false);
                if !resume {
                    self.forget_session();
                }
                vec![GwDo::Reconnect { resume }]
            }
            10 => self.hello(&payload.d, now_ms),
            11 => {
                self.acked = true;
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    /// Time passed: a heartbeat when due, or a reconnect when the last one wasn't acked.
    pub(crate) fn tick(&mut self, now_ms: u64) -> Vec<GwDo> {
        let (Some(interval), Some(due)) = (self.interval_ms, self.due_ms) else {
            return Vec::new();
        };
        if now_ms < due {
            return Vec::new();
        }
        if !self.acked {
            self.due_ms = None;
            return vec![GwDo::Reconnect { resume: true }];
        }
        self.acked = false;
        self.due_ms = Some(due + interval);
        vec![self.heartbeat()]
    }

    /// The socket closed, with Discord's code if it sent one.
    pub(crate) fn closed(&mut self, code: Option<u16>) -> Vec<GwDo> {
        (self.interval_ms, self.due_ms) = (None, None);
        let todo = match code {
            Some(4004) => GwDo::Stop(RemoteError::TokenRevoked),
            Some(4014) => GwDo::Stop(RemoteError::IntentsOff),
            Some(code @ 4010..=4013) => GwDo::Stop(RemoteError::Api {
                code,
                about: "Discord closed the Gateway (shards or intents not allowed)".into(),
            }),
            Some(4007 | 4009) => {
                self.forget_session();
                GwDo::Reconnect { resume: false }
            }
            _ => GwDo::Reconnect { resume: true },
        };
        vec![todo]
    }

    fn hello(&mut self, d: &Value, now_ms: u64) -> Vec<GwDo> {
        let Ok(hello) = serde_json::from_value::<Hello>(d.clone()) else {
            return Vec::new();
        };
        let first = (hello.heartbeat_interval as f64 * self.jitter) as u64;
        (self.interval_ms, self.due_ms, self.acked) =
            (Some(hello.heartbeat_interval), Some(now_ms + first), true);
        let secret = self.token.secret();
        let start = match (&self.session, self.seq) {
            (Some(session), Some(seq)) => json!({"op": 6, "d": {
                "token": secret, "session_id": session, "seq": seq,
            }}),
            _ => json!({"op": 2, "d": {
                "token": secret,
                "intents": INTENTS,
                "properties": {"os": "macos", "browser": "fuxx", "device": "fuxx"},
            }}),
        };
        vec![GwDo::Send(start.to_string())]
    }

    fn dispatch(&mut self, payload: Payload) -> Vec<GwDo> {
        let Some(name) = payload.t else {
            return Vec::new();
        };
        let event = match name.as_str() {
            "READY" => {
                let Ok(ready) = serde_json::from_value::<Ready>(payload.d) else {
                    return Vec::new();
                };
                (self.session, self.resume_url) =
                    (Some(ready.session_id), Some(ready.resume_gateway_url));
                GwEvent::Ready {
                    fresh: true,
                    user: ready.user.id.0,
                    guilds: ready.guilds.iter().map(|g| g.id.0).collect(),
                }
            }
            "RESUMED" => GwEvent::Resumed,
            _ => GwEvent::Dispatch {
                name,
                data: payload.d,
            },
        };
        vec![GwDo::Event(event)]
    }

    fn heartbeat(&self) -> GwDo {
        GwDo::Send(json!({"op": 1, "d": self.seq}).to_string())
    }

    fn forget_session(&mut self) {
        (self.session, self.resume_url, self.seq) = (None, None, None);
    }
}

#[cfg(test)]
#[path = "gateway_tests.rs"]
mod tests;
