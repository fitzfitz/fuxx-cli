use super::*;
use crate::providers::by_name;

fn model(id: &str, label: &str) -> ModelChoice {
    ModelChoice {
        id: id.into(),
        label: label.into(),
        resolves_to: None,
        efforts: Vec::new(),
    }
}

fn list(ids: &[&str]) -> Catalog {
    Catalog {
        models: ids.iter().map(|id| model(id, id)).collect(),
        ..Catalog::default()
    }
}

fn named(models: &[(&str, &str)]) -> Catalog {
    Catalog {
        models: models.iter().map(|(id, label)| model(id, label)).collect(),
        ..Catalog::default()
    }
}

fn agent(name: &str) -> &'static dyn Provider {
    by_name(name).expect(name)
}

fn scope(agent: &str, account: &str) -> Scope {
    Scope {
        agent: agent.into(),
        way: format!("{agent}+acp"),
        account: account.into(),
    }
}

fn fresh(news: &ModelNews, name: &str, list: &Catalog) -> Vec<String> {
    let models = news.fresh(name, agent(name), list).into_iter();
    models.map(|m| m.label.clone()).collect()
}

#[test]
fn the_first_list_is_quiet_and_a_model_added_later_is_news() {
    let (mut news, codex, mine) = (
        ModelNews::default(),
        agent("codex"),
        scope("codex", "system"),
    );
    let (old, new) = (list(&["gpt-6"]), list(&["gpt-6", "gpt-6-codex"]));
    assert!(news.heard(&mine, codex, &old));
    assert!(fresh(&news, "codex", &old).is_empty());
    assert!(!news.heard(&mine, codex, &old), "nothing changed");
    assert!(news.heard(&mine, codex, &new));
    assert_eq!(fresh(&news, "codex", &new), ["gpt-6-codex"]);
    // A tab whose own list hasn't it shows nothing.
    assert!(fresh(&news, "codex", &old).is_empty());
}

#[test]
fn claudes_alias_with_a_new_name_is_news_and_its_default_never() {
    let (mut news, claude) = (ModelNews::default(), agent("claude+acp"));
    let mine = scope("claude", "system");
    let old = named(&[("default", "Default (recommended)"), ("opus", "Opus 5")]);
    news.heard(&mine, claude, &old);
    let new = named(&[("default", "Default (new words)"), ("opus", "Opus 5.5")]);
    news.heard(&mine, claude, &new);
    let got = news.fresh("claude", claude, &new);
    assert_eq!(
        got.iter().map(|m| &*m.label).collect::<Vec<_>>(),
        ["Opus 5.5"]
    );
}

#[test]
fn a_service_not_seen_before_is_quiet() {
    let (mut news, opencode) = (ModelNews::default(), agent("opencode"));
    let mine = scope("opencode", "system");
    news.heard(&mine, opencode, &list(&["opencode/a"]));
    let login = list(&["opencode/a", "anthropic/x", "anthropic/y"]);
    assert!(news.heard(&mine, opencode, &login));
    assert!(fresh(&news, "opencode", &login).is_empty());
    let later = list(&["opencode/a", "anthropic/x", "anthropic/y", "anthropic/z"]);
    news.heard(&mine, opencode, &later);
    assert_eq!(fresh(&news, "opencode", &later), ["anthropic/z"]);
}

#[test]
fn another_account_starts_quiet() {
    let (mut news, codex) = (ModelNews::default(), agent("codex"));
    news.heard(&scope("codex", "system"), codex, &list(&["a"]));
    let work = list(&["a", "b", "c"]);
    news.heard(&scope("codex", "work"), codex, &work);
    assert!(fresh(&news, "codex", &work).is_empty());
}

#[test]
fn a_stand_in_or_empty_list_says_nothing() {
    let (mut news, codex, mine) = (
        ModelNews::default(),
        agent("codex"),
        scope("codex", "system"),
    );
    let stand_in = Catalog {
        fallback_models: true,
        ..list(&["a"])
    };
    assert!(!news.heard(&mine, codex, &stand_in));
    assert!(!news.heard(&mine, codex, &Catalog::default()));
    // Neither counted as the first list.
    news.heard(&mine, codex, &list(&["a", "b"]));
    assert!(fresh(&news, "codex", &list(&["a", "b"])).is_empty());
}

#[test]
fn a_model_gone_and_back_is_not_news() {
    let (mut news, codex, mine) = (
        ModelNews::default(),
        agent("codex"),
        scope("codex", "system"),
    );
    for ids in [&["a", "b"][..], &["a"], &["a", "b"]] {
        news.heard(&mine, codex, &list(ids));
    }
    assert!(fresh(&news, "codex", &list(&["a", "b"])).is_empty());
}

#[test]
fn clearing_one_leaves_the_others_and_holds_everywhere() {
    let (mut news, codex) = (ModelNews::default(), agent("codex"));
    let (mine, work) = (scope("codex", "system"), scope("codex", "work"));
    let all = list(&["a", "b", "c", "d"]);
    for s in [&mine, &work] {
        news.heard(s, codex, &list(&["a"]));
        news.heard(s, codex, &all);
    }
    assert_eq!(fresh(&news, "codex", &all), ["b", "c", "d"]);
    assert!(news.clear("codex", &["b".into()]));
    assert_eq!(fresh(&news, "codex", &all), ["c", "d"]);
    assert!(!news.clear("codex", &["b".into()]), "already clear");
    news.clear("codex", &["c".into(), "d".into()]);
    news.heard(&work, codex, &all);
    assert!(fresh(&news, "codex", &all).is_empty());
}

#[test]
fn a_model_you_cleared_stays_cleared_where_it_comes_later() {
    let (mut news, codex) = (ModelNews::default(), agent("codex"));
    let (mine, work) = (scope("codex", "system"), scope("codex", "work"));
    let all = list(&["a", "b"]);
    for s in [&mine, &work] {
        news.heard(s, codex, &list(&["a"]));
    }
    news.heard(&mine, codex, &all);
    news.clear("codex", &["b".into()]);
    news.heard(&work, codex, &all);
    assert!(fresh(&news, "codex", &all).is_empty());
}
