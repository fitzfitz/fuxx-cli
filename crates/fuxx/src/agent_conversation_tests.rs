use super::*;
use crate::providers::{Provider, TodoState};

fn permission(id: &str) -> Event {
    Event::Permission {
        id: id.into(),
        tool: "Bash".into(),
        what: "run ls".into(),
        detail: "ls".into(),
        always: None,
        about: None,
        by: None,
        plan: None,
    }
}

fn delta(message: &str, text: &str) -> Event {
    Event::TextDelta {
        message: message.into(),
        text: text.into(),
        parent: None,
    }
}

fn done(message: &str, text: &str) -> Event {
    Event::MessageDone {
        message: message.into(),
        text: text.into(),
        parent: None,
    }
}

fn decode(fixture: &str) -> Vec<Event> {
    let mut t = crate::providers::claude::CLAUDE.translator();
    fixture.lines().flat_map(|l| t.decode(l)).collect()
}

fn todo(text: &str) -> Event {
    Event::Todo(vec![TodoItem {
        text: text.into(),
        state: TodoState::Active,
    }])
}

/// Chore 16: a background shell is kept from its start to your next message after its
/// end, and each change redraws the Bash row that started it.
#[test]
fn background_shells_are_kept_and_touch_their_row() {
    use crate::providers::ShellEnd;
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(tool_started("t1"));
    // A background Bash's call ends at once ("Command running in background …").
    c.apply(Event::ToolFinished {
        id: "t1".into(),
        ok: true,
        summary: "Command running in background".into(),
        output: None,
    });
    let row = c.tool_index("t1").unwrap();
    let before = c.version(row);
    c.apply(Event::ShellStarted {
        id: "b1".into(),
        call: "t1".into(),
        description: "Run the tests".into(),
        command: "cargo test".into(),
        output: None,
    });
    assert_eq!(c.shells().counts(), (0, 1));
    assert!(c.shells().running_for_call("t1").is_some());
    assert!(c.version(row) > before, "its row says it runs");
    let started = c.version(row);
    c.apply(Event::ShellEnded {
        id: "b1".into(),
        end: ShellEnd::Done,
        output: None,
    });
    assert_eq!(c.shells().counts(), (1, 1));
    assert!(c.version(row) > started, "and that it ended");
    c.you("next".into(), Vec::new());
    assert!(c.shells().is_empty(), "gone with your next message");
    // The process gone: a running one is stopped.
    c.apply(Event::ShellStarted {
        id: "b2".into(),
        call: "t1".into(),
        description: "Serve".into(),
        command: "npm run dev".into(),
        output: None,
    });
    let running = c.version(row);
    c.process_gone();
    assert_eq!(c.shells().counts(), (1, 1));
    assert!(
        c.version(row) > running,
        "its row stops saying it runs (the review's finding 1)"
    );
}

