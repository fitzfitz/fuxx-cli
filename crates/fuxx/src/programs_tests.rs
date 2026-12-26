use super::*;
use fuxx_term::procs::parse_ps;

/// Chore (2026-11-17): an agent that ended takes its row's agent name with it once the
/// shell (or another program) is in front; one still running, one never seen running (a
/// preset typed but not started yet) and one whose front can't be looked up keep theirs.
#[test]
fn a_terminal_whose_agent_ended_goes_back_to_its_shell() {
    use std::collections::HashMap;
    let map = |ids: &[u64]| -> HashMap<u64, String> {
        ids.iter().map(|&id| (id, "claude".to_string())).collect()
    };
    let state = |id: u64| match id {
        1 | 4 => ProgramState::Prompt,
        2 => ProgramState::Running("vim".into()),
        3 => ProgramState::Unknown,
        _ => ProgramState::Running("claude".into()),
    };
    // 1 at its prompt and 2 in vim: ended. 3: unknown, kept. 5 still runs it.
    let mut ended = agents_ended(&map(&[1, 2, 3, 5]), &map(&[5]), state);
    ended.sort_unstable();
    assert_eq!(ended, [1, 2]);
    // 4 was never an agent (a preset not started yet): nothing ended.
    assert!(agents_ended(&map(&[]), &map(&[]), state).is_empty());
    assert!(agents_ended(&map(&[5]), &map(&[5]), state).is_empty());
}

/// The watch's readings, one terminal (1) running `claude`: an end is confirmed only when
/// seen twice in a row (a looping preset's moment at the prompt isn't one), never while the
/// agent is a stopped job (Ctrl-Z) or what's in front can't be looked up.
#[test]
fn an_agent_s_end_is_confirmed_on_two_readings() {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    let front = RefCell::new(ProgramState::Unknown);
    let suspended = Cell::new(false);
    let mut watched: HashMap<u64, String> = HashMap::new();
    let mut leaving = HashMap::new();
    let mut read = |seen: ProgramState| {
        *front.borrow_mut() = seen.clone();
        let now: HashMap<u64, String> = match &seen {
            ProgramState::Running(p) if p == "claude" => HashMap::from([(1, "claude".into())]),
            _ => HashMap::new(),
        };
        let ended = agents_settled(
            &watched,
            &now,
            &mut leaving,
            |_| front.borrow().clone(),
            |id, agent| id == 1 && agent == "claude" && suspended.get(),
        );
        watched = now;
        ended
    };
    let claude = || ProgramState::Running("claude".into());
    assert!(read(claude()).is_empty(), "it starts");
    // Running → Prompt → Running (a loop's moment at the prompt): kept.
    assert!(
        read(ProgramState::Prompt).is_empty(),
        "one reading isn't an end"
    );
    assert!(read(claude()).is_empty(), "it's back");
    assert!(read(ProgramState::Prompt).is_empty());
    // Prompt again: it ended, once.
    assert_eq!(read(ProgramState::Prompt), [1], "two readings: ended");
    assert!(read(ProgramState::Prompt).is_empty(), "said once");
    // Another program in front counts as the shell's prompt does.
    read(claude());
    read(ProgramState::Running("vim".into()));
    assert_eq!(read(ProgramState::Running("vim".into())), [1]);
    // Ctrl-Z: stopped below the shell, never an end while it's there; killed, it is.
    read(claude());
    suspended.set(true);
    assert!(read(ProgramState::Prompt).is_empty());
    assert!(
        read(ProgramState::Prompt).is_empty(),
        "suspended, not ended"
    );
    assert!(read(ProgramState::Prompt).is_empty());
    suspended.set(false);
    assert_eq!(read(ProgramState::Prompt), [1], "killed: ended");
    // What's in front unknown (the look-up lost it): not an end.
    read(claude());
    assert!(read(ProgramState::Unknown).is_empty());
    assert!(read(ProgramState::Unknown).is_empty());
}

