//! The right sidebar's Agents panel: what a new followed tab changes, which projects show, the folds, the words.

use std::path::{Path, PathBuf};

use crate::agent_sessions::Scope;
use crate::agent_sessions::side::{
    Folds, Side, SideChange, shown_groups, side_change, sidebar_empty,
};
use crate::agent_sessions::tidy::ProjectGroup;

fn side(agent: &str, project: &str, scope: Scope) -> Side {
    Side {
        agent: agent.into(),
        project: PathBuf::from(project),
        scope,
    }
}

fn group(path: &str) -> ProjectGroup {
    ProjectGroup {
        path: PathBuf::from(path),
        name: Path::new(path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into(),
        rows: Vec::new(),
    }
}

#[test]
fn a_new_followed_tab_changes_what_it_should() {
    let now = side("claude", "/p", Scope::Project);
    assert_eq!(side_change(None, &now), SideChange::Agent);
    assert_eq!(side_change(Some(&now), &now), SideChange::Same);
    assert_eq!(
        side_change(Some(&now), &side("claude", "/p", Scope::All)),
        SideChange::Scope
    );
    assert_eq!(
        side_change(Some(&now), &side("claude", "/q", Scope::Project)),
        SideChange::Project
    );
    assert_eq!(
        side_change(Some(&now), &side("codex", "/p", Scope::Project)),
        SideChange::Agent
    );
}

#[test]
fn project_shows_only_the_followed_folder_all_shows_every_one() {
    let groups = || vec![group("/p"), group("/q")];
    let project = shown_groups(groups(), &side("claude", "/q", Scope::Project));
    assert_eq!(project, [group("/q")]);
    let all = shown_groups(groups(), &side("claude", "/q", Scope::All));
    assert_eq!(all, [group("/p"), group("/q")]);
    // A folder with no sessions: nothing in Project.
    assert!(shown_groups(groups(), &side("claude", "/r", Scope::Project)).is_empty());
}

#[test]
fn fold_toggles_per_project() {
    let mut folds = Folds::default();
    folds.open(Path::new("/q"));
    assert!(folds.toggle(Path::new("/p")), "a folded one opens");
    assert!(folds.is_open(Path::new("/p")) && folds.is_open(Path::new("/q")));
    assert!(!folds.toggle(Path::new("/q")), "an open one folds");
    assert!(folds.is_open(Path::new("/p")) && !folds.is_open(Path::new("/q")));
    folds.clear();
    assert!(!folds.is_open(Path::new("/p")));
}

#[test]
fn sidebar_empty_words() {
    assert_eq!(
        sidebar_empty("Claude", Scope::Project),
        "No sessions fuxx started for Claude in this project yet."
    );
    assert_eq!(
        sidebar_empty("Claude", Scope::All),
        "No sessions fuxx started for Claude yet."
    );
}