fn tool_started(id: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Bash".into(),
        summary: "ls".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

#[test]
fn status_follows_the_turn() {
    let mut c = Conversation::new();
    assert_eq!(c.status(), Status::Idle);
    c.you("hi".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
    c.apply(permission("p1"));
    assert_eq!(c.status(), Status::Waiting);
    assert!(c.pending_permission().is_some());
    c.answered("p1", Answer::Allowed);
    assert_eq!(c.status(), Status::Working);
    assert!(c.pending_permission().is_none());
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(c.status(), Status::Done);
    c.you("again".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
}

/// Your report, 2026-12-11: the turn fold needs to know where each of Main's turns ended, so
/// a turn the agent starts by itself (a background task's report) doesn't join the one before.
#[test]
fn a_turn_end_marks_main_s_last_answer_in_it() {
    let ends = |c: &Conversation| -> Vec<usize> {
        (0..c.items().len())
            .filter(|&i| {
                matches!(
                    &c.items()[i],
                    Item::Agent {
                        ends_turn: true,
                        ..
                    }
                )
            })
            .collect()
    };
    let turn_done = || Event::TurnDone {
        ok: true,
        message: None,
    };
    let mut c = Conversation::new();
    c.you("go".into(), vec![]);
    c.apply(done("m1", "working on it"));
    c.apply(tool_started("t1"));
    c.apply(done("m2", "started a lookup"));
    // A subagent's words never end Main's turn.
    c.apply(Event::MessageDone {
        message: "s1".into(),
        text: "found it".into(),
        parent: Some("t1".into()),
    });
    c.apply(turn_done());
    assert_eq!(
        ends(&c),
        [3],
        "Main's last words in the turn, not the subagent's"
    );
    // A turn the agent starts by itself: its answer ends it too.
    c.apply(tool_started("t2"));
    c.apply(done("m3", "here is the pricing"));
    c.apply(turn_done());
    assert_eq!(ends(&c), [3, 6]);
    // A turn with no words of its own (stopped mid-tool) marks nothing new.
    c.apply(tool_started("t3"));
    let before = c.version(6);
    c.apply(turn_done());
    assert_eq!(ends(&c), [3, 6]);
    assert_eq!(
        c.version(6),
        before,
        "an answer already marked isn't touched again"
    );
    // Your next message: a turn with no answer looks no further back than it.
    c.you("again".into(), vec![]);
    c.apply(turn_done());
    assert_eq!(ends(&c), [3, 6]);
}

#[test]
fn a_notice_is_replaced_in_its_place() {
    let mut c = Conversation::new();
    c.apply(Event::Notice("Conversation restored".into()));
    c.you("hi".into(), Vec::new());
    c.replace_notice("Conversation restored", "a new one");
    assert!(matches!(c.items(), [Item::Notice(t), Item::You { .. }] if t == "a new one"));
    // None to replace: added.
    c.replace_notice("Conversation restored", "again");
    assert!(matches!(c.items().last(), Some(Item::Notice(t)) if t == "again"));
}

#[test]
fn deltas_build_one_message() {
    let mut c = Conversation::new();
    c.apply(delta("m1", "Hel"));
    c.apply(delta("m1", "lo"));
    assert_eq!(c.items().len(), 1);
    assert!(matches!(&c.items()[0],
            Item::Agent { text, done: false, .. } if text == "Hello"));
    c.apply(done("m1", "Hello!"));
    assert_eq!(c.items().len(), 1);
    assert!(matches!(&c.items()[0],
            Item::Agent { text, done: true, .. } if text == "Hello!"));
}

#[test]
fn todo_updates_in_place() {
    let mut c = Conversation::new();
    c.apply(todo("first"));
    c.apply(delta("m", "x"));
    c.apply(todo("second"));
    assert_eq!(c.items().len(), 2);
    assert!(matches!(&c.items()[0], Item::Todo(t) if t.len() == 1 && t[0].text == "second"));
}

#[test]
fn tool_output_is_capped() {
    let mut c = Conversation::new();
    c.apply(tool_started("t1"));
    let out: Vec<String> = (0..100_000).map(|i| format!("line {i}")).collect();
    c.apply(Event::ToolFinished {
        id: "t1".into(),
        ok: true,
        summary: "done".into(),
        output: Some(out.join("\n")),
    });
    match &c.items()[0] {
        Item::Tool {
            output: Some(o),
            dropped_lines,
            running: false,
            ok: Some(true),
            result,
            ..
        } => {
            assert_eq!(o.lines().count(), OUTPUT_KEEP_LINES);
            assert!(o.ends_with("line 99999"));
            assert!(o.starts_with("line 98000"));
            assert_eq!(*dropped_lines, 98_000);
            assert_eq!(result, "done");
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn tool_output_is_capped_by_bytes() {
    let mut c = Conversation::new();
    c.apply(tool_started("t1"));
    let long = "é".repeat(1000);
    let out = vec![long; 600].join("\n"); // 600 lines, ~1.2 MB
    c.apply(Event::ToolFinished {
        id: "t1".into(),
        ok: true,
        summary: String::new(),
        output: Some(out),
    });
    match &c.items()[0] {
        Item::Tool {
            output: Some(o),
            dropped_lines,
            ..
        } => {
            assert!(o.len() <= OUTPUT_KEEP_BYTES);
            assert_eq!(o.lines().count() + dropped_lines, 600);
            assert!(*dropped_lines > 0);
            assert!(o.lines().all(|l| l.chars().count() == 1000));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn one_huge_line_keeps_its_tail() {
    for line in ["x".repeat(1_000_000), "é".repeat(500_000)] {
        let mut c = Conversation::new();
        c.apply(tool_started("t1"));
        c.apply(Event::ToolFinished {
            id: "t1".into(),
            ok: true,
            summary: String::new(),
            output: Some(line.clone()),
        });
        match &c.items()[0] {
            Item::Tool {
                output: Some(o),
                dropped_lines,
                ..
            } => {
                assert!(!o.is_empty());
                assert!(o.len() <= OUTPUT_KEEP_BYTES);
                assert!(o.len() > OUTPUT_KEEP_BYTES - 4);
                assert!(line.ends_with(o.as_str()));
                assert_eq!(*dropped_lines, 0);
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

#[test]
fn turn_end_settles_tools_and_questions() {
    for end in 0..2 {
        let mut c = Conversation::new();
        c.you("x".into(), vec![]);
        c.apply(tool_started("t1"));
        c.apply(permission("p1"));
        assert_eq!(c.status(), Status::Waiting);
        if end == 0 {
            c.apply(Event::TurnDone {
                ok: false,
                message: None,
            });
        } else {
            c.process_ended(None, "");
        }
        assert_eq!(c.status(), Status::Done);
        assert!(c.pending_permission().is_none());
        assert!(c.items().iter().any(|i| matches!(
            i,
            Item::Permission {
                answer: Some(Answer::Expired),
                ..
            }
        )));
        assert!(c.items().iter().any(|i| matches!(
            i,
            Item::Tool {
                running: false,
                ok: None,
                ..
            }
        )));
    }
}

#[test]
fn past_turns_read_done_not_working() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::you("hi"),
        Past::Event(Event::MessageDone {
            message: "m".into(),
            text: "Hello".into(),
            parent: None,
        }),
    ]);
    assert_eq!(c.status(), Status::Done);
    assert_eq!(c.items().len(), 2);
    assert!(matches!(&c.items()[0], Item::You { text, .. } if text == "hi"));
    // A new turn after it is one send: its TurnDone reads Done again.
    c.you("next".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn past_with_an_open_tool_settles_it() {
    let mut c = Conversation::new();
    c.past(vec![Past::Event(tool_started("t1"))]);
    assert!(matches!(&c.items()[0], Item::Tool { running: false, .. }));
    assert_eq!(c.status(), Status::Done);
    let mut empty = Conversation::new();
    empty.past(Vec::new());
    assert_eq!(empty.status(), Status::Idle, "nothing past: nothing said");
}

/// A failed resume drops what its run said; nothing is left running or waiting.
#[test]
fn keep_first_drops_the_rest_and_settles() {
    let mut c = Conversation::new();
    c.apply(Event::Notice("before".into()));
    c.you("x".into(), vec![]);
    c.apply(permission("p1"));
    c.apply(Event::Error("No conversation found".into()));
    c.keep_first(1);
    assert!(matches!(c.items(), [Item::Notice(n)] if n == "before"));
    assert_eq!(c.status(), Status::Done);
    assert!(c.pending_permission().is_none());
    c.you("again".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
}

#[test]
fn spawn_failure_is_one_error_and_done() {
    let mut c = Conversation::new();
    c.failed_to_start("No such file");
    assert_eq!(c.status(), Status::Done);
    assert!(matches!(c.items(), [Item::Error(e)] if e.contains("No such file")));
}

#[test]
fn a_turn_main_starts_itself_works_until_its_result() {
    // A turn the agent starts on its own (a background subagent waking it) works until its
    // `result`; history replays through `past`, which settles.
    let mut c = Conversation::new();
    assert_eq!(c.status(), Status::Idle);
    c.apply(delta("m", "old"));
    assert_eq!(c.status(), Status::Working);
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(c.status(), Status::Done);
    c.process_ended(Some(1), "bye");
    c.you("again".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
}

#[test]
fn clean_exit_is_never_an_error() {
    let mut c = Conversation::new();
    c.process_ended(Some(0), "some warning");
    assert!(!c.items().iter().any(|i| matches!(i, Item::Error(_))));
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn pausing_is_one_notice_and_done() {
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.apply(permission("p1"));
    assert_eq!(c.status(), Status::Waiting);
    c.paused();
    assert!(c.items().iter().any(|i| matches!(
        i,
        Item::Permission {
            answer: Some(Answer::Expired),
            ..
        }
    )));
    assert_eq!(
        c.items().last(),
        Some(&Item::Notice(PAUSED_NOTICE.to_string()))
    );
    assert!(!c.items().iter().any(|i| matches!(i, Item::Error(_))));
    assert_eq!(
        c.items()
            .iter()
            .filter(|i| matches!(i, Item::Notice(_)))
            .count(),
        1
    );
    assert_eq!(c.status(), Status::Done);
    assert!(c.pending_permission().is_none());
    // Sending again starts a turn.
    c.you("y".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
}

#[test]
fn crash_is_done_with_an_error() {
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.process_ended(Some(1), "not logged in");
    assert_eq!(c.status(), Status::Done);
    assert!(matches!(c.items().last(), Some(Item::Error(e)) if e.contains("not logged in")));
}

#[test]
fn failed_turn_shows_one_error() {
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.apply(Event::Error("boom".into()));
    c.apply(Event::TurnDone {
        ok: false,
        message: Some("boom".into()),
    });
    let errors = c
        .items()
        .iter()
        .filter(|i| matches!(i, Item::Error(_)))
        .count();
    assert_eq!(errors, 1);
    assert_eq!(c.status(), Status::Done);
    // A failure with a different message still shows.
    c.apply(Event::TurnDone {
        ok: false,
        message: Some("other".into()),
    });
    assert!(matches!(c.items().last(), Some(Item::Error(e)) if e == "other"));
}

#[test]
fn title_counts_characters() {
    let mut c = Conversation::new();
    assert_eq!(c.title(), None);
    c.you("é".repeat(50) + "\nsecond line", vec![]);
    assert_eq!(c.title(), Some("é".repeat(40) + "…"));
    let mut d = Conversation::new();
    d.you("short\nmore".into(), vec![]);
    assert_eq!(d.title(), Some("short".into()));
}

#[test]
fn started_and_usage_are_recorded() {
    let mut c = Conversation::new();
    c.apply(Event::Started {
        conversation: "abc".into(),
        model: Some("m".into()),
    });
    c.apply(Event::Usage {
        context_pct: Some(12),
        cost_usd: Some(0.5),
    });
    assert_eq!(c.conversation(), Some("abc"));
    assert_eq!(c.model(), Some("m"));
    assert_eq!(c.context_pct(), Some(12));
    assert_eq!(c.cost_usd(), Some(0.5));
}

/// agy says `init` the moment it starts, before anything is sent (your report, 2026-11-23:
/// a new agent tab read "Cultivating…" with nothing running).
#[test]
fn an_agent_starting_up_is_idle_until_something_is_sent() {
    let mut c = Conversation::new();
    c.apply(Event::Started {
        conversation: "abc".into(),
        model: None,
    });
    assert_eq!(c.status(), Status::Idle);
    c.you("hi".into(), vec![]);
    assert_eq!(c.status(), Status::Working);
}

#[test]
fn replays_the_tools_fixture() {
    let mut t = crate::providers::claude::CLAUDE.translator();
    let mut c = Conversation::new();
    let text = include_str!("providers/fixtures/claude-tools.jsonl");
    for e in text.lines().flat_map(|l| t.decode(l)) {
        c.apply(e);
    }
    let tools: Vec<_> = c
        .items()
        .iter()
        .filter(|i| matches!(i, Item::Tool { .. }))
        .collect();
    assert!(!tools.is_empty());
    assert!(
        tools
            .iter()
            .all(|i| matches!(i, Item::Tool { running: false, .. }))
    );
}

#[test]
fn a_queued_second_message_keeps_working_until_its_own_result() {
    // claude-queue.jsonl (recorded without Claude's echo): two messages sent mid-turn, two
    // `result`s — each `TurnDone` counts one.
    let mut c = Conversation::new();
    c.you("A".into(), vec![]);
    c.you("B".into(), vec![]);
    let mut results = 0;
    for e in decode(include_str!("providers/fixtures/claude-queue.jsonl")) {
        let is_done = matches!(e, Event::TurnDone { .. });
        c.apply(e);
        if is_done {
            results += 1;
            let want = if results == 1 {
                Status::Working
            } else {
                Status::Done
            };
            assert_eq!(c.status(), want, "after result {results}");
        }
    }
    assert_eq!(results, 2);
}

#[test]
fn an_interrupt_drops_queued_turns_so_status_does_not_stick() {
    let mut c = Conversation::new();
    c.you("A".into(), vec![]);
    c.you("B".into(), vec![]);
    for e in decode(include_str!(
        "providers/fixtures/claude-interrupt-text.jsonl"
    )) {
        c.apply(e);
    }
    assert_eq!(c.status(), Status::Done);
    // A crash with sends outstanding also clears them.
    let mut d = Conversation::new();
    d.you("A".into(), vec![]);
    d.you("B".into(), vec![]);
    d.process_ended(Some(1), "");
    d.you("C".into(), vec![]);
    d.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(d.status(), Status::Done);
}

fn started(id: &str, label: &str) -> Event {
    Event::SubagentStarted {
        id: id.into(),
        parent: None,
        label: label.into(),
        kind: "Explore".into(),
        task: "Find the config loader".into(),
        model: None,
        controls: LaneControls {
            stop: true,
            message: true,
            woken_by_steps: false,
            without_call: false,
        },
    }
}

/// An agy-like lane: woken by its steps.
fn started_woken(id: &str, label: &str) -> Event {
    match started(id, label) {
        Event::SubagentStarted {
            id,
            parent,
            label,
            kind,
            task,
            model,
            ..
        } => Event::SubagentStarted {
            id,
            parent,
            label,
            kind,
            task,
            model,
            controls: LaneControls {
                woken_by_steps: true,
                ..LaneControls::default()
            },
        },
        other => other,
    }
}

fn sub_tool(id: &str, parent: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Read".into(),
        summary: "src/cfg.rs".into(),
        parent: Some(parent.into()),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

#[test]
fn a_subagent_becomes_a_lane() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(started("t2", "Tester"));
    let lanes = c.lanes();
    assert_eq!(lanes.len(), 2, "in start order");
    assert_eq!(lanes[0].id, "t1");
    assert_eq!(lanes[0].label, "Reader");
    assert_eq!(lanes[0].kind, "Explore");
    assert_eq!(lanes[0].task, "Find the config loader");
    assert!(lanes[0].controls.stop);
    assert_eq!(lanes[0].status, LaneStatus::Working);
    assert_eq!(c.lane("t2").map(|l| l.label.as_str()), Some("Tester"));
    // Started again (a resend): still one lane.
    c.apply(started("t1", "Reader"));
    assert_eq!(c.lanes().len(), 2);
}

#[test]
fn progress_fills_the_lanes_stats() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::SubagentProgress {
        id: "t1".into(),
        tokens: Some(18_200),
        tools: Some(12),
        last_tool: Some("Grep".into()),
    });
    let lane = c.lane("t1").unwrap();
    assert_eq!(lane.tokens, Some(18_200));
    assert_eq!(lane.tools, Some(12));
    assert_eq!(lane.last_tool.as_deref(), Some("Grep"));
}

#[test]
fn lane_steps_counts_its_tools() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(sub_tool("r1", "t1"));
    c.apply(sub_tool("r2", "t1"));
    c.apply(sub_tool("r3", "other"));
    assert_eq!(c.lane_steps("t1"), 2);
    assert_eq!(c.lane_steps("nobody"), 0);
}

#[test]
fn a_late_done_replaces_stopped() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Stopped,
    });
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Done);
}

#[test]
fn clearing_drops_the_lanes() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::Cleared);
    assert!(c.lanes().is_empty(), "/clear");
    c.apply(started("t2", "Tester"));
    c.keep_first(0);
    assert!(c.lanes().is_empty(), "a failed resume");
}

/// The 2026-11-25 chores: a plan still waiting when the turn ends is expired, its plan kept
/// (the card shows it, with no live buttons).
#[test]
fn a_plan_expires_with_the_turn() {
    let mut c = Conversation::new();
    c.you("plan it".into(), Vec::new());
    let plan = crate::providers::PlanDraft {
        title: "Retry".into(),
        markdown: "# Retry\n1. a".into(),
        file: None,
    };
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "ExitPlanMode".into(),
        what: String::new(),
        detail: String::new(),
        always: None,
        about: None,
        by: None,
        plan: Some(plan.clone()),
    });
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    let card = c
        .items()
        .iter()
        .find(|i| matches!(i, Item::Permission { .. }))
        .cloned();
    let Some(Item::Permission {
        answer, plan: kept, ..
    }) = card
    else {
        panic!("no card");
    };
    assert_eq!(answer, Some(Answer::Expired));
    assert_eq!(kept.as_deref(), Some(&plan));
}

#[test]
fn settling_a_turn_leaves_a_working_lanes_steps() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(started("t1", "Reader"));
    c.apply(sub_tool("r1", "t1"));
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    let running = |c: &Conversation| {
        c.items()
            .iter()
            .any(|i| matches!(i, Item::Tool { id, running: true, .. } if id == "r1"))
    };
    let open = |c: &Conversation| {
        c.items()
            .iter()
            .any(|i| matches!(i, Item::Permission { answer: None, .. }))
    };
    assert!(
        running(&c),
        "a background lane's step goes on after Main's turn"
    );
    assert!(open(&c), "and its question stays open");
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    assert!(!running(&c) && !open(&c), "they settle when the lane ends");
}

#[test]
fn an_end_sets_done_failed_or_stopped() {
    let mut c = Conversation::new();
    for id in ["a", "b", "c"] {
        c.apply(started(id, id));
    }
    c.apply(Event::SubagentEnded {
        id: "a".into(),
        end: LaneEnd::Done,
    });
    c.apply(Event::SubagentEnded {
        id: "b".into(),
        end: LaneEnd::Failed("no such file".into()),
    });
    c.apply(Event::SubagentEnded {
        id: "c".into(),
        end: LaneEnd::Stopped,
    });
    assert_eq!(c.lane("a").unwrap().status, LaneStatus::Done);
    assert_eq!(
        c.lane("b").unwrap().status,
        LaneStatus::Failed("no such file".into())
    );
    assert_eq!(c.lane("c").unwrap().status, LaneStatus::Stopped);
}

#[test]
fn a_lanes_permission_makes_it_waiting() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Waiting);
    assert!(
        matches!(c.items().last(), Some(Item::Permission { by: Some(b), .. }) if b == "t1"),
        "the card knows who asks"
    );
    c.answered("p1", Answer::Allowed);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Working);
}

#[test]
fn agy_lanes_still_wake_on_steps() {
    let mut c = Conversation::new();
    c.apply(started_woken("t1", "Reader"));
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    c.apply(sub_tool("r1", "t1"));
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Working);
}

