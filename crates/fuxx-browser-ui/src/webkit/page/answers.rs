//! What WebKit answers a script with, as the text `crate::answers` reads.
//! Must not: decide what to run.

use block2::RcBlock;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSError, NSString};
use objc2_web_kit::{WKErrorCode, WKWebView};
use serde_json::Value;

use fuxx_ui::platform::web_answer::exception_message;

use crate::answers::{Slot, answer_text};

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

/// Give `slot` what WebKit's answer to an eval script means.
pub(crate) fn answer_script(
    slot: &Slot<Value>,
    result: Option<&AnyObject>,
    error: Option<&NSError>,
) {
    answer_text(slot, text_of(result, error));
}

fn text_of(result: Option<&AnyObject>, error: Option<&NSError>) -> Result<String, String> {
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

#[cfg(test)]
#[path = "answers_tests.rs"]
mod tests;
