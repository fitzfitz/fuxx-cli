use std::path::Path;

use fuxx_git::worktrees::Lock;

use super::seats::{Held, Placement};
use super::*;

fn listed(path: &str, main: bool) -> Listed {
    Listed {
        path: path.into(),
        head: "0123456789abcdef".into(),
        branch: Some("b".into()),
        main,
        lock: None,
    }
}

/// `main` and its linked worktrees, nobody anywhere.
fn found(main: &str, linked: &[&str]) -> Known {
    let mut all = vec![listed(main, true)];
    all.extend(linked.iter().map(|path| listed(path, false)));
    let free = Placement {
        held: Held::Free,
        lock: Lock::None,
    };
    Known {
        home: main.into(),
        places: vec![free; all.len()],
        listed: all,
        ..Known::default()
    }
}

/// The panel at `/r/app`, whose worktrees are `/r/a` and `/r/b`, listed at `now`.
fn panel(now: Instant) -> WorktreesPanel {
    let mut panel = WorktreesPanel::new();
    panel.follow(Path::new("/r/app"));
    let pass = panel.begin(now, Vec::new()).unwrap();
    assert!(panel.list(pass, found("/r/app", &["/r/a", "/r/b"])));
    panel.end(pass, true, Duration::ZERO);
    panel
}

#[test]
fn a_late_answer_for_another_project_is_dropped() {
    let now = Instant::now();
    let mut panel = WorktreesPanel::new();
    panel.follow(Path::new("/r/app"));
    let pass = panel.begin(now, Vec::new()).unwrap();
    panel.follow(Path::new("/other"));
    assert!(!panel.list(pass, found("/r/app", &["/r/a"])));
    assert!(!panel.hold(pass, "/r/a".into(), None));
    assert!(panel.known.is_none());
    // The other project's own pass begins at once, whatever still runs for the first.
    let next = panel.begin(now, Vec::new()).unwrap();
    panel.end(pass, true, Duration::ZERO);
    assert!(panel.begin(now, Vec::new()).is_none(), "one at a time");
    assert!(panel.list(next, found("/other", &[])));
}

#[test]
fn another_worktree_of_the_project_keeps_its_list() {
    let now = Instant::now();
    let mut panel = panel(now);
    panel.toggle_row(Path::new("/r/b"));
    panel.follow(Path::new("/r/a"));
    assert!(panel.known.is_some());
    assert!(panel.opened(Path::new("/r/b")));
    panel.follow(Path::new("/other"));
    assert!(panel.known.is_none());
    assert!(!panel.opened(Path::new("/r/b")));
}

#[test]
fn it_waits_ten_times_what_a_pass_took() {
    let ms = Duration::from_millis;
    assert_eq!(pace(ms(40)), REFRESH, "at least 2 s");
    assert_eq!(pace(ms(700)), ms(7_000));
    assert_eq!(pace(ms(9_000)), ms(30_000), "at most 30 s");

    let now = Instant::now();
    let mut panel = panel(now);
    let pass = panel.begin(now + REFRESH, Vec::new()).unwrap();
    panel.end(pass, true, ms(700));
    let from = now + REFRESH;
    assert!(panel.begin(from + ms(6_900), Vec::new()).is_none());
    assert!(panel.begin(from + ms(7_000), Vec::new()).is_some());
}

/// git gave no list: what was shown stays, and the next pass waits longer.
#[test]
fn a_failed_pass_keeps_the_list_and_backs_off() {
    let now = Instant::now();
    let mut panel = panel(now);
    let from = now + REFRESH;
    let pass = panel.begin(from, Vec::new()).unwrap();
    panel.end(pass, false, Duration::ZERO);
    assert!(panel.known.is_some());
    assert!(panel.begin(from + REFRESH, Vec::new()).is_none());
    assert!(panel.begin(from + REFRESH * 2, Vec::new()).is_some());
}

/// A tab opened, closed or moved shows within 2 s, however long the last pass took.
#[test]
fn a_tab_s_move_cuts_the_wait_short() {
    let now = Instant::now();
    let mut panel = panel(now);
    let from = now + REFRESH;
    let at = |folder: &str| {
        vec![Sign {
            tab: TabId(1),
            pid: Some(7),
            folder: Some(folder.into()),
        }]
    };
    let pass = panel.begin(from, at("/r/app")).unwrap();
    panel.end(pass, true, Duration::from_secs(3));
    assert!(panel.begin(from + REFRESH, at("/r/app")).is_none());
    assert!(panel.begin(from + REFRESH, at("/r/a")).is_some());
}

