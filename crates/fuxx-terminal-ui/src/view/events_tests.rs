use super::integration_after;
use fuxx_term::command_name::CommandMark;

/// Final review #2: a background-service session turns card-capable only on a real mark,
/// or at its snapshot (`Unknown`) when its grid already holds a tag; a bash session never.
#[test]
fn only_a_real_mark_or_a_tag_makes_a_session_card_capable() {
    assert_eq!(
        integration_after(&CommandMark::Unknown, None, || false),
        None
    );
    assert_eq!(
        integration_after(&CommandMark::Unknown, None, || true),
        Some(true)
    );
    assert_eq!(
        integration_after(&CommandMark::Prompt, None, || false),
        Some(true)
    );
    assert_eq!(
        integration_after(&CommandMark::Prompt, Some(false), || true),
        Some(false),
        "a spawned shell's answer stands"
    );
}
