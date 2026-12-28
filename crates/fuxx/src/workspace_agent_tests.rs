use super::*;
use fuxx_agent::providers::claude::CLAUDE;

fn tabs(list: &[(u64, bool)]) -> Vec<(TabId, bool)> {
    list.iter().map(|&(id, ok)| (TabId(id), ok)).collect()
}

#[test]
fn pick_takes_the_last_used_then_reading_order() {
    let list = tabs(&[(1, true), (2, true), (3, true)]);
    assert_eq!(pick_agent_tab(&list, Some(TabId(2))), Some(TabId(2)));
    // Gone (not listed): the first in reading order.
    assert_eq!(pick_agent_tab(&list, Some(TabId(9))), Some(TabId(1)));
    assert_eq!(pick_agent_tab(&list, None), Some(TabId(1)));
    assert_eq!(pick_agent_tab(&[], Some(TabId(1))), None);
}

#[test]
fn pick_skips_tabs_that_failed() {
    let list = tabs(&[(1, false), (2, true), (3, false)]);
    // The last used one failed to start: not picked.
    assert_eq!(pick_agent_tab(&list, Some(TabId(1))), Some(TabId(2)));
    assert_eq!(pick_agent_tab(&list, Some(TabId(3))), Some(TabId(2)));
    assert_eq!(pick_agent_tab(&tabs(&[(1, false)]), None), None);
}

/// A new tab still waiting for its view counts as attachable by the caller, so a second
/// Ask finds it instead of opening another.
#[test]
fn a_waiting_new_tab_is_a_target() {
    let list = tabs(&[(1, true)]);
    assert_eq!(pick_agent_tab(&list, Some(TabId(1))), Some(TabId(1)));
    assert_eq!(pick_agent_tab(&list, None), Some(TabId(1)));
    // The new tab, last used, beside an older one: still the new one.
    let list = tabs(&[(1, true), (5, true)]);
    assert_eq!(pick_agent_tab(&list, Some(TabId(5))), Some(TabId(5)));
}

#[test]
fn ask_agent_falls_back_to_last_anywhere_then_claude() {
    assert_eq!(ask_agent(Some("agy"), Some("claude")), "agy");
    assert_eq!(ask_agent(None, Some("agy")), "agy");
    assert_eq!(ask_agent(None, None), "claude");
}

/// The classic view types the provider's resume command into a shell: only for an id of
/// the provider's shape (anything else could be a shell command).
#[test]
fn a_classic_command_is_typed_only_for_an_id_of_the_provider_s_shape() {
    const ID: &str = "0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c";
    assert_eq!(
        classic_command(&CLAUDE, ID).as_deref(),
        Some("claude --resume 0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c")
    );
    for bad in [
        "",
        "abc",
        "x; rm -rf ~",
        "$(open -a Calculator)",
        &format!("{ID} &"),
    ] {
        assert_eq!(classic_command(&CLAUDE, bad), None, "{bad}");
    }
    assert_eq!(
        bad_id_notice("Claude"),
        "Claude's conversation id doesn't look right, so the classic view didn't open"
    );
}

/// Another conversation's session id (a UUID, as Claude's are).
const OTHER: &str = "0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c";

#[test]
fn a_native_claude_resume_with_equals_holds_it() {
    const ID: &str = "5f1e2d3c-4b5a-4968-8776-655443322110";
    let row = |args: &str| ps(&format!("  700     1   700   700 S+   {args}\n"));
    for args in [
        format!("claude --resume={ID}"),
        format!("claude --session-id={ID}"),
    ] {
        assert_eq!(
            conversation_holder(Some(&row(&args)), &CLAUDE, ID, &[], &Classic::Closed),
            Holder::Held,
            "{args}"
        );
    }
    // Another conversation's, and the tab's own: free.
    let other = row(&format!("claude --resume={OTHER}"));
    assert_eq!(
        conversation_holder(Some(&other), &CLAUDE, ID, &[], &Classic::Closed),
        Holder::Free
    );
    let own = row(&format!("claude --resume={ID}"));
    assert_eq!(
        conversation_holder(Some(&own), &CLAUDE, ID, &[700], &Classic::Closed),
        Holder::Free
    );
}

