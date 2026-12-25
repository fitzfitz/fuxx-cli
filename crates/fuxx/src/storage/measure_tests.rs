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
            worktrees: vec![Worktree {
                path: wt,
                branch: None,
            }],
        }],
    };
    let mut sent = Vec::new();
    measure(&places, None, |m| sent.push(m));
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