#[test]
fn programs_are_read_from_the_ps_table_and_kept_steady() {
    // s1: zsh at its prompt; s2: zsh running claude (a node package); s3: zsh running make.
    let ps = "\
            100 1 100 100 Ss -zsh\n\
            200 1 200 210 Ss -zsh\n\
            210 200 210 210 S+ node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js\n\
            300 1 300 310 Ss -zsh\n\
            310 300 310 310 S+ make all\n";
    let shells = [(1, 100), (2, 200), (3, 300), (4, 999)];
    let mut programs = Programs::default();
    assert_eq!(programs.state(1), ProgramState::Unknown, "never looked up");
    assert!(programs.take(Some(parse_ps(ps)), &shells));
    assert_eq!(programs.state(1), ProgramState::Prompt);
    assert_eq!(programs.state(2), ProgramState::Running("claude".into()));
    assert_eq!(programs.state(3), ProgramState::Running("make".into()));
    // A shell not in the table, and one never asked about.
    assert_eq!(programs.state(4), ProgramState::Unknown);
    assert_eq!(programs.state(5), ProgramState::Unknown);
    assert!(programs.table().is_some_and(|t| t.len() == 5));
    // make ends: one answer isn't enough, two are.
    let after = "100 1 100 100 Ss -zsh\n300 1 300 300 Ss -zsh\n";
    assert!(!programs.take(Some(parse_ps(after)), &shells[2..3]));
    assert_eq!(programs.state(3), ProgramState::Running("make".into()));
    assert!(programs.take(Some(parse_ps(after)), &shells[2..3]));
    assert_eq!(programs.state(3), ProgramState::Prompt);
    // Terminals not asked about are kept as they were, never forgotten for it (the caller
    // asks about every local terminal, `ps -A` being system-wide): s2 still runs claude.
    assert_eq!(
        programs.state(2),
        ProgramState::Running("claude".into()),
        "s2 not asked about: kept"
    );
    assert_eq!(programs.state(1), ProgramState::Prompt, "s1 too");
    // Each one answers from the table, its name on screen or not: claude ends in s2 (the
    // prompt after an agent is taken at once).
    let s2_done = "100 1 100 100 Ss -zsh\n200 1 200 200 Ss -zsh\n300 1 300 300 Ss -zsh\n";
    assert!(programs.take(Some(parse_ps(s2_done)), &shells));
    assert_eq!(programs.state(2), ProgramState::Prompt);
    assert_eq!(programs.state(3), ProgramState::Prompt);
    // ps failing: the last good names are kept (not wiped to their folders); the table
    // goes (the agent checks that read it wait for a good one).
    assert!(!programs.take(None, &shells), "nothing shown changed");
    assert_eq!(programs.state(1), ProgramState::Prompt);
    assert_eq!(programs.state(2), ProgramState::Prompt);
    assert!(programs.table().is_none());
    // Gone terminals are forgotten.
    programs.take(Some(parse_ps(ps)), &shells);
    programs.retain(|id| id == 1);
    assert_eq!(programs.state(2), ProgramState::Unknown);
    assert_eq!(programs.state(1), ProgramState::Prompt);
}

#[test]
fn ps_runs_at_most_every_3_s() {
    let now = Instant::now();
    let mut programs = Programs::default();
    assert_eq!(programs.wait(now), Duration::ZERO, "never run: at once");
    programs.last_run = Some(now);
    assert_eq!(programs.wait(now), PROGRAMS_REFRESH);
    assert_eq!(
        programs.wait(now + Duration::from_secs(1)),
        Duration::from_secs(2)
    );
    assert_eq!(programs.wait(now + Duration::from_secs(5)), Duration::ZERO);
    assert_eq!(PROGRAMS_REFRESH, Duration::from_secs(3));
}

#[test]
fn a_failed_ps_waits_30_s_and_a_good_one_3_s() {
    assert_eq!(programs_wait(true), PROGRAMS_REFRESH);
    assert_eq!(programs_wait(false), Duration::from_secs(30));
    assert_eq!(programs_wait(false), PROGRAMS_RETRY);
    let now = Instant::now();
    let s = Duration::from_secs;
    let mut programs = Programs {
        last_run: Some(now),
        ..Default::default()
    };
    // It fails (or runs past its cap): the next try 30 s after it began.
    programs.take(None, &[(1, 100)]);
    assert_eq!(programs.wait(now), s(30));
    assert_eq!(programs.wait(now + s(10)), s(20));
    assert_eq!(programs.wait(now + s(31)), Duration::ZERO);
    // It works again: back to every 3 s.
    programs.last_run = Some(now + s(31));
    programs.take(Some(parse_ps("100 1 100 100 Ss -zsh\n")), &[(1, 100)]);
    assert_eq!(programs.wait(now + s(31)), PROGRAMS_REFRESH);
}