/// R13 holds for a provider other than Claude: an `agy` (a native binary, its arguments as
/// given) opened by `classic_argv` (`agy --conversation <id>`), typed with `=`, or run by
/// path, holds the conversation; the tab's own `agy -p= … --conversation <id>`, another
/// conversation's, and a `claude` naming the same id don't.
#[test]
fn a_classic_agy_holds_its_conversation() {
    use fuxx_agent::providers::agy::AGY;
    const ID: &str = "6a1c234d-7469-40ef-b093-c74ad8006c28";
    let classic = AGY.classic_argv(ID).join(" ");
    let table = ps(&format!(
        "  500     1   500   600 Ss   -zsh\n  600   500   600   600 S+   {classic}\n  \
             900     1   900     0 Ss   agy -p= --input-format stream-json --output-format \
             stream-json --mode accept-edits --conversation {ID}\n"
    ));
    assert_eq!(
        conversation_holder(Some(&table), &AGY, ID, &[900], &Classic::Closed),
        Holder::Held
    );
    assert_eq!(
        conversation_holder(Some(&table), &AGY, ID, &[900], &Classic::Shell(500)),
        Holder::Held
    );
    let row = |args: &str| ps(&format!("  700     1   700   700 S+   {args}\n"));
    for (args, holder) in [
        (format!("agy --conversation={ID}"), Holder::Held),
        (
            format!("/Users/me/.local/bin/agy --mode plan --conversation {ID}"),
            Holder::Held,
        ),
        (format!("agy --conversation {OTHER}"), Holder::Free),
        (format!("claude --resume {ID}"), Holder::Free),
    ] {
        assert_eq!(
            conversation_holder(Some(&row(&args)), &AGY, ID, &[], &Classic::Closed),
            holder,
            "{args}"
        );
    }
    // Only the tab's own process left: free.
    let own = ps(&format!(
        "  900     1   900     0 Ss   agy -p= --mode auto --conversation {ID}\n"
    ));
    assert_eq!(
        conversation_holder(Some(&own), &AGY, ID, &[900], &Classic::Closed),
        Holder::Free
    );
    // A background-service classic view: an `agy -c` there may be it; another id is not.
    let blind = Classic::Blind(vec![900]);
    for (args, holder) in [
        ("agy -c".to_string(), Holder::Held),
        (format!("agy --conversation {OTHER}"), Holder::Free),
    ] {
        assert_eq!(
            conversation_holder(Some(&row(&args)), &AGY, ID, &[900], &blind),
            holder,
            "{args}"
        );
    }
}