#[test]
fn a_late_step_doesnt_reopen_a_claude_lane() {
    // The stuck lanes (the lanes chore): Claude's steps after the end never revive it;
    // only its resume does.
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    c.apply(sub_tool("r1", "t1"));
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Done);
    // A question after the end doesn't revive it either.
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Done);
}

#[test]
fn a_resume_reopens_any_ended_lane_and_keeps_its_place() {
    for end in [
        LaneEnd::Done,
        LaneEnd::Failed("no".into()),
        LaneEnd::Stopped,
    ] {
        let mut c = Conversation::new();
        c.apply(started("a", "Explore"));
        c.apply(started("b", "Tester"));
        c.apply(Event::SubagentEnded {
            id: "a".into(),
            end: end.clone(),
        });
        c.apply(Event::SubagentResumed {
            id: "a".into(),
            controls: LaneControls {
                stop: true,
                message: false,
                woken_by_steps: false,
                without_call: false,
            },
            said: Some("Also the docs".into()),
        });
        let lane = &c.lanes()[0];
        assert_eq!(lane.id, "a", "{end:?}: its place");
        assert_eq!(lane.label, "Explore");
        assert_eq!(lane.status, LaneStatus::Working, "{end:?}");
        assert!(!lane.controls.message, "the resume's controls");
        assert_eq!(lane.runs, 2);
        // Its old end is a divider in its lane, with what Main said.
        let divider = c.items().iter().find_map(|i| match i {
            Item::Resumed {
                lane, ended, said, ..
            } => Some((lane.clone(), ended.clone(), said.clone())),
            _ => None,
        });
        let was = match &end {
            LaneEnd::Done => LaneStatus::Done,
            LaneEnd::Failed(w) => LaneStatus::Failed(w.clone()),
            LaneEnd::Stopped => LaneStatus::Stopped,
        };
        assert_eq!(
            divider,
            Some(("a".into(), was, Some("Also the docs".into())))
        );
    }
    // An Ended lane (cut off) resumes too.
    let mut c = Conversation::new();
    c.past(vec![Past::Event(started("a", "Explore"))]);
    assert_eq!(c.lane("a").unwrap().status, LaneStatus::Ended);
    c.apply(Event::SubagentResumed {
        id: "a".into(),
        controls: LaneControls::default(),
        said: None,
    });
    assert_eq!(c.lane("a").unwrap().status, LaneStatus::Working);
}

