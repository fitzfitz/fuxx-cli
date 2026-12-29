use super::*;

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