#[test]
fn a_saved_service_classic_view_this_run_cant_see_stays_blind() {
    let agents = || vec![900];
    let blind = Classic::Blind(vec![900]);
    let nothing = |_: u64| None;
    let service7 = |id: u64| {
        (id == 7).then_some(SeenTerminal {
            service: Some(7),
            shell: None,
        })
    };
    // A local terminal of this run that only shares the saved session's number.
    let local7 = |id: u64| {
        (id == 7).then_some(SeenTerminal {
            service: None,
            shell: Some(500),
        })
    };
    let local3 = |id: u64| {
        (id == 3).then_some(SeenTerminal {
            service: None,
            shell: Some(500),
        })
    };
    // Saved, but not in this run's list (the service couldn't be reached, or adopting it
    // failed): its classic terminal may still run the agent → blind, never closed.
    assert_eq!(
        classic_state(Some((7, false)), Some(7), nothing, agents()),
        (blind.clone(), None)
    );
    assert_eq!(
        classic_state(None, Some(7), nothing, agents()),
        (blind.clone(), None)
    );
    // A local session whose id equals the saved one is not it: blind, not its shell.
    assert_eq!(
        classic_state(Some((7, false)), Some(7), local7, agents()),
        (blind.clone(), None)
    );
    assert_eq!(classic_state(None, Some(7), local7, agents()).0, blind);
    // The service's own session 7: blind (no shell pid), and it's the terminal to name.
    assert_eq!(
        classic_state(Some((7, false)), Some(7), service7, agents()),
        (blind.clone(), Some(7))
    );
    // A local classic view of this run (never saved): its shell; gone, closed.
    assert_eq!(
        classic_state(Some((3, false)), None, local3, agents()),
        (Classic::Shell(500), Some(3))
    );
    assert_eq!(
        classic_state(Some((3, false)), None, nothing, agents()),
        (Classic::Closed, None)
    );
    assert_eq!(
        classic_state(None, None, local3, agents()),
        (Classic::Closed, None)
    );
    // Opened moments ago: starting, whatever `ps` will say; its terminal already gone,
    // closed.
    assert_eq!(
        classic_state(Some((3, true)), None, local3, agents()),
        (Classic::Starting, Some(3))
    );
    assert_eq!(
        classic_state(Some((3, true)), None, nothing, agents()),
        (Classic::Closed, None)
    );
    // So an npm `claude` left in that unseen service terminal holds the conversation.
    let t = ps(NPM);
    let (classic, _) = classic_state(Some((7, false)), Some(7), local7, vec![900, 950]);
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &classic),
        Holder::Held
    );
}

#[test]
fn a_new_agent_tab_starts_where_the_terminal_is_now() {
    let p = |s: &str| Some(PathBuf::from(s));
    assert_eq!(
        new_agent_folder(p("/w/app/src"), p("/w/other"), p("/w/app")),
        p("/w/app/src"),
        "its terminal's folder now"
    );
    assert_eq!(
        new_agent_folder(None, p("/w/other"), p("/w/app")),
        p("/w/other"),
        "else the active terminal's"
    );
    assert_eq!(new_agent_folder(None, None, p("/w/app")), p("/w/app"));
    assert_eq!(new_agent_folder(None, None, None), None, "your home");
}

#[test]
fn launch_plan_follows_the_provider() {
    let p = |n: &str, c: &str| Preset {
        name: n.into(),
        command: c.into(),
    };
    assert_eq!(
        launch_plan_for(&p("claude", "claude")),
        LaunchPlan::ShellThenAgent("claude")
    );
    assert_eq!(
        launch_plan_for(&p("claude", "claude --model sonnet")),
        LaunchPlan::ShellThenAgent("claude")
    );
    assert_eq!(launch_plan_for(&p("aider", "aider")), LaunchPlan::Classic);
}

#[test]
fn an_unnamed_shell_row_takes_the_agent_label() {
    assert_eq!(agent_row_label(Some("Claude"), false), Some("Claude"));
    assert_eq!(agent_row_label(Some("Claude"), true), None);
    assert_eq!(agent_row_label(None, false), None);
}

#[test]
fn sending_after_classic_view_never_makes_a_second_writer() {
    assert_eq!(after_classic(false, false), AfterClassic::Send);
    assert_eq!(after_classic(false, true), AfterClassic::Send);
    assert_eq!(after_classic(true, true), AfterClassic::Warn);
    assert_eq!(after_classic(true, false), AfterClassic::Respawn);
    // Another fuxx tab on it (M11ba): said as such, wherever a classic view is.
    let notice = held_notice("Claude", &Holder::FuxxTab, Some("Terminal 2"));
    assert_eq!(notice, crate::agent_tab::idle::fuxx_tab_notice("Claude"));
}

fn ps(text: &str) -> Vec<Proc> {
    procs::parse_ps(text)
}

/// `ps` as it would read with a native (`claude` binary) classic terminal's
/// `claude --resume c1`: its shell 500 (a local terminal, at no prompt: `claude` has it) and
/// that `claude`; another conversation's `claude`; the tab's own `claude -p … --resume c1`
/// (group 900, which it leads) and a tool its agent runs (in that group).
const TABLE: &str = "\
  500     1   500   600 Ss   -zsh
  600   500   600   600 S+   claude --resume c1
  700     1   700   700 S+   claude --resume c2
  900     1   900     0 Ss   claude -p --input-format stream-json --resume c1
  901   900   900     0 S    /bin/zsh -c npm test
