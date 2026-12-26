use super::*;
use crate::model_news::Scope;
use crate::providers::{Catalog, ModelChoice, by_name};

fn state() -> UpdatesState {
    let mut state = UpdatesState {
        last_check: Some(1_800_000_000),
        ..UpdatesState::default()
    };
    state.bad.insert("codex".into(), Version(0, 180, 0));
    let failed = Failed {
        at: 1_800_000_001,
        to: Some(Version(1, 24, 3)),
        why: "no space left".into(),
    };
    state.failed.insert("opencode".into(), failed);
    let begun = Begun {
        from: Some(Version(0, 174, 0)),
        to: Some(Version(0, 181, 0)),
        owner: Owner::Npm {
            prefix: "/h/npm".into(),
        },
    };
    state.begun.insert("codex".into(), begun);
    let scope = Scope {
        agent: "opencode".into(),
        way: "opencode+acp".into(),
        account: "system".into(),
    };
    let opencode = by_name("opencode").expect("opencode");
    for ids in [&["opencode/a"][..], &["opencode/a", "opencode/b"]] {
        let models = ids.iter().map(|id| ModelChoice {
            id: id.to_string(),
            label: id.to_string(),
            resolves_to: None,
            efforts: Vec::new(),
        });
        let list = Catalog {
            models: models.collect(),
            ..Catalog::default()
        };
        state.news.heard(&scope, opencode, &list);
    }
    state.news.clear("opencode", &["opencode/b".into()]);
    state
}

#[test]
fn the_file_reads_back_as_it_was() {
    let json = state().to_json();
    assert_eq!(UpdatesState::from_json(&json), Ok(state()));
    insta::assert_snapshot!(json);
}

#[test]
fn a_file_that_isnt_one_is_bad_and_another_fuxxs_is_told_apart() {
    for junk in ["", "[]", r#"{"version":1}"#] {
        let read = UpdatesState::from_json(junk);
        assert!(matches!(read, Err(StateError::Bad(_))), "{junk}");
    }
    let other = UpdatesState::from_json(r#"{"version":2,"models":"other"}"#);
    assert_eq!(other, Err(StateError::OtherVersion(2)));
}
