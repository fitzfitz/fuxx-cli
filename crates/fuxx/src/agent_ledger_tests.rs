use super::*;
use fuxx_agent::agent_activity::{Activity, Check, CheckWhat, How, Outcome, ToolKind, Touch};
use fuxx_agent::agent_conversation::Conversation;
use fuxx_agent::agent_lanes::View;
use fuxx_agent::providers::{Event, LaneControls, Past};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CWD: &str = "/tmp/fx/code/my-app";

fn cwd() -> &'static Path {
    Path::new(CWD)
}

fn started(c: &mut Conversation, id: &str, parent: Option<&str>, a: &Activity) {
    c.apply(Event::ToolStarted {
        id: id.into(),
        name: "Bash".into(),
        summary: String::new(),
        parent: parent.map(String::from),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    });
    c.apply(Event::Activity {
        id: id.into(),
        activity: a.clone(),
    });
}

fn call(c: &mut Conversation, id: &str, parent: Option<&str>, a: Activity) {
    started(c, id, parent, &a);
    c.apply(Event::ToolFinished {
        id: id.into(),
        ok: a.failed.is_none(),
        summary: String::new(),
        output: None,
    });
    c.apply(Event::Activity {
        id: id.into(),
        activity: a,
    });
}

fn lane(c: &mut Conversation, id: &str) {
    started(c, id, None, &Activity::default());
    c.apply(Event::SubagentStarted {
        id: id.into(),
        parent: None,
        label: id.into(),
        kind: String::new(),
        task: "look".into(),
        model: None,
        controls: LaneControls::default(),
    });
}

fn touching(kind: ToolKind, path: &str, how: How) -> Activity {
    Activity {
        kind,
        touches: vec![Touch {
            path: path.into(),
            how,
        }],
        ..Default::default()
    }
}

fn edit(path: &str, plus: Option<u32>, minus: Option<u32>) -> Activity {
    touching(
        ToolKind::Edit,
        path,
        How::Changed {
            plus,
            minus,
            at: None,
        },
    )
}

fn check(scope: &str, outcome: Outcome) -> Activity {
    let what = if scope.contains("clippy") {
        CheckWhat::Lint
    } else {
        CheckWhat::Tests
    };
    Activity {
        kind: ToolKind::Execute,
        check: Some(Check {
            what,
            scope: scope.into(),
            outcome,
        }),
        ..Default::default()
    }
}

fn failed() -> Outcome {
    Outcome::Failed {
        failed: Some(1),
        of: Some(3),
        first_error: None,
    }
}

fn turn() -> Conversation {
    let mut c = Conversation::new();
    c.you("go".into(), vec![]);
    c
}

fn main_of(c: &Conversation) -> Ledger {
    ledger_of(c, &View::Main, &ToolTimes::new(), cwd()).expect("a live turn")
}

fn paths(changed: &[Changed]) -> Vec<PathBuf> {
    changed.iter().map(|c| c.path.clone()).collect()
}

#[test]
fn main_s_ledger_covers_the_whole_tab_and_a_lane_only_itself() {
    let mut c = turn();
    call(&mut c, "1", None, edit("src/a.rs", Some(1), Some(0)));
    lane(&mut c, "L");
    call(&mut c, "2", Some("L"), edit("src/b.rs", Some(1), Some(0)));
    assert_eq!(
        paths(&main_of(&c).changed),
        [
            Path::new(CWD).join("src/a.rs"),
            Path::new(CWD).join("src/b.rs")
        ]
    );
    let l = ledger_of(&c, &View::Lane("L".into()), &ToolTimes::new(), cwd()).unwrap();
    assert_eq!(paths(&l.changed), [Path::new(CWD).join("src/b.rs")]);
}

