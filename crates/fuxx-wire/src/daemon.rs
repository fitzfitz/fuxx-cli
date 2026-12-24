//! M10a: the wire format between the GUI and the background `fuxx daemon` (study §2.3.3).
//! Pure: no I/O, no threads, no gpui.
//!
//! A frame is `u32 BE length | u8 kind | payload`. `length` counts the kind byte and the
//! payload, and may not exceed [`MAX_FRAME`]. Hot-path frames (`Input`, `Write`, `Output`,
//! `Snapshot`) have a fixed binary header followed by raw bytes, so PTY output is never
//! base64'd. Every other kind is a JSON object. Unknown JSON fields are ignored, so a newer
//! peer can add fields; an unknown kind byte decodes to [`Frame::Unknown`] so a newer peer can
//! add kinds.

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

/// Oldest and newest protocol version this build speaks.
pub const PROTO_MIN: u32 = 1;
pub const PROTO_MAX: u32 = 2;
/// The first version with `Create.program` and the `ExitCode` frame.
pub const PROTO_PROGRAMS: u32 = 2;
/// Largest accepted `length` field (kind byte plus payload).
pub const MAX_FRAME: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum ProtoError {
    /// The length field is zero or above `MAX_FRAME`. The stream is unrecoverable.
    BadLength(usize),
    /// A binary payload is shorter than its header says.
    Malformed(&'static str),
    /// A JSON payload didn't parse as its kind.
    Json(String),
    /// No protocol version in common.
    Incompatible {
        ours: (u32, u32),
        theirs: (u32, u32),
    },
}

impl std::fmt::Display for ProtoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadLength(n) => write!(f, "bad frame length {n}"),
            Self::Malformed(what) => write!(f, "malformed frame: {what}"),
            Self::Json(e) => write!(f, "bad frame JSON: {e}"),
            Self::Incompatible { ours, theirs } => write!(
                f,
                "no common protocol version (ours {}..={}, theirs {}..={})",
                ours.0, ours.1, theirs.0, theirs.1
            ),
        }
    }
}

impl std::error::Error for ProtoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dims {
    pub cols: u16,
    pub rows: u16,
}

/// Cell size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellPx {
    pub w: u16,
    pub h: u16,
}

/// A session's progress bar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub percent: u8,
    pub label: Option<String>,
}

/// Tri-state field: absent = leave (`None`), `null` = clear (`Some(None)`), value = set.
fn tri<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Ui,
    Script,
    /// A role from a newer peer.
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub proto_min: u32,
    pub proto_max: u32,
    pub app_version: String,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HelloOk {
    pub proto: u32,
    pub daemon_version: String,
    pub pid: u32,
    /// Random, chosen when the daemon starts: tells this daemon from any other (a pid can be
    /// reused). Absent from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IncompatibleInfo {
    pub proto_min: u32,
    pub proto_max: u32,
}

/// One entry of `Sessions`: enough to draw the sidebar before attaching anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionInfo {
    pub id: u64,
    pub name: String,
    pub project: Option<String>,
    pub preset: Option<String>,
    pub title: Option<String>,
    pub status: String,
    pub note: Option<String>,
    pub progress: Option<Progress>,
    pub dims: Dims,
    pub alive: bool,
    /// Unix seconds.
    pub created_at: u64,
    /// The shell's (or program's) pid while it runs (M11bb: the resources popover finds the
    /// terminal's processes by it). Absent from an older daemon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Create {
    pub cwd: Option<String>,
    pub startup: Option<String>,
    /// The GUI's environment plus the `FUXX_*` scripting variables.
    pub env: BTreeMap<String, String>,
    pub dims: Dims,
    pub cell_px: CellPx,
    pub name: Option<String>,
    pub project: Option<String>,
    pub preset: Option<String>,
    /// The program and its arguments, run directly instead of the login shell (`startup` is
    /// then ignored). Protocol 2: a version-1 daemon ignores the field and starts the shell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resize {
    pub id: u64,
    pub cols: u16,
    pub rows: u16,
    pub cell_w: u16,
    pub cell_h: u16,
}

/// Per field: absent leaves it as it is, `null` clears it, a value sets it
/// (`None` / `Some(None)` / `Some(Some(v))`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetMeta {
    pub id: u64,
    #[serde(
        default,
        deserialize_with = "tri",
        skip_serializing_if = "Option::is_none"
    )]
    pub name: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "tri",
        skip_serializing_if = "Option::is_none"
    )]
    pub project: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "tri",
        skip_serializing_if = "Option::is_none"
    )]
    pub preset: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "tri",
        skip_serializing_if = "Option::is_none"
    )]
    pub note: Option<Option<String>>,
    #[serde(
        default,
        deserialize_with = "tri",
        skip_serializing_if = "Option::is_none"
    )]
    pub progress: Option<Option<Progress>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadText {
    pub id: u64,
    pub scope: String,
}