fn relay_of(c: &Conversation) -> Vec<(String, bool, RelayState)> {
    c.items()
        .iter()
        .filter_map(|i| match i {
            Item::You {
                text,
                taken,
                to: Some(r),
                ..
            } => Some((text.clone(), *taken, r.state.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_relay_counts_as_a_message_to_main() {
    let mut c = Conversation::new();
    c.you_as("go".into(), Vec::new(), Some("u1".into()));
    c.apply(Event::Taken {
        id: Some("u1".into()),
    });
    c.apply(started("t1", "Explore"));
    c.apply(turn_done());
    assert_eq!(c.status(), Status::Done);
    c.relay(
        "Also the docs".into(),
        Some("u2".into()),
        "t1".into(),
        false,
    );
    assert_eq!(c.status(), Status::Working, "waiting on Main's turn");
    assert_eq!(c.latest_you(), Some(c.items().len() - 1));
    assert!(c.cancel_unread("u2"), "taken back like any message");
    assert_eq!(c.status(), Status::Done);
    c.relay(
        "Also the docs".into(),
        Some("u3".into()),
        "t1".into(),
        false,
    );
    c.apply(Event::Taken {
        id: Some("u3".into()),
    });
    assert_eq!(
        relay_of(&c),
        [("Also the docs".into(), true, RelayState::Sent)]
    );
    c.apply(Event::PassedOn {
        call: "toolu_s".into(),
        lane: "t1".into(),
    });
    assert_eq!(relay_of(&c)[0].2, RelayState::Delivered);
    assert_eq!(c.passed_on("toolu_s"), Some("t1"));
    c.apply(turn_done());
    assert_eq!(relay_of(&c)[0].2, RelayState::Delivered, "kept");
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn a_relay_not_passed_on_or_too_late_says_so() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Explore"));
    c.apply(started("t2", "Tester"));
    c.relay("one".into(), Some("u1".into()), "t1".into(), false);
    c.relay("two".into(), Some("u2".into()), "t2".into(), false);
    c.apply(Event::Taken {
        id: Some("u1".into()),
    });
    // Explore finishes before Main passes "one" on; Main's turn ends.
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    c.apply(Event::Taken {
        id: Some("u2".into()),
    });
    c.apply(turn_done());
    let states: Vec<RelayState> = relay_of(&c).into_iter().map(|r| r.2).collect();
    assert_eq!(states, [RelayState::LaneEnded, RelayState::NotPassed]);
}

#[test]
fn a_relay_shows_in_main_and_its_lane() {
    use crate::agent_lanes::View;
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(agent_call("t1"));
    c.apply(started("t1", "Explore"));
    c.apply(sub_tool("r1", "t1"));
    c.relay(
        "Also the docs".into(),
        Some("u2".into()),
        "t1".into(),
        false,
    );
    let relay = c.items().len() - 1;
    c.apply(sub_tool("r2", "t1"));
    let lanes = ["t1"];
    let main = crate::agent_chat::rows_of(c.items(), &View::Main, &lanes);
    assert!(main.contains(&relay), "your bubble in Main");
    let lane = crate::agent_chat::rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert_eq!(
        lane.last(),
        Some(&relay),
        "last in its lane while undelivered"
    );
    assert_eq!(lane.len(), 3, "r1, r2 and the relay, once");
    c.apply(Event::PassedOn {
        call: "s1".into(),
        lane: "t1".into(),
    });
    c.apply(sub_tool("r3", "t1"));
    let lane = crate::agent_chat::rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert_eq!(
        lane[lane.len() - 2],
        relay,
        "delivered: it stays where it was, r3 after it"
    );
    // An about message is Main's only.
    c.relay("What did it find?".into(), None, "t1".into(), true);
    let about = c.items().len() - 1;
    let lane = crate::agent_chat::rows_of(c.items(), &View::Lane("t1".into()), &lanes);
    assert!(!lane.contains(&about));
}

#[test]
fn a_past_relay_is_delivered_or_not_passed() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::Event(started("t1", "Explore")),
        Past::Relay {
            text: "one".into(),
            id: Some("u1".into()),
            to: "t1".into(),
            about: false,
        },
        Past::Event(Event::PassedOn {
            call: "s1".into(),
            lane: "t1".into(),
        }),
        Past::Relay {
            text: "two".into(),
            id: None,
            to: "t1".into(),
            about: false,
        },
    ]);
    let states: Vec<RelayState> = relay_of(&c).into_iter().map(|r| r.2).collect();
    assert_eq!(states, [RelayState::Delivered, RelayState::NotPassed]);
    assert!(relay_of(&c).iter().all(|r| r.1), "taken");
}

#[test]
fn process_end_stops_working_lanes() {
    for end in 0..3 {
        let mut c = Conversation::new();
        c.apply(started("w", "Working"));
        c.apply(started("d", "Done"));
        c.apply(Event::SubagentEnded {
            id: "d".into(),
            end: LaneEnd::Done,
        });
        match end {
            0 => c.process_ended(Some(1), ""),
            1 => c.paused(),
            _ => c.paused_with("held"),
        }
        // The agent exiting leaves its lanes without a report (the lanes chore); a pause
        // fuxx made stops them.
        let cut = if end == 0 {
            LaneStatus::Ended
        } else {
            LaneStatus::Stopped
        };
        assert_eq!(c.lane("w").unwrap().status, cut, "{end}");
        assert_eq!(c.lane("d").unwrap().status, LaneStatus::Done, "{end}");
    }
}

#[test]
fn a_gone_process_stops_its_lanes_and_settles_them() {
    // Review 1: Force stop or a restart (no `process_ended`): nothing of its lanes spins or
    // waits on.
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(started("t1", "Reader"));
    c.apply(sub_tool("r1", "t1"));
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    c.process_gone();
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Stopped);
    assert!(c.pending_permission().is_none(), "its question expired");
    assert!(
        !c.items()
            .iter()
            .any(|i| matches!(i, Item::Tool { running: true, .. }))
    );
}

#[test]
fn a_resumed_lane_without_its_result_is_ended() {
    // Review 2: the app quit mid-subagent: no result in the transcript. The lanes chore:
    // it ended without a report (a hollow ring, never a spinner).
    let mut c = Conversation::new();
    c.past(vec![Past::Event(started("t1", "Reader"))]);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Ended);
    assert!(!c.lane("t1").unwrap().status.live());
}