#[test]
fn parallel_subagents_editing_one_file_count_it_once() {
    let mut c = turn();
    lane(&mut c, "A");
    lane(&mut c, "B");
    call(
        &mut c,
        "1",
        Some("A"),
        edit("/tmp/fx/code/my-app/src/api.rs", Some(2), Some(1)),
    );
    let r = fuxx_agent::agent_activity_command::read_command("sed -i '3s/a/b/' src/api.rs");
    let sed = Activity {
        kind: r.kind,
        touches: r.touches,
        ..Default::default()
    };
    call(&mut c, "2", Some("B"), sed);
    let times = ToolTimes::new();
    let main = ledger_of(&c, &View::Main, &times, cwd()).unwrap();
    assert_eq!(main.changed.len(), 1);
    assert_eq!(
        main.changed[0].path,
        PathBuf::from("/tmp/fx/code/my-app/src/api.rs")
    );
    assert_eq!(
        (main.changed[0].plus, main.changed[0].minus),
        (Some(2), Some(1))
    );
    assert_eq!(
        ledger_of(&c, &View::Lane("A".into()), &times, cwd())
            .unwrap()
            .changed
            .len(),
        1
    );
    assert_eq!(
        ledger_of(&c, &View::Lane("B".into()), &times, cwd())
            .unwrap()
            .changed
            .len(),
        1
    );
}

#[test]
fn a_failed_edit_is_not_counted_changed() {
    let mut c = turn();
    let bad = Activity {
        failed: Some("String to replace not found in file.".into()),
        ..edit("src/cli.rs", Some(1), Some(1))
    };
    call(&mut c, "1", None, bad);
    let l = main_of(&c);
    assert!(l.changed.is_empty());
    assert!(l.read.is_empty());
}

#[test]
fn script_touched_files_are_listed_apart_and_never_counted() {
    let mut c = turn();
    let r = fuxx_agent::agent_activity_command::read_command(
        "python3 - <<'EOF'\nsrc = open('src/api_client.rs').read()\nEOF",
    );
    let script = Activity {
        kind: r.kind,
        touches: r.touches,
        ..Default::default()
    };
    call(&mut c, "1", None, script);
    let l = main_of(&c);
    assert!(l.changed.is_empty());
    assert_eq!(
        l.scripted,
        [PathBuf::from("/tmp/fx/code/my-app/src/api_client.rs")]
    );
}

#[test]
fn checks_count_passed_over_runs_planned_and_unknown_apart() {
    let mut c = turn();
    let planned = Activity {
        planned_failure: true,
        ..check("cargo test api::", failed())
    };
    call(
        &mut c,
        "1",
        None,
        check("cargo test", Outcome::Passed { n: Some(2) }),
    );
    call(&mut c, "2", None, check("cargo test cli::", failed()));
    call(&mut c, "3", None, planned);
    call(&mut c, "4", None, check("cargo test", Outcome::Unknown));
    call(
        &mut c,
        "5",
        None,
        check("cargo test", Outcome::Passed { n: None }),
    );
    let l = main_of(&c);
    // P/T counts the scopes, as the popover's rows (chore 36: it counted every run): of
    // `cargo test`, `cli::` and `api::`, only the first's latest run passed.
    assert_eq!((l.passed, l.total, l.checks.len()), (1, 3, 5));
    assert!(l.checks[2].planned);
    // One group per scope, in the order first run, each with its runs.
    assert_eq!(
        l.scopes
            .iter()
            .map(|s| (s.scope.as_str(), s.runs.len()))
            .collect::<Vec<_>>(),
        [
            ("cargo test", 3),
            ("cargo test cli::", 1),
            ("cargo test api::", 1)
        ]
    );
    assert!(!l.scopes[0].failing() && l.scopes[1].failing() && !l.scopes[2].failing());
}

#[test]
fn a_compile_error_under_cargo_test_is_the_build_failing() {
    let mut c = turn();
    let e0425 = Outcome::Failed {
        failed: None,
        of: None,
        first_error: Some("error[E0425]: cannot find function `call_within`".into()),
    };
    call(&mut c, "1", None, check("cargo test cli::", e0425));
    let l = main_of(&c);
    assert_eq!(l.failing, Some(CheckWhat::Build));
    assert_eq!(
        crate::agent_status_line::chips(&l, &[PathBuf::from(CWD)])
            .last()
            .map(|c| c.text.as_str()),
        Some("build")
    );
}

