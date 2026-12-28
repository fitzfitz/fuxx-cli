use super::*;

#[test]
fn a_command_without_a_browser_tab_errors_as_before() {
    let e = no_browser(3);
    assert_eq!(
        (e.code, e.message.as_str()),
        (
            "not_found",
            "no browser for s3 (fuxx browser open URL first)"
        )
    );
}

#[test]
fn a_page_s_time_limit_is_a_timeout_and_the_rest_refusals() {
    // Timeouts are `timeout` (exit 124); other page errors are refusals.
    assert_eq!(page_error(didnt_answer(SCRIPT_LIMIT)).code, "timeout");
    assert_eq!(page_error("the script failed: x".into()).code, "refused");
}

#[test]
fn an_unknown_comment_is_not_found() {
    let e = no_comment(7);
    assert_eq!(
        (e.code, e.message.as_str()),
        ("not_found", "no comment 7 on this page")
    );
}
