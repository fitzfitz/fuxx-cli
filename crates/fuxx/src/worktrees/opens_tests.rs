use super::*;
use crate::agent_detect::Found;

fn agent(preset: usize, name: &str, provider: Option<&'static str>, found: Found) -> AgentRow {
    AgentRow {
        preset,
        name: name.into(),
        provider,
        found,
    }
}

/// Claude is there, Codex isn't, Gemini is being looked for, and Mine has no tabs of its own.
pub(crate) fn agents() -> [AgentRow; 4] {
    [
        agent(0, "Claude", Some("claude"), Found::Yes),
        agent(1, "Codex", Some("codex"), Found::No),
        agent(2, "Gemini", Some("gemini"), Found::Checking),
        agent(3, "Mine", None, Found::Unknown),
    ]
}

#[test]
fn choices_leave_out_what_isnt_installed() {
    let names = [
        (Opens::Agent(0), "Claude"),
        (Opens::Agent(2), "Gemini"),
        (Opens::Agent(3), "Mine"),
        (Opens::Terminal, "Terminal"),
        (Opens::Nothing, "Nothing"),
    ];
    let want: Vec<_> = names.map(|(o, name)| (o, name.to_string())).into();
    assert_eq!(choices(&agents()), want);
}

#[test]
fn the_agent_used_last_is_chosen() {
    let agents = agents();
    assert_eq!(first_choice(&agents, "gemini"), Opens::Agent(2));
    assert_eq!(first_choice(&agents, "codex"), Opens::Agent(0), "not here");
    assert_eq!(first_choice(&agents[1..2], "codex"), Opens::Terminal);
}
