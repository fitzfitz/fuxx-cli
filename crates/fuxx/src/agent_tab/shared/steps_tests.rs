//! The shared commands' pure decisions, from the M11ay review's minors (the chore after M11ay).

use super::*;
use crate::shared_commands::CompactRoute;
use fuxx_agent::providers::Fresh;
use std::path::Path;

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
    assert_eq!(
        fresh_step(Fresh::InPlace, &paused),
        FreshStep::BesideClassic
    );
}

#[test]
fn paused_tab_starts_fresh_beside_the_classic_view() {
    // The classic view keeps the old conversation; the tab starts a new one (no second writer of either).
    let paused = FreshState {
        paused: true,
        has_process: false,
        ..at_rest()
    };
    for fresh in [Fresh::InPlace, Fresh::Restart] {
        assert_eq!(fresh_step(fresh, &paused), FreshStep::BesideClassic);
    }
}

#[test]
fn compact_on_a_paused_tab_says_where_the_conversation_is() {
    use CompactRoute::{Action, Text};
    assert_eq!(
        compact_step(Some(Action), false),
        Some(CompactStep::Request)
    );
    assert_eq!(
        compact_step(Some(Action), true),
        Some(CompactStep::InClassic)
    );
    // As text it is a message: a paused tab asks for the conversation back first, as for any message.
    assert_eq!(compact_step(Some(Text), true), Some(CompactStep::Text));
    assert_eq!(compact_step(None, false), None);
}

#[test]
fn a_pick_counts_only_as_the_whole_path() {
    let dir = fuxx_base::test_temp::dir("m11ay-at-whole");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let here = dir.join("src/main.rs");
    std::fs::write(&here, "fn main() {}").unwrap();
    let picked = vec![("src/main.rs".to_string(), here.clone())];
    for text in [
        "see crates/x/src/main.rs",
        "see src/main.rs.bak",
        "see src/main.rsx",
        "see ./src/main.rs",
    ] {
        assert!(file_refs(text, &picked).is_empty(), "{text}");
    }
    for text in [
        "src/main.rs",
        "look at src/main.rs.",
        "(src/main.rs)",
        "src/main.rs, then `src/main.rs`",
        "read src/main.rs\nnow",
    ] {
        assert_eq!(file_refs(text, &picked), vec![here.clone()], "{text}");
    }
}

#[test]
fn a_path_picked_twice_is_kept_once() {
    let mut picks = Vec::new();
    let path = Path::new("/tmp/fx/src/main.rs");
    remember_pick(&mut picks, "src/main.rs", path);
    remember_pick(&mut picks, "src/main.rs", path);
    remember_pick(&mut picks, "src/lib.rs", Path::new("/tmp/fx/src/lib.rs"));
    assert_eq!(picks.len(), 2);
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

#[test]
fn only_a_held_request_becomes_the_agents_action() {
    use super::{HeldTo, held_request};
    use crate::shared_commands::Shared;
    use fuxx_agent::providers::Action;
    assert_eq!(
        held_request(&HeldTo::Shared(Shared::New), Fresh::InPlace, false),
        Some(Action::NewConversation)
    );
    assert_eq!(
        held_request(&HeldTo::Shared(Shared::Clear), Fresh::InPlace, false),
        Some(Action::NewConversation)
    );
    assert_eq!(
        held_request(&HeldTo::Shared(Shared::Compact), Fresh::InPlace, true),
        Some(Action::Compact)
    );
    // A line typed or scripted as "/new" stays a message, wherever it goes.
    assert_eq!(held_request(&HeldTo::Main, Fresh::InPlace, true), None);
}

#[test]
fn a_skill_named_like_a_shared_command_goes_to_the_agent() {
    use super::{PickStep, Picked, pick_step};
    use crate::shared_commands::Shared;
    let offered = [Shared::Plan, Shared::New];
    let skill = |typed: &str| Picked::Agent(typed.to_string());
    // Inserted as `/plan`, Enter would run fuxx's /plan: picked alone, it goes to the agent now.
    assert_eq!(
        pick_step(&skill("/plan"), true, &offered),
        PickStep::SendToAgent
    );
    assert_eq!(pick_step(&skill("/tidy"), true, &offered), PickStep::Insert);
    assert_eq!(pick_step(&skill("$plan"), true, &offered), PickStep::Insert);
    // With words after it the line isn't bare: it goes in as text.
    assert_eq!(
        pick_step(&skill("/plan"), false, &offered),
        PickStep::Insert
    );
    assert_eq!(
        pick_step(&Picked::Shared(Shared::Plan), true, &offered),
        PickStep::RunShared(Shared::Plan)
    );
    assert_eq!(
        pick_step(&Picked::Shared(Shared::Plan), false, &offered),
        PickStep::Insert
    );
}

#[test]
fn a_fresh_start_that_fails_stops_holding_sends() {
    use super::ends_fresh_wait;
    use fuxx_agent::providers::Event;
    assert!(ends_fresh_wait(&Event::Cleared));
    assert!(ends_fresh_wait(&Event::TurnDone {
        ok: false,
        message: Some("not logged in".into())
    }));
    // The old turn ending well (before the agent clears) still waits.
    assert!(!ends_fresh_wait(&Event::TurnDone {
        ok: true,
        message: None
    }));
}
