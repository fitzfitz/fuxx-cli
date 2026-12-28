use super::left::{Left, left_running};
use super::own::{may_sleep, new_descendants};
use super::*;
use fuxx_term::procs::Proc;

/// Review focus 3: a model picked and a message typed mid-turn — when the turn ends the change
/// is applied first, then the held message goes to the agent as it now is.
#[test]
fn held_change_goes_before_a_queued_message() {
    assert_eq!(send_order(1, 1, false), vec!["apply", "flush"]);
    assert_eq!(send_order(2, 3, false), vec!["apply", "flush"]);
    // Nothing held: the message just goes.
    assert_eq!(send_order(0, 1, false), vec!["flush"]);
    // Nothing typed: what was picked stays held for your next message.
    assert!(send_order(1, 0, false).is_empty());
    assert!(send_order(0, 0, false).is_empty());
}

/// The whole-branch review: a model picked mid-turn (Claude takes it only between turns), then a
/// message that goes mid-turn at once — that turn's end applies the pick, not the message after.
#[test]
fn a_message_sent_mid_turn_takes_the_held_change() {
    assert_eq!(send_order(1, 0, true), vec!["apply"]);
    assert_eq!(send_order(1, 1, true), vec!["apply", "flush"]);
    assert!(send_order(0, 0, true).is_empty());
}

const CLEAR: Busy = Busy {
    turn: false,
    waiting: false,
    lanes: false,
    tools: false,
    shells: false,
    queued: false,
    held_shared: false,
    starting: false,
};

/// Review focus 1: a permission or question waiting for you (or anything else running) keeps
/// the tab awake; only all clear is quiet.
#[test]
fn waiting_for_you_is_never_quiet() {
    assert!(quiet(&CLEAR));
    let each: [fn(&mut Busy); 8] = [
        |b| b.turn = true,
        |b| b.waiting = true,
        |b| b.lanes = true,
        |b| b.tools = true,
        |b| b.shells = true,
        |b| b.queued = true,
        |b| b.held_shared = true,
        |b| b.starting = true,
    ];
    for (i, set) in each.iter().enumerate() {
        let mut busy = CLEAR;
        set(&mut busy);
        assert!(!quiet(&busy), "field {i} alone keeps it awake");
    }
}

/// Your word, 2026-12-28 (it was 5).
#[test]
fn the_limit_is_ten_minutes() {
    assert_eq!(IDLE_AFTER, std::time::Duration::from_secs(600));
}

/// No agent helper is known by its commands.
fn no_helper(_: &[&str]) -> Option<&'static str> {
    None
}

fn proc(pid: u32, ppid: u32, stat: &str) -> Proc {
    Proc {
        pid,
        ppid,
        pgid: pid,
        tpgid: 0,
        stat: stat.into(),
        args: format!("p{pid}"),
    }
}

/// A process the agent started after its own start (a dev server and its child) keeps it
/// awake; its MCP servers from the start don't, and a zombie has ended.
#[test]
fn a_process_the_agent_started_keeps_it_awake() {
    let baseline: HashSet<u32> = [11].into();
    let table = [
        proc(1, 0, "S"),
        proc(10, 1, "S"),
        proc(11, 10, "S"),
        proc(12, 10, "S"),
        proc(13, 12, "R"),
        proc(20, 1, "S"),
    ];
    assert_eq!(new_descendants(&table, 10, &baseline), vec![12, 13]);
    let mut gone = table.clone();
    gone[3] = proc(12, 10, "Z");
    assert_eq!(new_descendants(&gone, 10, &baseline), vec![13]);
}

/// The whole-branch review: a dev server a turn put in the background (`npm run dev &`) whose
/// parent ended is reparented to launchd but stays in the agent's process group — which the sleep
/// would end. It keeps the tab awake; one in the group from the start doesn't.
#[test]
fn a_process_left_in_its_group_keeps_it_awake() {
    let in_group = |pid, ppid| Proc {
        pgid: 10,
        ..proc(pid, ppid, "S")
    };
    let table = [
        proc(1, 0, "S"),
        proc(10, 1, "S"),
        in_group(30, 1),
        in_group(31, 30),
    ];
    assert_eq!(new_descendants(&table, 10, &HashSet::new()), vec![30, 31]);
    let baseline: HashSet<u32> = [30, 31].into();
    assert!(new_descendants(&table, 10, &baseline).is_empty());
}