/// Reply to `ReadText` (not in the study's table; a request with no reply is useless).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Text {
    pub id: u64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resized {
    pub id: u64,
    pub seq: u64,
    pub cols: u16,
    pub rows: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub id: u64,
    pub seq: u64,
    pub dims: Dims,
    /// The window title; it isn't in the VT bytes.
    pub title: Option<String>,
    pub vt_bytes: Vec<u8>,
}

/// Reply to `Info` (`fuxx daemon status`; not in the study's table).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DaemonInfo {
    pub pid: u32,
    pub version: String,
    pub proto: u32,
    pub uptime_secs: u64,
    pub sessions: u64,
    /// As in `HelloOk`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<u64>,
}

/// Reply to `Stop` (`fuxx daemon stop`): `stopping` false means refused because of `sessions`;
/// true means the daemon hung them up (if any) and is exiting.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StopReply {
    pub stopping: bool,
    pub sessions: Vec<SessionInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    // Client to daemon.
    Hello(Hello),
    List,
    Create(Create),
    Attach {
        id: u64,
    },
    Detach {
        id: u64,
    },
    Input {
        id: u64,
        bytes: Vec<u8>,
    },
    /// Bytes for the child that aren't typing (mouse reports): as `Input`, but the daemon's
    /// status tracker doesn't count them.
    Write {
        id: u64,
        bytes: Vec<u8>,
    },
    Resize(Resize),
    SetTheme {
        palette: serde_json::Value,
    },
    SetMeta(SetMeta),
    Close {
        id: u64,
    },
    ReadText(ReadText),
    /// Ask for `DaemonInfo`.
    Info,
    /// End the daemon; without `force` it refuses while sessions are alive.
    Stop {
        force: bool,
    },
    // Daemon to client.
    HelloOk(HelloOk),
    Incompatible(IncompatibleInfo),
    Sessions(Vec<SessionInfo>),
    Created {
        id: u64,
    },
    Snapshot(Snapshot),
    Output {
        id: u64,
        seq: u64,
        notifications: u32,
        bytes: Vec<u8>,
    },
    Resized(Resized),
    Status {
        id: u64,
        status: String,
    },
    Title {
        id: u64,
        title: Option<String>,
    },
    Bell {
        id: u64,
    },
    /// Protocol 2: the child's exit code (`None` if it couldn't be read), right before its
    /// `Exited`. Only on connections that negotiated version 2 or later.
    ExitCode {
        id: u64,
        code: Option<u32>,
    },
    Exited {
        id: u64,
    },
    /// A click on one of the service's banners about session `id`: the window shows it (M11c).
    /// A window that doesn't know this kind skips it.
    Show {
        id: u64,
    },
    Resync {
        id: u64,
    },
    Text(Text),
    DaemonInfo(DaemonInfo),
    StopReply(StopReply),
    /// A request failed (`id`: the session it was about, if any).
    Error {
        id: Option<u64>,
        message: String,
    },
    /// A kind this build doesn't know; skip it.
    Unknown {
        kind: u8,
    },
}

mod kind {
    pub(crate) const HELLO: u8 = 0x01;
    pub(crate) const HELLO_OK: u8 = 0x02;
    pub(crate) const INCOMPATIBLE: u8 = 0x03;
    pub(crate) const LIST: u8 = 0x04;
    pub(crate) const SESSIONS: u8 = 0x05;
    pub(crate) const CREATE: u8 = 0x06;
    pub(crate) const CREATED: u8 = 0x07;
    pub(crate) const ATTACH: u8 = 0x08;
    pub(crate) const DETACH: u8 = 0x09;
    pub(crate) const INPUT: u8 = 0x0A;
    pub(crate) const RESIZE: u8 = 0x0B;
    pub(crate) const SET_THEME: u8 = 0x0C;
    pub(crate) const SET_META: u8 = 0x0D;
    pub(crate) const CLOSE: u8 = 0x0E;
    pub(crate) const READ_TEXT: u8 = 0x0F;
    pub(crate) const SNAPSHOT: u8 = 0x10;
    pub(crate) const OUTPUT: u8 = 0x11;
    pub(crate) const STATUS: u8 = 0x12;
    pub(crate) const TITLE: u8 = 0x13;
    pub(crate) const BELL: u8 = 0x14;
    pub(crate) const EXITED: u8 = 0x15;
    pub(crate) const RESYNC: u8 = 0x16;
    pub(crate) const RESIZED: u8 = 0x17;
    pub(crate) const TEXT: u8 = 0x18;
    pub(crate) const INFO: u8 = 0x19;
    pub(crate) const DAEMON_INFO: u8 = 0x1A;
    pub(crate) const STOP: u8 = 0x1B;
    pub(crate) const STOP_REPLY: u8 = 0x1C;
    pub(crate) const ERROR: u8 = 0x1D;
    pub(crate) const WRITE: u8 = 0x1E;
    pub(crate) const EXIT_CODE: u8 = 0x1F;
    pub(crate) const SHOW: u8 = 0x20;
}

