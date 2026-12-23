//! The right sidebar's Agents panel: what a new followed tab changes, which projects show, the folds, the words.

use std::path::{Path, PathBuf};

use crate::agent_sessions::Scope;
use std::collections::HashSet;

use crate::agent_sessions::side::{
    Folds, RowClick, Side, SideChange, clean_ids, disk_text, empty_words, header_count,
    pick_toggle, row_click, shown_groups, side_change, trim_pick,
};
use crate::agent_sessions::tidy::{ListRow, ProjectGroup};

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
}

fn row(id: &str, open: bool, size: Option<u64>) -> ListRow {
    ListRow {
        id: id.into(),
        title: id.into(),
        when: "Today".into(),
        size,
        open,
        from_setup: false,
        project: PathBuf::from("/p"),
    }
}

#[test]
fn row_click_goes_to_an_open_session() {
    assert_eq!(row_click(true), RowClick::GoTo);
    assert_eq!(row_click(false), RowClick::Resume);
}

#[test]
fn pick_refuses_open_rows() {
    let mut pick = HashSet::new();
    assert!(!pick_toggle(&mut pick, &row("a", true, None)));
    assert!(pick.is_empty());
    assert!(pick_toggle(&mut pick, &row("b", false, None)));
    assert!(pick.contains("b"));
    assert!(!pick_toggle(&mut pick, &row("b", false, None)));
    assert!(pick.is_empty());
}

#[test]
fn pick_trims_to_shown_closed_rows() {
    let mut pick: HashSet<String> = ["a", "b", "c"].map(String::from).into();
    let (a, b) = (row("a", false, None), row("b", true, None));
    trim_pick(&mut pick, &[&a, &b]);
    assert_eq!(pick, HashSet::from(["a".to_string()]));
}

#[test]
fn clean_ids_are_the_folders_rows() {
    let (a, b) = (row("a", false, None), row("b", true, None));
    assert_eq!(clean_ids(&[&a, &b]), ["a", "b"]);
}

#[test]
fn header_count_words() {
    assert_eq!(header_count(Scope::All, 4, "fuxx-cli"), "4 sessions");
    assert_eq!(header_count(Scope::All, 1, "fuxx-cli"), "1 session");
    assert_eq!(header_count(Scope::Project, 3, "fuxx-cli"), "3 in fuxx-cli");
    assert_eq!(header_count(Scope::Project, 0, "empty"), "0 in empty");
}

#[test]
fn empty_words_per_scope() {
    assert_eq!(
        empty_words("Claude", Scope::Project),
        (
            "No sessions here yet",
            "Sessions fuxx starts for Claude in this folder show up here.".to_string()
        )
    );
    assert_eq!(
        empty_words("Claude", Scope::All),
        (
            "No sessions yet",
            "Sessions fuxx starts for Claude show up here.".to_string()
        )
    );
}

#[test]
fn disk_text_sums_known_sizes() {
    let rows = [
        row("a", false, Some(2_400_000)),
        row("b", false, None),
        row("c", false, Some(860_000)),
    ];
    let refs: Vec<&ListRow> = rows.iter().collect();
    assert_eq!(
        disk_text(&refs),
        Some(format!(
            "{} on disk",
            crate::temp_files::size_label(3_260_000)
        ))
    );
    let none = [row("d", false, None)];
    assert_eq!(disk_text(&[&none[0]]), None);
}

#[test]
fn menu_case_for_a_row() {
    use crate::agent_sessions::side::menu_case;
    use crate::context_menu::SessionCase;
    assert_eq!(menu_case(true, false, 0), SessionCase::Open);
    assert_eq!(
        menu_case(false, false, 1),
        SessionCase::Closed { picked: false }
    );
    assert_eq!(
        menu_case(false, true, 1),
        SessionCase::Closed { picked: true }
    );
    assert_eq!(menu_case(false, true, 3), SessionCase::Picked(3));
    // Not picked while others are: its own menu.
    assert_eq!(
        menu_case(false, false, 3),
        SessionCase::Closed { picked: false }
    );
}

#[test]
fn ask_lines_two_lines() {
    use crate::agent_sessions::side::ask_lines;
    let size = crate::temp_files::size_label(16_400_000);
    assert_eq!(
        ask_lines(2, Some(16_400_000)),
        (
            format!("Delete 2 sessions ({size})?"),
            "They can't be resumed afterwards."
        )
    );
    assert_eq!(
        ask_lines(1, None),
        (
            "Delete 1 session?".to_string(),
            "It can't be resumed afterwards."
        )
    );
}

#[test]
fn row_meta_words() {
    use crate::agent_sessions::views::row_meta;
    let mut r = row("a", true, Some(2_400_000));
    let size = crate::temp_files::size_label(2_400_000);
    assert_eq!(
        row_meta(&r),
        (Some("Open now · "), format!("Today · {size}"))
    );
    r.open = false;
    r.from_setup = true;
    r.size = None;
    assert_eq!(row_meta(&r), (None, "Today · your setup".to_string()));
}

#[test]
fn a_question_goes_with_any_change_of_what_shows() {
    use crate::agent_sessions::side::question_survives;
    assert!(question_survives(SideChange::Same));
    for change in [SideChange::Scope, SideChange::Project, SideChange::Agent] {
        assert!(!question_survives(change), "{change:?}");
    }
}

#[test]
fn a_question_goes_when_a_fold_hides_its_sessions() {
    use crate::agent_sessions::side::question_survives_fold;
    let asked = ["a".to_string(), "b".to_string()];
    assert!(question_survives_fold(&asked, &["c".to_string()]));
    assert!(!question_survives_fold(&asked, &["b".to_string()]));
}

#[test]
fn clean_in_this_project_leaves_other_folders() {
    use crate::agent_sessions::model::{Entry, Facts, Why};
    use crate::agent_sessions::tidy::{chosen, project_groups};
    let entry = |id: &str, project: &str| Entry {
        agent: "claude".into(),
        home: PathBuf::from("/h"),
        env: Vec::new(),
        id: id.into(),
        project: PathBuf::from(project),
        title: None,
        started: 0,
        seen: 0,
        from_setup: false,
    };
    let list = [entry("a", "/p"), entry("b", "/q")];
    let none = HashSet::new();
    let groups = project_groups(&list, "claude", &none, &Default::default(), 1_000_000, 0);
    let shown = shown_groups(groups, &side("claude", "/p", Scope::Project));
    let rows: Vec<&ListRow> = shown.iter().flat_map(|g| &g.rows).collect();
    let ids = clean_ids(&rows);
    let idle = |_: &Entry| {
        Some(Facts {
            open: false,
            held: false,
            used: 0,
        })
    };
    let taken = chosen(
        &list,
        Why::Clean,
        Some("claude"),
        Some(&ids),
        idle,
        1_000_000,
    );
    let taken: Vec<&str> = taken.iter().map(|e| e.id.as_str()).collect();
    assert_eq!(taken, ["a"], "/q's session stays");
}
