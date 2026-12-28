//! When a page failed, and when it has settled.

use super::*;

#[test]
fn a_load_that_never_left_the_blank_page_failed() {
    let url = "http://localhost:3000/";
    let failed = Some(format!("the page failed to load: {url}"));
    assert_eq!(load_error(Some(url), "", false, None), failed);
    assert_eq!(load_error(Some(url), "about:blank", false, None), failed);
    // Still loading, or nothing asked for yet: no verdict.
    assert_eq!(load_error(Some(url), "", true, None), None);
    assert_eq!(load_error(None, "", false, None), None);
    // A page arrived (even after a redirect elsewhere).
    assert_eq!(
        load_error(Some(url), "http://localhost:3000/login", false, None),
        None
    );
}

#[test]
fn a_failed_navigation_gives_its_reason() {
    let url = "http://localhost:3000/";
    let refused = Some("Could not connect to the server.");
    let failed = Some("the page failed to load: Could not connect to the server.".to_string());
    // The old page is still showing: only WebKit's reason tells.
    assert_eq!(
        load_error(Some(url), "https://example.com/", false, refused),
        failed
    );
    assert_eq!(load_error(Some(url), "", false, refused), failed);
    // Not while something is still loading (a redirect or the next try).
    assert_eq!(
        load_error(Some(url), "https://example.com/", true, refused),
        None
    );
}

#[test]
fn a_page_settles_once_it_stops_loading() {
    let state = |loading: bool, error: Option<&str>| PageState {
        url: "http://localhost:3000/".into(),
        title: "App".into(),
        loading,
        error: error.map(str::to_string),
    };
    assert_eq!(settled(&state(true, None)), None);
    assert_eq!(
        settled(&state(false, None)),
        Some(Ok(json!({"url": "http://localhost:3000/", "title": "App"})))
    );
    let failed = "the page failed to load: Could not connect to the server.";
    let e = settled(&state(false, Some(failed))).unwrap().unwrap_err();
    assert_eq!((e.code, e.message.as_str()), ("refused", failed));
}
