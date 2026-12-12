use std::process::Command;
use std::time::Duration;

use crate::command_name::Finished;
use crate::native_notify::{self, About, Permission, PostError};
use crate::status::{self, Status, age_label};

/// Which way a banner goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Native,
    Script,
}

/// Native only from the app bundle with banners allowed; anything else (unbundled, not answered,
/// denied, no reply in time) is the `osascript` banner.
pub fn route(bundled: bool, permission: Option<Permission>) -> Route {
    if bundled && permission == Some(Permission::Allowed) {
        Route::Native
    } else {
        Route::Script
    }
}

/// Show a desktop notification: a native banner when fuxx runs from its app bundle and macOS
/// allows it, else the `osascript` one. `about` is the terminal it is about (with the run that
/// numbered it), if any.
///
/// Best-effort: failures are swallowed so a notification can never crash or interrupt the app.
/// It blocks (up to ~2 s reading the permission plus ~2 s for the post, so ~4 s, then ~100 ms
/// for `osascript`), so call it off the UI thread. A native post that fails is logged and falls
/// back to `osascript`: never both, never neither.
///
/// Why `osascript` stays as the fallback: on modern macOS (tested on 26.x), the
/// `NSUserNotification` API that `notify-rust`/`mac-notification-sys` rely on is deprecated and
/// does not display notifications for an unbundled binary — `show()` succeeds but nothing
/// appears. `osascript`'s `display notification` goes through an entitled system component and
/// works without shipping fuxx as a signed `.app` bundle.
pub fn fire(summary: &str, subtitle: &str, body: &str, about: Option<About>) {
    let bundled = native_notify::is_bundled();
    let permission = if bundled {
        native_notify::permission()
    } else {
        None
    };
    if route(bundled, permission) == Route::Native {
        match native_notify::post(summary, subtitle, body, about) {
            Ok(()) => return,
            Err(PostError::Unbundled) => {}
            Err(why) => eprintln!(
                "[fuxx] notifications: the native banner failed ({why:?}); using osascript"
            ),
        }
    }
    fire_script(summary, subtitle, body);
}

/// The `osascript` banner (with its subtitle, when there is one).
fn fire_script(summary: &str, subtitle: &str, body: &str) {
    let mut script = format!(
        "display notification \"{}\" with title \"{}\"",
        applescript_escape(body),
        applescript_escape(summary),
    );
    if !subtitle.is_empty() {
        script.push_str(&format!(" subtitle \"{}\"", applescript_escape(subtitle)));
    }
    let _ = Command::new("osascript").arg("-e").arg(script).status();
}

/// Make text safe inside an AppleScript double-quoted string. Session titles are set by the
/// programs running in them (OSC 0/2), so this is untrusted input: escape `\` and `"`, and drop
/// control characters.
pub fn applescript_escape(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

/// Focus-aware rule: notify when a session *changes* to Done or Waiting, unless you are looking
/// at it (it's the active session AND the fuxx window is focused).
pub fn should_notify(
    old: Status,
    new: Status,
    is_active_session: bool,
    window_active: bool,
) -> bool {
    let noteworthy = matches!(new, Status::Done | Status::Waiting);
    let looking_at_it = is_active_session && window_active;
    noteworthy && old != new && !looking_at_it
}

/// Notification body for a status, if that status is worth one.
pub fn message(status: Status) -> Option<&'static str> {
    match status {
        Status::Done => Some("Finished"),
        Status::Waiting => Some("Needs your input"),
        Status::Idle | Status::Working => None,
    }
}

/// The title of a question the agent `who` asked without waiting on it (agy): the tab isn't
/// Waiting, so not Waiting's "Needs your input".
pub fn asked_title(who: &str) -> String {
    format!("{who} asked a question")
}

/// Whether a question the agent asked without waiting on it (agy) is told: a `new` one, `live`
/// (not one a restored tab's history still holds open, 2026-12-12), while you aren't `looking`.
pub fn tells_asked(new: bool, live: bool, looking: bool) -> bool {
    new && live && !looking
}