/// Batch 3, chore 2: a message sent under an id keeps it; the agent's echo of that id marks
/// it read (only then can it be rewound or forked from); an echo with no id marks the oldest
/// unread one.
#[test]
fn a_message_keeps_its_id_and_its_echo_marks_it_taken() {
    let mut c = Conversation::new();
    c.you_as("first".into(), Vec::new(), Some("u1".into()));
    c.you_as("second".into(), Vec::new(), Some("u2".into()));
    let taken = |c: &Conversation| -> Vec<(Option<String>, bool)> {
        c.items()
            .iter()
            .filter_map(|i| match i {
                Item::You { id, taken, .. } => Some((id.clone(), *taken)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(
        taken(&c),
        [(Some("u1".into()), false), (Some("u2".into()), false)]
    );
    c.apply(Event::Taken {
        id: Some("u2".into()),
    });
    assert_eq!(
        taken(&c),
        [(Some("u1".into()), false), (Some("u2".into()), true)]
    );
    c.apply(Event::Taken { id: None });
    assert_eq!(
        taken(&c),
        [(Some("u1".into()), true), (Some("u2".into()), true)]
    );
    // The plain `you` has no id (an agent that takes none).
    c.you("third".into(), Vec::new());
    assert!(matches!(
        c.items().last(),
        Some(Item::You {
            id: None,
            taken: false,
            ..
        })
    ));
}

#[test]
fn history_messages_are_taken_with_their_ids() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::You {
            text: "old".into(),
            id: Some("h1".into()),
        },
        Past::Event(said("ok")),
    ]);
    assert!(matches!(
        &c.items()[0],
        Item::You { text, id: Some(id), taken: true, .. } if text == "old" && id == "h1"
    ));
}

fn agent_call(id: &str) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Agent".into(),
        summary: "Explore".into(),
        parent: None,
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    }
}

/// Batch 3, wave 3: a message not yet read can be cancelled: it goes (counted no more:
/// the turn it would have started never comes); a read one, or one by another id, stays.
#[test]
fn an_unread_message_can_be_cancelled_and_a_read_one_cannot() {
    let mut c = Conversation::new();
    c.you_as("one".into(), Vec::new(), Some("u1".into()));
    c.apply(Event::Taken {
        id: Some("u1".into()),
    });
    c.apply(said("working"));
    c.you_as("note".into(), Vec::new(), Some("u2".into()));
    c.apply(said("still working"));
    assert!(!c.cancel_unread("u1"), "already read");
    assert!(!c.cancel_unread("nobody"));
    let before = c.items().len();
    assert!(c.cancel_unread("u2"));
    assert_eq!(c.items().len(), before - 1);
    assert!(
        !c.items()
            .iter()
            .any(|i| matches!(i, Item::You { text, .. } if text == "note"))
    );
    assert_eq!(c.latest_you(), Some(0));
    // Its turn never comes: the first one's end leaves nothing waiting.
    c.apply(turn_done());
    assert_eq!(c.status(), Status::Done);
    assert!(!c.cancel_unread("u2"), "once");
}

/// Batch 3, chore 2: Rewind cuts the conversation before one of your messages: it and all
/// after it go (handed back, for Undo Rewind), the lanes started before it stay, your
/// latest message is the one before, and nothing runs or waits.
#[test]
fn cut_before_drops_the_message_and_what_came_after() {
    let mut c = Conversation::new();
    c.you_as("one".into(), Vec::new(), Some("u1".into()));
    c.apply(agent_call("t1"));
    c.apply(started("t1", "Reader"));
    c.apply(turn_done());
    c.you_as("two".into(), vec!["a.rs".into()], Some("u2".into()));
    c.apply(agent_call("t2"));
    c.apply(started("t2", "Tester"));
    c.apply(said("working"));
    let ix = c.latest_you().expect("two");
    assert_eq!(ix, 2);
    let before = c.items()[..ix].to_vec();
    let cut = c.cut_before(ix).expect("a message of yours");
    assert_eq!(c.items(), &before[..]);
    assert_eq!(c.latest_you(), Some(0));
    assert_eq!(
        c.lanes().iter().map(|l| l.id.as_str()).collect::<Vec<_>>(),
        ["t1"]
    );
    assert_eq!(c.status(), Status::Done, "nothing runs on");
    assert!(matches!(
        cut.message(),
        Some(Item::You { text, attachments, .. }) if text == "two" && attachments == &["a.rs"]
    ));
    assert_eq!(cut.items().len(), 3);
    // Undo Rewind: all of it back, as it was.
    c.restore(cut);
    assert_eq!(c.items().len(), 5);
    assert_eq!(c.latest_you(), Some(2));
    assert_eq!(c.lanes().len(), 2);
    // Only a message of yours is a place to cut.
    assert!(c.cut_before(1).is_none());
    assert!(c.cut_before(99).is_none());
    assert_eq!(c.items().len(), 5, "nothing cut");
    // Cutting the first message leaves nothing: Idle.
    let _ = c.cut_before(0).expect("one");
    assert!(c.items().is_empty() && c.lanes().is_empty());
    assert_eq!((c.latest_you(), c.status()), (None, Status::Idle));
}

/// Undo Rewind (and a rewind that failed) after something was added since the cut (the
/// "Rewound" notice, a send that failed): what came after the cut goes, the cut comes back.
#[test]
fn restore_drops_what_came_after_the_cut() {
    let mut c = Conversation::new();
    c.you_as("one".into(), Vec::new(), Some("u1".into()));
    c.apply(turn_done());
    c.you_as("two".into(), Vec::new(), Some("u2".into()));
    c.apply(said("on it"));
    let whole = c.items().to_vec();
    let cut = c.cut_before(1).expect("two");
    c.apply(Event::Notice("Rewound".into()));
    c.you_as("again".into(), Vec::new(), Some("u3".into()));
    c.restore(cut);
    assert_eq!(c.items(), &whole[..]);
    assert_eq!(c.latest_you(), Some(1));
}

