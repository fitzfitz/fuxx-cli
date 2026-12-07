//! Show sessions: the list's rows, dates and foot, and Resume's tab.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::agent_sessions::model::Entry;
use crate::agent_sessions::tidy::{date_label, foot_text, list_rows};
use crate::agent_sessions::{EMPTY, resume_kind};
use crate::layout_model::TabKind;

const DAY: u64 = 86_400;
/// 2026-12-07 12:00 UTC.
const NOW: u64 = 1_796_644_800;

fn entry(id: &str, project: &str, seen: u64, from_setup: bool) -> Entry {
    Entry {
        agent: "claude".into(),
        home: PathBuf::from("/h"),
        env: Vec::new(),
        id: id.into(),
        project: PathBuf::from(project),
        title: (id != "u").then(|| format!("Title {id}")),
        started: seen,
        seen,
        from_setup,
    }
}

fn entries() -> Vec<Entry> {
    vec![
        entry("a", "/w/fuxx-cli", NOW - 3 * DAY, false),
        entry("b", "/w/my-app", NOW - DAY, false),
        entry("c", "/w/fuxx-cli", NOW - 100, false),
        entry("u", "/w/my-app", NOW - 40 * DAY, true),
    ]
}

#[test]
fn rows_group_by_project_newest_first() {
    let sizes: HashMap<String, Option<u64>> = [("a".to_string(), Some(41_000_000))].into();
    let groups = list_rows(&entries(), "claude", &HashSet::new(), &sizes, NOW, 0);
    let shape: Vec<(String, Vec<String>)> = groups
        .iter()
        .map(|(heading, rows)| (heading.clone(), rows.iter().map(|r| r.id.clone()).collect()))
        .collect();
    assert_eq!(
        shape,
        [
            (
                "FUXX-CLI".to_string(),
                vec!["c".to_string(), "a".to_string()]
            ),
            ("MY-APP".to_string(), vec!["b".to_string(), "u".to_string()]),
        ]
    );
    let a = &groups[0].1[1];
    assert_eq!((a.title.as_str(), a.size), ("Title a", Some(41_000_000)));
    let u = &groups[1].1[1];
    assert_eq!(u.title, "Untitled");
    assert!(u.from_setup);
    // Another agent's aren't listed.
    assert!(list_rows(&entries(), "codex", &HashSet::new(), &sizes, NOW, 0).is_empty());
}

#[test]
fn open_rows_have_no_tick() {
    let open: HashSet<String> = ["b".to_string()].into();
    let groups = list_rows(&entries(), "claude", &open, &HashMap::new(), NOW, 0);
    let b = groups[1].1.iter().find(|r| r.id == "b").unwrap();
    assert!(b.open && !b.tickable());
    let c = &groups[0].1[0];
    assert!(!c.open && c.tickable());
}

#[test]
fn a_session_being_deleted_cant_be_resumed() {
    let open: HashSet<String> = ["b".to_string()].into();
    let groups = list_rows(&entries(), "claude", &open, &HashMap::new(), NOW, 0);
    let row = |id: &str| {
        groups
            .iter()
            .flat_map(|(_, r)| r)
            .find(|r| r.id == id)
            .unwrap()
    };
    let deleting: HashSet<String> = ["c".to_string()].into();
    assert!(!row("c").resumable(&deleting), "its delete is running");
    assert!(row("a").resumable(&deleting));
    assert!(
        !row("b").resumable(&HashSet::new()),
        "open in a tab already"
    );
}

#[test]
fn dates_read_well() {
    assert_eq!(date_label(NOW - 100, NOW, 0), "Today");
    assert_eq!(date_label(NOW - DAY, NOW, 0), "Yesterday");
    // 2026-12-05.
    assert_eq!(date_label(NOW - 2 * DAY, NOW, 0), "Dec 5");
    // 2025-12-05.
    assert_eq!(date_label(NOW - 367 * DAY, NOW, 0), "Dec 5, 2025");
    // Your time zone decides the day: 23:00 the day before in UTC is today at UTC+7.
    assert_eq!(date_label(NOW - 13 * 3600, NOW, 7 * 3600), "Today");
}

#[test]
fn the_foot_counts_the_ticked() {
    assert_eq!(foot_text(2, Some(47_000_000)), "2 selected · 47.0 MB");
    assert_eq!(foot_text(1, None), "1 selected");
}

#[test]
fn resume_opens_a_tab_on_the_session() {
    let fresh = TabKind::Agent {
        provider: "claude+acp".into(),
        cwd: PathBuf::from("/w/my-app"),
        conversation: None,
        mode: None,
        title: None,
        model: None,
        effort: None,
    };
    match resume_kind(fresh, "s1".into()) {
        TabKind::Agent {
            provider,
            cwd,
            conversation,
            ..
        } => {
            assert_eq!(provider, "claude+acp");
            assert_eq!(cwd, PathBuf::from("/w/my-app"));
            assert_eq!(conversation.as_deref(), Some("s1"));
        }
        other => panic!("an agent tab, got {other:?}"),
    }
}

#[test]
fn the_empty_list_says_so() {
    assert!(list_rows(&[], "claude", &HashSet::new(), &HashMap::new(), NOW, 0).is_empty());
    assert_eq!(
        EMPTY,
        "No sessions yet. Agent tabs you open from now on show up here."
    );
}
