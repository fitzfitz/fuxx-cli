//! The `/` words a phone may type, and the ones it may not.

use super::*;

#[test]
fn the_phone_commands_parse() {
    assert_eq!(parse("/status"), Some(Phone::Status));
    assert_eq!(parse("/tasks"), Some(Phone::Tasks));
    assert_eq!(parse("/subagents"), Some(Phone::Subagents));
    assert_eq!(parse("/land"), Some(Phone::Land));
    assert_eq!(parse("/list"), Some(Phone::List));
    assert_eq!(parse("/model"), Some(Phone::Model(None)));
    assert_eq!(
        parse("/model  opus "),
        Some(Phone::Model(Some("opus".into())))
    );
    assert_eq!(parse("/mode plan"), Some(Phone::Mode(Some("plan".into()))));
}

#[test]
fn bot_suffix_is_ignored() {
    assert_eq!(parse("/status@my_bot"), Some(Phone::Status));
    assert_eq!(
        parse("/model@my_bot sonnet"),
        Some(Phone::Model(Some("sonnet".into())))
    );
}

#[test]
fn other_slash_words_are_refused() {
    for word in [
        "/new",
        "/effort",
        "/usage",
        "/plan",
        "/frobnicate",
        "/",
        "/STATUS2",
    ] {
        assert_eq!(parse(word), Some(Phone::Refused), "{word}");
    }
}

#[test]
fn plain_text_and_paths_are_not_commands() {
    assert_eq!(parse("fix the tests"), None);
    assert_eq!(parse("/Users/me/fuxx-cli/src is broken"), None);
    assert_eq!(parse(" /status"), Some(Phone::Status));
}

#[test]
fn namespaced_agent_commands_are_refused() {
    for word in ["/superpowers:brainstorming", "/foo.bar", "/review@my_bot x"] {
        assert_eq!(parse(word), Some(Phone::Refused), "{word}");
    }
    assert_eq!(parse("/Users/me/fuxx-cli is broken"), None);
}

#[test]
fn menu_lists_exactly_the_phone_commands() {
    assert_eq!(MENU.len(), 9);
    for (word, _) in MENU {
        let parsed = parse(&format!("/{word}"));
        assert!(
            parsed.is_some_and(|p| p != Phone::Refused),
            "/{word} is in the menu but refused"
        );
    }
    for word in [
        "status",
        "tasks",
        "subagents",
        "land",
        "list",
        "model",
        "mode",
        "clear",
        "compact",
    ] {
        assert!(
            MENU.iter().any(|(w, _)| *w == word),
            "/{word} works but isn't in the menu"
        );
    }
}

#[test]
fn menu_follows_telegrams_rules() {
    for (word, about) in MENU {
        assert!((1..=32).contains(&word.len()), "{word}");
        assert!(
            word.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "{word}"
        );
        assert!((1..=256).contains(&about.chars().count()), "{about}");
    }
}

#[test]
fn clear_and_compact_parse() {
    assert_eq!(parse("/clear"), Some(Phone::Clear));
    assert_eq!(parse("/compact"), Some(Phone::Compact));
    assert_eq!(parse("/clear@my_fuxx_bot"), Some(Phone::Clear));
}
