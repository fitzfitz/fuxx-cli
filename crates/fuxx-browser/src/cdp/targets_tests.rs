use serde_json::{Value, json};

use super::*;

fn page(id: &str, opener: Option<&str>) -> Value {
    json!({"targetInfo": {"targetId": id, "type": "page", "url": "about:blank", "openerId": opener}})
}

const CREATED: &str = "Target.targetCreated";
const GONE: &str = "Target.targetDestroyed";

/// Chrome tells of a page before it answers who asked for it.
#[test]
fn a_page_of_fuxx_s_is_known_by_its_answer() {
    let mut targets = Targets::default();
    targets.lets_others_in();
    targets.asks();
    targets.asks();
    assert_eq!(targets.hears(CREATED, &page("A", None)), None);
    assert_eq!(targets.hears(CREATED, &page("X", None)), None);
    assert_eq!(targets.made(Some("A")), vec![]);
    // Only once every page fuxx asked for is known is the other one somebody's.
    assert_eq!(targets.made(Some("B")), vec![Whose::Another("X".into())]);
    assert_eq!(
        targets.hears(CREATED, &page("Y", None)),
        Some(Whose::Another("Y".into()))
    );
}

#[test]
fn one_that_failed_is_waited_for_no_longer() {
    let mut targets = Targets::default();
    targets.lets_others_in();
    targets.asks();
    targets.hears(CREATED, &page("X", None));
    assert_eq!(targets.made(None), vec![Whose::Another("X".into())]);
}

/// The page Chrome starts with is nobody's.
#[test]
fn before_anyone_is_let_in_there_is_nobody_else() {
    let mut targets = Targets::default();
    assert_eq!(targets.hears(CREATED, &page("0", None)), None);
    targets.lets_others_in();
    targets.asks();
    assert_eq!(targets.made(Some("A")), vec![]);
}

#[test]
fn what_a_page_opens_is_its_opener_s() {
    let mut targets = Targets::default();
    targets.asks();
    targets.made(Some("A"));
    // Shown in the page that opened it, so it goes.
    assert_eq!(
        targets.hears(CREATED, &page("P", Some("A"))),
        Some(Whose::Popup("P".into()))
    );
    targets.lets_others_in();
    targets.hears(CREATED, &page("X", None));
    assert_eq!(
        targets.hears(CREATED, &page("Q", Some("X"))),
        Some(Whose::Another("Q".into()))
    );
    assert_eq!(
        targets.hears(CREATED, &page("R", Some("Q"))),
        Some(Whose::Another("R".into()))
    );
}

#[test]
fn a_page_that_goes_is_told_of_once_and_nothing_else_is() {
    let mut targets = Targets::default();
    targets.lets_others_in();
    targets.hears(CREATED, &page("X", None));
    let gone = json!({"targetId": "X"});
    assert_eq!(targets.hears(GONE, &gone), Some(Whose::Gone("X".into())));
    assert_eq!(targets.hears(GONE, &gone), None);
    let worker = json!({"targetInfo": {"targetId": "W", "type": "service_worker"}});
    assert_eq!(targets.hears(CREATED, &worker), None);
    assert_eq!(
        targets.hears("Target.targetInfoChanged", &page("Z", None)),
        None
    );
    // Gone before fuxx's own were all known.
    targets.asks();
    targets.hears(CREATED, &page("V", None));
    targets.hears(GONE, &json!({"targetId": "V"}));
    assert_eq!(targets.made(Some("B")), vec![]);
}

#[test]
fn with_chrome_every_other_page_goes() {
    let mut targets = Targets::default();
    targets.lets_others_in();
    targets.hears(CREATED, &page("X", None));
    assert!(targets.is_another("X") && !targets.is_another("A"));
    assert_eq!(targets.ends(), vec![Whose::Gone("X".into())]);
    assert_eq!(targets.ends(), vec![]);
}
