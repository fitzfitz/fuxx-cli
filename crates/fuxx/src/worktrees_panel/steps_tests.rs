use fuxx_agent::agent_activity::{Activity, How, ToolKind, Touch, command_activity};

use fuxx_agent::agent_conversation::{Relay, RelayState};

use super::*;

fn you() -> Item {
    Item::You {
        text: "go on".into(),
        attachments: Vec::new(),
        id: None,
        taken: true,
        to: None,
    }
}

/// What Main says; `ends`: the agent said its turn ended there.
fn says(ends: bool) -> Item {
    Item::Agent {
        message: "m".into(),
        text: "Done.".into(),
        done: true,
        parent: None,
        ends_turn: ends,
    }
}

fn step(activity: Activity) -> Item {
    Item::Tool {
        id: "t".into(),
        name: "x".into(),
        summary: String::new(),
        parent: None,
        running: false,
        ok: Some(true),
        result: String::new(),
        detail: None,
        output: None,
        dropped_lines: 0,
        activity: Some(Box::new(activity)),
    }
}

fn ran(command: &str) -> Item {
    step(command_activity(command, None).0)
}

fn file(path: &str, how: How) -> Item {
    step(Activity {
        kind: ToolKind::Edit,
        touches: vec![Touch {
            path: path.into(),
            how,
        }],
        ..Activity::default()
    })
}

fn changed(path: &str) -> Item {
    let how = How::Changed {
        plus: None,
        minus: None,
        at: None,
    };
    file(path, how)
}

/// The turns of `items` in the folder `/r/app`, home `/home/me`: each place, `?` after one that isn't sure.
fn told(items: &[Item]) -> Vec<Vec<String>> {
    told_from(items, items.len())
}

/// The same, the chat read back up to item `live_from`.
fn told_from(items: &[Item], live_from: usize) -> Vec<Vec<String>> {
    let home = Some(Path::new("/home/me"));
    let turns = turns(items, live_from, Path::new("/r/app"), home);
    let place = |p: &Place| format!("{}{}", p.path.display(), if p.sure { "" } else { "?" });
    let turn = |t: &Turn| t.iter().map(place).collect();
    turns.iter().map(turn).collect()
}

#[test]
fn each_turn_says_where_it_worked_the_latest_first() {
    let items = [
        you(),
        ran("git worktree add /r/b"),
        ran("cd /r/b && cargo test"),
        says(true),
        you(),
        changed("/r/c/src/a.rs"),
    ];
    assert_eq!(told(&items), [vec!["/r/c/src/a.rs"], vec!["/r/b"]]);
}

/// A question answered without a step, or by reading alone, is no turn of work.
#[test]
fn a_turn_that_only_read_is_left_out() {
    let read = How::Read { lines: None };
    let items = [
        you(),
        ran("cd /r/b && ls"),
        says(true),
        you(),
        file("/r/app/README.md", read),
        ran("cat /r/app/a.rs"),
        says(true),
        you(),
    ];
    assert_eq!(told(&items), [["/r/b"]]);
}

/// The agent's shell may stand elsewhere than the tab: a relative path is only a guess.
#[test]
fn a_relative_path_is_not_sure() {
    let items = [
        you(),
        ran("cd .worktrees/b && ls"),
        ran("cd ../x && ls"),
        ran("cd ~/c && ls"),
    ];
    assert_eq!(
        told(&items),
        [["/r/app/.worktrees/b?", "/r/x?", "/home/me/c"]]
    );
}

#[test]
fn what_failed_or_was_denied_changed_nothing() {
    let failed = |not_run| Activity {
        failed: Some("no such file".into()),
        not_run,
        places: vec!["/r/b".into()],
        touches: vec![Touch {
            path: "/r/c/a.rs".into(),
            how: How::Changed {
                plus: None,
                minus: None,
                at: None,
            },
        }],
        ..Activity::default()
    };
    // A command that failed ran there all the same.
    assert_eq!(told(&[you(), step(failed(false))]), [["/r/b"]]);
    assert!(told(&[you(), step(failed(true))]).is_empty());
}

#[test]
fn a_place_is_told_once_a_turn_and_old_turns_are_left() {
    let mut items = vec![you(), ran("cd /r/old && ls"), says(true)];
    for _ in 0..TURNS {
        items.extend([
            you(),
            ran("cd /r/b && ls"),
            ran("cd /r/b && make"),
            says(true),
        ]);
    }
    assert_eq!(told(&items), vec![vec!["/r/b"]; TURNS]);
}

/// What you say while the agent works starts no turn: the review of 2026-12-29.
#[test]
fn a_message_mid_turn_is_the_same_turn() {
    let passed_on = Item::You {
        text: "faster".into(),
        attachments: Vec::new(),
        id: None,
        taken: true,
        to: Some(Relay {
            lane: "l".into(),
            about: false,
            state: RelayState::Sent,
            settled_at: None,
        }),
    };
    for said in [vec![you()], vec![you(), you()], vec![passed_on]] {
        let mut items = vec![you(), ran("cd /r/b && ls")];
        items.extend(said);
        items.push(changed("/r/app/README.md"));
        assert_eq!(told_from(&items, 0), [["/r/b", "/r/app/README.md"]]);
        assert_eq!(told(&items), [["/r/b", "/r/app/README.md"]]);
    }
}

/// Said after its words: live, only words the agent ended its turn with; a chat read back doesn't say which did.
#[test]
fn words_end_a_turn_when_the_agent_says_so() {
    let items = |ends| {
        let b = ran("cd /r/b && ls");
        [you(), b, says(ends), you(), ran("cd /r/c && ls")]
    };
    let apart = [["/r/c"], ["/r/b"]];
    assert_eq!(told_from(&items(true), 0), apart);
    assert_eq!(told_from(&items(false), 0), [["/r/b", "/r/c"]]);
    assert_eq!(told(&items(false)), apart);
    // Stopped by you in the middle of a call.
    let mut stopped = items(false);
    if let Item::Tool { ok, .. } = &mut stopped[1] {
        *ok = None;
    }
    stopped.swap(1, 2);
    assert_eq!(told_from(&stopped, 0), apart);
}

/// An agent that says a command's folder beside it: another than the tab's is where it worked.
#[test]
fn a_command_s_own_folder_counts_when_it_is_another() {
    let ran_in = |command: &str, folder: &str| {
        let mut activity = command_activity(command, None).0;
        activity.ran_in = Some(folder.into());
        step(activity)
    };
    assert_eq!(told(&[you(), ran_in("cargo test", "/r/b")]), [["/r/b"]]);
    assert!(told(&[you(), ran_in("cargo test", "/r/app/")]).is_empty());
    let deeper = [you(), ran_in("cd crates && ls", "/r/b")];
    assert_eq!(told(&deeper), [["/r/b", "/r/b/crates"]]);
}

/// A folder only the shell knows is nowhere, not the tab's own.
#[test]
fn a_folder_in_a_variable_is_not_guessed() {
    for command in ["cd \"$DIR\" && ls", "cd /r/$NAME && ls", "cd `pwd` && ls"] {
        assert!(told(&[you(), ran(command)]).is_empty(), "{command}");
    }
    assert_eq!(told(&[you(), ran("cd ~ && ls")]), [["/home/me"]]);
    // A file can have one in its name.
    let route = "/r/b/routes/$id.tsx";
    assert_eq!(told(&[you(), changed(route)]), [[route]]);
}
