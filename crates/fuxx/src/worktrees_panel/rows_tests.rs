use std::time::Duration;

use fuxx_git::status::{Change, ChangeList, Counts, Mark};
use fuxx_git::worktrees::{Block, Branch, Line};
use fuxx_workspace::model::TabId;
use gpui::SharedString;

use super::*;
use crate::worktrees::Held;

const MB: u64 = 1024 * 1024;

fn listed(path: &str, branch: &str, main: bool) -> Listed {
    Listed {
        path: path.into(),
        head: "0123456789abcdef0123456789abcdef01234567".into(),
        branch: (!branch.is_empty()).then(|| branch.into()),
        main,
        lock: None,
    }
}

fn change(path: &str, staged: bool, added: u32) -> Change {
    Change {
        path: path.into(),
        mark: Mark::Modified,
        counts: Counts::Lines { added, removed: 1 },
        folder: false,
        staged,
        untracked: false,
    }
}

fn holds(files: usize, ahead: u32) -> Holds {
    Holds {
        changes: ChangeList {
            entries: (0..files)
                .map(|n| change(&format!("f{n}"), false, 10))
                .collect(),
            more: 0,
            counts_failed: false,
        },
        ahead: Some(ahead),
        commits: vec![
            Line {
                hash: "c0de551".into(),
                subject: "feat: x".into(),
            };
            ahead.min(20) as usize
        ],
        orphans: false,
        paused: None,
        touched: None,
    }
}

struct Pass {
    known: Known,
    sizes: HashMap<PathBuf, u64>,
    deleting: HashSet<PathBuf>,
    now: Instant,
}

impl Pass {
    /// `/r/app` (main, on `master`) and what `more` adds, nobody anywhere.
    fn new(more: Vec<Listed>) -> Self {
        let mut listed = vec![listed("/r/app", "master", true)];
        listed.extend(more);
        let places = listed.iter().map(|_| Placement::free()).collect();
        Self {
            known: Known {
                home: "/r/app".into(),
                listed,
                base: Some(Base {
                    name: "master".into(),
                    refs: vec!["refs/heads/master".into()],
                }),
                seats: Vec::new(),
                places,
                holds: HashMap::new(),
            },
            sizes: HashMap::new(),
            deleting: HashSet::new(),
            now: Instant::now(),
        }
    }

    fn one(holds: Holds) -> Self {
        let mut pass = Self::new(vec![listed("/r/a", "a", false)]);
        pass.known.holds.insert("/r/a".into(), Some(holds));
        pass
    }

    /// A tab of `agent` with `status` for `ago` in the listed folder `at`.
    fn seat(&mut self, at: usize, agent: Option<&'static str>, status: Status, ago: u64) {
        let n = self.known.seats.len();
        self.known.seats.push(Seat {
            window: None,
            tab: TabId(n as u64 + 1),
            agent,
            title: SharedString::from("Fix it"),
            status,
            since: Some(self.now - Duration::from_secs(ago)),
            pid: None,
            folder: None,
            start: None,
            turns: Vec::new(),
        });
        match &mut self.known.places[at].held {
            Held::Fuxx(seats) => seats.push(n),
            held => *held = Held::Fuxx(vec![n]),
        }
    }

    fn sections(&self) -> Vec<Section> {
        let live: Vec<Option<Seat>> = self.known.seats.iter().cloned().map(Some).collect();
        self.sections_with(&live)
    }

    fn sections_with(&self, live: &[Option<Seat>]) -> Vec<Section> {
        sections(&Seen {
            known: &self.known,
            live,
            sizes: &self.sizes,
            deleting: &self.deleting,
            now: self.now,
            wall: SystemTime::UNIX_EPOCH + Duration::from_secs(10 * 86_400),
        })
    }

    /// `/r/a`'s row.
    fn row(&self) -> Row {
        let sections = self.sections();
        let mut rows = sections.into_iter().flat_map(|s| s.rows);
        rows.find(|r| r.path == Path::new("/r/a")).unwrap()
    }
}

#[test]
fn an_agent_s_state_is_said() {
    for (status, ago, words) in [
        (Status::Working, 120, "Working 2m"),
        (Status::Waiting, 5, "Waits for you"),
        (Status::Done, 14 * 60, "Done 14m ago"),
        (Status::Idle, 5, "Idle"),
    ] {
        let mut pass = Pass::one(holds(7, 4));
        pass.seat(1, Some("codex"), status, ago);
        let row = pass.row();
        assert_eq!(row.state.words(), words);
        assert_eq!(row.facts, "7 files \u{b7} 4 commits");
        assert_eq!(row.tile, Tile::Agent("codex", status));
        assert_eq!(row.verdict, Verdict::Blocked(Block::Used));
    }
}

