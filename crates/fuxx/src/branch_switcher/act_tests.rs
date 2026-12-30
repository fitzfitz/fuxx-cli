use fuxx_git::branch_list::Target;
use fuxx_git::worktrees::Listed;
use gpui::WindowHandle;

use super::*;
use crate::worktrees::Placement;

const AT: &str = "/r/.fuxx/worktrees/x";

fn row(mark: Behind) -> Row {
    Row {
        target: Target::Local("x".into()),
        label: "x".into(),
        mark,
        conflict: None,
        origin_section: false,
        subject: String::new(),
        date: 0,
        author: None,
        worktree: None,
    }
}

fn in_worktree() -> Row {
    Row {
        worktree: Some(AT.into()),
        conflict: Some(3),
        ..row(Behind::LocalOnly)
    }
}

fn seat(tab: u64, agent: Option<&'static str>, status: Status) -> Seat {
    Seat {
        window: None,
        tab: TabId(tab),
        agent,
        title: "t".into(),
        status,
        since: None,
        pid: None,
        folder: None,
        start: None,
        turns: Vec::new(),
    }
}

/// `x` is in main, and `there` is in its worktree.
fn facts(there: There) -> Facts {
    Facts {
        at: [(PathBuf::from(AT), there)].into(),
        base: Some(Base {
            name: "main".into(),
            refs: Vec::new(),
        }),
        merged: ["x".to_string(), "main".to_string()].into(),
        held: Some(HashSet::new()),
    }
}

fn said(row: &Row, facts: Option<&Facts>, seats: &[Seat]) -> String {
    mark(row, facts, seats).map_or(String::new(), |m| m.words(false))
}

#[test]
fn who_works_there_comes_first() {
    let here = facts(There::Here(0));
    let who = |agent, status| said(&in_worktree(), Some(&here), &[seat(1, agent, status)]);
    assert_eq!(who(Some("claude"), Status::Working), "Claude working");
    assert_eq!(who(Some("claude"), Status::Waiting), "Claude waits for you");
    assert_eq!(who(Some("codex"), Status::Done), "Codex done");
    assert_eq!(who(Some("codex"), Status::Idle), "Codex idle");
    assert_eq!(who(None, Status::Idle), "Terminal open");
    let nobody = |there| said(&in_worktree(), Some(&facts(there)), &[]);
    assert_eq!(nobody(There::Outside), "In use outside fuxx");
    assert_eq!(nobody(There::Free), "Worktree");
    assert_eq!(nobody(There::Making), "Worktree");
    assert_eq!(nobody(There::Missing), "worktree folder missing");
}

/// Each says itself before the next: files in the way, ahead and behind, in main, local only or gone.
#[test]
fn the_first_that_applies_is_the_mark() {
    let all = facts(There::Free);
    let ahead = Behind::Diverged {
        ahead: 2,
        behind: 1,
    };
    let mut in_way = row(ahead.clone());
    in_way.conflict = Some(3);
    assert_eq!(said(&in_way, Some(&all), &[]), "3 files in the way");
    in_way.conflict = Some(1);
    assert_eq!(said(&in_way, Some(&all), &[]), "1 file in the way");
    in_way.conflict = Some(0);
    assert_eq!(said(&in_way, Some(&all), &[]), "\u{2191}2 \u{2193}1");
    for mark in [Behind::LocalOnly, Behind::UpstreamGone, Behind::Even] {
        assert_eq!(said(&row(mark), Some(&all), &[]), "in main");
    }
    let other = Facts::default();
    assert_eq!(
        said(&row(Behind::LocalOnly), Some(&other), &[]),
        "local only"
    );
    let gone = row(Behind::UpstreamGone);
    assert_eq!(said(&gone, Some(&other), &[]), "gone from origin");
    assert_eq!(said(&row(Behind::Even), Some(&other), &[]), "");
}

#[test]
fn main_and_origin_s_are_not_in_main() {
    let all = facts(There::Free);
    let mut main = row(Behind::Even);
    main.target = Target::Local("main".into());
    assert_eq!(said(&main, Some(&all), &[]), "");
    let mut far = row(Behind::None);
    far.origin_section = true;
    assert_eq!(said(&far, Some(&all), &[]), "");
}

#[test]
fn before_the_look_only_what_the_read_says() {
    assert_eq!(said(&in_worktree(), None, &[]), "Worktree");
    assert_eq!(said(&row(Behind::LocalOnly), None, &[]), "local only");
}

#[test]
fn a_narrow_mark_keeps_what_matters() {
    let short = |m: Mark| m.words(true);
    assert_eq!(short(Mark::Who("Claude".into(), Status::Working)), "Claude");
    assert_eq!(short(Mark::InWay(3)), "3 in the way");
}