/// Fork (batch 3, chore 2): a copy of the conversation before your message, with no id of its
/// own (the fork's comes when it starts), `head` as its first row, the source untouched.
#[test]
fn forked_before_copies_what_came_before_under_a_head() {
    let mut c = Conversation::new();
    c.apply(Event::Started {
        conversation: "S".into(),
        model: Some("m".into()),
    });
    c.you_as("one".into(), Vec::new(), Some("u1".into()));
    c.apply(agent_call("t1"));
    c.apply(started("t1", "Reader"));
    c.apply(turn_done());
    c.you_as("two".into(), Vec::new(), Some("u2".into()));
    c.apply(said("working"));
    let whole = c.items().to_vec();
    assert!(matches!(&whole[2], Item::You { text, .. } if text == "two"));
    let f = c
        .forked_before(2, Item::Notice("Forked".into()))
        .expect("a message of yours");
    assert_eq!(c.items(), &whole[..], "the source untouched");
    assert_eq!(f.items()[0], Item::Notice("Forked".into()));
    assert_eq!(&f.items()[1..], &whole[..2]);
    assert_eq!(f.latest_you(), Some(1));
    assert_eq!(f.conversation(), None);
    assert_eq!(f.lanes().len(), 1);
    assert_eq!(f.status(), Status::Done);
    // The lane's start moved with the head: a cut before "one" drops it.
    let mut f = f;
    let _ = f.cut_before(1).expect("one");
    assert!(f.lanes().is_empty());
    assert!(c.forked_before(1, Item::Notice("x".into())).is_none());
}

fn said(text: &str) -> Event {
    Event::TextDelta {
        message: "m2".into(),
        text: text.into(),
        parent: None,
    }
}

fn turn_done() -> Event {
    Event::TurnDone {
        ok: true,
        message: None,
    }
}

#[test]
fn a_note_read_in_the_same_turn_leaves_main_done() {
    // Your report (2026-11-22): a message sent mid-turn read in that same turn ("Claude
    // reads it after this step") gets no `result` of its own: Main must not stay Working.
    let mut c = Conversation::new();
    c.you("first".into(), Vec::new());
    c.apply(Event::Taken { id: None });
    c.you("a note".into(), Vec::new());
    c.apply(Event::Taken { id: None });
    c.apply(turn_done());
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn a_queued_message_works_again_when_its_turn_starts() {
    let mut c = Conversation::new();
    c.you("first".into(), Vec::new());
    c.apply(Event::Taken { id: None });
    c.you("queued".into(), Vec::new());
    c.apply(turn_done());
    assert_eq!(
        c.status(),
        Status::Working,
        "not read yet: its turn is to come"
    );
    c.apply(Event::Taken { id: None });
    c.apply(said("on it"));
    c.apply(turn_done());
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn a_lanes_steps_after_main_finished_dont_make_main_work() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(started("bg", "Watch"));
    c.apply(turn_done());
    c.apply(sub_tool("r1", "bg"));
    assert_eq!(c.status(), Status::Done, "Main's own status");
}

#[test]
fn a_lane_with_another_open_question_still_waits() {
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    for id in ["p1", "p2"] {
        c.apply(Event::Permission {
            id: id.into(),
            tool: "Bash".into(),
            what: "ls".into(),
            detail: String::new(),
            always: None,
            about: None,
            by: Some("t1".into()),
            plan: None,
        });
    }
    c.answered("p1", Answer::Allowed);
    assert_eq!(
        c.lane("t1").unwrap().status,
        LaneStatus::Waiting,
        "p2 still open"
    );
    c.answered("p2", Answer::Allowed);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Working);
}

#[test]
fn a_late_step_doesnt_revive_a_stopped_lane() {
    // Review 3: a stopped lane's lagging lines; a done one woken again does reopen.
    let mut c = Conversation::new();
    c.apply(started("t1", "Reader"));
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Stopped,
    });
    c.apply(sub_tool("late", "t1"));
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Stopped);
}

#[test]
fn subagent_text_keeps_its_parent() {
    let mut c = Conversation::new();
    c.apply(Event::TextDelta {
        message: "m".into(),
        text: "hi".into(),
        parent: Some("toolu_p".into()),
    });
    c.apply(Event::MessageDone {
        message: "m".into(),
        text: "hi!".into(),
        parent: Some("toolu_p".into()),
    });
    c.apply(done("main", "ok"));
    assert!(matches!(&c.items()[0],
            Item::Agent { parent: Some(p), text, done: true, .. } if p == "toolu_p" && text == "hi!"));
    assert!(matches!(&c.items()[1], Item::Agent { parent: None, .. }));
}

#[test]
fn a_second_text_block_does_not_overwrite_the_first() {
    let mut c = Conversation::new();
    c.apply(delta("m", "one"));
    c.apply(done("m", "one"));
    c.apply(delta("m", "two"));
    c.apply(done("m", "two"));
    // Without streaming, a second finished block also stands alone.
    c.apply(done("n", "a"));
    c.apply(done("n", "b"));
    let texts: Vec<&str> = c
        .items()
        .iter()
        .filter_map(|i| match i {
            Item::Agent { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["one", "two", "a", "b"]);
}

#[test]
fn a_turn_end_finishes_a_half_streamed_message() {
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.apply(delta("m", "partial"));
    c.apply(Event::TurnDone {
        ok: false,
        message: None,
    });
    assert!(matches!(&c.items()[1], Item::Agent { done: true, .. }));
}

/// `/clear` (Claude's `conversation_reset`): what was said, its cost and context go; the
/// conversation id stays until the agent reports the new one.
#[test]
fn cleared_empties_the_conversation() {
    let mut c = Conversation::new();
    c.apply(Event::Started {
        conversation: "old".into(),
        model: Some("m".into()),
    });
    c.you("hello".into(), Vec::new());
    c.apply(Event::Notice("note".into()));
    c.apply(Event::Usage {
        context_pct: Some(40),
        cost_usd: Some(1.5),
    });
    c.apply(Event::Cleared);
    assert!(c.items().is_empty());
    assert_eq!(c.cost_usd(), None);
    assert_eq!(c.context_pct(), None);
    assert_eq!(c.conversation(), Some("old"));
}

/// Your latest message is kept by index as items come (the chat's latest-prompt strip,
/// chore after M11ar): no scan of the conversation per frame.
#[test]
fn the_latest_you_follows_what_is_pushed() {
    let mut c = Conversation::new();
    assert_eq!(c.latest_you(), None, "nothing said yet");
    c.apply(Event::Notice("note".into()));
    assert_eq!(c.latest_you(), None, "a notice is not you");
    c.you("first".into(), Vec::new());
    assert_eq!(c.latest_you(), Some(1));
    c.apply(said("reply"));
    c.apply(turn_done());
    assert_eq!(c.latest_you(), Some(1), "the agent's reply leaves it");
    c.you("second".into(), Vec::new());
    assert_eq!(c.latest_you(), Some(3));
    // A failed resume keeps only what came before it: back to the one still there.
    c.keep_first(3);
    assert_eq!(c.latest_you(), Some(1));
    c.keep_first(1);
    assert_eq!(c.latest_you(), None);
    // History: its last message of yours.
    c.past(vec![Past::you("old one"), Past::you("old two")]);
    assert_eq!(c.latest_you(), Some(2));
    c.apply(Event::Cleared);
    assert_eq!(c.latest_you(), None, "`/clear` takes it with the rest");
}

// ---- Batch 3, chore 8: the agent's question picker ----

fn ask(id: &str, by: Option<&str>) -> Event {
    Event::Question {
        id: id.into(),
        questions: vec![crate::providers::Question {
            header: "Test runner".into(),
            text: "Which test runner?".into(),
            options: vec![crate::providers::QOption {
                label: "Vitest".into(),
                description: String::new(),
                preview: None,
            }],
            multi: false,
        }],
        by: by.map(String::from),
    }
}

fn reply_of(c: &Conversation, id: &str) -> Option<Reply> {
    c.items().iter().find_map(|i| match i {
        Item::Question { id: q, reply, .. } if q == id => Some(reply.clone()),
        _ => None,
    })?
}

fn picked(label: &str) -> QAnswer {
    QAnswer {
        labels: vec![label.into()],
        other: None,
    }
}

/// 2026-11-24: agy's question came after it went on (print mode skips it): the tab doesn't
/// wait on it, the turn's end leaves it open, and only you close it — your answer, a skip,
/// or another message (not answered).
#[test]
fn a_question_answered_by_message_waits_on_nothing() {
    let mut c = Conversation::new();
    c.set_questions_by_message(true);
    assert!(c.questions_by_message());
    c.you("set up tests".into(), Vec::new());
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    c.apply(ask("q1", None));
    assert_eq!(c.status(), Status::Done, "agy isn't blocked");
    assert_eq!(c.oldest_ask(), Some(1), "the card is still the box's");
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    c.process_ended(Some(0), "");
    assert_eq!(reply_of(&c, "q1"), None, "only you close it");
    // The card's own message: answered first, then sent.
    c.reply("q1", Reply::Answered(vec![picked("Vitest")]));
    c.you("My answers to your questions: …".into(), Vec::new());
    assert!(matches!(reply_of(&c, "q1"), Some(Reply::Answered(_))));
    // Another message while one is open: not answered.
    c.apply(ask("q2", None));
    c.you("never mind, use Jest".into(), Vec::new());
    assert_eq!(reply_of(&c, "q2"), Some(Reply::Expired));
    assert_eq!(c.oldest_ask(), None);
    // Claude's questions are unchanged: they wait, and the turn's end expires them.
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(ask("q1", None));
    c.you("more".into(), Vec::new());
    assert_eq!(reply_of(&c, "q1"), None, "a note mid-ask leaves it open");
    assert_eq!(c.status(), Status::Waiting);
}

#[test]
fn a_question_waits_and_answering_works_again() {
    let mut c = Conversation::new();
    c.you("set up tests".into(), Vec::new());
    c.apply(ask("q1", None));
    assert_eq!(c.status(), Status::Waiting);
    assert_eq!(c.pending_ask(), Some(1));
    assert_eq!(c.oldest_ask(), Some(1));
    c.reply("q1", Reply::Answered(vec![picked("Vitest")]));
    assert_eq!(c.status(), Status::Working, "the turn goes on");
    assert_eq!(c.pending_ask(), None);
    assert_eq!(
        reply_of(&c, "q1"),
        Some(Reply::Answered(vec![picked("Vitest")]))
    );
    // Answered once: a second reply changes nothing.
    c.reply("q1", Reply::Skipped);
    assert!(matches!(reply_of(&c, "q1"), Some(Reply::Answered(_))));
}

/// The agent stopped waiting (Claude's `control_cancel_request`): the open card settles at
/// once, not at the turn's end; an answered one keeps its answer.
#[test]
fn a_withdrawn_ask_settles_now_and_an_answered_one_keeps_its_answer() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(started("t1", "Reader"));
    c.apply(ask("q1", Some("t1")));
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "npm test".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    c.apply(Event::Permission {
        id: "p2".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: None,
        plan: None,
    });
    c.answered("p2", Answer::Allowed);
    c.apply(Event::AskWithdrawn { id: "q1".into() });
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Expired));
    assert_eq!(c.pending_ask(), None);
    assert_eq!(
        c.lane("t1").unwrap().status,
        LaneStatus::Waiting,
        "p1 waits"
    );
    c.apply(Event::AskWithdrawn { id: "p1".into() });
    let answer_of = |c: &Conversation, id: &str| {
        c.items().iter().find_map(|i| match i {
            Item::Permission { id: p, answer, .. } if p == id => Some(answer.clone()),
            _ => None,
        })
    };
    assert_eq!(answer_of(&c, "p1"), Some(Some(Answer::Withdrawn)));
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Working);
    assert_eq!(c.status(), Status::Working, "nothing waits");
    c.apply(Event::AskWithdrawn { id: "p2".into() });
    assert_eq!(answer_of(&c, "p2"), Some(Some(Answer::Allowed)));
}

