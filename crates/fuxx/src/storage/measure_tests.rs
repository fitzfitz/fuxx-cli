use std::fs;
use std::path::PathBuf;

use fuxx_git::worktrees::Worktree;

use super::*;
use crate::storage::{AgentPlaces, FuxxPlace, Project};

/// fuxx's places, then the agents', then the projects'; an agent with one folder lists its
/// entries, a project its Claude sessions then each worktree (no git: changes unknown).
#[test]
fn measure_sends_each_place_in_order() {
    let dir = fuxx_base::test_temp::dir("storage-measure");
    let _ = fs::remove_dir_all(&dir);
    let claude = dir.join(".claude");
    fs::create_dir_all(claude.join("projects")).unwrap();
    fs::write(claude.join("history.jsonl"), vec![1u8; 9000]).unwrap();
    let logs = dir.join("logs");
    fs::create_dir_all(&logs).unwrap();
    let sessions = dir.join("sessions");
    let wt = dir.join("wt");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(&wt).unwrap();
    let places = Places {
        fuxx: vec![(FuxxPlace::Logs, vec![logs])],
        agents: vec![AgentPlaces {
            name: "Claude".into(),
            agents: vec!["claude"],
            places: vec![("~/.claude".into(), claude)],
        }],
        projects: vec![Project {
            root: PathBuf::from("/w/app"),
            claude: vec![sessions],
            claude_shared: false,
            worktrees: vec![Worktree {
                path: wt,
                branch: None,
            }],
        }],
    };
    let mut sent = Vec::new();
    measure(&places, None, |m| {
        sent.push(m);
        true
    });
    let keys: Vec<PlaceKey> = sent.iter().map(|m| m.key).collect();
    assert_eq!(
        keys,
        [
            PlaceKey::Fuxx(FuxxPlace::Logs),
            PlaceKey::Agent(0),
            PlaceKey::Project(0)
        ]
    );
    let agent: Vec<&str> = sent[1].parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(agent, ["history.jsonl", "projects"]);
    let project: Vec<&str> = sent[2].parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(project, [CLAUDE_SESSIONS, "Worktree wt"]);
    assert_eq!(sent[2].changes, [None]);
    let _ = fs::remove_dir_all(&dir);
}

/// Settings closed mid-measure: once nobody listens, the walk stops.
#[test]
fn measure_stops_when_nobody_listens() {
    let places = Places {
        fuxx: FuxxPlace::ALL.iter().map(|&p| (p, Vec::new())).collect(),
        agents: Vec::new(),
        projects: Vec::new(),
    };
    let mut sent = 0;
    measure(&places, None, |_| {
        sent += 1;
        false
    });
    assert_eq!(sent, 1);
}

/// A folder that isn't there (a terminal's folder since deleted, an SSH path) is no project;
/// the check runs here, off the UI thread.
#[test]
fn places_of_drops_missing_folders() {
    let dir = fuxx_base::test_temp::dir("storage-places-of");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("here")).unwrap();
    let inputs = Inputs {
        home: dir.clone(),
        known: vec![dir.join("here"), dir.join("gone")],
        ..Inputs::default()
    };
    let places = places_of(&inputs, None);
    let roots: Vec<PathBuf> = places.projects.iter().map(|p| p.root.clone()).collect();
    assert_eq!(roots, [dir.join("here")]);
}

/// A project's Claude sessions in several folders: Show opens the largest; a shared one says so.
#[test]
fn claude_sessions_show_the_largest_and_say_shared() {
    let dir = fuxx_base::test_temp::dir("storage-claude-largest");
    let _ = fs::remove_dir_all(&dir);
    let (small, big) = (dir.join("small"), dir.join("big"));
    fs::create_dir_all(&small).unwrap();
    fs::create_dir_all(&big).unwrap();
    fs::write(big.join("s.jsonl"), vec![1u8; 20_000]).unwrap();
    let places = Places {
        fuxx: Vec::new(),
        agents: Vec::new(),
        projects: vec![Project {
            root: PathBuf::from("/w/app"),
            claude: vec![small, big.clone()],
            claude_shared: true,
            worktrees: Vec::new(),
        }],
    };
    let mut sent = Vec::new();
    measure(&places, None, |m| {
        sent.push(m);
        true
    });
    assert_eq!(sent[0].parts[0].path.as_deref(), Some(big.as_path()));
    assert_eq!(sent[0].parts[0].name, CLAUDE_SESSIONS_SHARED);
}
