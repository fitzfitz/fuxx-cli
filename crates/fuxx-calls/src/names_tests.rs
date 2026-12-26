use super::*;

fn names() -> Names<u32> {
    Names::default()
}

#[test]
fn numbers_count_up_and_are_never_reused() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.add(2, "codex", Saved::default());
    n.add(3, "claude", Saved::default());
    assert_eq!(
        (n.of(1), n.of(2), n.of(3)),
        (Some("codex-1"), Some("codex-2"), Some("claude-1"))
    );
    n.close(2);
    n.add(4, "codex", Saved::default());
    assert_eq!(n.of(4), Some("codex-3"));
    assert_eq!(n.of(1), Some("codex-1"));
}

#[test]
fn the_first_message_names_it_and_a_clash_gets_a_number() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.add(2, "claude", Saved::default());
    assert!(n.first_message(1, "fix the retry logic"));
    assert!(n.first_message(2, "fix the retry logic"));
    assert_eq!(
        (n.of(1), n.of(2)),
        (Some("fix-retry-logic"), Some("fix-retry-logic-2"))
    );
    // Set once.
    assert!(!n.first_message(1, "write the docs"));
    assert_eq!(n.of(1), Some("fix-retry-logic"));
    // Nothing usable: it keeps its number.
    n.add(3, "codex", Saved::default());
    assert!(!n.first_message(3, "/compact"));
    assert_eq!(n.of(3), Some("codex-2"));
    // A closed tab's name is free again.
    n.close(1);
    n.add(4, "codex", Saved::default());
    n.first_message(4, "fix the retry logic");
    assert_eq!(n.of(4), Some("fix-retry-logic"));
}

#[test]
fn a_clash_number_fits_the_length() {
    let mut n = names();
    let said = "x".repeat(40);
    for tab in 1..=2 {
        n.add(tab, "codex", Saved::default());
        n.first_message(tab, &said);
    }
    assert_eq!(n.of(2).unwrap().len(), crate::handle::MAX);
    assert!(n.of(2).unwrap().ends_with("x-2"));
}

#[test]
fn your_rename_always_wins() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.rename(1, "Codex API").unwrap();
    n.first_message(1, "fix the retry logic");
    assert_eq!(n.of(1), Some("codex-api"));
    // An empty name gives the automatic one back: by now the first message's.
    n.rename(1, "  ").unwrap();
    assert_eq!(n.of(1), Some("fix-retry-logic"));
}

#[test]
fn a_taken_name_is_refused() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.add(2, "codex", Saved::default());
    n.rename(1, "api").unwrap();
    let taken = n.rename(2, "API").unwrap_err();
    assert_eq!(taken.to_string(), "`api` is taken by another tab");
    assert_eq!(n.of(2), Some("codex-2"));
    // Its own name again is no clash.
    n.rename(1, "api").unwrap();
}

#[test]
fn an_old_name_is_only_a_hint() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.rename(1, "codex-api").unwrap();
    assert_eq!(n.find("codex-api"), Ok(1));
    assert_eq!(n.find("@tab:Codex-API"), Ok(1));
    let hint = n.find("codex-1").unwrap_err();
    assert_eq!(
        hint.to_string(),
        "no tab `codex-1`; it was renamed to `codex-api`"
    );
    assert_eq!(
        n.find("nope").unwrap_err().to_string(),
        "no open tab `nope`"
    );
    // Another tab takes the old name: the name is that tab's.
    n.add(2, "codex", Saved::default());
    n.rename(2, "codex-1").unwrap();
    assert_eq!(n.find("codex-1"), Ok(2));
    // The hint goes with its tab.
    n.close(2);
    n.close(1);
    assert_eq!(
        n.find("codex-1").unwrap_err().to_string(),
        "no open tab `codex-1`"
    );
}

#[test]
fn saved_names_come_back() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.add(2, "codex", Saved::default());
    n.first_message(1, "fix the retry logic");
    n.rename(1, "api").unwrap();
    let (one, two) = (n.saved(1), n.saved(2));
    // A number is this run's own: nothing to save.
    assert_eq!(two, Saved::default());
    let mut later = names();
    later.add(7, "codex", one);
    later.add(8, "codex", two);
    assert_eq!((later.of(7), later.of(8)), (Some("api"), Some("codex-1")));
    assert!(later.unnamed(8) && !later.unnamed(7));
    later.first_message(8, "write the docs");
    assert_eq!(later.of(8), Some("write-docs"));
    later.rename(7, "").unwrap();
    assert_eq!(later.of(7), Some("fix-retry-logic"));
}

/// Two tabs that began alike keep their own names when they come back, whichever is first.
#[test]
fn a_clash_number_is_saved_with_the_name() {
    let mut n = names();
    for tab in 1..=2 {
        n.add(tab, "codex", Saved::default());
        n.first_message(tab, "fix the retry logic");
    }
    let mut later = names();
    later.add(8, "codex", n.saved(2));
    later.add(7, "codex", n.saved(1));
    assert_eq!(
        (later.of(7), later.of(8)),
        (Some("fix-retry-logic"), Some("fix-retry-logic-2"))
    );
}

/// An agent that knew a tab by its old name must hear that it was renamed, never reach a newcomer.
#[test]
fn an_automatic_name_skips_an_open_tab_s_old_one() {
    let mut n = names();
    n.add(1, "codex", Saved::default());
    n.first_message(1, "fix the retry logic");
    n.rename(1, "codex-api").unwrap();
    n.add(2, "claude", Saved::default());
    n.first_message(2, "fix the retry logic");
    assert_eq!(n.of(2), Some("fix-retry-logic-2"));
    let old = n.find("fix-retry-logic").unwrap_err();
    assert_eq!(
        old.to_string(),
        "no tab `fix-retry-logic`; it was renamed to `codex-api`"
    );
    // You may give the old name to another tab yourself, and a tab may take its own back.
    n.rename(2, "fix-retry-logic").unwrap();
    assert_eq!(n.find("fix-retry-logic"), Ok(2));
    n.rename(2, "").unwrap();
    n.rename(1, "").unwrap();
    assert_eq!(n.of(1), Some("fix-retry-logic"));
}
