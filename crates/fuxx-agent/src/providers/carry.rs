//! What a conversation's translator hands the next one (M11bj): its own state that the events don't carry — Claude's
//! task list with its tasks' ids, so a resumed session or a restarted process goes on with the list rather than
//! starting a new one. Opaque to everyone but the provider that made it. Read off the UI thread at a resume
//! (`Provider::resume_state`, beside the history), and handed on at a restart (`Translator::carried`).

use std::any::Any;

/// A translator's state for the next one of its conversation.
pub struct Carry(Box<dyn Any + Send>);

impl Carry {
    pub fn new<T: Any + Send>(state: T) -> Self {
        Carry(Box::new(state))
    }

    /// The state, when it is a `T` (another provider's reads as none).
    pub fn take<T: Any>(self) -> Option<T> {
        self.0.downcast::<T>().ok().map(|b| *b)
    }
}
