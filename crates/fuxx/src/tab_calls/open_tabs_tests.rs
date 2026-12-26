use super::*;

fn line(tab: u64, handle: &str, agent: &str, title: Option<&str>, folder: &str) -> TabLine {
    TabLine {
        tab: TabId(tab),
        handle: handle.into(),
        agent: agent.to_string().into(),
        title: title.map(str::to_string),
        folder: folder.into(),
        status: Status::Idle,
    }
}

fn lines() -> Vec<TabLine> {
    vec![
        line(
            1,
            "review-pr",
            "Claude",
            Some("review this PR"),
            "~/proj/api",
        ),
        line(
            2,
            "fix-retry-logic",
            "Codex",
            Some("can you fix the retry logic"),
            "~/proj/api",
        ),
        line(3, "gemini-1", "Gemini", None, "~/proj/cli"),
        line(
            4,
            "write-docs-export",
            "Codex",
            Some("write docs for the Exporter"),
            "~/proj/cli",
        ),
    ]
}

fn found(own: u64, query: &str) -> Vec<usize> {
    let found = matching(&lines(), TabId(own), query);
    found.into_iter().map(|(ix, _)| ix).collect()
}

#[test]
fn every_other_tab_is_listed_as_it_stands() {
    assert_eq!(found(2, ""), [0, 2, 3], "never your own");
    assert_eq!(found(9, ""), [0, 1, 2, 3]);
    assert!(matching(&[], TabId(1), "").is_empty());
}

#[test]
fn a_query_finds_by_handle_agent_title_and_folder() {
    assert_eq!(found(1, "retry"), [1]);
    assert_eq!(found(1, "GEMINI"), [2]);
    assert_eq!(found(1, "codex"), [1, 3], "by agent, in order");
    assert_eq!(found(1, "exporter"), [3], "by title");
    assert_eq!(found(1, "proj/cli"), [2, 3], "by folder");
    assert_eq!(found(2, "retry"), [0usize; 0], "still not your own");
    assert_eq!(found(1, "nothing"), [0usize; 0]);
}

/// A handle that matches comes before a tab found another way, and says which letters did.
#[test]
fn a_handle_found_comes_first() {
    let mut lines = lines();
    lines[0].title = Some("write docs too".into());
    let found = matching(&lines, TabId(9), "docs");
    assert_eq!(found, [(3, vec![6, 7, 8, 9]), (0, vec![])]);
}
