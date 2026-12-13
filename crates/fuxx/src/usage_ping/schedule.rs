//! The usage ping's two ticks: record that fuxx is open today, and send what waits. Each loads the state file,
//! changes it and saves it; the network call is passed in (`host::send` in the app, a stand-in in tests).

use std::path::Path;

use fuxx_ping::{PingError, UtcDay};

use super::host::{load_or_create, save};

/// What a send tick did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    /// Nothing due (no notice yet, no day waiting), or the state couldn't be read or made.
    Nothing,
    /// The switch is off: the days waiting were forgotten.
    Forgot,
    /// The server saved this many days.
    Saved(usize),
    /// Offline, or the server said no: the days wait for the next try.
    Failed,
}

/// Today in UTC, read from fuxx's one clock.
pub fn today() -> UtcDay {
    UtcDay::from_unix_secs(fuxx_base::clock::now_unix() as i64)
}

/// The two versions a ping carries: fuxx's and macOS's (`unknown` when `sw_vers` says nothing). Blocks.
pub fn versions() -> (String, String) {
    let macos = fuxx_base::os::macos_version().unwrap_or_else(|| "unknown".to_string());
    (crate::update_release::current().to_string(), macos)
}

/// fuxx is open `today`.
pub fn tick_record(dir: &Path, today: UtcDay) {
    let recorded = load_or_create(dir).and_then(|mut state| {
        state.record(today);
        state.prune(today);
        save(dir, &state)
    });
    if let Err(err) = recorded {
        eprintln!("[fuxx] usage ping: today isn't recorded: {err}");
    }
}

/// One send: nothing unless the switch is on, you've seen the notice and a day waits; the days the server saved
/// stop waiting. One log line per outcome.
pub fn tick_send(
    dir: &Path,
    switch_on: bool,
    today: UtcDay,
    send: impl FnOnce(&str) -> Result<Vec<UtcDay>, PingError>,
) -> Sent {
    let (sent, said) = send_once(dir, switch_on, today, send);
    eprintln!("[fuxx] usage ping: {said}");
    sent
}

fn send_once(
    dir: &Path,
    switch_on: bool,
    today: UtcDay,
    send: impl FnOnce(&str) -> Result<Vec<UtcDay>, PingError>,
) -> (Sent, String) {
    let mut state = match load_or_create(dir) {
        Ok(state) => state,
        Err(err) => return (Sent::Nothing, format!("{err}; nothing sent")),
    };
    if !switch_on {
        state.forget_days();
        let said = match save(dir, &state) {
            Ok(()) => "off; nothing waits".to_string(),
            Err(err) => format!("off; {err}"),
        };
        return (Sent::Forgot, said);
    }
    let waiting = state.days.len();
    state.prune(today);
    if state.days.len() != waiting
        && let Err(err) = save(dir, &state)
    {
        eprintln!("[fuxx] usage ping: {err}");
    }
    if !state.due(switch_on) {
        return (Sent::Nothing, "nothing to send".to_string());
    }
    let (app, macos) = versions();
    let body = state.body(&app, &macos);
    match send(&body.to_json()) {
        Ok(saved) => {
            let acknowledged = load_or_create(dir).and_then(|mut state| {
                state.acknowledge(&saved);
                save(dir, &state)
            });
            let said = match acknowledged {
                Ok(()) => format!("{} day(s) saved", saved.len()),
                Err(err) => format!("{} day(s) saved; {err}", saved.len()),
            };
            (Sent::Saved(saved.len()), said)
        }
        Err(err) => (
            Sent::Failed,
            format!("{err}; the days wait for the next try"),
        ),
    }
}