#[test]
fn a_subagents_question_makes_its_lane_wait() {
    let mut c = Conversation::new();
    c.you("go".into(), Vec::new());
    c.apply(started("t1", "Reader"));
    c.apply(ask("q1", Some("t1")));
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Waiting);
    assert_eq!(c.status(), Status::Waiting);
    // A permission of its own as well: it waits until both are answered.
    c.apply(Event::Permission {
        id: "p1".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    c.reply("q1", Reply::Skipped);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Waiting);
    c.answered("p1", Answer::Allowed);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Working);
    // And the other way round: a permission answered while its question waits.
    c.apply(ask("q2", Some("t1")));
    c.apply(Event::Permission {
        id: "p2".into(),
        tool: "Bash".into(),
        what: "ls".into(),
        detail: String::new(),
        always: None,
        about: None,
        by: Some("t1".into()),
        plan: None,
    });
    c.answered("p2", Answer::Allowed);
    assert_eq!(c.lane("t1").unwrap().status, LaneStatus::Waiting);
    // Its lane's end expires it.
    c.apply(Event::SubagentEnded {
        id: "t1".into(),
        end: LaneEnd::Done,
    });
    assert_eq!(reply_of(&c, "q2"), Some(Reply::Expired));
    assert_eq!(c.pending_ask(), None);
}

#[test]
fn turn_end_and_process_end_expire_it() {
    for end in 0..4 {
        let mut c = Conversation::new();
        c.you("x".into(), vec![]);
        c.apply(ask("q1", None));
        match end {
            0 => c.apply(turn_done()),
            1 => c.process_ended(Some(1), ""),
            2 => c.process_gone(),
            _ => c.paused(),
        }
        assert_eq!(reply_of(&c, "q1"), Some(Reply::Expired), "{end}");
        assert_eq!(c.pending_ask(), None, "{end}");
        assert_ne!(c.status(), Status::Waiting, "{end}");
    }
}

#[test]
fn its_tool_result_closes_it() {
    let finished = |ok| Event::ToolFinished {
        id: "q1".into(),
        ok,
        summary: String::new(),
        output: None,
    };
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.apply(ask("q1", None));
    c.apply(finished(true));
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Answered(Vec::new())));
    assert_eq!(c.pending_ask(), None);
    // A failed result (an interrupt) leaves it not answered.
    let mut c = Conversation::new();
    c.apply(ask("q1", None));
    c.apply(finished(false));
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Expired));
    // Answered here first: its result keeps what you chose.
    let mut c = Conversation::new();
    c.apply(ask("q1", None));
    c.reply("q1", Reply::Skipped);
    c.apply(finished(false));
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Skipped));
}

/// The design review (fix 3): a restored result's reply closes the question with what you
/// chose, or as skipped; one already closed keeps its reply.
#[test]
fn a_replayed_reply_closes_it_with_your_answers() {
    let answers = vec![crate::providers::QAnswer {
        labels: vec!["Vitest".into()],
        other: None,
    }];
    let mut c = Conversation::new();
    c.past(vec![
        Past::Event(ask("q1", None)),
        Past::Event(Event::QuestionReplied {
            id: "q1".into(),
            answers: Some(answers.clone()),
        }),
        Past::Event(ask("q2", None)),
        Past::Event(Event::QuestionReplied {
            id: "q2".into(),
            answers: None,
        }),
    ]);
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Answered(answers)));
    assert_eq!(reply_of(&c, "q2"), Some(Reply::Skipped));
    assert_eq!(c.pending_ask(), None);
    let mut c = Conversation::new();
    c.apply(ask("q1", None));
    c.reply("q1", Reply::Expired);
    c.apply(Event::QuestionReplied {
        id: "q1".into(),
        answers: None,
    });
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Expired));
}

#[test]
fn history_never_leaves_one_open() {
    let mut c = Conversation::new();
    c.past(vec![
        Past::you("set up tests"),
        Past::Event(ask("q1", None)),
        Past::Event(Event::ToolFinished {
            id: "q1".into(),
            ok: true,
            summary: String::new(),
            output: None,
        }),
        Past::you("again"),
        Past::Event(ask("q2", None)),
    ]);
    assert_eq!(reply_of(&c, "q1"), Some(Reply::Answered(Vec::new())));
    assert_eq!(reply_of(&c, "q2"), Some(Reply::Expired));
    assert_eq!(c.pending_ask(), None);
    assert_eq!(c.status(), Status::Done);
}