/// Review focus 2: the process list can't be read: the tab stays awake.
#[test]
fn no_process_list_stays_awake() {
    let baseline: HashSet<u32> = [11].into();
    assert!(!may_sleep(None, 10, &baseline, &no_helper));
    let table = [proc(10, 1, "S"), proc(11, 10, "S")];
    assert!(may_sleep(Some(&table), 10, &baseline, &no_helper));
    let busy = [proc(10, 1, "S"), proc(11, 10, "S"), proc(12, 11, "S")];
    assert!(!may_sleep(Some(&busy), 10, &baseline, &no_helper));
}

/// An asleep tab reads Idle where its status is worded; never while something runs (a guard:
/// a busy tab is never asleep).
#[test]
fn asleep_reads_idle() {
    assert_eq!(shown(Status::Done, true), Status::Idle);
    assert_eq!(shown(Status::Done, false), Status::Done);
    assert_eq!(shown(Status::Idle, true), Status::Idle);
    assert_eq!(shown(Status::Working, true), Status::Working);
    assert_eq!(shown(Status::Waiting, true), Status::Waiting);
}

#[test]
fn the_pill_says_idle_asleep() {
    let theme = fuxx_ui::theme::Theme::default();
    let pill = |asleep| crate::agent_top::pill(shown(Status::Done, asleep), false, &theme).word;
    assert_eq!(pill(true), "Idle");
    assert_eq!(pill(false), "Done");
}

/// Review focus 4: the same conversation open in another fuxx tab while this one sleeps —
/// sending says so and keeps the text; nothing starts.
#[test]
fn another_fuxx_tab_holds_it() {
    use fuxx_workspace::model::TabId;
    let (t1, t2) = (TabId(1), TabId(2));
    let open = |pairs: &[(TabId, &str)]| -> Vec<(TabId, String)> {
        pairs.iter().map(|(t, id)| (*t, id.to_string())).collect()
    };
    assert!(other_tab_holds(&open(&[(t1, "s"), (t2, "s")]), t1, "s"));
    assert!(!other_tab_holds(&open(&[(t1, "s")]), t1, "s"));
    assert!(!other_tab_holds(&open(&[(t1, "s"), (t2, "x")]), t1, "s"));
    assert_eq!(
        fuxx_tab_notice("Claude"),
        "Claude is open on this conversation in another fuxx tab — close it there first"
    );
}

/// Review focus 5: Enter twice on an asleep tab — one start; the second Enter waits (your text
/// stays in the box until the first is sent), so nothing goes twice.
#[test]
fn a_second_send_while_waking_waits() {
    assert_eq!(wake_step(true, false), Wake::Check);
    assert_eq!(wake_step(true, true), Wake::Wait);
    assert_eq!(wake_step(false, false), Wake::Send);
    assert_eq!(wake_step(false, true), Wake::Send);
}

/// Chore after M11ba (deferred minor 1): more typed while the wake's check runs — once the first
/// message goes, the box keeps only what was added; an edit elsewhere stays whole.
#[test]
fn a_second_enter_keeps_only_what_was_added() {
    let sent = "Fix the parser";
    assert_eq!(after_wake_box("Fix the parser", sent), "");
    assert_eq!(
        after_wake_box("Fix the parser and the lexer", sent),
        "and the lexer"
    );
    assert_eq!(after_wake_box("Fix the lexer", sent), "Fix the lexer");
}