#[test]
fn opening_a_row_closes_the_other() {
    let mut panel = panel(Instant::now());
    let (a, b) = (Path::new("/r/a"), Path::new("/r/b"));
    panel.toggle_row(a);
    panel.whole.commits = true;
    assert!(panel.opened(a));
    panel.toggle_row(b);
    assert!(!panel.opened(a) && panel.opened(b));
    assert!(!panel.whole.commits, "another row's list starts short");
    panel.toggle_row(b);
    assert!(!panel.opened(b));
}

#[test]
fn folding_a_section_keeps_its_open_row() {
    let mut panel = panel(Instant::now());
    panel.toggle_row(Path::new("/r/a"));
    panel.toggle_section(false);
    assert!(panel.folded(false) && !panel.folded(true));
    assert!(panel.opened(Path::new("/r/a")));
    panel.toggle_section(false);
    assert!(!panel.folded(false));
    assert!(panel.opened(Path::new("/r/a")));
}

/// A row whose folder is gone isn't open any more, and what it held is forgotten.
#[test]
fn a_folder_that_went_is_forgotten() {
    let now = Instant::now();
    let mut panel = panel(now);
    panel.toggle_row(Path::new("/r/a"));
    let pass = panel.begin(now + REFRESH, Vec::new()).unwrap();
    assert!(panel.hold(pass, "/r/b".into(), Some(Holds::default())));
    assert!(
        !panel.hold(pass, "/r/b".into(), Some(Holds::default())),
        "the same answer again draws nothing"
    );
    assert!(panel.list(pass, found("/r/app", &["/r/b"])));
    assert!(!panel.opened(Path::new("/r/a")));
    assert_eq!(panel.known.as_ref().unwrap().holds.len(), 1, "/r/b's stays");
}

#[test]
fn folds_are_kept_per_project() {
    let now = Instant::now();
    let mut panel = panel(now);
    panel.toggle_section(true);
    let app = SavedFold {
        project: "/r/app".into(),
        used: true,
        unused: false,
    };
    assert_eq!(panel.folds(), std::slice::from_ref(&app));

    panel.follow(Path::new("/other"));
    let pass = panel.begin(now, Vec::new()).unwrap();
    panel.list(pass, found("/other", &[]));
    assert!(!panel.folded(true));
    panel.toggle_section(false);
    assert_eq!(panel.folds()[1], app, "newest first");
    // Open again: nothing to remember.
    panel.toggle_section(false);
    assert_eq!(panel.folds(), [app]);

    // From a worktree the project is the same one.
    panel.follow(Path::new("/r/a"));
    let pass = panel.begin(now, Vec::new()).unwrap();
    panel.list(pass, found("/r/app", &["/r/a"]));
    assert!(panel.folded(true));
}

#[test]
fn only_the_last_fifty_projects_are_kept() {
    let mut panel = WorktreesPanel::new();
    for n in 0..60 {
        let root = format!("/p{n}");
        panel.follow(Path::new(&root));
        let pass = panel.begin(Instant::now(), Vec::new()).unwrap();
        panel.list(pass, found(&root, &[]));
        panel.toggle_section(true);
    }
    assert_eq!(panel.folds().len(), 50);
    assert_eq!(panel.folds()[0].project, Path::new("/p59"));
}

#[test]
fn a_size_is_measured_once_and_again_after_ten_minutes_away() {
    let now = Instant::now();
    let mut panel = panel(now);
    assert_eq!(panel.unmeasured(now).as_deref(), Some(Path::new("/r/a")));
    panel.measured("/r/a".into(), 8, now);
    assert_eq!(panel.unmeasured(now).as_deref(), Some(Path::new("/r/b")));
    panel.measured("/r/b".into(), 8, now);
    // Never the main folder's, and not while it just stays shown.
    let later = now + Duration::from_secs(600);
    assert_eq!(panel.unmeasured(later), None);
    panel.shown_again();
    assert_eq!(panel.unmeasured(now), None);
    panel.shown_again();
    assert_eq!(panel.unmeasured(later).as_deref(), Some(Path::new("/r/a")));
}

/// A bare repository: its folds and deletes hold on to the repository, not to a worktree that may go.
#[test]
fn a_bare_project_outlives_its_worktrees() {
    let now = Instant::now();
    let mut panel = WorktreesPanel::new();
    panel.follow(Path::new("/r/a"));
    let pass = panel.begin(now, Vec::new()).unwrap();
    let mut known = found("/r/app.git", &["/r/a", "/r/b"]);
    known.listed.remove(0);
    known.places.remove(0);
    panel.list(pass, known);
    assert_eq!(panel.project.as_deref(), Some(Path::new("/r/app.git")));
}