/// Chore 22: a running call that is a check makes the checks chip's arc; a finished one
/// doesn't.
#[test]
fn a_running_check_is_checking() {
    let mut c = turn();
    started(
        &mut c,
        "1",
        None,
        &check("cargo test cli::", Outcome::Unknown),
    );
    assert!(main_of(&c).checking, "running");
    let mut done = turn();
    call(&mut done, "1", None, check("cargo test cli::", failed()));
    assert!(!main_of(&done).checking, "finished");
    let mut edit_only = turn();
    started(
        &mut edit_only,
        "1",
        None,
        &edit("src/a.rs", Some(1), Some(0)),
    );
    assert!(!main_of(&edit_only).checking, "not a check");
}

#[test]
fn failing_holds_until_the_same_kind_and_scope_passes() {
    let mut c = turn();
    call(&mut c, "1", None, check("cargo test cli::", failed()));
    call(
        &mut c,
        "2",
        None,
        check("cargo clippy", Outcome::Passed { n: None }),
    );
    assert_eq!(main_of(&c).failing, Some(CheckWhat::Tests));
    call(
        &mut c,
        "3",
        None,
        check("cargo test cli::", Outcome::Passed { n: Some(3) }),
    );
    assert_eq!(main_of(&c).failing, None);
}

#[test]
fn the_latest_running_call_leads_with_plus_n_running() {
    let mut c = turn();
    lane(&mut c, "A");
    let reading = touching(ToolKind::Read, "src/a.rs", How::Read { lines: None });
    started(&mut c, "1", Some("A"), &reading);
    let tests = check("cargo test", Outcome::Unknown);
    started(&mut c, "2", None, &tests);
    let now = Instant::now();
    let mut times = ToolTimes::new();
    times.insert("A".into(), (now - Duration::from_secs(30), None));
    times.insert("1".into(), (now - Duration::from_secs(20), None));
    times.insert("2".into(), (now - Duration::from_secs(5), None));
    let l = ledger_of(&c, &View::Main, &times, cwd()).unwrap();
    let running = l.running.expect("running");
    assert_eq!(running.title, tests.running_title());
    assert_eq!(
        running.more, 1,
        "the lane's row itself is never a running call"
    );
    assert_eq!(running.id, "2");
}

#[test]
fn no_ledger_for_a_restored_turn() {
    let mut c = Conversation::new();
    c.past(vec![Past::You {
        text: "hi".into(),
        id: None,
    }]);
    call(&mut c, "1", None, edit("src/a.rs", Some(1), Some(0)));
    assert!(ledger_of(&c, &View::Main, &ToolTimes::new(), cwd()).is_none());
    c.you("again".into(), vec![]);
    call(&mut c, "2", None, edit("src/b.rs", Some(1), Some(0)));
    assert!(ledger_of(&c, &View::Main, &ToolTimes::new(), cwd()).is_some());
}

/// Chore 36, your picture: four rows (`--no-run` and the build piped, no verdict; a test
/// that failed then passed; one more) under "1/6 passed": the header counted runs.
#[test]
fn the_checks_header_counts_the_rows() {
    let mut c = turn();
    call(
        &mut c,
        "1",
        None,
        check("cargo test --bin fuxx --no-run", Outcome::Unknown),
    );
    let build = || Activity {
        check: Some(Check {
            what: CheckWhat::Build,
            scope: "cargo build --features ui-shots".into(),
            outcome: Outcome::Unknown,
        }),
        ..check("", Outcome::Unknown)
    };
    call(&mut c, "2", None, build());
    call(&mut c, "3", None, build());
    call(
        &mut c,
        "4",
        None,
        check("cargo test --bin fuxx the_task", failed()),
    );
    call(
        &mut c,
        "5",
        None,
        check(
            "cargo test --bin fuxx the_task",
            Outcome::Passed { n: Some(1) },
        ),
    );
    call(
        &mut c,
        "6",
        None,
        check("cargo clippy --all-targets", Outcome::Unknown),
    );
    let l = main_of(&c);
    assert_eq!(l.scopes.len(), 4);
    assert_eq!((l.passed, l.total), (1, 4), "as many as the rows");
}