/// A notification's text under its title: what a waiting session asks (`question`), or, for a
/// finished one, what it was doing (`doing`: its terminal's title, part 5) and how long it
/// worked (`worked`: the Working stretch that just ended). Without those, the plain message.
pub fn body(
    status: Status,
    question: Option<&str>,
    worked: Option<Duration>,
    doing: Option<&str>,
) -> Option<String> {
    let doing = doing.map(str::trim).filter(|d| !d.is_empty());
    let shown = match (status, question, worked, doing) {
        (Status::Waiting, Some(question), _, _) => question.to_string(),
        (Status::Done, _, Some(worked), Some(doing)) => {
            format!("{doing} \u{b7} worked {}", age_label(worked))
        }
        (Status::Done, _, Some(worked), None) => format!("Worked for {}", age_label(worked)),
        _ => message(status)?.to_string(),
    };
    Some(shown)
}

/// A notification's words (M11q).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// What follows `—` in the banner's title (`banner_title`).
    pub message: String,
    /// The banner's text under its title.
    pub body: String,
    /// The 🔔 entry's words.
    pub listed: String,
    /// A command that failed.
    pub failed: bool,
    /// Its banner goes out whatever the length of the run (no `QUIET_UNDER`).
    pub always: bool,
}

/// The words of a terminal's notification, if `status` is worth one. A command that `ended`
/// (its end mark) is told by its short form and how it ended, always. Else the status's own
/// words (`body`: `question`, `worked`, `doing`), under the short form of the command `running`
/// there when there is one (an agent started at the prompt that went quiet or asks), else
/// under `message`.
pub fn words(
    status: Status,
    question: Option<&str>,
    worked: Option<Duration>,
    doing: Option<&str>,
    running: Option<&str>,
    ended: Option<&Finished>,
) -> Option<Words> {
    if let Some(fin) = ended {
        return Some(Words {
            message: fin.name().to_string(),
            body: fin.words(),
            listed: fin.listed(),
            failed: fin.ending.failed(),
            always: true,
        });
    }
    let body = body(status, question, worked, doing)?;
    Some(Words {
        message: running.or(message(status))?.to_string(),
        listed: body.clone(),
        body,
        failed: false,
        always: false,
    })
}

/// What a command's end mark tells (plan-time call 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndTell {
    /// The status settles on Done (`status::settles_on_end`), and that change is told by the
    /// M4 rules, with the ending's words.
    pub settle: bool,
    /// The ending goes to the 🔔 list (and to scripts).
    pub list: bool,
    /// A banner goes out for it.
    pub banner: bool,
}

/// What the end mark of a command that ran for `ran` tells about a terminal in `status`, so
/// that each ending has at most one banner. Nothing is told while you are `looking` at it (the
/// active terminal of the focused window); it settles all the same. A terminal that settles
/// here is told with a banner, however short the run. One already Done (the silence guess was
/// first) has the ending listed once (`end_told`: this Done's ending was), with a banner only
/// if this Done had none (`done_bannered`: its run was under `QUIET_UNDER`, or you were
/// looking then).
pub fn end_tells(
    status: Status,
    ran: Duration,
    looking: bool,
    done_bannered: bool,
    end_told: bool,
) -> EndTell {
    let settle = status::settles_on_end(status, ran);
    let list = !looking && (settle || (status == Status::Done && !end_told));
    EndTell {
        settle,
        list,
        banner: list && (settle || !done_bannered),
    }
}

/// A banner's title (M11v part 5): the workspace's name, as the sidebar and the 🔔 list say it,
/// and what happened: `Chores list — Finished`.
pub fn banner_title(workspace: &str, message: &str) -> String {
    format!("{workspace} \u{2014} {message}")
}

/// A banner's subtitle: `#3 · proj · claude`: its ⌘ number, its folder group (left out when it is
/// the workspace's own name, or none) and the agent running there (if one is).
pub fn banner_subtitle(
    number: usize,
    group: Option<&str>,
    workspace: &str,
    agent: Option<&str>,
) -> String {
    let mut parts = vec![format!("#{number}")];
    parts.extend(group.filter(|g| *g != workspace).map(str::to_string));
    parts.extend(agent.filter(|a| !a.is_empty()).map(str::to_string));
    parts.join(" \u{b7} ")
}

/// Whether a Finished banner goes out: not for a run shorter than `QUIET_UNDER` (an agent's
/// pause, not its work); the 🔔 list keeps it anyway. Unknown length: it does.
pub fn worth_a_banner(status: Status, worked: Option<Duration>) -> bool {
    status != Status::Done || worked.is_none_or(|w| w >= QUIET_UNDER)
}

/// Runs shorter than this finish without a banner (part 5, AI's call: 10 s).
pub const QUIET_UNDER: Duration = Duration::from_secs(10);

#[cfg(test)]
#[path = "notifier_tests.rs"]
mod tests;
