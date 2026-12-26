use super::*;
use proptest::prelude::*;

#[test]
fn the_first_three_meaningful_words() {
    let name = |s: &str| from_message(s);
    assert_eq!(
        name("can you fix the retry logic in the api client").as_deref(),
        Some("fix-retry-logic")
    );
    assert_eq!(
        name("tolong benerin bug login di halaman ini dong").as_deref(),
        Some("benerin-bug-login")
    );
    assert_eq!(
        name("Don't touch main!").as_deref(),
        Some("dont-touch-main")
    );
    assert_eq!(name("review PR 42").as_deref(), Some("review-pr-42"));
}

#[test]
fn paths_links_and_images_are_not_words() {
    assert_eq!(
        from_message("[Image #1] fix @src/api/client.rs see https://example.com/x spacing")
            .as_deref(),
        Some("fix-see-spacing")
    );
}

#[test]
fn nothing_usable_gives_none() {
    for said in [
        "",
        "  ",
        "/compact",
        "/review the api",
        "\u{1f389}\u{1f389}",
        "[Image #1]",
        "can you please",
        "日本語",
    ] {
        assert_eq!(from_message(said), None, "{said:?}");
    }
}

#[test]
fn whole_words_within_24_characters() {
    assert_eq!(
        from_message("internationalization documentation review").as_deref(),
        Some("internationalization")
    );
    let long = from_message(&"x".repeat(40)).unwrap();
    assert_eq!(long.len(), MAX);
}

#[test]
fn a_typed_name_is_put_right() {
    assert_eq!(clean("My  Codex_API!").as_deref(), Some("my-codex-api"));
    assert_eq!(clean(" --- "), None);
    assert_eq!(clean(""), None);
    // While typing, the dash just typed stays.
    assert_eq!(typed("My "), "my-");
    assert_eq!(typed(" a"), "a");
    assert_eq!(typed(&"ab".repeat(20)).len(), MAX);
}

fn valid(name: &str) -> bool {
    (1..=MAX).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
        && !name.contains("--")
}

proptest! {
    #[test]
    fn any_message_gives_a_valid_handle(said in "\\PC{0,80}") {
        if let Some(name) = from_message(&said) {
            prop_assert!(valid(&name), "{name:?}");
            prop_assert_eq!(from_message(&said), Some(name));
        }
    }

    #[test]
    fn any_typed_name_is_valid(said in "\\PC{0,60}") {
        if let Some(name) = clean(&said) {
            prop_assert!(valid(&name), "{name:?}");
            prop_assert_eq!(clean(&name), Some(name));
        }
    }
}
