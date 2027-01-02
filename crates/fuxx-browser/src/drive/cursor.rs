//! An agent's cursor in a page (Browser 2): where it goes before an act, and how it looks. `cursor.js` draws it.
//! Must not: act on the page.

use std::time::Duration;

use serde_json::{Value, json};

use fuxx_base::text::{cut, one_line};

use super::{Act, Mark, Ref, Script, Scroll, script};

/// How long it glides to an element (`cursor.js`' `GLIDE`): the act comes after.
pub const GLIDE: Duration = Duration::from_millis(180);
/// The most it says beside itself: more than its three lines hold.
const MAX_WHY: usize = 160;

/// How it looks for one step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cursor {
    /// The agent's, which it is drawn with.
    pub mark: Mark,
    /// Why the agent does it, in its words.
    pub why: Option<String>,
    /// It glides, and isn't just there (Reduce Motion).
    pub moves: bool,
    /// It shows a click once it is there.
    pub clicks: bool,
}

impl Cursor {
    /// As it goes to do `act`.
    pub fn for_act(&self, act: &Act) -> Self {
        Self {
            clicks: matches!(act, Act::Click(_) | Act::Check(..) | Act::Select(..)),
            ..self.clone()
        }
    }

    /// To `at` (none: whatever has the page's focus), which it outlines for a second, or, if `stays`, until it goes
    /// on. Answers `{ok: true, glides, at}`, or `{error}` as an act does.
    pub fn to(&self, at: Option<&Ref>, stays: bool) -> Script {
        let why = self.why.as_deref().map(|why| cut(&one_line(why), MAX_WHY));
        script(
            "return globalThis.fuxxDrive.point(to);",
            json!({ "to": {
                "ref": at, "mark": self.mark.args(), "why": why.unwrap_or_default(), "moves": self.moves, "stays": stays,
                "clicks": self.clicks,
            } }),
        )
    }

    /// It is there, with nothing to touch: where it is, else at `at`, else near the middle. The page isn't held.
    pub fn rests(&self, at: Option<(i32, i32)>) -> Script {
        script(
            "return globalThis.fuxxDrive.rest(at);",
            json!({ "at": { "mark": self.mark.args(), "moves": self.moves, "at": at } }),
        )
    }

    /// Where `Cursor::to`'s answer says it goes.
    pub fn place(answer: &Value) -> Option<(i32, i32)> {
        serde_json::from_value(answer["at"].clone()).ok()
    }

    /// Whether `Cursor::to`'s answer says it is on its way.
    pub fn glides(answer: &Value) -> bool {
        answer["glides"] == true
    }
}

/// Takes it off a page its agent is done with: a function's body.
pub fn cursor_gone_js() -> &'static str {
    "if (globalThis.fuxxCursor) globalThis.fuxxCursor.gone();"
}

/// Takes it off while its agent is on another page; what its mouse holds open stays so. A function's body.
pub fn cursor_leaves_js() -> &'static str {
    "if (globalThis.fuxxCursor) globalThis.fuxxCursor.leaves();"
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
