//! What a page answers a script or a screenshot with, and who is told, whatever engine it is on: a value, what the script
//! threw, or `browser closed`. Must not: decide what to run, or name an engine.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use futures::channel::oneshot;
use serde_json::Value;

use fuxx_ui::platform::web_answer::CLOSED;

use crate::engine::Answer;

/// Added to the error when a page refuses `eval` (statements need it; one expression doesn't).
pub(crate) const EVAL_REFUSED_HINT: &str =
    "this page allows only an expression here: wrap statements in (() => { … })()";

/// Where a script's or screenshot's answer goes: taken by whichever comes first, the
/// engine's answer or the browser closing.
pub(crate) type Slot<T> = Rc<Cell<Option<oneshot::Sender<Result<T, String>>>>>;

/// A request still waiting for the engine, whatever its answer's type.
trait Unanswered {
    /// Answer `browser closed` (unless the engine answered first).
    fn give_up(&self);
}

impl<T> Unanswered for Cell<Option<oneshot::Sender<Result<T, String>>>> {
    fn give_up(&self) {
        if let Some(tx) = self.take() {
            let _ = tx.send(Err(CLOSED.to_string()));
        }
    }
}

/// The scripts and screenshots of one page its engine hasn't answered yet. Dropped, each answers `browser closed`.
#[derive(Default)]
pub(crate) struct Pending(RefCell<Vec<Weak<dyn Unanswered>>>);

impl Pending {
    /// An answer to wait for, and where both the engine and the page's end can give it, first come first served.
    pub(crate) fn pend<T: 'static>(&self) -> (Slot<T>, Answer<T>) {
        let (tx, rx) = oneshot::channel();
        let slot: Slot<T> = Rc::new(Cell::new(Some(tx)));
        let mut pending = self.0.borrow_mut();
        // Answered requests are gone (the engine let go of them): forget them.
        pending.retain(|request| request.strong_count() > 0);
        let request: Weak<dyn Unanswered> = Rc::downgrade(&slot) as Weak<_>;
        pending.push(request);
        (slot, rx)
    }

    /// Nothing waits any longer.
    pub(crate) fn give_up(&self) {
        for request in self.0.take() {
            if let Some(request) = request.upgrade() {
                request.give_up();
            }
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.give_up();
    }
}

/// An answer longer than this is read on a thread of its own: a script's text can be megabytes.
const READ_HERE: usize = 64 * 1024;

/// Give `slot` what an eval script's answer, as text, means.
pub(crate) fn answer_text(slot: &Slot<Value>, text: Result<String, String>) {
    if text.as_ref().is_ok_and(|text| text.len() > READ_HERE) {
        answer_from(slot, move || read_answer(&text?));
    } else {
        answer(slot, text.and_then(|text| read_answer(&text)));
    }
}

fn read_answer(text: &str) -> Result<Value, String> {
    parse_answer(text).map_err(|e| {
        if e.starts_with("the script failed: EvalError") {
            format!("{} ({EVAL_REFUSED_HINT})", e.trim_end())
        } else {
            e
        }
    })
}

/// Whether whoever asked still waits.
pub(crate) fn is_wanted<T>(slot: &Slot<T>) -> bool {
    let tx = slot.take();
    let wanted = tx.as_ref().is_some_and(|tx| !tx.is_canceled());
    slot.set(tx);
    wanted
}

/// Give `slot` its answer, unless it has had one (or the browser closed first).
pub(crate) fn answer<T>(slot: &Slot<T>, answer: Result<T, String>) {
    if let Some(tx) = slot.take() {
        let _ = tx.send(answer);
    }
}

/// The same with what `work` gives, done on a thread of its own.
pub(crate) fn answer_from<T: Send + 'static>(
    slot: &Slot<T>,
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) {
    if let Some(tx) = slot.take() {
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
    }
}

/// An eval script's answer as a value: `{"ok": value}` (a missing `ok` is `null`) or
/// `{"error": text}`, which becomes `the script failed: <text>`.
fn parse_answer(text: &str) -> Result<Value, String> {
    let answer: serde_json::Map<String, Value> = serde_json::from_str(text)
        .map_err(|e| format!("the page's answer isn't a JSON object ({e})"))?;
    match answer.get("error") {
        Some(error) => Err(format!(
            "the script failed: {}",
            error
                .as_str()
                .map_or_else(|| error.to_string(), str::to_string)
        )),
        None => Ok(answer.get("ok").cloned().unwrap_or(Value::Null)),
    }
}

#[cfg(test)]
#[path = "answers_tests.rs"]
mod tests;