#[test]
fn a_terminal_and_a_stranger_are_said() {
    let mut pass = Pass::one(holds(0, 0));
    pass.seat(1, None, Status::Working, 1);
    assert_eq!(pass.row().state.words(), "Terminal open");
    assert_eq!(pass.row().tile, Tile::Terminal(Status::Working));

    let mut pass = Pass::one(holds(0, 0));
    pass.known.listed[1].lock = Some("claude session a (pid 7)".into());
    pass.known.places[1] = Placement {
        held: Held::Outside,
        stepped: Vec::new(),
        lock: Lock::Live,
    };
    assert_eq!(pass.row().state.words(), "In use outside fuxx");
    assert_eq!(pass.sections()[0].rows.len(), 1);
    assert!(pass.sections()[0].used);
}

/// An agent there by its steps alone: in use, and in a delete's way only while it is at work.
#[test]
fn an_agent_done_with_its_work_there_lets_it_go() {
    let stepped = |status, ago| {
        let mut pass = Pass::one(holds(0, 0));
        pass.seat(1, Some("claude"), status, ago);
        pass.known.places[1].stepped = vec![0];
        assert!(pass.sections()[0].rows.iter().any(|r| r.name == "a"));
        pass.row()
    };
    for (status, last) in [
        (Status::Done, "Claude worked here last, 14m ago."),
        (Status::Idle, "Claude worked here last."),
    ] {
        let row = stepped(status, 14 * 60);
        assert!(matches!(row.verdict, Verdict::Goes { .. }), "{status:?}");
        assert!(row.may_be_asked());
        assert_eq!(row.last.as_deref(), Some(last));
        assert_eq!(row.tile, Tile::Agent("claude", status));
    }
    for status in [Status::Working, Status::Waiting] {
        let row = stepped(status, 1);
        assert_eq!(row.verdict, Verdict::Blocked(Block::Used), "{status:?}");
        assert!(!row.may_be_asked());
        assert_eq!(row.last, None);
    }
    // Its folder is there, or it is somebody else's: never asked about.
    let mut pass = Pass::one(holds(0, 0));
    pass.seat(1, Some("claude"), Status::Done, 60);
    assert!(!pass.row().may_be_asked());
    assert_eq!(pass.row().last, None);
    pass.known.places[1].held = Held::Outside;
    pass.known.places[1].lock = Lock::Live;
    assert!(!pass.row().may_be_asked());
}

/// The most urgent agent speaks for the folder; a terminal beside it doesn't, whatever it does.
#[test]
fn an_agent_speaks_before_a_terminal() {
    let mut pass = Pass::one(holds(0, 0));
    pass.seat(1, None, Status::Waiting, 1);
    pass.seat(1, Some("claude"), Status::Done, 60);
    pass.seat(1, Some("codex"), Status::Working, 60);
    let row = pass.row();
    assert_eq!(row.tile, Tile::Agent("codex", Status::Working));
    assert_eq!(row.seats, [2, 1, 0]);
}

#[test]
fn what_nobody_uses_says_what_it_holds() {
    let facts = |files, ahead| Pass::one(holds(files, ahead)).row().facts;
    assert_eq!(facts(1, 0), "1 file");
    assert_eq!(facts(0, 2), "2 commits");
    assert_eq!(facts(1, 1), "1 file \u{b7} 1 commit");

    let mut pass = Pass::one(holds(6, 3));
    let day = Duration::from_secs(86_400);
    let held = pass.known.holds.get_mut(Path::new("/r/a")).unwrap();
    held.as_mut().unwrap().touched = Some(SystemTime::UNIX_EPOCH + day * 5);
    assert_eq!(pass.row().state.words(), "5 d ago");
    assert_eq!((pass.row().added, pass.row().removed), (60, 6));
}

#[test]
fn nothing_to_lose_says_its_size() {
    let mut pass = Pass::one(holds(0, 0));
    let row = pass.row();
    assert_eq!(row.state.words(), "Nothing to lose");
    assert_eq!(row.facts, "", "no size yet: nothing there, never 0");
    assert!(matches!(
        row.verdict,
        Verdict::Goes {
            branch: Branch::Goes,
            ..
        }
    ));
    pass.sizes.insert("/r/a".into(), 8 * MB);
    assert_eq!(
        pass.row().facts,
        fuxx_base::temp_files::model::size_label(8 * MB)
    );
}