#[test]
fn what_enter_does() {
    let there = |t| act(&in_worktree(), Some(&facts(t)));
    assert_eq!(there(There::Here(4)), Act::GoTo(4));
    assert_eq!(there(There::Free), Act::OpenWith(AT.into()));
    assert_eq!(there(There::Outside), Act::OpenWith(AT.into()));
    assert_eq!(there(There::Missing), Act::Missing(AT.into()));
    assert_eq!(there(There::Making), Act::Making);
    assert_eq!(there(There::Nowhere), Act::Way, "as with no worktree");
    assert_eq!(act(&in_worktree(), None), Act::Wait, "not looked yet");
    let mut plain = row(Behind::Even);
    assert_eq!(act(&plain, None), Act::Ask);
    plain.conflict = Some(0);
    assert_eq!(act(&plain, None), Act::Ask);
    plain.conflict = Some(2);
    assert_eq!(act(&plain, None), Act::Way);
}

/// `/r` with `main` in it, and a worktree inside it with `linked`.
fn look(main: Held, linked: Held, lock: Lock, seats: Vec<Seat>) -> Look {
    let listed = |path: &str, main| Listed {
        path: path.into(),
        head: "1".into(),
        branch: None,
        main,
        lock: None,
    };
    let place = |held, lock| Placement {
        held,
        stepped: Vec::new(),
        lock,
    };
    Look {
        home: "/r".into(),
        listed: vec![listed("/r", true), listed(AT, false)],
        base: None,
        seats,
        places: vec![place(main, Lock::None), place(linked, lock)],
    }
}

#[test]
fn a_worktree_s_tabs_are_found_as_they_are_now() {
    let seats = vec![
        seat(1, None, Status::Idle),
        seat(2, Some("claude"), Status::Idle),
        seat(3, Some("codex"), Status::Waiting),
    ];
    let mut live: Vec<_> = seats.iter().cloned().map(Some).collect();
    let all = look(Held::Free, Held::Fuxx(vec![0, 1, 2]), Lock::None, seats);
    let at = PathBuf::from(AT);
    let who = |look: &Look, live: &[Option<Seat>], gone: &[&str]| {
        let gone = gone.iter().map(PathBuf::from).collect();
        there([&at].into_iter(), Some(look), live, &gone, &HashSet::new())[&at]
    };
    assert_eq!(who(&all, &live, &[]), There::Here(2), "it waits for you");
    live[2] = None;
    assert_eq!(who(&all, &live, &[]), There::Here(1), "before a terminal");
    live[1] = None;
    assert_eq!(who(&all, &live, &[]), There::Here(0));
    live[0] = None;
    assert_eq!(who(&all, &live, &[]), There::Free, "all closed since");
    assert_eq!(who(&all, &live, &[AT]), There::Missing);
    let outside = look(Held::Free, Held::Outside, Lock::Live, Vec::new());
    assert_eq!(who(&outside, &[], &[]), There::Outside);
    let mut making = outside.clone();
    making.listed.pop();
    making.places.pop();
    assert_eq!(who(&making, &[], &[]), There::Nowhere);
    let (nothing, made) = (HashSet::new(), HashSet::from([at.clone()]));
    let found = there([&at].into_iter(), Some(&making), &[], &nothing, &made);
    assert_eq!(found[&at], There::Making);
    let none = there([&at].into_iter(), None, &[], &nothing, &nothing);
    assert_eq!(none[&at], There::Free, "git gave no list");
}

#[test]
fn what_runs_here_and_not_in_a_worktree_inside() {
    let seats = vec![
        seat(1, Some("claude"), Status::Working),
        seat(2, Some("codex"), Status::Idle),
        seat(3, Some("claude"), Status::Idle),
        seat(4, None, Status::Idle),
        seat(5, None, Status::Idle),
        seat(6, Some("gemini"), Status::Working),
    ];
    let live: Vec<_> = seats.iter().cloned().map(Some).collect();
    let main = Held::Fuxx(vec![0, 1, 2, 3, 4]);
    let all = look(main, Held::Fuxx(vec![5]), Lock::None, seats);
    // Tab 3's terminal has Claude in it, 4's a dev server, 5's nothing, 6's is the worktree's.
    let programs = [(3, "\u{2733} fix"), (4, "vite"), (6, "gemini")];
    let programs = programs.map(|(tab, label)| (TabId(tab), label.to_string()));
    let runs = |at: &str, live: &[Option<Seat>]| runs_here(Path::new(at), &all, live, &programs);
    assert_eq!(
        runs("/r", &live),
        ["Claude", "Claude", "vite"],
        "an idle agent tab is no program running"
    );
    assert_eq!(runs(AT, &live).len(), 1);
    assert!(runs("/elsewhere", &live).is_empty());
    let mut gone = live.clone();
    gone[0] = None;
    assert_eq!(runs("/r", &gone), ["Claude", "vite"], "closed since");
}

/// Another window has a tab of the same number: its programs aren't this one's.
#[test]
fn a_program_is_of_its_own_window() {
    let mut other = seat(4, None, Status::Idle);
    other.window = Some(WindowHandle::new(1u64.into()));
    let live = [Some(other.clone())];
    let all = look(Held::Fuxx(vec![0]), Held::Free, Lock::None, vec![other]);
    let programs = [(TabId(4), "vite".to_string())];
    assert!(runs_here(Path::new("/r"), &all, &live, &programs).is_empty());
}
