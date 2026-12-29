use std::path::Path;
use std::time::{Duration, Instant};

use fuxx_git::worktrees::{Base, Lock};
use fuxx_term::status::Status;
use fuxx_workspace::model::TabId;

use super::*;
use crate::right_sidebar::REFRESH;
use crate::worktrees_panel::place::{Held, Placement};
use crate::worktrees_panel::rows::{Known, State, Tile};
use crate::worktrees_panel::seats::Seat;

const GB: u64 = 1_000_000_000;

fn listed(path: &str, main: bool) -> Listed {
    Listed {
        path: path.into(),
        head: "0123456789abcdef".into(),
        branch: Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into()),
        main,
        lock: None,
    }
}

fn row(path: &str, verdict: Verdict) -> Row {
    let at = listed(path, verdict == Verdict::Blocked(Block::Main));
    Row {
        path: path.into(),
        name: at.branch.unwrap(),
        main: at.main,
        tile: Tile::Free,
        state: State::Idle,
        facts: String::new(),
        added: 0,
        removed: 0,
        verdict,
        seats: Vec::new(),
        busy: false,
        last: None,
        deleting: false,
    }
}

fn goes(branch: Branch) -> Verdict {
    Verdict::Goes { branch, sure: true }
}

fn words(verdict: Verdict, size: Option<u64>) -> (Words, bool) {
    let asked = listed("/r/a", false);
    match question(asked, &row("/r/a", verdict), Some("master"), size) {
        Question::Delete { words, go, .. } => (words, go),
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_goes_is_said() {
    let folder = "The folder goes (8.1 GB), with files git ignores such as target and .env.";
    for (branch, more) in [
        (Branch::Goes, " Its branch goes too: master has all of it."),
        (
            Branch::Stays(3),
            " Its branch stays: it has 3 commits master doesn't.",
        ),
        (
            Branch::Stays(1),
            " Its branch stays: it has 1 commit master doesn't.",
        ),
        (Branch::Kept, " Its branch stays."),
        (Branch::None, ""),
    ] {
        let (words, go) = words(goes(branch), Some(8_100_000_000));
        assert_eq!(words.title, "Delete a?");
        assert_eq!(words.body, format!("{folder}{more}"));
        assert!(go);
        assert_eq!(words.way, None);
    }
    let (words, _) = words(goes(Branch::None), None);
    assert_eq!(
        words.body,
        "The folder goes, with files git ignores such as target and .env."
    );
}

#[test]
fn what_stands_in_the_way_is_said() {
    let blocked = |block| {
        let (words, go) = words(Verdict::Blocked(block), Some(GB));
        assert!(!go, "{words:?}");
        (words.title, words.body, words.way)
    };
    assert_eq!(
        blocked(Block::Files(6)),
        (
            "a has 6 files not committed".into(),
            "Commit or revert them first. fuxx never deletes work that is nowhere else.".into(),
            Some(Way::Changes)
        )
    );
    let (title, body, _) = blocked(Block::Files(1));
    assert_eq!(title, "a has 1 file not committed");
    assert!(body.starts_with("Commit or revert it first."));

    let (title, _, way) = blocked(Block::Used);
    assert_eq!((title.as_str(), way), ("a is in use", Some(Way::Tab)));
    let (title, body, way) = blocked(Block::Locked("on a drive I unplug".into()));
    assert_eq!((title.as_str(), way), ("a is locked", None));
    assert!(
        body.contains("\u{201c}on a drive I unplug\u{201d}"),
        "{body}"
    );
    assert!(!blocked(Block::Locked(String::new())).1.contains('\u{201c}'));
    let (title, body, _) = blocked(Block::Inside(1));
    assert_eq!(title, "a has a worktree inside it");
    assert_eq!(
        body,
        "It would go too, with its work. Delete that one first."
    );
    assert_eq!(blocked(Block::Inside(2)).0, "a has 2 worktrees inside it");
    let (title, body, _) = blocked(Block::Paused("a rebase"));
    assert_eq!(title, "a is in the middle of a rebase");
    assert!(body.starts_with("Finish or abort it first."), "{body}");
    let (title, body, _) = blocked(Block::Hidden(2));
    assert_eq!(title, "a has 2 files git was told to overlook");
    assert!(body.starts_with("git doesn't say whether they changed."));
    assert_eq!(blocked(Block::Orphans).0, "a has commits no branch has");
    assert_eq!(blocked(Block::Unread).0, "a can't be read");
    assert_eq!(blocked(Block::Main).0, "a is the main folder");
}

fn section(used: bool, rows: Vec<Row>) -> Section {
    Section { used, rows }
}

#[test]
fn clean_up_takes_only_nothing_to_lose() {
    let sections = [
        section(
            true,
            vec![
                row("/r/app", Verdict::Blocked(Block::Main)),
                row("/r/used", Verdict::Blocked(Block::Used)),
            ],
        ),
        section(
            false,
            vec![
                row("/r/done", goes(Branch::Goes)),
                row("/r/master", goes(Branch::Kept)),
                row("/r/ahead", goes(Branch::Stays(2))),
                row("/r/files", Verdict::Blocked(Block::Files(2))),
                row("/r/unread", Verdict::Blocked(Block::Unread)),
                Row {
                    deleting: true,
                    ..row("/r/going", goes(Branch::Goes))
                },
            ],
        ),
    ];
    let paths = |q: Option<Question>| match q {
        Some(Question::CleanUp { at, kept }) => (at, kept),
        other => panic!("{other:?}"),
    };
    let rows = sections.iter().flat_map(|s| &s.rows);
    let all: Vec<Listed> = rows
        .map(|r| listed(&r.path.to_string_lossy(), r.main))
        .collect();
    let (at, kept) = paths(clean_up(&sections, &all));
    assert_eq!(at, [listed("/r/done", false), listed("/r/master", false)]);
    // Not the main folder, which is no worktree to clean, nor one already on its way out.
    assert_eq!(kept, 4);
    assert_eq!(clean_up(&sections[..1], &all), None, "no button");
}

#[test]
fn clean_up_counts_in_words() {
    assert_eq!(clean_up_words(1, 0), ("Clean up 1 worktree?".into(), None));
    let kept = |n| clean_up_words(3, n).1.unwrap();
    assert_eq!(clean_up_words(3, 0).0, "Clean up 3 worktrees?");
    assert_eq!(kept(3), "Kept: 3 in use or with work of their own.");
    assert_eq!(kept(1), "Kept: 1 in use or with work of its own.");
}

/// The panel at `/r/app` with `/r/a`, `/r/b` and `/r/c`, each clean and free.
fn panel() -> WorktreesPanel {
    let mut panel = WorktreesPanel::new();
    panel.follow(Path::new("/r/app"));
    let pass = panel.begin(Instant::now(), Vec::new()).unwrap();
    panel.list(pass, known(&["/r/app", "/r/a", "/r/b", "/r/c"]));
    panel.end(pass, true, Duration::ZERO);
    panel
}

fn known(paths: &[&str]) -> Known {
    let free = Placement::free();
    Known {
        home: "/r/app".into(),
        listed: paths.iter().map(|p| listed(p, *p == "/r/app")).collect(),
        places: vec![free; paths.len()],
        base: Some(Base {
            name: "master".into(),
            refs: Vec::new(),
        }),
        ..Known::default()
    }
}

fn ask(panel: &mut WorktreesPanel, path: &str) {
    panel.question = Some(question(
        listed(path, false),
        &row(path, goes(Branch::Goes)),
        Some("master"),
        None,
    ));
}

fn title(panel: &WorktreesPanel) -> Option<String> {
    match panel.question.as_ref()? {
        Question::Delete { words, .. } | Question::Refused { words, .. } => {
            Some(words.title.clone())
        }
        Question::CleanUp { at, kept } => Some(clean_up_words(at.len(), *kept).0),
    }
}

#[test]
fn a_question_falls_with_its_row() {
    let mut panel = panel();
    ask(&mut panel, "/r/a");
    let pass = panel.begin(Instant::now() + REFRESH, Vec::new()).unwrap();
    panel.list(pass, known(&["/r/app", "/r/a", "/r/b"]));
    assert!(panel.question.is_some());
    panel.list(pass, known(&["/r/app", "/r/b"]));
    assert_eq!(panel.question, None);

    // Of several, those that are left.
    panel.question = Some(Question::CleanUp {
        at: vec![listed("/r/a", false), listed("/r/b", false)],
        kept: 0,
    });
    panel.list(pass, known(&["/r/app", "/r/b"]));
    assert_eq!(title(&panel).as_deref(), Some("Clean up 1 worktree?"));

    ask(&mut panel, "/r/b");
    panel.follow(Path::new("/other"));
    assert_eq!(panel.question, None, "another project's");
}

/// A tab opened there between the question and the click: nothing goes, and the question says why.
#[test]
fn a_tab_opened_meanwhile_blocks() {
    let mut now = known(&["/r/app", "/r/a"]);
    let at = now.listed[1].clone();
    assert_eq!(live(&now, &at, false), (false, Lock::None));
    now.places[1].held = Held::Fuxx(vec![0]);
    assert_eq!(live(&now, &at, false), (true, Lock::None));
    // One it can't place is taken for used.
    assert!(live(&now, &listed("/r/new", false), false).0);

    let mut panel = panel();
    panel.queue([listed("/r/a", false)], Branch::Goes, false);
    let job = panel.next_job().unwrap();
    panel.ended(&job, Err(Refused::Blocked(Block::Used)));
    assert_eq!(title(&panel).as_deref(), Some("a is in use"));
    assert!(!panel.deleting.contains(Path::new("/r/a")));
    assert_eq!(panel.listed().count(), 4, "its row stays");
}

/// An agent that worked there and is done: Delete asks and says who; Clean up leaves it, at the click too.
#[test]
fn where_an_agent_worked_last_is_asked_about_and_not_cleaned_up() {
    let mut worked = row("/r/a", goes(Branch::Goes));
    worked.seats = vec![0];
    worked.last = Some("Claude worked here last, 14m ago.".into());
    assert!(!cleanable(&worked));
    match question(listed("/r/a", false), &worked, Some("master"), None) {
        Question::Delete { words, go, .. } => {
            assert!(go);
            let first = words.body.lines().next();
            assert_eq!(first, Some("Claude worked here last, 14m ago."));
            assert_eq!(words.body.lines().count(), 2);
        }
        other => panic!("{other:?}"),
    }

    let mut now = known(&["/r/app", "/r/a"]);
    let at = now.listed[1].clone();
    now.places[1].held = Held::Fuxx(vec![0]);
    now.places[1].stepped = vec![0];
    now.seats = vec![seat(Status::Done)];
    assert!(!live(&now, &at, false).0);
    assert!(live(&now, &at, true).0, "Clean up's");
    now.seats = vec![seat(Status::Working)];
    assert!(live(&now, &at, false).0, "it went on meanwhile");
}

fn seat(status: Status) -> Seat {
    Seat {
        window: None,
        tab: TabId(1),
        agent: Some("claude"),
        title: "t".into(),
        status,
        since: None,
        pid: None,
        folder: None,
        start: None,
        turns: Vec::new(),
    }
}

/// One that takes minutes: the others can still be opened, folded, asked about and queued; its own row offers nothing.
#[test]
fn a_long_delete_holds_nothing_up() {
    let mut panel = panel();
    ask(&mut panel, "/r/a");
    panel.go();
    assert_eq!(panel.question, None, "answered");
    let job = panel.next_job().unwrap();
    assert_eq!(job.asked.path, Path::new("/r/a"));

    panel.toggle_row(Path::new("/r/b"));
    panel.toggle_section(true);
    ask(&mut panel, "/r/b");
    panel.queue([listed("/r/b", false)], Branch::Goes, false);
    assert!(panel.next_job().is_none(), "one at a time");
    assert!(panel.deleting.contains(Path::new("/r/b")));
    panel.queue([listed("/r/a", false)], Branch::Goes, false);
    ask(&mut panel, "/r/c");

    let late = panel.begin(Instant::now() + REFRESH, Vec::new()).unwrap();
    panel.ended(&job, Ok(Branch::Goes));
    assert!(panel.listed().all(|l| l.path != Path::new("/r/a")));
    // A pass that began before it went can't bring its row back.
    assert!(!panel.list(late, known(&["/r/app", "/r/a", "/r/b", "/r/c"])));
    assert_eq!(title(&panel).as_deref(), Some("Delete c?"), "left alone");

    let next = panel.next_job().unwrap();
    assert_eq!(next.asked.path, Path::new("/r/b"));
    panel.ended(&next, Ok(Branch::Goes));
    assert!(panel.next_job().is_none(), "/r/a was asked once");
}

#[test]
fn clean_up_goes_on_past_a_refusal() {
    let mut panel = panel();
    let all = ["/r/a", "/r/b", "/r/c"].map(|p| listed(p, false));
    panel.queue(all, Branch::Goes, true);
    let first = panel.next_job().unwrap();
    panel.ended(&first, Ok(Branch::Goes));
    let second = panel.next_job().unwrap();
    panel.ended(&second, Err(Refused::Blocked(Block::Files(1))));
    assert_eq!(panel.question, None, "said once all are done");
    let third = panel.next_job().unwrap();
    panel.ended(&third, Err(Refused::Git("Permission denied".into())));
    let Some(Question::Refused { words, .. }) = &panel.question else {
        panic!("{:?}", panel.question)
    };
    assert_eq!(words.title, "2 worktrees stay");
    assert_eq!(
        words.body,
        "b has 1 file not committed.\nc: Permission denied"
    );
}

/// git's own line is shown as it is.
#[test]
fn what_git_refuses_is_said_in_its_words() {
    let mut panel = panel();
    panel.queue([listed("/r/a", false)], Branch::Goes, false);
    let job = panel.next_job().unwrap();
    panel.ended(&job, Err(Refused::Git("Permission denied".into())));
    let Some(Question::Refused { words, .. }) = &panel.question else {
        panic!("{:?}", panel.question)
    };
    assert_eq!(words.title, "a wasn't deleted");
    assert_eq!(words.body, "Permission denied");
}

/// Another project is shown by the time it ends: nothing of it is said there.
#[test]
fn a_delete_that_ends_under_another_project_is_quiet() {
    let mut panel = panel();
    panel.queue(
        [listed("/r/a", false), listed("/r/b", false)],
        Branch::Goes,
        true,
    );
    let job = panel.next_job().unwrap();
    panel.follow(Path::new("/other"));
    panel.ended(&job, Err(Refused::Blocked(Block::Used)));
    assert_eq!(panel.question, None);
    let next = panel.next_job().unwrap();
    assert_eq!(next.project, Path::new("/r/app"), "the rest still goes");
}

/// A commit made there after the question: it is read, then asked about anew, once no other question stands.
#[test]
fn one_that_changed_is_asked_about_anew() {
    let mut panel = panel();
    ask(&mut panel, "/r/a");
    panel.go();
    let job = panel.next_job().unwrap();
    ask(&mut panel, "/r/b");
    panel.ended(&job, Err(Refused::Changed));
    let a = Path::new("/r/a");
    assert!(!panel.asks_again(a), "not over the one being read");
    panel.question = None;
    assert!(!panel.asks_again(Path::new("/r/b")));
    assert!(panel.asks_again(a));
    panel.ask(&row("/r/a", goes(Branch::Stays(1))));
    assert_eq!(title(&panel).as_deref(), Some("Delete a?"));
    panel.question = None;
    assert!(!panel.asks_again(a), "asked once");
}

/// Only an offered Delete deletes; Clean up's takes all it named.
#[test]
fn what_stands_in_the_way_deletes_nothing() {
    let mut panel = panel();
    panel.ask(&row("/r/a", Verdict::Blocked(Block::Files(2))));
    panel.go();
    assert!(panel.next_job().is_none());
    assert!(panel.question.is_some());

    panel.question = Some(Question::CleanUp {
        at: vec![listed("/r/a", false), listed("/r/b", false)],
        kept: 1,
    });
    panel.go();
    assert_eq!(panel.deleting.len(), 2);
    assert!(panel.next_job().unwrap().many);
}

#[test]
fn show_the_changes_opens_the_row() {
    let mut panel = panel();
    panel.toggle_section(false);
    panel.ask(&row("/r/a", Verdict::Blocked(Block::Files(9))));
    panel.show_files(Path::new("/r/a"));
    assert_eq!(panel.question, None);
    assert!(panel.opened(Path::new("/r/a")) && panel.whole.files);
    assert!(!panel.folded(false), "its section too");
}

/// What the question said of the branch goes with the delete; Clean up said nothing of any.
#[test]
fn what_was_said_of_the_branch_goes_along() {
    let mut panel = panel();
    panel.ask(&row("/r/a", goes(Branch::Stays(3))));
    panel.go();
    assert_eq!(panel.next_job().unwrap().said, Branch::Stays(3));
    panel.at_work = false;
    panel.question = Some(Question::CleanUp {
        at: vec![listed("/r/b", false)],
        kept: 0,
    });
    panel.go();
    assert_eq!(panel.next_job().unwrap().said, Branch::Goes);
}

/// git stopped in the middle: its row is gone, and the folder that is left can be found.
#[test]
fn one_half_deleted_says_where_the_rest_is() {
    let mut panel = panel();
    let partly = || Err(Refused::Partly("Permission denied".into()));
    panel.queue([listed("/r/a", false)], Branch::Goes, false);
    let job = panel.next_job().unwrap();
    panel.ended(&job, partly());
    assert_eq!(panel.listed().count(), 3);
    let Some(Question::Refused { words, left }) = &panel.question else {
        panic!("{:?}", panel.question)
    };
    assert_eq!(words.title, "a was only partly deleted");
    assert_eq!(
        words.body,
        "Permission denied\nWhat is left is in /r/a. Its branch stays."
    );
    assert_eq!(left.as_deref(), Some(Path::new("/r/a")));

    panel.queue([listed("/r/b", false)], Branch::Goes, true);
    let job = panel.next_job().unwrap();
    panel.ended(&job, partly());
    let Some(Question::Refused { words, .. }) = &panel.question else {
        panic!("{:?}", panel.question)
    };
    assert_eq!(words.body, "b was only partly deleted: /r/b");
}
