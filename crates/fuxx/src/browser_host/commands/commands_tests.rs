use super::*;
use futures::FutureExt;
use gpui::TestAppContext;

/// An agent that may wait `limit` for a tool hears that its step isn't done, before its own client gives up on it.
#[test]
fn a_caller_hears_in_time() {
    let cx = TestAppContext::single();
    let executor = cx.executor();
    let said = |answered: u64, limit: Option<u64>| {
        let timer = executor.clone();
        let answer = executor.spawn(async move {
            timer.timer(Duration::from_secs(answered)).await;
            Ok(json!({}))
        });
        let on = executor.clone();
        let limit = limit.map(Duration::from_secs);
        let waits = executor.spawn(async move { in_time(answer, limit, &on).await });
        executor.advance_clock(Duration::from_secs(300));
        executor.run_until_parked();
        waits.now_or_never().expect("an answer by then")
    };
    assert_eq!(said(200, None), Ok(json!({})));
    assert_eq!(said(40, Some(50)), Ok(json!({})));
    let late = said(200, Some(50)).unwrap_err();
    assert_eq!(late.code, "timeout");
    assert!(
        late.message.starts_with("no answer within 50 s"),
        "{}",
        late.message
    );
}

#[test]
fn an_unknown_comment_is_not_found() {
    let e = no_comment(7);
    assert_eq!(
        (e.code, e.message.as_str()),
        ("not_found", "no comment 7 on this page")
    );
}

#[test]
fn a_tab_that_isn_t_there_is_not_found() {
    let e = no_tab(4);
    assert_eq!(
        (e.code, e.message.as_str()),
        ("not_found", "no browser tab 4 (see tabs)")
    );
}