#[test]
fn oldest_open_ask_wins() {
    let mut c = Conversation::new();
    c.you("x".into(), vec![]);
    c.apply(ask("q1", None));
    c.apply(ask("q2", None));
    assert_eq!(c.pending_ask(), Some(1));
    c.reply("q1", Reply::Skipped);
    assert_eq!(c.pending_ask(), Some(2));
    // A permission asked before the question goes first.
    let mut c = Conversation::new();
    c.apply(permission("p1"));
    c.apply(ask("q1", None));
    assert_eq!(c.oldest_ask(), Some(0));
    c.answered("p1", Answer::Allowed);
    assert_eq!(c.oldest_ask(), Some(1));
}

/// The cache is what a full scan finds, after every way items move.
#[test]
fn open_asks_matches_a_full_scan() {
    fn scan(c: &Conversation) -> Vec<usize> {
        c.items()
            .iter()
            .enumerate()
            .filter(|(_, i)| matches!(i, Item::Question { reply: None, .. }))
            .map(|(ix, _)| ix)
            .collect()
    }
    let check = |c: &Conversation, what: &str| assert_eq!(c.open_asks, scan(c), "{what}");
    let mut c = Conversation::new();
    c.past(vec![Past::You {
        text: "one".into(),
        id: Some("m1".into()),
    }]);
    c.apply(ask("q1", None));
    check(&c, "asked");
    c.you_as("two".into(), Vec::new(), Some("m2".into()));
    c.you_as("three".into(), Vec::new(), Some("m3".into()));
    c.apply(ask("q2", None));
    check(&c, "asked again");
    assert!(c.cancel_unread("m2"));
    check(&c, "a message before it taken back");
    let cut = c.cut_before(2).expect("a message of yours");
    check(&c, "cut");
    c.restore(cut);
    check(&c, "restored");
    let fork = c.forked_before(2, Item::Notice("fork".into())).unwrap();
    check(&fork, "forked");
    c.keep_first(2);
    check(&c, "kept the first two");
    c.apply(ask("q3", None));
    c.apply(Event::Cleared);
    check(&c, "cleared");
    assert!(c.open_asks.is_empty());
}

// ---- the agent activity chore ----

fn activity_of(derived: &str, check: Option<crate::agent_activity::Outcome>) -> Event {
    Event::Activity {
        id: "t1".into(),
        activity: Activity {
            derived: derived.into(),
            check: check.map(|outcome| crate::agent_activity::Check {
                what: crate::agent_activity::CheckWhat::Tests,
                scope: "cargo test".into(),
                outcome,
            }),
            ..Default::default()
        },
    }
}

fn finished_ok(id: &str, ok: bool) -> Event {
    Event::ToolFinished {
        id: id.into(),
        ok,
        summary: String::new(),
        output: None,
    }
}

fn tool_activity<'a>(c: &'a Conversation, id: &str) -> Option<&'a Activity> {
    c.items().iter().find_map(|i| match i {
        Item::Tool {
            id: t, activity, ..
        } if t == id => activity.as_deref(),
        _ => None,
    })
}

fn failed_check() -> Option<crate::agent_activity::Outcome> {
    Some(crate::agent_activity::Outcome::Failed {
        failed: Some(1),
        of: Some(3),
        first_error: None,
    })
}

#[test]
fn an_activity_is_stored_on_its_tool_and_replaced_at_its_finish() {
    let mut c = Conversation::new();
    c.apply(tool_started("t1"));
    assert!(tool_activity(&c, "t1").is_none());
    c.apply(activity_of("Reading api.rs", None));
    assert_eq!(tool_activity(&c, "t1").unwrap().derived, "Reading api.rs");
    c.apply(finished_ok("t1", true));
    c.apply(activity_of("Read api.rs", None));
    assert_eq!(tool_activity(&c, "t1").unwrap().derived, "Read api.rs");
}

#[test]
fn a_failure_the_narration_announced_is_planned() {
    let run = |narration: Option<&str>, said: Option<&str>| {
        let mut c = Conversation::new();
        if let Some(n) = narration {
            c.apply(done("m1", n));
        }
        c.apply(tool_started("t1"));
        c.apply(finished_ok("t1", false));
        let Event::Activity { id, mut activity } = activity_of("Ran tests", failed_check()) else {
            unreachable!()
        };
        activity.said = said.map(String::from);
        c.apply(Event::Activity { id, activity });
        tool_activity(&c, "t1").unwrap().planned_failure
    };
    assert!(run(Some("Write the failing test first (red first)."), None));
    assert!(!run(None, None));
    assert!(!run(Some("Run the tests."), None));
    assert!(run(None, Some("Run it, it should fail")));
}

#[test]
fn only_the_first_red_run_of_a_check_is_planned() {
    let failed_run = |c: &mut Conversation, id: &str| {
        c.apply(tool_started(id));
        c.apply(finished_ok(id, false));
        let Event::Activity { activity, .. } = activity_of("Ran tests", failed_check()) else {
            unreachable!()
        };
        c.apply(Event::Activity {
            id: id.into(),
            activity,
        });
    };
    let mut c = Conversation::new();
    c.you("add retries".into(), vec![]);
    c.apply(done("m1", "Write the failing test first (red first)."));
    failed_run(&mut c, "t1");
    c.apply(tool_started("t2"));
    c.apply(finished_ok("t2", true));
    failed_run(&mut c, "t3");
    assert!(tool_activity(&c, "t1").unwrap().planned_failure);
    assert!(
        !tool_activity(&c, "t3").unwrap().planned_failure,
        "the same check failing again after a change is a real failure"
    );
    // A new narration starts a new run: its announced failure is planned again.
    c.apply(done("m2", "Now another failing test first (red first)."));
    failed_run(&mut c, "t4");
    assert!(tool_activity(&c, "t4").unwrap().planned_failure);
}

#[test]
fn narration_is_the_text_just_before_the_run() {
    let mut c = Conversation::new();
    c.you("go".into(), vec![]);
    c.apply(done("m1", "A"));
    c.apply(tool_started("t1"));
    c.apply(tool_started("t2"));
    assert_eq!(c.narration_before(3), Some("A"));
    assert_eq!(c.narration_before(2), Some("A"));
    let mut c = Conversation::new();
    c.apply(done("m1", "A"));
    c.you("go".into(), vec![]);
    c.apply(tool_started("t1"));
    assert_eq!(c.narration_before(2), None);
    // A subagent's tool reads only its own lane's text.
    let mut c = Conversation::new();
    c.apply(done("m1", "Main says"));
    c.apply(Event::MessageDone {
        message: "m2".into(),
        text: "Lane says".into(),
        parent: Some("L".into()),
    });
    c.apply(done("m3", "Main again"));
    c.apply(Event::ToolStarted {
        id: "t1".into(),
        name: "Bash".into(),
        summary: "ls".into(),
        parent: Some("L".into()),
        detail: None,
        writes: Vec::new(),
        texts: Vec::new(),
    });
    assert_eq!(c.narration_before(3), Some("Lane says"));
}

#[test]
fn live_from_is_where_the_history_ends() {
    let mut c = Conversation::new();
    assert_eq!(c.live_from(), 0);
    c.past(vec![
        Past::You {
            text: "hi".into(),
            id: None,
        },
        Past::Event(done("m1", "hello")),
    ]);
    assert_eq!(c.live_from(), c.items().len());
    c.apply(Event::Cleared);
    assert_eq!(c.live_from(), 0);
}
