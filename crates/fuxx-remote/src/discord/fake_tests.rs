//! Test doubles for the Discord bot: a REST that records each call and answers from a script, and a Gateway wire
//! that plays scripted frames.

use crate::RemoteError;
use crate::discord::poll::{Conn, Wire};
use crate::discord::rest::Rest;
use crate::discord::socket::Frame;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// One recorded REST call: method, path, JSON body (or a file post's `payload_json`), file name.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Call {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) body: Value,
    pub(crate) file: Option<String>,
}

/// Answers by the first unused script line whose method and path start match; else 200 with `{}` (or `default`).
#[derive(Default)]
pub(crate) struct FakeRest {
    pub(crate) calls: Mutex<Vec<Call>>,
    script: Mutex<Vec<(String, String, u16, String)>>,
}

impl FakeRest {
    pub(crate) fn answering(script: &[(&str, &str, u16, Value)]) -> FakeRest {
        let script = script
            .iter()
            .map(|(m, p, s, b)| (m.to_string(), p.to_string(), *s, b.to_string()))
            .collect();
        FakeRest {
            calls: Mutex::default(),
            script: Mutex::new(script),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("calls").clone()
    }
}

impl Rest for FakeRest {
    fn call(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
        file: Option<(&str, &Path)>,
    ) -> Result<(u16, String), RemoteError> {
        self.calls.lock().expect("calls").push(Call {
            method: method.into(),
            path: path.into(),
            body: body.cloned().unwrap_or(Value::Null),
            file: file.map(|(name, _)| name.into()),
        });
        let mut script = self.script.lock().expect("script");
        match script
            .iter()
            .position(|(m, p, _, _)| m == method && path.starts_with(p.as_str()))
        {
            Some(at) => {
                let (_, _, status, body) = script.remove(at);
                Ok((status, body))
            }
            None => Ok((200, json!({"id": "900"}).to_string())),
        }
    }

    fn clock_offset(&self) -> Option<i64> {
        Some(0)
    }
}

/// A wire whose connection plays `frames` (then reads nothing) and records what is sent.
#[derive(Clone, Default)]
pub(crate) struct FakeWire {
    pub(crate) frames: Arc<Mutex<VecDeque<Frame>>>,
    pub(crate) sent: Arc<Mutex<Vec<String>>>,
    /// What `FakeRest` had seen when each frame was sent (to check taps are answered before `poll` returns).
    pub(crate) opened: Arc<Mutex<Vec<String>>>,
}

impl FakeWire {
    pub(crate) fn playing(frames: &[Value]) -> FakeWire {
        let wire = FakeWire::default();
        wire.frames
            .lock()
            .expect("frames")
            .extend(frames.iter().map(|f| match f.get("close") {
                Some(code) => Frame::Closed(code.as_u64().and_then(|c| u16::try_from(c).ok())),
                None => Frame::Text(f.to_string()),
            }));
        wire
    }
}

struct FakeConn(FakeWire);

impl Conn for FakeConn {
    fn read(&mut self) -> Result<Option<Frame>, RemoteError> {
        Ok(self.0.frames.lock().expect("frames").pop_front())
    }

    fn send(&mut self, text: &str) -> Result<(), RemoteError> {
        self.0.sent.lock().expect("sent").push(text.into());
        Ok(())
    }
}

impl Wire for FakeWire {
    fn open(&self, url: &str) -> Result<Box<dyn Conn>, RemoteError> {
        self.opened.lock().expect("opened").push(url.into());
        Ok(Box::new(FakeConn(self.clone())))
    }
}

/// Gateway frames: hello, then a dispatch.
pub(crate) fn hello() -> Value {
    json!({"op": 10, "d": {"heartbeat_interval": 41_250}})
}

pub(crate) fn dispatch(name: &str, seq: u64, d: Value) -> Value {
    json!({"op": 0, "t": name, "s": seq, "d": d})
}

pub(crate) fn ready(guilds: &[&str]) -> Value {
    let guilds: Vec<Value> = guilds
        .iter()
        .map(|g| json!({"id": g, "unavailable": true}))
        .collect();
    dispatch(
        "READY",
        1,
        json!({"user": {"id": BOT, "username": "fuxx-bot", "bot": true}, "guilds": guilds,
               "session_id": "s", "resume_gateway_url": "wss://resume.example.test"}),
    )
}

pub(crate) const BOT: &str = "111";
pub(crate) const GUILD: &str = "3000";
pub(crate) const CHANNEL: &str = "4000";
pub(crate) const THREAD: &str = "4001";