/// Chore 2026-12-08: Claude through its ACP adapter. The agent is the adapter (`node
/// claude-agent-acp`); the `claude` CLI under it, in its group and no shell, is its own helper — but
/// a tool's shell under that helper (its own group) is a turn's, and keeps the tab awake. Seen: a
/// release watcher (`gh run view` in a loop) running when the tab fell asleep, its result lost.
#[test]
fn a_command_under_claudes_cli_keeps_it_awake() {
    let run = |pid, ppid, pgid, args: &str| Proc {
        pgid,
        args: args.into(),
        ..proc(pid, ppid, "S")
    };
    let table = [
        run(10, 1, 10, "node /usr/local/bin/claude-agent-acp"),
        run(
            11,
            10,
            10,
            "/usr/local/lib/claude-agent-sdk/claude --output-format stream-json",
        ),
        run(12, 11, 10, "node playwright-mcp"),
        run(13, 11, 10, "npm exec @upstash/context7-mcp"),
        run(14, 13, 10, "node context7-mcp"),
        run(
            40,
            11,
            40,
            "/bin/zsh -c source ~/.claude/shell-snapshots/s.sh && gh run watch",
        ),
        run(41, 40, 40, "gh run view 1 --json status"),
    ];
    // The CLI and the MCP server were there at the start; one started later is still its own.
    let baseline: HashSet<u32> = [11, 12].into();
    assert_eq!(new_descendants(&table, 10, &baseline), vec![40, 41]);
    assert!(!may_sleep(Some(&table), 10, &baseline, &no_helper));
    // The command over: it may sleep.
    assert!(may_sleep(Some(&table[..5]), 10, &baseline, &no_helper));
}

/// Chore after M11ba (deferred minor 5): an MCP server the agent starts on first use (directly under
/// it, in its group, not a shell) is its own, with its children; what a tool's shell runs (its
/// own group, or a shell in the agent's) keeps it awake.
#[test]
fn a_helper_the_agent_starts_later_lets_it_sleep() {
    let run = |pid, ppid, pgid, args: &str| Proc {
        pgid,
        args: args.into(),
        ..proc(pid, ppid, "S")
    };
    let table = [
        proc(10, 1, "S"),
        run(40, 10, 10, "npm exec @playwright/mcp@latest"),
        run(41, 40, 10, "node playwright-mcp"),
        run(50, 10, 50, "/bin/zsh -c npm run dev"),
        run(51, 50, 50, "node vite"),
        run(60, 10, 10, "/bin/bash -lc npm run dev"),
        run(61, 60, 10, "node vite"),
    ];
    assert_eq!(
        new_descendants(&table, 10, &HashSet::new()),
        vec![50, 51, 60, 61]
    );
}

/// Chore after M11ba (deferred minor 6): a tab never sent a message starts as a restart does — on
/// the conversation it was resumed from, never the empty session its first start opened (a
/// folder picked meanwhile gets a new one there).
#[test]
fn a_never_messaged_tab_wakes_on_a_new_conversation() {
    let s = |x: &str| Some(x.to_string());
    assert_eq!(resume_on_start(false, s("empty"), None), None);
    assert_eq!(resume_on_start(false, s("empty"), s("old")), s("old"));
    assert_eq!(resume_on_start(true, s("s-1"), s("old")), s("s-1"));
}

/// M11bb's Sleep: offered only when the 10-minute timer itself would let the tab sleep now.
fn agent_with(child: Option<Proc>) -> Vec<Proc> {
    let mut table = vec![proc(100, 1, "S"), proc(101, 100, "S")];
    table.extend(child);
    table
}

#[test]
fn can_sleep_now_true_when_quiet_and_own_only() {
    let baseline = (100, HashSet::from([101]));
    assert!(sleepable(
        Some(100),
        true,
        Some(&baseline),
        &agent_with(None),
        &no_helper
    ));
}

#[test]
fn can_sleep_now_false_with_a_leftover_process() {
    let baseline = (100, HashSet::from([101]));
    let server = Some(Proc {
        args: "node server.js".into(),
        ..proc(200, 100, "S")
    });
    assert!(!sleepable(
        Some(100),
        true,
        Some(&baseline),
        &agent_with(server),
        &no_helper
    ));
}

#[test]
fn can_sleep_now_false_before_baseline() {
    assert!(!sleepable(
        Some(100),
        true,
        None,
        &agent_with(None),
        &no_helper
    ));
    // A baseline from an earlier process of the tab's doesn't count.
    let old = (99, HashSet::new());
    assert!(!sleepable(
        Some(100),
        true,
        Some(&old),
        &agent_with(None),
        &no_helper
    ));
}

