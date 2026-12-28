use super::*;

#[test]
fn the_title_shows_in_a_tooltip_only_when_it_says_more() {
    assert_eq!(
        extra_title("api", Some("me@mac:~/fuxx-cli")),
        Some("me@mac:~/fuxx-cli")
    );
    assert_eq!(extra_title("fuxx-cli", Some("fuxx-cli")), None);
    assert_eq!(extra_title("fuxx-cli", Some("  ")), None);
    assert_eq!(extra_title("fuxx-cli", None), None);
}

#[test]
fn a_new_workspace_is_new_fuxxpace_until_its_terminal_is_named() {
    assert_eq!(workspace_name("╭∩╮"), "New Fuxxpace");
    assert_eq!(workspace_name("claude"), "claude");
    assert_eq!(workspace_name("Chores list"), "Chores list");
}
