use super::*;
use crate::palette_items::Focused;
use crate::tab_bar::TabIcon;

pub(in crate::worktrees_panel) fn seat(tab: u64, folder: &str, pid: u32) -> Seat {
    Seat {
        window: None,
        tab: TabId(tab),
        agent: Some("claude"),
        title: "t".into(),
        status: Status::Idle,
        since: None,
        pid: Some(pid),
        folder: Some(folder.into()),
        start: None,
        turns: Vec::new(),
    }
}

/// A shell that reports no folder is where its process is, else where it started.
#[test]
fn a_shell_without_a_report_is_asked_for_its_folder() {
    let silent = |tab, pid| Seat {
        folder: None,
        start: Some("/r/app".into()),
        ..seat(tab, "", pid)
    };
    let mut seats = [silent(1, 10), silent(2, 20), seat(3, "/r/c", 30)];
    settle(&mut seats, &|pid| (pid == 10).then(|| "/r/b".into()));
    let folders: Vec<_> = seats.iter().map(|s| s.folder.clone().unwrap()).collect();
    assert_eq!(folders, ["/r/b", "/r/app", "/r/c"].map(PathBuf::from));
}

#[test]
fn a_file_tab_is_no_seat() {
    let icon = || TabIcon::Agent {
        badge: "CC",
        rgb: 0,
        logo: None,
    };
    let mut facts = TabFacts::idle("a.rs".into(), icon(), Focused::File);
    let who = || Who {
        agent: None,
        pid: None,
        start: None,
        reported: None,
    };
    assert!(Seat::of(TabId(1), facts.clone(), |_| who()).is_none());
    facts.follow = Follow::Folder("/r/app".into());
    let seat = Seat::of(TabId(1), facts, |_| who()).unwrap();
    assert_eq!(seat.folder, Some("/r/app".into()));
}
