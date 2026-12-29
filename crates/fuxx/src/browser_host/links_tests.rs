use super::*;
use fuxx_terminal_ui::layout::{TerminalData, TerminalLayout};
use fuxx_workspace::model::WorkspaceId;

/// A workspace of one terminal pane.
fn one() -> (Model, WorkspaceId, PaneId) {
    let mut m = Model::new();
    let o = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    (m, o.workspace, o.pane)
}

#[test]
fn an_auto_open_names_its_terminal_or_agent_tab() {
    let (mut m, ws, p) = one();
    let agent = m
        .add_tab(
            p,
            crate::agent_tab::tab_item::AgentData {
                provider: "claude".into(),
                cwd: "code/my-app".into(),
                conversation: None,
                mode: None,
                title: None,
                model: None,
                effort: None,
                classic: None,
                account: None,
                handle: None,
                renamed: None,
                worked: None,
            }
            .boxed(),
        )
        .map(|o| o.tab);
    let _ = ws;
    let terminal = m.terminal_tab(1).unwrap();
    let agents = |n: u64| (n == 2).then_some(agent).flatten();
    let tab = |p: serde_json::Value| caller_tab(&m, agents, &p).map_err(|e| e.code);
    assert_eq!(tab(serde_json::json!({"caller": 1})), Ok(terminal));
    assert_eq!(tab(serde_json::json!({"agent": "a2"})), Ok(agent.unwrap()));
    assert_eq!(tab(serde_json::json!({"caller": 9})), Err("not_found"));
    assert_eq!(tab(serde_json::json!({"agent": "a7"})), Err("not_found"));
    assert_eq!(tab(serde_json::json!({"agent": "s1"})), Err("bad_request"));
    assert_eq!(tab(serde_json::json!({})), Err("bad_request"));
}
