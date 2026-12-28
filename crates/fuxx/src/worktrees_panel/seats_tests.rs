use super::*;
use crate::palette_items::Focused;
use crate::tab_bar::TabIcon;

const SESSION: &str = "claude session b (pid 70 start Mon Dec 28 09:37:21 2026)";

fn listed(path: &str, lock: Option<&str>) -> Listed {
    Listed {
        path: path.into(),
        head: "1".repeat(40),
        branch: Some("b".into()),
        main: path == "/r/app",
        lock: lock.map(Into::into),
    }
}

fn seat(tab: u64, folder: &str, pid: u32) -> Seat {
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
    }
}

fn proc(pid: u32, ppid: u32) -> Proc {
    Proc {
        pid,
        ppid,
        pgid: pid,
        tpgid: 0,
        stat: "S".into(),
        args: "x".into(),
    }
}

/// `place` with every path real and the processes of `table` alive.
fn placed(listed: &[Listed], seats: &[Seat], table: &[Proc]) -> Vec<Placement> {
    let alive = |pid| table.iter().any(|p| p.pid == pid);
    place(listed, seats, table, &alive, &|p| p.to_path_buf())
}

fn held(placed: &[Placement]) -> Vec<Held> {
    placed.iter().map(|p| p.held.clone()).collect()
}

#[test]
fn the_deepest_worktree_holds_a_tab() {
    let list = [
        listed("/r/app", None),
        listed("/r/app/.claude/worktrees/b", None),
    ];
    let seats = [
        seat(1, "/r/app/.claude/worktrees/b/src", 10),
        seat(2, "/r/app/src", 20),
        seat(3, "/elsewhere", 30),
    ];
    assert_eq!(
        held(&placed(&list, &seats, &[])),
        [Held::Fuxx(vec![1]), Held::Fuxx(vec![0])]
    );
}

#[test]
fn a_sibling_with_the_same_start_is_another() {
    let list = [listed("/r/app", None), listed("/r/app-2", None)];
    // `/r/app-3` is no worktree of this project: its tab is in none of them.
    let seats = [seat(1, "/r/app-2/src", 10), seat(2, "/r/app-3/src", 20)];
    assert_eq!(
        held(&placed(&list, &seats, &[])),
        [Held::Free, Held::Fuxx(vec![0])]
    );
}

#[test]
fn a_moved_claude_sits_where_its_lock_is() {
    let list = [listed("/r/app", None), listed("/r/b", Some(SESSION))];
    let seats = [seat(1, "/r/app", 70)];
    let table = [proc(70, 1)];
    let at = placed(&list, &seats, &table);
    assert_eq!(held(&at), [Held::Free, Held::Fuxx(vec![0])]);
    assert_eq!(at[1].lock, Lock::Live);
}

/// A subagent's worktree: the tab is in it, and still where it was.
#[test]
fn a_subagent_s_lock_leaves_its_tab_where_it_is() {
    let list = [
        listed("/r/app", None),
        listed("/r/b", Some("claude agent a1 (pid 70)")),
    ];
    let at = placed(&list, &[seat(1, "/r/app", 70)], &[proc(70, 1)]);
    assert_eq!(held(&at), [Held::Fuxx(vec![0]), Held::Fuxx(vec![0])]);
}

#[test]
fn a_lock_under_a_terminal_is_that_tab() {
    let list = [listed("/r/app", None), listed("/r/b", Some(SESSION))];
    // A shell (10) running claude (70) under a wrapper (60).
    let table = [proc(10, 1), proc(60, 10), proc(70, 60), proc(20, 1)];
    let seats = [seat(1, "/r/app", 20), seat(2, "/r/app", 10)];
    assert_eq!(
        held(&placed(&list, &seats, &table)),
        [Held::Fuxx(vec![0]), Held::Fuxx(vec![1])]
    );
}

#[test]
fn the_most_urgent_comes_first() {
    let list = [listed("/r/app", None)];
    let mut seats = [
        seat(1, "/r/app", 1),
        seat(2, "/r/app", 2),
        seat(3, "/r/app", 3),
    ];
    seats[1].status = Status::Working;
    seats[2].status = Status::Waiting;
    assert_eq!(
        held(&placed(&list, &seats, &[])),
        [Held::Fuxx(vec![2, 1, 0])]
    );
}

/// Review Focus 3: a tab of another window is somebody working there too.
#[test]
fn every_window_counts() {
    let list = [listed("/r/app", None), listed("/r/b", None)];
    let mut there = seat(1, "/r/b", 10);
    there.window = Some(WindowHandle::new(gpui::WindowId::from(7)));
    assert_eq!(
        held(&placed(&list, &[there], &[])),
        [Held::Free, Held::Fuxx(vec![0])]
    );
}

#[test]
fn a_live_lock_of_no_tab_is_outside() {
    let list = [listed("/r/app", None), listed("/r/b", Some(SESSION))];
    let at = placed(&list, &[seat(1, "/r/app", 20)], &[proc(70, 1), proc(20, 1)]);
    assert_eq!(held(&at), [Held::Fuxx(vec![0]), Held::Outside]);
    // No process list (`ps` failed): alive is enough to say so.
    let at = place(&list, &[], &[], &|pid| pid == 70, &|p| p.to_path_buf());
    assert_eq!((&at[1].held, &at[1].lock), (&Held::Outside, &Lock::Live));
}

#[test]
fn a_dead_pid_is_gone() {
    let list = [listed("/r/app", None), listed("/r/b", Some(SESSION))];
    let at = placed(&list, &[], &[proc(20, 1)]);
    assert_eq!((&at[1].held, &at[1].lock), (&Held::Free, &Lock::Gone));
}

#[test]
fn a_reason_nobody_reads_is_unknown() {
    let list = [
        listed("/r/a", Some("on a USB disk")),
        listed("/r/b", Some("")),
        listed("/r/c", None),
    ];
    let locks: Vec<_> = placed(&list, &[], &[])
        .into_iter()
        .map(|p| p.lock)
        .collect();
    assert_eq!(
        locks,
        [
            Lock::Unknown("on a USB disk".into()),
            Lock::Unknown(String::new()),
            Lock::None
        ]
    );
}

#[test]
fn links_are_followed_before_matching() {
    let list = [listed("/private/r/app", None)];
    let real = |p: &Path| match p.strip_prefix("/r") {
        Ok(rest) => Path::new("/private/r").join(rest),
        Err(_) => p.to_path_buf(),
    };
    let at = place(&list, &[seat(1, "/r/app/src", 1)], &[], &|_| false, &real);
    assert_eq!(held(&at), [Held::Fuxx(vec![0])]);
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
