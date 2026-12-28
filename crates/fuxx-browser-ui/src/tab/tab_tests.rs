//! A browser tab's title.

use super::*;

#[test]
fn a_browser_tab_is_titled_by_its_page_then_its_host() {
    assert_eq!(
        browser_tab_title("https://docs.rs/gpui", "gpui - Rust"),
        "gpui - Rust"
    );
    assert_eq!(
        browser_tab_title("http://localhost:3000/a?b", " "),
        "localhost:3000"
    );
    assert_eq!(browser_tab_title("", ""), BROWSER_TITLE);
    assert_eq!(browser_tab_title("about:blank", ""), BROWSER_TITLE);
}
