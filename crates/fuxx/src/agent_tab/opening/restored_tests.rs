use super::*;

fn agent(conversation: Option<&str>, worked: Option<Vec<Vec<std::path::PathBuf>>>) -> AgentData {
    AgentData {
        conversation: conversation.map(Into::into),
        worked,
        ..AgentData::new("claude", "/r/app".into())
    }
}

#[test]
fn a_tab_whose_work_is_known_rests() {
    assert!(rests(&agent(Some("c1"), Some(Vec::new()))));
    assert!(rests(&agent(Some("c1"), Some(vec![vec!["/r/app".into()]]))));
    assert!(rests(&agent(None, None)), "nothing said in it yet");
}

/// Saved by an older fuxx: it starts, once.
#[test]
fn a_tab_whose_work_is_not_known_starts() {
    assert!(!rests(&agent(Some("c1"), None)));
}
