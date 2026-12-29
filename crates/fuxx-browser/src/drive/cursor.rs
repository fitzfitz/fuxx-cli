//! An agent's cursor in a page (Browser 2): where it goes before an act, and how it looks. `cursor.js` draws it.
//! Must not: act on the page.

use std::time::Duration;

use serde_json::{Value, json};

use fuxx_base::text::{cut, one_line};

use super::{Act, Ref, Script, Scroll, script};

/// How long it glides to an element (`cursor.js`' `GLIDE`): the act comes after.
pub const GLIDE: Duration = Duration::from_millis(180);
/// The most it says beside itself.
const MAX_WHY: usize = 80;

/// How it looks for one step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    /// The agent's colour, as CSS has a colour's channels (`217, 119, 87`).
    pub agent: String,
    /// Why the agent does it, in its words.
    pub why: Option<String>,
    /// It glides, and isn't just there (Reduce Motion).
    pub moves: bool,
}

impl Cursor {
    /// To `at` (none: whatever has the page's focus), which it outlines for a second, or, if `stays`, for as long as the
    /// cursor is there. Answers `{ok: true, glides}`, or `{error}` as an act does.
    pub fn to(&self, at: Option<&Ref>, stays: bool) -> Script {
        let why = self.why.as_deref().map(|why| cut(&one_line(why), MAX_WHY));
        script(
            "return globalThis.fuxxDrive.point(to);",
            json!({ "to": {
                "ref": at, "agent": self.agent, "why": why.unwrap_or_default(), "moves": self.moves, "stays": stays,
            } }),
        )
    }

    /// Whether `Cursor::to`'s answer says it is on its way.
    pub fn glides(answer: &Value) -> bool {
        answer["glides"] == true
    }
}

/// Takes it off the page: a function's body.
pub fn cursor_gone_js() -> &'static str {
    "if (globalThis.fuxxCursor) globalThis.fuxxCursor.gone();"
}

/// The milliseconds since the person last typed in the page; null when they haven't.
pub fn typed() -> Script {
    Script {
        body: "const at = globalThis.fuxxGuard && globalThis.fuxxGuard.typed;\n\
               return typeof at === 'number' ? Math.round(performance.now() - at) : null;"
            .to_string(),
        args: serde_json::Map::new(),
    }
}

impl Act {
    /// What the cursor goes to before it is done, one after the other; none: whatever has the page's focus.
    pub fn touches(&self) -> Vec<Option<&Ref>> {
        match self {
            Self::Click(r)
            | Self::Fill(r, _)
            | Self::Hover(r)
            | Self::Scroll(Scroll::To(r) | Scroll::By { on: Some(r), .. })
            | Self::Select(r, _)
            | Self::Check(r, _)
            | Self::Upload(r, _) => vec![Some(r)],
            Self::Drag { from, to } => vec![Some(from), Some(to)],
            Self::Press(_) => vec![None],
            Self::Scroll(Scroll::By { on: None, .. }) => vec![],
        }
    }
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