#[test]
fn can_sleep_now_false_when_not_still_or_no_agent() {
    let baseline = (100, HashSet::from([101]));
    assert!(!sleepable(
        Some(100),
        false,
        Some(&baseline),
        &agent_with(None),
        &no_helper
    ));
    assert!(!sleepable(
        None,
        true,
        Some(&baseline),
        &agent_with(None),
        &no_helper
    ));
}

#[test]
fn sleep_decides_on_a_table_read_just_now() {
    let baseline = (100, HashSet::from([101]));
    let clean = agent_with(None);
    let busy = agent_with(Some(Proc {
        args: "node server.js".into(),
        ..proc(200, 100, "S")
    }));
    assert!(sleeps_on(
        100,
        Some(100),
        true,
        Some(&baseline),
        Some(&clean),
        &no_helper
    ));
    assert!(
        !sleeps_on(
            100,
            Some(100),
            true,
            Some(&baseline),
            Some(&busy),
            &no_helper
        ),
        "a server started since the last read keeps it awake"
    );
    assert!(
        !sleeps_on(100, Some(100), true, Some(&baseline), None, &no_helper),
        "the list couldn't be read"
    );
    assert!(
        !sleeps_on(
            100,
            Some(300),
            true,
            Some(&baseline),
            Some(&clean),
            &no_helper
        ),
        "the agent restarted meanwhile"
    );
}

/// A Claude tab in a git repo as it was on 2026-12-28 (M11bl): the adapter 10, the `claude` CLI 11 in its group, and
/// Claude's git monitor in a group of its own (its shell 40, git 41, the shell 42 that ends them with Claude); `more`
/// runs beside it.
fn with_git_monitor(more: &[(u32, u32, u32, &str)]) -> Vec<Proc> {
    const MONITOR: &str =
        "/bin/sh -c exec 3<&0; \"$@\" & sh /opt/homebrew/bin/git fsmonitor--daemon run";
    let tree = [
        (10, 1, 10, "node /usr/local/bin/claude-agent-acp"),
        (
            11,
            10,
            10,
            "/usr/local/lib/claude-agent-sdk/claude --verbose",
        ),
        (40, 11, 40, MONITOR),
        (41, 40, 40, "/opt/homebrew/bin/git fsmonitor--daemon run"),
        (42, 40, 40, MONITOR),
    ];
    tree.iter()
        .chain(more)
        .map(|&(pid, ppid, pgid, args)| Proc {
            pgid,
            args: args.into(),
            ..proc(pid, ppid, "S")
        })
        .collect()
}

/// What Claude's provider answers.
fn claudes(group: &[&str]) -> Option<&'static str> {
    fuxx_agent::providers::by_name("claude")?.own_helper(group)
}

/// Your report, 2026-12-28 ("some of the processes are idle but they still cost memory"): the git monitor Claude runs
/// for itself kept every tab in a git repo awake for good. It is Claude's own, named even when it was there at the start.
#[test]
fn the_git_monitor_lets_it_sleep() {
    let table = with_git_monitor(&[]);
    for baseline in [HashSet::from([11]), HashSet::from([11, 40, 41, 42])] {
        let left = left_running(&table, 10, &baseline, &claudes);
        assert_eq!(
            left,
            Left {
                work: vec![],
                helpers: vec!["Git file monitor"]
            }
        );
        assert!(may_sleep(Some(&table), 10, &baseline, &claudes));
    }
}

/// Review focus 4: a shell that runs the git monitor and something else is work, whole.
#[test]
fn a_shell_with_more_than_the_git_monitor_is_work() {
    let table = with_git_monitor(&[(43, 40, 40, "node vite")]);
    let baseline = HashSet::from([11]);
    let left = left_running(&table, 10, &baseline, &claudes);
    assert_eq!(left.work, vec![40, 41, 42, 43]);
    assert!(left.helpers.is_empty());
    assert!(!may_sleep(Some(&table), 10, &baseline, &claudes));
}

