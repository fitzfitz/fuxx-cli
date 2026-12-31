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

/// Every method an engine must have; the ones this is about are left as they are.
struct Plain;

impl Engine for Plain {
    fn load(&self, _: &str) {}
    fn show_again(&self, _: &str) {}
    fn back(&self) {}
    fn forward(&self) {}
    fn reload(&self) {}
    fn stop(&self) {}
    fn dialog(&self) -> Option<Dialog> {
        None
    }
    fn reply(&self, _: Reply) {}
    fn state(&self) -> PageState {
        unreachable!("not asked for")
    }
    fn can_go(&self) -> (bool, bool) {
        (false, false)
    }
    fn requested(&self) -> Option<String> {
        None
    }
    fn keeps_data(&self) -> bool {
        false
    }
    fn zoom(&self) -> f64 {
        1.0
    }
    fn set_zoom(&self, _: f64) {}
    fn eval(&self, _: &str) -> Answer<Value> {
        unreachable!("not asked for")
    }
    fn call(&self, _: World, _: &str, _: &Map<String, Value>) -> Answer<Value> {
        unreachable!("not asked for")
    }
    fn screenshot(&self, _: Option<PageRect>) -> Answer<Vec<u8>> {
        unreachable!("not asked for")
    }
}

#[test]
fn what_only_chromium_can_do_says_so_on_webkit() {
    let line = "not on WebKit: choose Chromium in Settings → Browser".to_string();
    for mut answer in [Plain.request(1), Plain.device("phone".parse().ok())] {
        assert_eq!(answer.try_recv(), Ok(Some(Err(line.clone()))));
    }
    assert_eq!(Plain.requests(0), None);
}
