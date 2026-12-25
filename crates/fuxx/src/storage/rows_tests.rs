use std::path::PathBuf;

use fuxx_base::disk::{EVERYTHING_ELSE, Part};
use fuxx_git::worktrees::Worktree;

use super::*;
use crate::storage::{AgentPlaces, FuxxPlace, Measured, Places, Project};

fn part(name: &str, bytes: u64) -> Part {
    Part {
        name: name.into(),
        path: Some(PathBuf::from(format!("/p/{name}"))),
        bytes,
    }
}

fn agent(name: &str, agents: &[&'static str], place: &str) -> AgentPlaces {
    AgentPlaces {
        name: name.into(),
        agents: agents.to_vec(),
        places: vec![(place.into(), PathBuf::from(place))],
    }
}

/// Places: fuxx's six, Claude and Codex, and two projects (one with a worktree).
fn places() -> Places {
    Places {
        fuxx: FuxxPlace::ALL
            .iter()
            .map(|&p| (p, vec![PathBuf::from(format!("/f/{}", p.label()))]))
            .collect(),
        agents: vec![
            agent("Claude", &["claude"], "~/.claude"),
            agent("Codex", &["codex"], "~/.codex"),
        ],
        projects: vec![
            Project {
                root: PathBuf::from("/w/app"),
                claude: vec![PathBuf::from("/c/-w-app")],
                claude_shared: false,
                worktrees: vec![Worktree {
                    path: PathBuf::from("/w/app-wt"),
                    branch: Some("feature-x".into()),
                }],
            },
            Project {
                root: PathBuf::from("/w/empty"),
                claude: Vec::new(),
                claude_shared: false,
                worktrees: Vec::new(),
            },
        ],
    }
}

/// A state with everything measured: Codex larger than Claude; the app project with its Claude
/// sessions and a worktree with changes; the empty project with nothing.
fn measured_state() -> StorageState {
    let mut s = StorageState::default();
    let job = s.start(places());
    for p in FuxxPlace::ALL {
        s.take(
            job,
            Measured {
                key: PlaceKey::Fuxx(p),
                bytes: 100,
                parts: vec![part(p.label(), 100)],
                changes: Vec::new(),
            },
        );
    }
    let parts = vec![part("projects", 300), part(EVERYTHING_ELSE, 50)];
    s.take(
        job,
        Measured {
            key: PlaceKey::Agent(0),
            bytes: 350,
            parts,
            changes: Vec::new(),
        },
    );
    s.take(
        job,
        Measured {
            key: PlaceKey::Agent(1),
            bytes: 900,
            parts: vec![part("packages", 900)],
            changes: Vec::new(),
        },
    );
    let app = vec![part(CLAUDE_SESSIONS, 40), part("Worktree feature-x", 60)];
    s.take(
        job,
        Measured {
            key: PlaceKey::Project(0),
            bytes: 100,
            parts: app,
            changes: vec![Some(true)],
        },
    );
    s.take(
        job,
        Measured {
            key: PlaceKey::Project(1),
            bytes: 0,
            parts: Vec::new(),
            changes: Vec::new(),
        },
    );
    s
}

fn titles(rows: &[Row]) -> Vec<&'static str> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Group { title, .. } => Some(*title),
            _ => None,
        })
        .collect()
}

