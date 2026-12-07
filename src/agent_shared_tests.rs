//! The tab's side of the shared commands (M11ay): how a picked skill is written.

use super::super::at_insertion;
use super::{FreshState, FreshStep, command_text, file_refs, fresh_step, holds_sends};
use crate::providers::Fresh;
use std::path::Path;

#[test]
fn picked_skill_uses_the_agents_form() {
    use crate::agent_box::AtRow;
    use crate::providers::{AgentCommand, CommandKind, by_name};
    let commands = vec![AgentCommand {
        name: "tidy".into(),
        about: String::new(),
        kind: CommandKind::Skill,
        aliases: Vec::new(),
    }];
    let root = Path::new("/tmp/fx");
    let row = AtRow::Named {
        ix: 0,
        positions: Vec::new(),
    };
    let insert =
        |agent: &str| at_insertion(&row, &[], &commands, root, root, by_name(agent).unwrap());
    assert_eq!(insert("codex").as_deref(), Some("$tidy "));
    assert_eq!(insert("claude").as_deref(), Some("/tidy "));
    assert_eq!(
        command_text(&commands[0], by_name("codex").unwrap()),
        "$tidy"
    );
}

#[test]
fn missing_file_sends_no_reference() {
    let dir = crate::test_temp::dir("m11ay-at-files");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let here = dir.join("src/main.rs");
    std::fs::write(&here, "fn main() {}").unwrap();
    let picked = vec![
        ("src/main.rs".to_string(), here.clone()),
        ("src/gone.rs".to_string(), dir.join("src/gone.rs")),
        ("src/lib.rs".to_string(), here.clone()),
    ];
    // Only a pick still in the text, whose file is there.
    assert_eq!(
        file_refs("read src/main.rs and src/gone.rs", &picked),
        vec![here]
    );
}

fn at_rest() -> FreshState {
    FreshState {
        paused: false,
        booting: false,
        ending: false,
        restart_waits: false,
        queued: false,
        has_process: true,
        working: false,
    }
}

#[test]
fn fresh_in_place_is_held_while_the_tab_holds_messages() {
    // The review's #5: booting (no process yet) holds it in the queue, so the held request replays after boot.
    for held in [
        FreshState {
            booting: true,
            has_process: false,
            ..at_rest()
        },
        FreshState {
            ending: true,
            ..at_rest()
        },
        FreshState {
            restart_waits: true,
            ..at_rest()
        },
        FreshState {
            queued: true,
            ..at_rest()
        },
    ] {
        assert_eq!(
            fresh_step(Fresh::InPlace, &held),
            FreshStep::Hold,
            "{held:?}"
        );
    }
    assert_eq!(fresh_step(Fresh::InPlace, &at_rest()), FreshStep::Request);
    let gone = FreshState {
        has_process: false,
        ..at_rest()
    };
    assert_eq!(fresh_step(Fresh::InPlace, &gone), FreshStep::RestartNow);
    let paused = FreshState {
        paused: true,
        ..at_rest()
    };
    assert_eq!(fresh_step(Fresh::InPlace, &paused), FreshStep::Nothing);
}

#[test]
fn fresh_by_restart_waits_for_the_turn_and_the_boot() {
    let working = FreshState {
        working: true,
        ..at_rest()
    };
    assert_eq!(fresh_step(Fresh::Restart, &working), FreshStep::WaitTurn);
    let booting = FreshState {
        booting: true,
        has_process: false,
        ..at_rest()
    };
    assert_eq!(fresh_step(Fresh::Restart, &booting), FreshStep::WaitTurn);
    assert_eq!(
        fresh_step(Fresh::Restart, &at_rest()),
        FreshStep::RestartNow
    );
}

#[test]
fn sends_wait_behind_a_fresh_start() {
    // The review's #6 and #7: what is typed after `/new` goes to the fresh conversation, its bubble kept.
    assert!(
        holds_sends(false, false, false, true, false),
        "a restart waiting for the turn"
    );
    assert!(
        holds_sends(false, false, false, false, true),
        "a fresh session asked for"
    );
    assert!(holds_sends(true, false, false, false, false));
    assert!(!holds_sends(false, false, false, false, false));
}
