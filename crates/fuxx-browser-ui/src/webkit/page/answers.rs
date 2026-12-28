//! What WebKit answers a script with, and who is told: a value, what the script threw, or `browser closed`.
//! Must not: decide what to run.

use std::cell::Cell;
use std::rc::Rc;

use block2::RcBlock;
use futures::channel::oneshot;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::{WKErrorCode, WKWebView};
use serde_json::Value;

use fuxx_ui::platform::web_answer::{CLOSED, exception_message};

/// Added to the error when a page refuses `eval` (statements need it; one expression doesn't).
pub(crate) const EVAL_REFUSED_HINT: &str =
    "this page allows only an expression here: wrap statements in (() => { … })()";

/// Where a script's or screenshot's answer goes: taken by whichever comes first, WebKit's
/// completion block or the browser closing.
pub(crate) type Slot<T> = Rc<Cell<Option<oneshot::Sender<Result<T, String>>>>>;

/// A request still waiting for WebKit, whatever its answer's type.
pub(crate) trait Unanswered {
    /// Answer `browser closed` (unless WebKit answered first).
    fn give_up(&self);
}

impl<T> Unanswered for Cell<Option<oneshot::Sender<Result<T, String>>>> {
    fn give_up(&self) {
        if let Some(tx) = self.take() {
            let _ = tx.send(Err(CLOSED.to_string()));
        }
    }
}

/// Run `script` (an eval script) in `view`; its answer goes to `slot`.
pub(crate) fn evaluate(view: &WKWebView, script: &str, slot: Slot<Value>) {
    let block = answers_to(slot);
    // SAFETY: main thread; WebKit copies the block and calls it once, on the main thread.
    unsafe { view.evaluateJavaScript_completionHandler(&NSString::from_str(script), Some(&block)) };
}

/// The completion block that gives `slot` a script's answer.
pub(crate) fn answers_to(slot: Slot<Value>) -> RcBlock<dyn Fn(*mut AnyObject, *mut NSError)> {
    RcBlock::new(move |result: *mut AnyObject, error: *mut NSError| {
        // SAFETY: WebKit passes a valid object or nil for each.
        let (result, error) = unsafe { (result.as_ref(), error.as_ref()) };
        answer_script(&slot, result, error);
    })
}

/// An answer longer than this is read on a thread of its own: a script's text can be megabytes.
const READ_HERE: usize = 64 * 1024;

/// Give `slot` what WebKit's answer to an eval script means.
pub(crate) fn answer_script(
    slot: &Slot<Value>,
    result: Option<&AnyObject>,
    error: Option<&NSError>,
) {
    let text = answer_text(result, error);
    if text.as_ref().is_ok_and(|text| text.len() > READ_HERE) {
        answer_from(slot, move || read_answer(&text?));
    } else {
        answer(slot, text.and_then(|text| read_answer(&text)));
    }
}

fn answer_text(result: Option<&AnyObject>, error: Option<&NSError>) -> Result<String, String> {
    match (result, error) {
        (_, Some(error)) => Err(format!(
            "the script failed: {}",
            exception_message(error).unwrap_or_else(|| error.localizedDescription().to_string())
        )),
        (Some(text), None) => match text.downcast_ref::<NSString>() {
            Some(text) => Ok(text.to_string()),
            None => Err("the page's answer isn't text".to_string()),
        },
        (None, None) => Err("the page's answer is empty".to_string()),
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

/// Whether WebKit refused a script because it didn't parse (so none of it ran).
pub(crate) fn is_syntax_error(error: &NSError) -> bool {
    did_not_parse(
        &error.domain().to_string(),
        error.code(),
        exception_message(error).as_deref(),
    )
}

/// `is_syntax_error` on the error's parts: a JavaScript exception in WebKit's domain whose
/// message is a `SyntaxError`.
fn did_not_parse(domain: &str, code: isize, message: Option<&str>) -> bool {
    domain == "WKErrorDomain"
        && code == WKErrorCode::JavaScriptExceptionOccurred.0
        && message.is_some_and(|m| m.starts_with("SyntaxError"))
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