";

/// The same with npm's `claude` (node): it sets `process.title = "claude"`, which writes
/// over its arguments, so `ps` shows each one as `claude` alone, `--resume c1` gone. The
/// classic terminal's (600), another conversation's run natively elsewhere (700), the
/// tab's own (900, with a tool in its group) and another agent tab's (950).
const NPM: &str = "\
  500     1   500   600 Ss   -zsh
  600   500   600   600 S+   claude
  700     1   700   700 S+   claude --resume 0b3c4a5e-1f2d-4e6a-9b8c-7d6e5f4a3b2c
  900     1   900     0 Ss   claude
  901   900   900     0 S    /bin/zsh -c npm test
  950     1   950     0 Ss   claude
";

#[test]
fn an_npm_claude_in_a_blind_classic_view_holds_it() {
    let t = ps(NPM);
    // A local classic terminal: its shell shows `claude` in front.
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &Classic::Shell(500)),
        Holder::Held
    );
    // A background-service one (no shell pid): its `claude` lost the id; it may be it.
    let agents = Classic::Blind(vec![900, 950]);
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &agents),
        Holder::Held
    );
    // Quit there: fuxx's own agents and another conversation's `claude` hold nothing.
    let quit = ps(&NPM.replace("  600   500   600   600 S+   claude\n", ""));
    assert_eq!(
        conversation_holder(Some(&quit), &CLAUDE, "c1", &[900], &agents),
        Holder::Free
    );
    // `claude -c` or a bare `claude --resume` there may be it too; another session id is not.
    for (args, holder) in [
        ("claude -c", Holder::Held),
        ("claude --resume", Holder::Held),
        // A prompt as `ps` joins it, and the picker's search: no session id there.
        ("claude -c fix the grep -r foo call", Holder::Held),
        ("claude --resume searchterm", Holder::Held),
        ("claude --resume=searchterm", Holder::Held),
        ("claude -r OTHER", Holder::Free),
        ("claude --resume=OTHER", Holder::Free),
        ("claude --session-id OTHER", Holder::Free),
    ] {
        let args = args.replace("OTHER", OTHER);
        let t = ps(&format!("  600   500   600   600 S+   {args}\n"));
        assert_eq!(
            conversation_holder(Some(&t), &CLAUDE, "c1", &[], &agents),
            holder,
            "{args}"
        );
    }
}

#[test]
fn a_restored_tab_counts_on_its_classic_view_while_its_session_lives() {
    // An older file (no classic view noted), or a local one (never noted): closed.
    assert_eq!(
        restored_classic(None, Some(&[7]), vec![900]),
        Classic::Closed
    );
    assert_eq!(restored_classic(None, None, vec![]), Classic::Closed);
    // Its session still there: blind (an npm `claude` there hides its arguments).
    assert_eq!(
        restored_classic(Some(7), Some(&[3, 7]), vec![900]),
        Classic::Blind(vec![900])
    );
    // Gone: closed.
    assert_eq!(
        restored_classic(Some(7), Some(&[3]), vec![900]),
        Classic::Closed
    );
    // The service couldn't be asked: it may be there.
    assert_eq!(
        restored_classic(Some(7), None, vec![900]),
        Classic::Blind(vec![900])
    );
    // So an npm `claude` left running there holds the restored tab's conversation.
    let t = ps(NPM);
    let classic = restored_classic(Some(7), Some(&[7]), vec![]);
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[], &classic),
        Holder::Held
    );
}

#[test]
fn a_late_check_sees_a_classic_view_opened_meanwhile() {
    let at = Instant::now();
    let later = at + std::time::Duration::from_secs(1);
    assert!(!classic_changed(false, None, None));
    assert!(!classic_changed(false, Some((3, at)), Some((3, at))));
    // It started opening, or it opened, or another one did: stale.
    assert!(classic_changed(true, None, None));
    assert!(classic_changed(true, Some((3, at)), Some((3, at))));
    assert!(classic_changed(false, None, Some((4, later))));
    assert!(classic_changed(false, Some((3, at)), Some((4, later))));
}

