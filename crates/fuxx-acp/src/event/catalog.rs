//! What the agent offers in this session: its modes, its config options (model, effort or thinking level, …), its
//! `/` commands; and what a session costs. Owns: `Catalog` and its parts, `Cost`. Must not: parse JSON.

/// The session's menus, sent whole whenever a part changes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub modes: Vec<ModeInfo>,
    pub current_mode: Option<String>,
    pub options: Vec<ConfigOption>,
    pub commands: Vec<CommandInfo>,
}

impl Catalog {
    /// The current value of the first option of `category` ("model", "thought_level").
    pub fn current(&self, category: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|o| o.category.as_deref() == Some(category))
            .map(|o| o.current.as_str())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.modes.is_empty() && self.options.is_empty() && self.commands.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeInfo {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
}

/// One config option: its id (to set it), its category (what it is about), its value now and its choices.
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigOption {
    pub id: String,
    pub name: String,
    pub category: Option<String>,
    pub current: String,
    pub choices: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CommandInfo {
    pub name: String,
    pub description: String,
}

/// One usage window of the agent's account (an agent's extra: Claude's live rate limits), as its usage listing
/// names it.
#[derive(Clone, Debug, PartialEq)]
pub struct RateWindow {
    pub limit: String,
    pub state: LimitStatus,
    /// Unix seconds.
    pub resets_at: Option<i64>,
    pub used_pct: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LimitStatus {
    Fine,
    Close,
    Reached,
}

/// What the session cost so far.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    pub amount: f64,
    pub currency: String,
}
