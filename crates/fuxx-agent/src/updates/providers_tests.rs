//! What each provider says about its updates.

use crate::providers::{acp, by_name};

#[test]
fn the_four_agents_fuxx_updates() {
    let rows: Vec<_> = acp::updatable()
        .into_iter()
        .map(|(agent, p)| (agent, p.updates().expect("its updates")))
        .collect();
    let said: Vec<_> = rows
        .iter()
        .map(|(a, u)| (*a, u.label, u.program, u.by_itself))
        .collect();
    assert_eq!(
        said,
        [
            ("claude", "Claude (Native)", "claude-agent-acp", false),
            ("codex", "Codex", "codex", false),
            ("opencode", "OpenCode", "opencode", false),
            ("agy", "agy", "agy", true),
        ]
    );
    // Only agy's newest version isn't known.
    let unknown = rows.iter().filter(|(_, u)| u.package.is_none());
    assert_eq!(unknown.map(|(a, _)| *a).collect::<Vec<_>>(), ["agy"]);
    // What is updated is what the agent's tabs run.
    for (agent, p) in acp::updatable() {
        assert_eq!(p.updates().unwrap().program, p.program(), "{agent}");
    }
}

#[test]
fn an_updated_program_is_asked_its_first_message() {
    for (agent, p) in acp::updatable() {
        let probe = p.hello_probe().expect("its first message");
        assert_eq!(probe.argv[0], p.program(), "{agent}");
        assert_eq!(probe.stdin.len(), 1, "{agent}");
        assert!(probe.stdin[0].contains("\"initialize\""), "{agent}");
        let answered = probe.until.expect("knows its answer");
        assert!(answered(r#"{"jsonrpc":"2.0","id":0,"result":{}}"#));
        assert!(!answered(r#"{"id":0,"error":{"message":"no"}}"#));
        assert!(!answered(r#"{"method":"session/update","params":{}}"#));
        assert!(!answered("starting…"));
    }
}

#[test]
fn an_agent_fuxx_doesnt_update_says_nothing() {
    let gemini = by_name("gemini").expect("gemini");
    assert!(gemini.updates().is_none() && gemini.hello_probe().is_none());
    // Terminal Agentic Claude runs `claude`, which updates itself.
    assert!(by_name("claude").expect("claude").updates().is_none());
}

#[test]
fn only_codex_among_the_native_agents_lists_its_models_without_a_session() {
    let asked: Vec<_> = acp::updatable()
        .into_iter()
        .filter(|(_, p)| !p.catalog_probes().is_empty())
        .collect();
    assert_eq!(asked.iter().map(|(a, _)| *a).collect::<Vec<_>>(), ["codex"]);
    let codex = asked[0].1;
    let probe = &codex.catalog_probes()[0];
    assert!(probe.stdin[2].contains("model/list"));
    assert!(!probe.stdin.concat().contains("thread/"));
    let answer = r#"{"id":2,"result":{"data":[{"id":"gpt-6","displayName":"GPT-6"}]}}"#;
    assert!(probe.until.expect("knows its answer")(answer));
    let list = codex.read_catalog(&[format!("{{\"id\":1,\"result\":{{}}}}\n{answer}")]);
    assert_eq!(list.expect("a list").models[0].label, "GPT-6");
    assert!(codex.read_catalog(&[String::new()]).is_err());
}
