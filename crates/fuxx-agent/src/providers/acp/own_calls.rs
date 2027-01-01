//! Calls of fuxx's own tools an agent asks about in a mode that shouldn't (your word, 2027-01-01: Auto doesn't ask).
//! Owns: the session's mode as the agent said it, and the one you chose last. Must not: answer for any other tool.

/// Whether fuxx says yes by itself to a call of its own tools.
#[derive(Default)]
pub(super) struct OwnCalls {
    /// The mode it does so in; None: it never does.
    pub(super) allowed_in: Option<&'static str>,
    /// The session's mode, as the agent last said.
    now: Option<String>,
    /// The mode you chose, until the agent answers.
    asked: Option<String>,
}

impl OwnCalls {
    pub(super) fn mode_is(&mut self, mode: Option<&str>) {
        self.now = mode.map(String::from);
    }

    pub(super) fn mode_asked(&mut self, mode: &str) {
        self.asked = Some(mode.to_string());
    }

    /// The agent took or refused `mode`; one you chose after it still waits.
    pub(super) fn mode_answered(&mut self, mode: &str) {
        self.asked.take_if(|asked| asked == mode);
    }

    /// Only while the agent is in that mode and you haven't just left it.
    pub(super) fn allowed(&self) -> bool {
        self.allowed_in.is_some_and(|mode| {
            self.now.as_deref() == Some(mode) && self.asked.as_deref().is_none_or(|m| m == mode)
        })
    }
}