#[test]
fn the_classic_view_never_opens_beside_a_live_process() {
    assert_eq!(reap_wait(true, false), ReapWait::Open);
    assert_eq!(reap_wait(true, true), ReapWait::Open);
    assert_eq!(reap_wait(false, false), ReapWait::Wait);
    assert_eq!(reap_wait(false, true), ReapWait::Refuse);
}

#[test]
fn a_classic_claude_holds_its_conversation() {
    let t = ps(TABLE);
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &Classic::Shell(500)),
        Holder::Held
    );
    // A daemon session's terminal: fuxx has no shell pid; the process itself says it.
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &Classic::Closed),
        Holder::Held
    );
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c2", &[], &Classic::Closed),
        Holder::Held
    );
}

#[test]
fn the_tabs_own_process_group_is_not_a_holder() {
    let t = ps(&TABLE.replace("  600   500   600   600 S+   claude --resume c1\n", ""));
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[900], &Classic::Closed),
        Holder::Free
    );
    // Without excluding it, its own process would hold it.
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[], &Classic::Closed),
        Holder::Held
    );
    // A zombie holds nothing; nor does another program naming the id.
    let z = ps("  600   500   600   600 Z+   claude --resume c1\n  610 1 610 0 S vim c1\n");
    assert_eq!(
        conversation_holder(Some(&z), &CLAUDE, "c1", &[], &Classic::Closed),
        Holder::Free
    );
}

#[test]
fn a_claude_typed_in_the_classic_terminal_holds_it() {
    // `claude -c` (no id in its arguments) in front of the classic terminal's shell.
    let t = ps("  500     1   500   600 Ss   -zsh\n  600   500   600   600 S+   claude -c\n");
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[], &Classic::Shell(500)),
        Holder::Held
    );
    // At its prompt: free.
    let t = ps("  500     1   500   500 Ss+  -zsh\n");
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[], &Classic::Shell(500)),
        Holder::Free
    );
    // Opened moments ago: its `claude` may not have started yet.
    assert_eq!(
        conversation_holder(Some(&t), &CLAUDE, "c1", &[], &Classic::Starting),
        Holder::Held
    );
}

#[test]
fn a_failed_ps_never_lets_the_tab_respawn() {
    let holder = conversation_holder(None, &CLAUDE, "c1", &[], &Classic::Closed);
    assert_eq!(holder, Holder::Unchecked);
    assert_eq!(
        after_classic(true, holder != Holder::Free),
        AfterClassic::Warn
    );
    assert!(held_notice("Claude", &holder, None).starts_with("Couldn't check"));
}

#[test]
fn a_resumed_tab_held_elsewhere_starts_paused() {
    assert!(starts_paused(true, &Holder::Held));
    assert!(starts_paused(true, &Holder::Unchecked));
    assert!(!starts_paused(true, &Holder::Free));
    assert!(!starts_paused(false, &Holder::Free));
}

#[test]
fn waiting_agent_beats_idle_shell() {
    assert_eq!(
        row_winner(Some((0, Status::Idle)), &[(TabId(7), Status::Waiting, 0)]),
        Some(RowWinner::Agent(TabId(7)))
    );
}

#[test]
fn a_tie_goes_to_the_terminal() {
    assert_eq!(
        row_winner(Some((0, Status::Done)), &[(TabId(7), Status::Done, 0)]),
        Some(RowWinner::Terminal(0))
    );
    // Between agent tabs, to the first in reading order.
    assert_eq!(
        row_winner(
            Some((0, Status::Idle)),
            &[
                (TabId(4), Status::Working, 0),
                (TabId(2), Status::Working, 0)
            ]
        ),
        Some(RowWinner::Agent(TabId(4)))
    );
}

