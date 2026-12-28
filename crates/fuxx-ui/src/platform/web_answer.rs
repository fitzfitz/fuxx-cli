//! Waiting for what a web view answers: with a limit, and with the words for each way it can fail. Must not: drive a page.

use std::time::Duration;

use futures::channel::oneshot;
use futures::future::{self, Either};
use gpui::BackgroundExecutor;
use objc2_foundation::{NSError, NSString};

/// What a pending script or screenshot answers when its browser closes first (and what a
/// command answers when its browser is gone before it could finish).
pub const CLOSED: &str = "browser closed";

/// An answer from a page's script or screenshot, or `the page didn't answer in
/// <N> s` once `limit` has passed. WebKit can't take a script back, so a late answer is dropped.
pub async fn within<T>(
    answer: oneshot::Receiver<Result<T, String>>,
    limit: Duration,
    executor: &BackgroundExecutor,
) -> Result<T, String> {
    answer_before(answer, executor.timer(limit), limit).await
}

/// `within`, with the timer that ends the wait passed in (`limit` is what it stands for).
async fn answer_before<T>(
    answer: oneshot::Receiver<Result<T, String>>,
    timer: impl Future<Output = ()> + Unpin,
    limit: Duration,
) -> Result<T, String> {
    match future::select(answer, timer).await {
        Either::Left((Ok(answer), _)) => answer,
        // WebKit dropped the request without answering: its web view is gone.
        Either::Left((Err(_), _)) => Err(CLOSED.to_string()),
        Either::Right(_) => Err(didnt_answer(limit)),
    }
}

/// The error for a page that took longer than `limit`.
pub fn didnt_answer(limit: Duration) -> String {
    format!("the page didn't answer in {} s", limit.as_secs())
}

/// The JavaScript exception an evaluation error carries (`SyntaxError: …`), if it carries one.
pub fn exception_message(error: &NSError) -> Option<String> {
    let key = NSString::from_str("WKJavaScriptExceptionMessage");
    let message = error.userInfo().objectForKey(&key)?;
    message.downcast::<NSString>().ok().map(|m| m.to_string())
}

#[cfg(test)]
#[path = "web_answer_tests.rs"]
mod tests;
