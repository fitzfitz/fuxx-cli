use fuxx_agent::agent_activity::command_activity;
use fuxx_agent::agent_conversation::Conversation;
use fuxx_agent::providers::Event;
use gpui::WindowHandle;

use super::*;
use crate::worktrees_panel::seats::tests::seat;
use crate::worktrees_panel::steps::{Turn, turns as turns_of};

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
    placed_with(listed, seats, table, &|_| None)
}

/// The same, each process in the folder `cwd` says.
fn placed_with(
    listed: &[Listed],
    seats: &[Seat],
    table: &[Proc],
    cwd: &dyn Fn(u32) -> Option<PathBuf>,
) -> Vec<Placement> {
    let alive = |pid| table.iter().any(|p| p.pid == pid);
    let mac = Mac {
        table,
        alive: &alive,
        real: &|p| p.to_path_buf(),
        cwd,
    };
    place(listed, seats, &mac)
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
    let mac = Mac {
        table: &[],
        alive: &|pid| pid == 70,
        real: &|p| p.to_path_buf(),
        cwd: &|_| None,
    };
    let at = place(&list, &[], &mac);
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
    let mac = Mac {
        table: &[],
        alive: &|_| false,
        real: &real,
        cwd: &|_| None,
    };
    let at = place(&list, &[seat(1, "/r/app/src", 1)], &mac);
    assert_eq!(held(&at), [Held::Fuxx(vec![0])]);
}

/// Turns of work, the latest first; a path with `?` is only a guess.
fn turns(turns: &[&[&str]]) -> Vec<Turn> {
    let place = |p: &&str| Place {
        path: p.trim_end_matches('?').into(),
        sure: !p.ends_with('?'),
    };
    turns
        .iter()
        .map(|t| t.iter().map(place).collect())
        .collect()
}

fn worked(tab: u64, folder: &str, status: Status, at: &[&[&str]]) -> Seat {
    Seat {
        status,
        turns: turns(at),
        ..seat(tab, folder, 70)
    }
}

/// Your report, 2026-12-29: an agent that made a worktree and works in it by `cd` was in the main folder alone.
#[test]
fn an_agent_is_where_its_steps_work() {
    let list = [
        listed("/r/app", None),
        listed("/r/app/.worktrees/b", None),
        listed("/r/c", None),
    ];
    let at = |turns: &[&[&str]]| {
        let placed = placed(&list, &[worked(1, "/r/app", Status::Done, turns)], &[]);
        let here = |p: &Placement| p.held != Held::Free;
        let here: Vec<bool> = placed.iter().map(here).collect();
        [here[0], here[1], here[2]]
    };
    let b = "/r/app/.worktrees/b/src";
    assert_eq!(at(&[&[b]]), [false, true, false]);
    // Subagents in two.
    assert_eq!(at(&[&[b, "/r/c"]]), [false, true, true]);
    // The main folder too, when a step names it in full; not on a guess.
    assert_eq!(at(&[&[b, "/r/app/docs"]]), [true, true, false]);
    assert_eq!(at(&[&[b, "/r/app/docs?"]]), [false, true, false]);
    assert_eq!(at(&[&["/r/app/.worktrees/b?"]]), [false, true, false]);
    // The latest turn that worked in the project counts, not one that worked in none of it.
    assert_eq!(at(&[&["/r/c"], &[b]]), [false, false, true]);
    assert_eq!(at(&[&["/r/app/docs"], &[b]]), [true, false, false]);
    assert_eq!(
        at(&[&["/tmp/x"], &["/r/app/x?"], &[b]]),
        [false, true, false]
    );
    assert_eq!(at(&[]), [true, false, false]);
}

/// While a turn runs, where the one before it worked is not given up yet.
#[test]
fn a_running_turn_keeps_the_last_one_s_worktree() {
    let list = [listed("/r/app", None), listed("/r/b", None)];
    let turns: &[&[&str]] = &[&["/r/app/docs"], &["/r/b"]];
    for (status, there) in [
        (Status::Working, true),
        (Status::Waiting, true),
        (Status::Done, false),
        (Status::Idle, false),
    ] {
        let at = placed(&list, &[worked(1, "/r/app", status, turns)], &[]);
        assert_eq!(at[1].held != Held::Free, there, "{status:?}");
    }
}

