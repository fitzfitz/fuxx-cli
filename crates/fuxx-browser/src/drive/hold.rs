//! A page kept for the agent that works in it: locked, and with a loader while it thinks. `hold.js` draws it, and `guard.js`
//! keeps the person's mouse and keys from the page.
//! Must not: decide when (`Driver::hold` does).

use serde_json::json;

use super::{Mark, Script, script};

/// How a page is held.
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub mark: Mark,
    /// The agent's name.
    pub name: String,
    /// It takes in what its step gave: the page is dimmed and says so.
    pub thinks: bool,
    /// The light turns, and it fades in (not with Reduce Motion).
    pub moves: bool,
    /// The light turns in a few steps a second: each is a picture of the whole page where that is streamed.
    pub few: bool,
}

impl Held {
    /// Holds the page so, whatever it was held for before.
    pub fn script(&self) -> Script {
        script(
            "return globalThis.fuxxDrive.hold(how);",
            json!({ "how": {
                "mark": self.mark.args(),
                "words": format!("{} is thinking…", self.name),
                "locked": "Locked. Take over to use the page",
                "thinks": self.thinks,
                "moves": self.moves,
                "few": self.few,
            } }),
        )
    }
}

/// The page is the person's again: a function's body.
pub fn free_js() -> &'static str {
    "if (globalThis.fuxxHold) globalThis.fuxxHold.free();"
}

#[cfg(test)]
#[path = "hold_tests.rs"]
mod tests;