#[test]
fn a_dev_server_beside_the_git_monitor_keeps_it_awake() {
    let table = with_git_monitor(&[
        (50, 11, 50, "/bin/zsh -c npm run dev"),
        (51, 50, 50, "node vite"),
    ]);
    let baseline = HashSet::from([11]);
    let left = left_running(&table, 10, &baseline, &claudes);
    assert_eq!(left.work, vec![50, 51]);
    assert_eq!(left.helpers, vec!["Git file monitor"]);
    assert!(!may_sleep(Some(&table), 10, &baseline, &claudes));
}

/// Only the agent's own provider can say what is its helper.
#[test]
fn another_agents_monitor_is_work() {
    let left = left_running(&with_git_monitor(&[]), 10, &HashSet::from([11]), &no_helper);
    assert_eq!(left.work, vec![40, 41, 42]);
    assert!(left.helpers.is_empty());
}

/// M11bl: what still runs is said only of a finished, awake tab.
#[test]
fn an_asleep_or_ended_tab_says_nothing_runs() {
    assert_eq!(shown_running(Status::Done, false, 2), 2);
    assert_eq!(shown_running(Status::Idle, false, 1), 1);
    assert_eq!(shown_running(Status::Done, true, 2), 0, "asleep");
    for busy in [Status::Working, Status::Waiting] {
        assert_eq!(shown_running(busy, false, 2), 0, "{busy:?}");
    }
}

/// Codex as it was on 2026-12-28: `codex` 10, the helper it starts with its first command 20, in a group of its own, and
/// a command 30 (no shell around it).
fn codex_with(command: bool) -> Vec<Proc> {
    let mut tree = vec![(10, 1, 10, "codex app-server"), (20, 10, 20, HOST)];
    if command {
        tree.push((30, 10, 30, "node vite"));
    }
    tree.into_iter()
        .map(|(pid, ppid, pgid, args)| Proc {
            pgid,
            args: args.into(),
            ..proc(pid, ppid, "S")
        })
        .collect()
}

const HOST: &str = "/opt/homebrew/bin/codex-code-mode-host";

/// What Codex's provider answers.
fn codexs(group: &[&str]) -> Option<&'static str> {
    use fuxx_agent::providers::protocol::{Protocol, tab_provider};
    fuxx_agent::providers::by_name(&tab_provider("codex", Protocol::Acp))?.own_helper(group)
}

/// Your first message 20 seconds or more after Codex started: its helper came after the reading, and kept the tab awake
/// for good.
#[test]
fn codexs_code_runner_lets_it_sleep() {
    let left = left_running(&codex_with(false), 10, &HashSet::new(), &codexs);
    assert!(left.work.is_empty(), "{:?}", left.work);
    assert_eq!(left.helpers, vec!["Code runner"]);
    let left = left_running(&codex_with(true), 10, &HashSet::new(), &codexs);
    assert_eq!(left.work, vec![30], "a command beside it is work");
}

/// A command the agent starts in its first 20 seconds is work; what was there before its first call is its own.
#[test]
fn what_starts_with_the_first_call_is_not_its_own() {
    let secs = Duration::from_secs;
    let table = [
        proc(10, 1, "S"),
        proc(11, 10, "S"),
        proc(12, 11, "S"),
        proc(30, 10, "S"),
        proc(31, 30, "S"),
    ];
    let ages = [(10, 20), (11, 19), (12, 17), (30, 8), (31, 7)]
        .map(|(pid, age)| (pid, secs(age)))
        .into();
    let own = |ages, call| own_at_start(&table, 10, ages, call);
    // The first call 8.4 s ago: `ps` tells whole seconds, so the one of 8 s could be from after it.
    assert_eq!(
        own(Some(&ages), Some(Duration::from_millis(8400))),
        HashSet::from([11, 12])
    );
    // No call yet, or no ages: all of it, as before.
    let all = HashSet::from([11, 12, 30, 31]);
    assert_eq!(own(Some(&ages), None), all);
    assert_eq!(own(None, Some(secs(8))), all);
    // Within a second of the call: taken for work, which only keeps the tab awake.
    assert_eq!(own(Some(&ages), Some(secs(17))), HashSet::from([11]));
}
