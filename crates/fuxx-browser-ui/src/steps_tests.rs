use fuxx_ui::platform::web_answer::didnt_answer;

use super::*;

#[test]
fn a_page_s_time_limit_is_a_timeout_and_the_rest_refusals() {
    // Timeouts are `timeout` (exit 124); other page errors are refusals.
    assert_eq!(page_error(didnt_answer(SCRIPT_LIMIT)).code, "timeout");
    assert_eq!(page_error("the script failed: x".into()).code, "refused");
}
