use super::*;

#[test]
fn agent_mark_for_known_and_unknown_agents() {
    let claude = agent_mark_for("claude");
    assert_eq!(&*claude.name, "claude");
    assert_eq!(claude.letter, 'C');
    let badge = fuxx_agent::providers::by_name("claude")
        .unwrap()
        .info()
        .badge_rgb;
    assert_eq!(claude.rgb, Some(badge));
    let aider = agent_mark_for("aider");
    assert_eq!(&*aider.name, "aider");
    assert_eq!(aider.letter, 'A');
    assert_eq!(aider.rgb, None);
}