#[test]
fn not_read_yet_is_dots() {
    let mut pass = Pass::new(vec![listed("/r/a", "a", false)]);
    assert_eq!(pass.row().facts, "\u{2026}");
    assert_eq!(pass.row().verdict, Verdict::Blocked(Block::Unread));
    // git failed on it.
    pass.known.holds.insert("/r/a".into(), None);
    assert_eq!(pass.row().facts, "\u{2026}");
}

#[test]
fn the_main_folder_leads() {
    let mut pass = Pass::new(vec![
        listed("/r/a", "a", false),
        listed("/r/b", "b", false),
        listed("/r/c", "c", false),
    ]);
    // git lists the main folder first whatever else; a section keeps that order.
    pass.seat(2, Some("claude"), Status::Waiting, 1);
    pass.seat(0, Some("claude"), Status::Idle, 1);
    let names = |s: &Section| s.rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    let sections = pass.sections();
    assert_eq!(names(&sections[0]), ["master", "b"]);
    assert_eq!(names(&sections[1]), ["a", "c"]);
    assert!(sections[0].rows[0].main);
    assert_eq!(sections[0].rows[0].verdict, Verdict::Blocked(Block::Main));
}

#[test]
fn a_detached_one_is_named_by_its_commit() {
    let pass = Pass::new(vec![listed("/r/a", "", false)]);
    assert_eq!(pass.row().name, "0123456");
}

#[test]
fn an_empty_section_is_left_out() {
    let pass = Pass::one(holds(0, 0));
    let sections = pass.sections();
    assert_eq!(sections.len(), 1);
    assert!(!sections[0].used);
}

/// A tab closed since the last pass is nobody there any more.
#[test]
fn a_closed_tab_leaves_its_row() {
    let mut pass = Pass::one(holds(0, 0));
    pass.seat(1, Some("claude"), Status::Idle, 1);
    let sections = pass.sections_with(&[None]);
    assert_eq!(sections.len(), 1);
    assert!(!sections[0].used);
    assert_eq!(sections[0].rows[1].tile, Tile::Free);
    assert!(
        sections[0].rows[1].seats.is_empty(),
        "nor a line of its own"
    );
}

#[test]
fn one_being_deleted_says_so() {
    let mut pass = Pass::one(holds(0, 0));
    pass.deleting.insert("/r/a".into());
    assert_eq!(pass.row().state.words(), "Deleting\u{2026}");
    assert!(pass.row().deleting);
}

/// A branch two worktrees have is kept, whichever goes.
#[test]
fn a_shared_branch_is_seen() {
    let mut pass = Pass::new(vec![listed("/r/a", "x", false), listed("/r/b", "x", false)]);
    pass.known.holds.insert("/r/a".into(), Some(holds(0, 0)));
    assert!(matches!(
        pass.row().verdict,
        Verdict::Goes {
            branch: Branch::Kept,
            ..
        }
    ));
}

#[test]
fn a_file_staged_and_edited_again_is_one_line() {
    let mut held = holds(0, 0);
    held.changes.entries = vec![
        change("a.rs", true, 2),
        change("a.rs", false, 3),
        change("b.rs", false, 1),
    ];
    let files = files(&held);
    assert_eq!(files.len(), 2);
    assert_eq!(
        files[0].counts,
        Counts::Lines {
            added: 5,
            removed: 2
        }
    );
}

/// Its folder deleted outside fuxx: git no longer lists it, and what is still remembered of it makes no row.
#[test]
fn a_folder_deleted_outside_drops_its_row() {
    let mut pass = Pass::one(holds(2, 0));
    pass.sizes.insert("/r/a".into(), 8 * MB);
    pass.known.listed.pop();
    pass.known.places.pop();
    let rows: Vec<_> = pass.sections().into_iter().flat_map(|s| s.rows).collect();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].main);
}

/// The one inside would go with it: it is no longer nothing to lose, so Clean up leaves it too.
#[test]
fn one_with_another_inside_stays() {
    let mut pass = Pass::new(vec![
        listed("/r/a", "a", false),
        listed("/r/a/.claude/worktrees/b", "b", false),
    ]);
    for path in ["/r/a", "/r/a/.claude/worktrees/b"] {
        let clean = Holds {
            ahead: Some(0),
            ..Holds::default()
        };
        pass.known.holds.insert(path.into(), Some(clean));
    }
    let sections = pass.sections();
    let row = |name: &str| {
        let mut rows = sections.iter().flat_map(|s| &s.rows);
        rows.find(|r| r.name == name).unwrap()
    };
    assert_eq!(row("a").verdict, Verdict::Blocked(Block::Inside(1)));
    assert!(row("b").verdict.nothing_to_lose());
}