fn place_labels(rows: &[Row]) -> Vec<String> {
    rows.iter()
        .filter_map(|r| match r {
            Row::Place { label, .. } => Some(label.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn groups_in_order_fuxx_agents_projects() {
    let rows = storage_rows(&measured_state(), &[], false);
    assert_eq!(titles(&rows), ["fuxx", "Agents", "Projects"]);
    // Temp files is listed too (its size and Show; its Clean is the group's above), so the
    // rows add up to fuxx's total.
    let labels = place_labels(&rows);
    assert_eq!(labels[0], "Temp files");
    assert!(matches!(
        &rows[1],
        Row::Place {
            clean: Clean::None,
            ..
        }
    ));
    assert_eq!(
        rows[0],
        Row::Group {
            title: "fuxx",
            bytes: Some(600)
        }
    );
}

#[test]
fn unmeasured_rows_have_no_bytes() {
    let mut s = StorageState::default();
    s.start(places());
    let rows = storage_rows(&s, &[], false);
    assert!(rows.iter().all(|r| match r {
        Row::Group { bytes, .. } | Row::Place { bytes, .. } => bytes.is_none(),
        _ => true,
    }));
}

#[test]
fn agents_largest_first_folded() {
    let rows = storage_rows(&measured_state(), &[], false);
    let agents: Vec<String> = place_labels(&rows)
        .into_iter()
        .filter(|l| l.contains(" \u{b7} "))
        .collect();
    assert_eq!(agents, ["Codex \u{b7} ~/.codex", "Claude \u{b7} ~/.claude"]);
    assert!(rows.iter().any(|r| matches!(
        r,
        Row::Place {
            key: PlaceKey::Agent(0),
            open: Some(false),
            ..
        }
    )));
}

#[test]
fn an_opened_agent_lists_parts_then_sessions() {
    let mut s = measured_state();
    s.toggle(PlaceKey::Agent(0));
    let sessions = [("claude".to_string(), 12, 340)];
    let rows = storage_rows(&s, &sessions, false);
    let at = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                Row::Place {
                    key: PlaceKey::Agent(0),
                    ..
                }
            )
        })
        .expect("Claude's row");
    let labels: Vec<String> = rows[at + 1..at + 3]
        .iter()
        .map(|r| match r {
            Row::Place {
                label, depth: 2, ..
            } => label.clone(),
            other => panic!("a part: {other:?}"),
        })
        .collect();
    assert_eq!(labels, ["projects", EVERYTHING_ELSE]);
    assert_eq!(
        rows[at + 3],
        Row::Sessions {
            agent: "claude".into(),
            count: 12,
            bytes: 340
        }
    );
    let mut codex = measured_state();
    codex.toggle(PlaceKey::Agent(1));
    let rows = storage_rows(&codex, &sessions, false);
    assert!(
        !rows.iter().any(|r| matches!(r, Row::Sessions { .. })),
        "none for Codex here"
    );
}

#[test]
fn update_clean_off_while_downloading() {
    let clean_of = |s: &StorageState, downloading| {
        storage_rows(s, &[], downloading)
            .into_iter()
            .find_map(|r| match r {
                Row::Place {
                    key: PlaceKey::Fuxx(FuxxPlace::Updates),
                    clean,
                    ..
                } => Some(clean),
                _ => None,
            })
            .expect("the updates row")
    };
    let mut s = measured_state();
    assert_eq!(clean_of(&s, false), Clean::Ready);
    assert_eq!(clean_of(&s, true), Clean::Off);
    s.freed = Some(37);
    assert_eq!(clean_of(&s, false), Clean::Freed(37));
    // Logs get no Clean.
    let logs = storage_rows(&s, &[], false)
        .into_iter()
        .find_map(|r| match r {
            Row::Place {
                key: PlaceKey::Fuxx(FuxxPlace::Logs),
                clean,
                ..
            } => Some(clean),
            _ => None,
        });
    assert_eq!(logs, Some(Clean::None));
}

#[test]
fn an_empty_project_says_nothing_kept() {
    let mut s = measured_state();
    s.toggle(PlaceKey::Project(1));
    let rows = storage_rows(&s, &[], false);
    let at = rows
        .iter()
        .position(|r| {
            matches!(
                r,
                Row::Place {
                    key: PlaceKey::Project(1),
                    ..
                }
            )
        })
        .expect("the empty project");
    assert_eq!(rows[at + 1], Row::Nothing);
}

#[test]
fn a_worktree_with_changes() {
    let mut s = measured_state();
    s.toggle(PlaceKey::Project(0));
    let rows = storage_rows(&s, &[], false);
    let wt = rows.iter().find_map(|r| match r {
        Row::Place {
            label,
            changes,
            depth: 2,
            ..
        } if label.starts_with("Worktree") => Some(*changes),
        _ => None,
    });
    assert_eq!(wt, Some(true));
    let sessions = rows
        .iter()
        .any(|r| matches!(r, Row::Place { label, changes: false, .. } if label == CLAUDE_SESSIONS));
    assert!(sessions);
}

#[test]
fn measured_words_by_age() {
    use std::time::Duration;
    assert_eq!(measured_words(Duration::from_secs(20)), "Measured just now");
    assert_eq!(
        measured_words(Duration::from_secs(60)),
        "Measured 1 min ago"
    );
    assert_eq!(
        measured_words(Duration::from_secs(59 * 60)),
        "Measured 59 min ago"
    );
    assert_eq!(
        measured_words(Duration::from_secs(3 * 3600)),
        "Measured 3 h ago"
    );
}

/// A Clean that failed says so on its row.
#[test]
fn a_failed_clean_says_so() {
    let mut s = measured_state();
    s.clean_problem = Some("Operation not permitted".into());
    let updates = storage_rows(&s, &[], false)
        .into_iter()
        .find_map(|r| match r {
            Row::Place {
                key: PlaceKey::Fuxx(FuxxPlace::Updates),
                clean,
                ..
            } => Some(clean),
            _ => None,
        });
    assert_eq!(updates, Some(Clean::Failed));
}
