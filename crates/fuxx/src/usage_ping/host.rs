//! The usage ping's I/O: the state file (`~/Library/Application Support/fuxx/usage-ping.json`), the machine id's
//! random bytes, and the one POST (`curl`, through the capped runner). Blocks: called on the background executor.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fuxx_base::proc::Ran;
use fuxx_ping::{MachineId, PingError, PingState, UtcDay};

/// Where the ping goes (the Worker in `fuxx-landing/workers/usage-ping`).
pub(crate) const PING_URL: &str = "https://telemetry.fuxx.fitzfitz.site/ping";

const STATE_FILE: &str = "usage-ping.json";

/// curl gives up at 20 s; the runner kills it at 25.
const SEND_CAP: Duration = Duration::from_secs(25);

/// fuxx's folder in Application Support; none without a home folder (then no ping).
pub fn state_dir() -> Option<PathBuf> {
    fuxx_base::paths::home().map(|home| home.join("Library/Application Support/fuxx"))
}

pub fn state_path(dir: &Path) -> PathBuf {
    dir.join(STATE_FILE)
}

/// The saved state; a new one (a new random id) when there is none or it can't be read as one, saved before it
/// is returned. A folder that can't be read is an error, not a new id.
pub fn load_or_create(dir: &Path) -> Result<PingState, PingError> {
    match std::fs::read_to_string(state_path(dir)) {
        Ok(text) => match PingState::from_json(&text) {
            Ok(state) => return Ok(state),
            Err(err) => eprintln!("[fuxx] usage ping: {err}; starting a new one"),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
        Err(err) => return Err(PingError::BadState(err.to_string())),
    }
    let bytes = fuxx_base::os::random_bytes().ok_or(PingError::NoRandom)?;
    let state = PingState::new(MachineId::from_bytes(bytes));
    save(dir, &state)?;
    Ok(state)
}

/// The saved state, if there is one that reads; never makes one (Show, the notice and the switch only look).
fn load(dir: &Path) -> Option<PingState> {
    let text = std::fs::read_to_string(state_path(dir)).ok()?;
    PingState::from_json(&text).ok()
}

/// The next ping's exact body, as `tick_send` would build it `today` (the same `PingState::body`); none when no
/// day waits.
pub fn preview(dir: &Path, today: UtcDay, app: &str, macos: &str) -> Option<String> {
    let mut state = load(dir)?;
    state.prune(today);
    (!state.days.is_empty()).then(|| state.body(app, macos).to_json())
}

/// The switch went off: the days waiting are dropped now (the id stays).
pub fn forget_days(dir: &Path) {
    let Some(mut state) = load(dir).filter(|s| !s.days.is_empty()) else {
        return;
    };
    state.forget_days();
    if let Err(err) = save(dir, &state) {
        eprintln!("[fuxx] usage ping: the days waiting aren't forgotten: {err}");
    }
}

/// Whether the notice is still to be shown (there is a state, and you haven't seen it).
pub fn notice_due(dir: &Path) -> bool {
    load(dir).is_some_and(|s| !s.notice_shown)
}

/// You've seen the notice: pings may go from the next send on.
pub fn mark_notice_shown(dir: &Path) {
    let marked = load_or_create(dir).and_then(|mut state| {
        state.notice_shown = true;
        save(dir, &state)
    });
    if let Err(err) = marked {
        eprintln!("[fuxx] usage ping: the notice isn't marked shown: {err}");
    }
}

/// Writes the state (the folder made if needed; a temp file and a rename, so a crash never leaves half a file).
pub fn save(dir: &Path, state: &PingState) -> Result<(), PingError> {
    fuxx_base::config::write_atomic(&state_path(dir), &state.to_json())
        .map_err(|err| PingError::CantSave(err.to_string()))
}

/// POSTs `body_json`; the days the server saved.
pub fn send(body_json: &str) -> Result<Vec<UtcDay>, PingError> {
    let mut curl = Command::new("/usr/bin/curl");
    curl.args(["-sS", "--max-time", "20", "-X", "POST"])
        .args(["-H", "Content-Type: application/json"])
        .args(["--data-binary", "@-", "-w", "\n%{http_code}", PING_URL]);
    match fuxx_base::proc::run_capped_outcome(curl, Some(body_json.as_bytes()), SEND_CAP) {
        Ran::Exited(code, out) => fuxx_ping::read_reply(code == Some(0), &out),
        Ran::TimedOut | Ran::Failed => Err(PingError::Offline),
    }
}
