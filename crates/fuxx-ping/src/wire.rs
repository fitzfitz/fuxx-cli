//! The ping's wire formats: its body (exactly four fields), the server's reply, and the state file.

use serde::{Deserialize, Serialize};

use crate::{PingError, UtcDay};

/// What one ping sends: the machine's id, fuxx's and macOS's versions, the days waiting. Nothing else, ever.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PingBody {
    pub id: String,
    pub app: String,
    pub macos: String,
    pub days: Vec<String>,
}

impl PingBody {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

/// The server's answer: the days it saved.
#[derive(Deserialize)]
struct Reply {
    saved: Vec<String>,
}

/// The state file (`usage-ping.json`).
#[derive(Serialize, Deserialize)]
pub(crate) struct StateFile {
    pub(crate) version: u32,
    pub(crate) id: String,
    pub(crate) days: Vec<String>,
    pub(crate) notice_shown: bool,
}

/// curl's answer (`stdout`: the body, then a line with the HTTP code, as `-w "\n%{http_code}"` writes it) as the
/// days the server saved. Only a 2xx whose body is the ping's reply counts: a captive portal's page answered 200 is
/// `BadReply`, and its days stay waiting.
pub fn read_reply(curl_succeeded: bool, stdout: &str) -> Result<Vec<UtcDay>, PingError> {
    let (body, code) = stdout.rsplit_once('\n').unwrap_or(("", stdout));
    let code: u16 = code.trim().parse().unwrap_or(0);
    match code {
        200..=299 if curl_succeeded => {
            let reply: Reply = serde_json::from_str(body).map_err(|_| PingError::BadReply)?;
            reply
                .saved
                .iter()
                .map(|d| d.parse().map_err(|_| PingError::BadReply))
                .collect()
        }
        100..=599 if !(200..=299).contains(&code) => Err(PingError::Server(code)),
        _ => Err(PingError::Offline),
    }
}