#[derive(Serialize, Deserialize)]
struct IdOnly {
    id: u64,
}
#[derive(Serialize, Deserialize)]
struct StatusBody {
    id: u64,
    status: String,
}
#[derive(Serialize, Deserialize)]
struct TitleBody {
    id: u64,
    title: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct ExitCodeBody {
    id: u64,
    code: Option<u32>,
}
#[derive(Serialize, Deserialize)]
struct ThemeBody {
    palette: serde_json::Value,
}
#[derive(Serialize, Deserialize)]
struct SnapshotMeta {
    dims: Dims,
    title: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct StopBody {
    force: bool,
}
#[derive(Serialize, Deserialize)]
struct ErrorBody {
    id: Option<u64>,
    message: String,
}
#[derive(Serialize, Deserialize)]
struct Empty {}

/// Highest protocol version both sides speak.
pub fn negotiate(client_min: u32, client_max: u32) -> Result<u32, ProtoError> {
    let hi = client_max.min(PROTO_MAX);
    if client_min <= client_max && hi >= client_min.max(PROTO_MIN) {
        Ok(hi)
    } else {
        Err(ProtoError::Incompatible {
            ours: (PROTO_MIN, PROTO_MAX),
            theirs: (client_min, client_max),
        })
    }
}

fn json<T: Serialize>(k: u8, body: &T) -> (u8, Vec<u8>) {
    (k, serde_json::to_vec(body).expect("frame bodies serialize"))
}

fn id_only(k: u8, id: u64) -> (u8, Vec<u8>) {
    json(k, &IdOnly { id })
}

/// A `Snapshot`'s binary payload: id, seq, the metadata's length and JSON, then the VT bytes.
fn snapshot_payload(s: &Snapshot) -> Vec<u8> {
    let meta = serde_json::to_vec(&SnapshotMeta {
        dims: s.dims,
        title: s.title.clone(),
    })
    .expect("snapshot meta serializes");
    let mut p = Vec::with_capacity(20 + meta.len() + s.vt_bytes.len());
    p.extend_from_slice(&s.id.to_be_bytes());
    p.extend_from_slice(&s.seq.to_be_bytes());
    p.extend_from_slice(&(meta.len() as u32).to_be_bytes());
    p.extend_from_slice(&meta);
    p.extend_from_slice(&s.vt_bytes);
    p
}

/// An `Output`'s binary payload: id, seq, the notification count, then the bytes.
fn output_payload(id: u64, seq: u64, notifications: u32, bytes: &[u8]) -> Vec<u8> {
    let mut p = Vec::with_capacity(20 + bytes.len());
    p.extend_from_slice(&id.to_be_bytes());
    p.extend_from_slice(&seq.to_be_bytes());
    p.extend_from_slice(&notifications.to_be_bytes());
    p.extend_from_slice(bytes);
    p
}

/// Encode one frame, length prefix included.
///
/// Callers keep `Input`, `Output` and `Snapshot` bytes small enough that the frame fits in
/// [`MAX_FRAME`]; the decoder rejects anything larger.
pub fn encode(frame: &Frame) -> Vec<u8> {
    let (k, payload) = match frame {
        Frame::Hello(b) => json(kind::HELLO, b),
        Frame::List => json(kind::LIST, &Empty {}),
        Frame::Create(b) => json(kind::CREATE, b),
        Frame::Attach { id } => id_only(kind::ATTACH, *id),
        Frame::Detach { id } => id_only(kind::DETACH, *id),
        Frame::Input { id, bytes } | Frame::Write { id, bytes } => {
            let mut p = Vec::with_capacity(8 + bytes.len());
            p.extend_from_slice(&id.to_be_bytes());
            p.extend_from_slice(bytes);
            let k = match frame {
                Frame::Input { .. } => kind::INPUT,
                _ => kind::WRITE,
            };
            (k, p)
        }
        Frame::Resize(b) => json(kind::RESIZE, b),
        Frame::SetTheme { palette } => json(
            kind::SET_THEME,
            &ThemeBody {
                palette: palette.clone(),
            },
        ),
        Frame::SetMeta(b) => json(kind::SET_META, b),
        Frame::Close { id } => id_only(kind::CLOSE, *id),
        Frame::ReadText(b) => json(kind::READ_TEXT, b),
        Frame::HelloOk(b) => json(kind::HELLO_OK, b),
        Frame::Incompatible(b) => json(kind::INCOMPATIBLE, b),
        Frame::Sessions(b) => json(kind::SESSIONS, b),
        Frame::Created { id } => id_only(kind::CREATED, *id),
        Frame::Snapshot(s) => (kind::SNAPSHOT, snapshot_payload(s)),
        Frame::Output {
            id,
            seq,
            notifications,
            bytes,
        } => (
            kind::OUTPUT,
            output_payload(*id, *seq, *notifications, bytes),
        ),
        Frame::Resized(b) => json(kind::RESIZED, b),
        Frame::Status { id, status } => json(
            kind::STATUS,
            &StatusBody {
                id: *id,
                status: status.clone(),
            },
        ),
        Frame::Title { id, title } => json(
            kind::TITLE,
            &TitleBody {
                id: *id,
                title: title.clone(),
            },
        ),
        Frame::Bell { id } => id_only(kind::BELL, *id),
        Frame::ExitCode { id, code } => json(
            kind::EXIT_CODE,
            &ExitCodeBody {
                id: *id,
                code: *code,
            },
        ),
        Frame::Exited { id } => id_only(kind::EXITED, *id),
        Frame::Show { id } => id_only(kind::SHOW, *id),
        Frame::Resync { id } => id_only(kind::RESYNC, *id),
        Frame::Text(b) => json(kind::TEXT, b),
        Frame::Info => json(kind::INFO, &Empty {}),
        Frame::DaemonInfo(b) => json(kind::DAEMON_INFO, b),
        Frame::Stop { force } => json(kind::STOP, &StopBody { force: *force }),
        Frame::StopReply(b) => json(kind::STOP_REPLY, b),
        Frame::Error { id, message } => json(
            kind::ERROR,
            &ErrorBody {
                id: *id,
                message: message.clone(),
            },
        ),
        Frame::Unknown { kind } => (*kind, Vec::new()),
    };
    debug_assert!(payload.len() < MAX_FRAME, "frame over MAX_FRAME");
    let len = u32::try_from(payload.len() + 1).expect("frame length fits u32");
    let mut out = Vec::with_capacity(5 + payload.len());
    out.extend_from_slice(&len.to_be_bytes());
    out.push(k);
    out.extend_from_slice(&payload);
    out
}

fn parse<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtoError> {
    serde_json::from_slice(payload).map_err(|e| ProtoError::Json(e.to_string()))
}

fn be_u64(b: &[u8]) -> u64 {
    u64::from_be_bytes(b[..8].try_into().expect("caller checked length"))
}

fn be_u32(b: &[u8]) -> u32 {
    u32::from_be_bytes(b[..4].try_into().expect("caller checked length"))
}

/// A `Snapshot` from its binary payload (see `snapshot_payload`).
fn decode_snapshot(p: &[u8]) -> Result<Frame, ProtoError> {
    if p.len() < 20 {
        return Err(ProtoError::Malformed("Snapshot header"));
    }
    let meta_len = be_u32(&p[16..]) as usize;
    let rest = &p[20..];
    if rest.len() < meta_len {
        return Err(ProtoError::Malformed("Snapshot metadata"));
    }
    let meta: SnapshotMeta = parse(&rest[..meta_len])?;
    Ok(Frame::Snapshot(Snapshot {
        id: be_u64(p),
        seq: be_u64(&p[8..]),
        dims: meta.dims,
        title: meta.title,
        vt_bytes: rest[meta_len..].to_vec(),
    }))
}

/// An `Output` from its binary payload (see `output_payload`).
fn decode_output(p: &[u8]) -> Result<Frame, ProtoError> {
    if p.len() < 20 {
        return Err(ProtoError::Malformed("Output header"));
    }
    Ok(Frame::Output {
        id: be_u64(p),
        seq: be_u64(&p[8..]),
        notifications: be_u32(&p[16..]),
        bytes: p[20..].to_vec(),
    })
}

fn decode_frame(k: u8, p: &[u8]) -> Result<Frame, ProtoError> {
    Ok(match k {
        kind::HELLO => Frame::Hello(parse(p)?),
        kind::HELLO_OK => Frame::HelloOk(parse(p)?),
        kind::INCOMPATIBLE => Frame::Incompatible(parse(p)?),
        kind::LIST => {
            parse::<Empty>(p)?;
            Frame::List
        }
        kind::SESSIONS => Frame::Sessions(parse(p)?),
        kind::CREATE => Frame::Create(parse(p)?),
        kind::CREATED => Frame::Created {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::ATTACH => Frame::Attach {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::DETACH => Frame::Detach {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::INPUT | kind::WRITE => {
            if p.len() < 8 {
                return Err(ProtoError::Malformed(match k {
                    kind::INPUT => "Input header",
                    _ => "Write header",
                }));
            }
            let (id, bytes) = (be_u64(p), p[8..].to_vec());
            match k {
                kind::INPUT => Frame::Input { id, bytes },
                _ => Frame::Write { id, bytes },
            }
        }
        kind::RESIZE => Frame::Resize(parse(p)?),
        kind::SET_THEME => Frame::SetTheme {
            palette: parse::<ThemeBody>(p)?.palette,
        },
        kind::SET_META => Frame::SetMeta(parse(p)?),
        kind::CLOSE => Frame::Close {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::READ_TEXT => Frame::ReadText(parse(p)?),
        kind::SNAPSHOT => decode_snapshot(p)?,
        kind::OUTPUT => decode_output(p)?,
        kind::RESIZED => Frame::Resized(parse(p)?),
        kind::STATUS => {
            let b: StatusBody = parse(p)?;
            Frame::Status {
                id: b.id,
                status: b.status,
            }
        }
        kind::TITLE => {
            let b: TitleBody = parse(p)?;
            Frame::Title {
                id: b.id,
                title: b.title,
            }
        }
        kind::BELL => Frame::Bell {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::EXIT_CODE => {
            let b: ExitCodeBody = parse(p)?;
            Frame::ExitCode {
                id: b.id,
                code: b.code,
            }
        }
        kind::EXITED => Frame::Exited {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::SHOW => Frame::Show {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::RESYNC => Frame::Resync {
            id: parse::<IdOnly>(p)?.id,
        },
        kind::TEXT => Frame::Text(parse(p)?),
        kind::INFO => {
            parse::<Empty>(p)?;
            Frame::Info
        }
        kind::DAEMON_INFO => Frame::DaemonInfo(parse(p)?),
        kind::STOP => Frame::Stop {
            force: parse::<StopBody>(p)?.force,
        },
        kind::STOP_REPLY => Frame::StopReply(parse(p)?),
        kind::ERROR => {
            let b: ErrorBody = parse(p)?;
            Frame::Error {
                id: b.id,
                message: b.message,
            }
        }
        other => Frame::Unknown { kind: other },
    })
}

/// Incremental frame decoder: `push` bytes as they arrive, then drain with `next`.
#[derive(Default)]
pub struct Decoder {
    buf: Vec<u8>,
    pos: usize,
    /// A bad length desyncs the stream for good; keep reporting it.
    fatal: Option<ProtoError>,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) {
        if self.fatal.is_some() {
            return; // desynced; don't buffer more
        }
        if self.pos > 0 {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        self.buf.extend_from_slice(bytes);
    }
}

/// Frames as they complete: `None` when more bytes are needed. A bad payload is an `Err` for that
/// frame only; the following frame still decodes. A bad length is fatal.
impl Iterator for Decoder {
    type Item = Result<Frame, ProtoError>;

    fn next(&mut self) -> Option<Self::Item> {
        if let Some(e) = &self.fatal {
            return Some(Err(e.clone()));
        }
        let avail = &self.buf[self.pos..];
        if avail.len() < 4 {
            return None;
        }
        let len = be_u32(avail) as usize;
        if len == 0 || len > MAX_FRAME {
            let e = ProtoError::BadLength(len);
            self.fatal = Some(e.clone());
            return Some(Err(e));
        }
        if avail.len() < 4 + len {
            return None;
        }
        let k = avail[4];
        let result = decode_frame(k, &avail[5..4 + len]);
        self.pos += 4 + len;
        Some(result)
    }
}

#[cfg(test)]
#[path = "daemon_tests.rs"]
mod tests;
