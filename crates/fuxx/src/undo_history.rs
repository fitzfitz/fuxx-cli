//! Undo and redo for a text field (the 2026-11-24 chores: "undo/redo what I typed … any text
//! input"), shared by `NameInput` and the agent box's `Composer`. Generic over what a field
//! keeps (its text and selection; the box's pasted-image pills are part of its text). Typing
//! groups into word-sized steps and a run of deletes into one; a paste, a cut or a deleted
//! selection, or a prompt recalled is one step each. A new edit
//! drops what redo held; a send or a commit clears it all.

/// What an edit was, for grouping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKind {
    /// A typed character: letters and digits run on into one step; anything else ends it.
    Typed(char),
    Paste,
    /// A deletion or a cut.
    Delete,
    /// An older prompt recalled with ↑ (or ↓ back).
    Recall,
}

/// The most steps kept.
pub const LIMIT: usize = 200;

#[derive(Clone, Debug)]
pub struct UndoHistory<S> {
    undo: Vec<S>,
    redo: Vec<S>,
    /// The last edit, while typing may still run on into it.
    last: Option<EditKind>,
}

impl<S> Default for UndoHistory<S> {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            last: None,
        }
    }
}

impl<S: Clone + PartialEq> UndoHistory<S> {
    /// An edit of `kind` is about to change the field from `before`.
    pub fn record(&mut self, before: S, kind: EditKind) {
        let word =
            |k: Option<EditKind>| matches!(k, Some(EditKind::Typed(c)) if c.is_alphanumeric());
        // A letter after a letter runs on into the same step, and a delete after a delete.
        let runs_on = (word(Some(kind)) && word(self.last))
            || (kind == EditKind::Delete && self.last == Some(EditKind::Delete));
        self.last = Some(kind);
        self.redo.clear();
        if runs_on || self.undo.last() == Some(&before) {
            return;
        }
        self.undo.push(before);
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
    }

    /// Back one step from `now`: the state to show, if there is one.
    pub fn undo(&mut self, now: S) -> Option<S> {
        let back = self.undo.pop()?;
        self.redo.push(now);
        self.last = None;
        Some(back)
    }

    /// Forward one step from `now`, after an undo.
    pub fn redo(&mut self, now: S) -> Option<S> {
        let forward = self.redo.pop()?;
        self.undo.push(now);
        self.last = None;
        Some(forward)
    }

    /// A caret move or a click: the next typing starts a new step.
    pub fn break_run(&mut self) {
        self.last = None;
    }

    /// Sent or committed: nothing to go back to.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
#[path = "undo_history_tests.rs"]
mod tests;
