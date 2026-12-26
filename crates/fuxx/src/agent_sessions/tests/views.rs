//! Settings → Agents' "Sessions fuxx started": its place, its words, and what Clean and the timer take.

use std::collections::HashSet;
use std::path::PathBuf;

use crate::agent_sessions::model::{Entry, Facts, Keep, Why};
use crate::agent_sessions::session_of;
use crate::agent_sessions::tidy::{ask_text, chosen, row_line, summaries};
use crate::preferences::{Control, Section, palette_settings};

fn entry(agent: &str, id: &str, from_setup: bool) -> Entry {
    Entry {
        agent: agent.into(),
        home: PathBuf::from("/h"),
        env: Vec::new(),
        id: id.into(),
        project: PathBuf::from("/w/my-app"),
        title: None,
        started: 0,
        seen: 0,
        from_setup,
    }
}

#[test]
fn the_agents_page_has_the_sessions_group() {
    let groups = Section::Agents.groups();
    let titles: Vec<&str> = groups.iter().map(|g| g.title).collect();
    assert_eq!(
        titles,
        ["Agent tabs", "Updates", "Accounts", "Sessions fuxx started"]
    );
    assert_eq!(
        groups[3].rows,
        [Control::AgentSessions, Control::AgentSessionsKeep]
    );
    assert_eq!(
        Control::AgentSessionsKeep.label(),
        "Delete fuxx's sessions after"
    );
    assert_eq!(
        Control::AgentSessionsKeep.explanation(),
        "Off keeps them until you press Clean. A deleted session can't be resumed."
    );
    let labels: Vec<&str> = Keep::ALL.iter().map(|k| k.label()).collect();
    assert_eq!(labels, ["Off", "30 days", "90 days"]);
    // Rows: Claude, Codex, Gemini, opencode, only those with sessions.
    let entries = [
        entry("opencode", "o", false),
        entry("claude", "c1", false),
        entry("gemini", "g", false),
        entry("claude", "c2", true),
    ];
    let rows: Vec<(String, usize)> = summaries(&entries, &HashSet::new())
        .into_iter()
        .map(|s| (s.agent, s.count))
        .collect();
    assert_eq!(
        rows,
        [
            ("claude".into(), 2),
            ("gemini".into(), 1),
            ("opencode".into(), 1)
        ]
    );
}

#[test]
fn a_rows_line_reads_well() {
    assert_eq!(row_line(42, 3), "42 sessions · 3 open");
    assert_eq!(row_line(1, 0), "1 session");
    assert_eq!(row_line(5, 0), "5 sessions");
    let open: HashSet<String> = ["c1".to_string()].into();
    let entries = [entry("claude", "c1", false), entry("claude", "c2", false)];
    let s = &summaries(&entries, &open)[0];
    assert_eq!((s.count, s.open), (2, 1));
}

#[test]
fn clean_asks_with_what_it_takes() {
    assert_eq!(
        ask_text(39, Some(371_000_000)),
        "Delete 39 sessions (371.0 MB)? They can't be resumed."
    );
    assert_eq!(
        ask_text(1, Some(12_000_000)),
        "Delete 1 session (12.0 MB)? It can't be resumed."
    );
    assert_eq!(
        ask_text(2, None),
        "Delete 2 sessions? They can't be resumed."
    );
}

#[test]
fn clean_takes_only_its_agent_and_the_ticked() {
    let now = 2_000_000_000;
    let entries = [
        entry("claude", "a", false),
        entry("claude", "b", true),
        entry("codex", "c", false),
        entry("claude", "d", false),
    ];
    let old = |e: &Entry| {
        Some(Facts {
            open: e.id == "d",
            held: false,
            used: 0,
        })
    };
    let ids = |v: Vec<&Entry>| v.into_iter().map(|e| e.id.clone()).collect::<Vec<_>>();
    assert_eq!(
        ids(chosen(&entries, Why::Clean, Some("claude"), None, old, now)),
        ["a"]
    );
    let ticked = ["b".to_string(), "d".to_string()];
    assert_eq!(
        ids(chosen(&entries, Why::Ticked, None, Some(&ticked), old, now)),
        ["b"]
    );
    assert_eq!(
        ids(chosen(
            &entries,
            Why::Sweep(Keep::Day30),
            None,
            None,
            old,
            now
        )),
        ["a", "c"]
    );
    assert!(chosen(&entries, Why::Clean, None, None, |_| None, now).is_empty());
}

#[test]
fn the_palette_finds_sessions_on_agents() {
    let all = palette_settings();
    let sessions = all
        .iter()
        .find(|s| s.name == "Sessions fuxx started")
        .expect("listed");
    assert_eq!(sessions.section, Section::Agents);
    assert!(sessions.keywords.contains(&"sessions"));
    let keep = all
        .iter()
        .find(|s| s.name == "Delete fuxx's sessions after")
        .expect("listed");
    assert!(keep.keywords.contains(&"agent-sessions-keep"));
}

#[test]
fn open_ids_cover_saved_and_live_ids() {
    let saved = "s".to_string();
    assert_eq!(session_of(Some("l".into()), Some(&saved)), Some("l".into()));
    assert_eq!(session_of(None, Some(&saved)), Some("s".into()));
    assert_eq!(session_of(None, None), None);
}
