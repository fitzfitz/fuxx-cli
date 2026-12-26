use super::*;
use fuxx_calls::calls::Waiting;

#[test]
fn an_ending_with_nothing_to_read_is_an_error() {
    let ok = |ending: Ending| result_of(&ending, "api").is_ok();
    assert!(ok(Ending::Answer("Done.".into())));
    assert!(ok(Ending::Stopped(Some("Half.".into()))));
    assert!(ok(Ending::StillWorking(Waiting::Running)));
    for bad in [
        Ending::TurnedDown,
        Ending::Closed,
        Ending::InClassic,
        Ending::Failed("no credit".into()),
    ] {
        assert!(!ok(bad.clone()), "{bad:?}");
    }
    let said = result_of(&Ending::Answer("Done.".into()), "api").unwrap();
    assert_eq!(said, json!({ "text": "Done." }));
}

#[test]
fn each_tab_has_a_secret_of_its_own() {
    let mut calls = TabCalls::default();
    let one = calls.new_secret(TabId(1)).expect("random bytes");
    let two = calls.new_secret(TabId(2)).expect("random bytes");
    assert!(one != two && one.len() == 32);
    assert_eq!(calls.secrets.get(&one), Some(&TabId(1)));
}