/// A tab whose own folder is a worktree stays in it wherever its agent works: its process is there.
#[test]
fn a_tab_never_leaves_its_own_worktree() {
    let list = [
        listed("/r/app", None),
        listed("/r/b", None),
        listed("/r/c", None),
    ];
    let at = placed(&list, &[worked(1, "/r/b", Status::Done, &[&["/r/c"]])], &[]);
    let there = Held::Fuxx(vec![0]);
    assert_eq!(held(&at), [Held::Free, there.clone(), there]);
    // There by its folder in one, by its steps alone in the other.
    assert!(at[1].stepped.is_empty());
    assert_eq!(at[2].stepped, [0]);
}

/// A program a tab started (a build, a dev server) works where it runs; the tab stays where it was.
#[test]
fn a_program_of_a_tab_works_where_it_runs() {
    let list = [listed("/r/app", None), listed("/r/b", None)];
    let table = [proc(10, 1), proc(60, 10), proc(61, 60)];
    let cwd = |pid| (pid == 61).then(|| PathBuf::from("/r/b/src"));
    let at = placed_with(&list, &[seat(1, "/r/app", 10)], &table, &cwd);
    let there = Held::Fuxx(vec![0]);
    assert_eq!(held(&at), [there.clone(), there]);
    assert!(at[1].stepped.is_empty());
    // An agent's helpers, which stand in the main folder, don't bring it back there.
    let agent = worked(1, "/r/app", Status::Done, &[&["/r/b"]]);
    let table = [proc(70, 1), proc(71, 70)];
    let at = placed_with(&list, &[agent], &table, &|_| Some("/r/app".into()));
    assert_eq!(held(&at), [Held::Free, Held::Fuxx(vec![0])]);
}

/// Who has done its work there no longer stands in a delete's way.
#[test]
fn only_a_tab_at_work_there_is_in_the_way() {
    let list = [listed("/r/app", None), listed("/r/b", None)];
    for (status, busy) in [
        (Status::Working, true),
        (Status::Waiting, true),
        (Status::Done, false),
        (Status::Idle, false),
    ] {
        let seats = [worked(1, "/r/app", status, &[&["/r/b"]])];
        let at = placed(&list, &seats, &[]);
        assert_eq!(at[1].busy(|n| Some(seats[n].status)), busy, "{status:?}");
        // Its folder is there: in the way, whatever it does.
        let seats = [worked(1, "/r/b", status, &[])];
        assert!(placed(&list, &seats, &[])[1].busy(|n| Some(seats[n].status)));
        // Closed since.
        assert!(!at[1].busy(|_| None));
    }
}

/// From the steps of a chat to the row: it makes a worktree, copies a file to its root, and is there.
#[test]
fn a_chat_that_makes_a_worktree_is_in_it() {
    let list = [listed("/r/app", None), listed("/r/b", None)];
    for command in ["git worktree add ../b", "cp /tmp/x.toml /r/b"] {
        let mut chat = Conversation::new();
        chat.apply(Event::ToolStarted {
            id: "t".into(),
            name: "Bash".into(),
            summary: command.into(),
            parent: None,
            detail: None,
            writes: Vec::new(),
            texts: Vec::new(),
        });
        chat.apply(Event::Activity {
            id: "t".into(),
            activity: command_activity(command, None).0,
        });
        let mut agent = seat(1, "/r/app", 70);
        agent.status = Status::Working;
        agent.turns = turns_of(chat.items(), 0, Path::new("/r/app"), None);
        let at = placed(&list, &[agent], &[]);
        assert_eq!(at[1].held, Held::Fuxx(vec![0]), "{command}");
        assert_eq!(at[1].stepped, [0], "{command}");
    }
}