/// M11bl: between equally urgent ones, the agent tab with something running wins (its row says so); a more urgent
/// one still comes first.
#[test]
fn a_tie_goes_to_the_tab_with_something_running() {
    let (idle, done) = (Status::Idle, Status::Done);
    let agent = |id| Some(RowWinner::Agent(TabId(id)));
    assert_eq!(
        row_winner(Some((0, idle)), &[(TabId(7), idle, 1)]),
        agent(7)
    );
    assert_eq!(
        row_winner(Some((0, done)), &[(TabId(7), idle, 1)]),
        Some(RowWinner::Terminal(0))
    );
    assert_eq!(
        row_winner(Some((0, idle)), &[(TabId(7), idle, 0)]),
        Some(RowWinner::Terminal(0))
    );
    // Between agent tabs too; two that both run something: the first in reading order.
    let tabs = [
        (TabId(4), done, 0),
        (TabId(2), done, 2),
        (TabId(3), done, 5),
    ];
    assert_eq!(row_winner(None, &tabs), agent(2));
}

#[test]
fn no_agents_is_the_terminal() {
    assert_eq!(
        row_winner(Some((2, Status::Working)), &[]),
        Some(RowWinner::Terminal(2))
    );
    assert_eq!(row_winner(None, &[]), None);
}

#[test]
fn an_agent_only_workspace_has_an_agent_subject() {
    assert_eq!(
        row_winner(None, &[(TabId(3), Status::Idle, 0)]),
        Some(RowWinner::Agent(TabId(3)))
    );
}

#[test]
fn an_unknown_provider_looks_grey_with_its_name() {
    assert_eq!(provider_look("gone"), ("gone".into(), "?", 0x6b6b6b));
    let (label, badge, _) = provider_look("claude");
    assert_eq!((label.as_ref(), badge), ("Claude", "CC"));
}

/// Your report (2026-11-21): a row whose terminal works beside a finished agent tab shows
/// the work, not the ✓ (the agent tab wins only when it needs you more).
#[test]
fn a_working_terminal_beats_a_finished_agent_tab() {
    let tab = TabId(7);
    assert_eq!(
        row_winner(Some((0, Status::Working)), &[(tab, Status::Done, 0)]),
        Some(RowWinner::Terminal(0))
    );
    assert_eq!(
        row_winner(Some((0, Status::Working)), &[(tab, Status::Waiting, 0)]),
        Some(RowWinner::Agent(tab))
    );
}

/// A native-only agent (Codex) opens in a shell first, then the agent (moved here from the providers'
/// tests in Arch 2c: the launch plan is the app's).
#[test]
fn native_only_presets_open_agent_tabs_whatever_the_toggle() {
    let codex = fuxx_agent::presets::Preset {
        name: "codex".into(),
        command: "codex".into(),
    };
    assert_eq!(launch_plan_for(&codex), LaunchPlan::ShellThenAgent("codex"));
}

/// The app's tests and scenes never read or show your own agent folders: in the app's test build
/// every provider sees the fixtures' scrubbed home (Arch 2c: the providers are their own crate, so
/// the app's tests turn this on through `fuxx-agent/test-support`).
#[test]
fn agents_see_the_scrubbed_home_in_the_apps_tests() {
    const { assert!(fuxx_agent::providers::SCRUBBED_HOME) };
    assert_eq!(
        fuxx_agent::providers::here_home(),
        Some(std::path::PathBuf::from("/Users/me"))
    );
}

/// A native agent is told the app's own version when fuxx says hello (`clientInfo`), not the
/// agent core crate's (Arch 2c review: the move made it 0.1.0).
#[test]
fn native_agents_are_told_the_apps_version() {
    use fuxx_agent::providers::{by_name, test_support::acp_start};
    let mut t = by_name("claude+acp")
        .expect("Claude's native twin")
        .translator_for(&acp_start(None), true);
    let hello = t.hello();
    let init: serde_json::Value = serde_json::from_str(&hello[0]).expect("a JSON line");
    assert_eq!(init["method"], "initialize");
    assert_eq!(
        init["params"]["clientInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
}
