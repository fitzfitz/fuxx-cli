use super::*;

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
