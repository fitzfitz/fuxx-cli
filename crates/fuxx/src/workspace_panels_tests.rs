//! Tests for the right sidebar's list of panels: their order, keys and icons, which tabs show, and what each keeps.

use std::path::PathBuf;

use fuxx_ui::icons::Icon;
use fuxx_workspace::panel::PanelKind;
use gpui::{IntoElement, div};

use super::*;
use crate::restore::decode;
use crate::right_sidebar::RightSidebarState;
use crate::{activity_panel, changes_panel, files_panel, right_sidebar_agents, worktrees_panel};
use fuxx_terminal_ui::layout::TerminalData;

/// What the tabs that come and go ask about the followed folder and tab.
struct Followed {
    repo: Option<bool>,
    /// As Changes last knew it (`ChangesPanel::in_git`).
    git: bool,
    agents: bool,
}

/// The real list's panels, in its order, shown by the real rules for a `Followed` (a `Workspace` needs a window).
fn strip() -> PanelList<Followed> {
    let stand_in = |p: &PanelKind<Workspace>| {
        let kind = PanelKind::<Followed>::new(p.key, p.label, p.icon, |_, _, _, _| {
            div().into_any_element()
        });
        match p.key {
            changes_panel::KEY => kind.shown_when(|f| changes_panel::tab_shows(f.repo)),
            worktrees_panel::KEY => kind.shown_when(|f| f.git),
            right_sidebar_agents::KEY => kind.shown_when(|f| f.agents),
            _ => kind,
        }
    };
    PanelList::new(panel_list().all().iter().map(stand_in).collect())
}

fn shown(repo: Option<bool>, agents: bool) -> Vec<&'static str> {
    let git = repo == Some(true);
    strip()
        .shown(&Followed { repo, git, agents })
        .map(|p| p.key)
        .collect()
}

/// The panel that shows with `key` chosen.
fn shown_as(key: &str, repo: Option<bool>, agents: bool) -> &'static str {
    let git = repo == Some(true);
    strip().chosen(key, &Followed { repo, git, agents }).key
}

#[test]
fn the_git_tab_hides_outside_a_repo() {
    // Your words: "hide git tab if the folder is not git". Only once that's known: while
    // the folder's root is being looked up the tab stays (no flicker).
    assert_eq!(shown(Some(false), true), ["files", "activity", "agents"]);
    let all = ["files", "changes", "worktrees", "activity", "agents"];
    assert_eq!(shown(Some(true), true), all);
    let unknown = ["files", "changes", "activity", "agents"];
    assert_eq!(shown(None, true), unknown, "not known yet");
    // Changes chosen in a folder that isn't a repo: Files shows.
    assert_eq!(shown_as("changes", Some(false), false), "files");
    assert_eq!(shown_as("changes", None, false), "changes");
    assert_eq!(shown_as("activity", Some(false), false), "activity");
}

#[test]
fn panels_are_files_changes_activity_and_load_by_key() {
    let list = panel_list();
    let keys: Vec<_> = list.all().iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        ["files", "changes", "worktrees", "activity", "agents"]
    );
    let labels: Vec<_> = list.all().iter().map(|p| p.label).collect();
    assert_eq!(
        labels,
        ["Files", "Changes", "Worktrees", "Activity", "Agents"]
    );
    for key in keys {
        assert_eq!(list.known(Some(key)), key);
    }
    // Missing or unknown (a newer or hand-edited file): Files.
    for unknown in [None, Some("bogus"), Some("Changes")] {
        assert_eq!(list.known(unknown), files_panel::KEY);
    }
    // Loaded with the rest of the sidebar's state.
    let mut state = RightSidebarState::new();
    assert_eq!(state.panel, files_panel::KEY);
    let saved = decode(r#"{"version":2,"right_sidebar_panel":"activity"}"#).expect("loads");
    state.load(&saved);
    assert_eq!(state.panel, activity_panel::KEY);
    state.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(state.panel, files_panel::KEY);
}

#[test]
fn the_switch_shows_each_panel_as_an_icon_with_its_name_in_the_tooltip() {
    // Your call (2026-11-20): "a full width tab with icons only, tooltip for the label".
    let tabs: Vec<_> = panel_list()
        .all()
        .iter()
        .map(|p| (p.icon, p.label))
        .collect();
    assert_eq!(
        tabs,
        [
            (Icon::Folder, "Files"),
            (Icon::GitCompare, "Changes"),
            (Icon::Fork, "Worktrees"),
            (Icon::Activity, "Activity"),
            (Icon::Users, "Agents")
        ]
    );
}

#[test]
fn agents_panel_only_while_an_agent_is_followed() {
    let git = ["files", "changes", "worktrees", "activity"];
    assert_eq!(shown(Some(true), false), git);
    assert_eq!(shown(Some(false), true), ["files", "activity", "agents"]);
    assert_eq!(shown_as("agents", Some(true), false), "files");
    assert_eq!(shown_as("agents", None, true), "agents");
    assert_eq!(shown_as("changes", Some(false), true), "files");
}

#[test]
fn an_agent_tab_lists_its_agent_and_folder_only_when_recorded() {
    use crate::right_sidebar_agents::agent_sessions_of;
    let agent = |provider: &str| {
        crate::agent_tab::tab_item::AgentData {
            provider: provider.into(),
            cwd: PathBuf::from("/w/api"),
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
        .boxed()
    };
    assert_eq!(
        agent_sessions_of(agent("claude").as_ref()),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    // A Native tab's id names its protocol too; the record keeps the agent's plain name (review finding 1).
    assert_eq!(
        agent_sessions_of(agent("claude+native").as_ref()),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(
        agent_sessions_of(agent("codex+native").as_ref()),
        Some(("codex".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(agent_sessions_of(agent("agy").as_ref()), None);
    assert_eq!(agent_sessions_of(agent("my-own-agent").as_ref()), None);
    assert_eq!(agent_sessions_of(TerminalData::boxed(3).as_ref()), None);
}

#[test]
fn the_agents_scope_loads_with_the_sidebar() {
    use crate::agent_sessions::Scope;
    let mut panels = Panels::new();
    assert_eq!(panels.agents.scope, Scope::Project);
    let saved = decode(r#"{"version":2,"right_sidebar_agents_scope":"all"}"#).expect("loads");
    panels.load(&saved);
    assert_eq!(panels.agents.scope, Scope::All);
    panels.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(panels.agents.scope, Scope::Project);
}

#[test]
fn the_worktrees_folds_load_with_the_sidebar() {
    let mut panels = Panels::new();
    let saved = r#"{"version":2,"worktree_folds":[{"project":"/w/api","used":true}]}"#;
    panels.load(&decode(saved).expect("loads"));
    let fold = &panels.worktrees.folds()[0];
    assert_eq!(fold.project, PathBuf::from("/w/api"));
    assert!(fold.used && !fold.unused);
    panels.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert!(panels.worktrees.folds().is_empty());
}

#[test]
fn the_agents_list_is_made_only_once_its_panel_shows() {
    use crate::right_sidebar_agents::agents_group_wanted;
    assert!(agents_group_wanted(right_sidebar_agents::KEY, false));
    let closed = agents_group_wanted(right_sidebar_agents::KEY, true);
    assert!(!closed, "sidebar closed");
    assert!(!agents_group_wanted(files_panel::KEY, false));
}
