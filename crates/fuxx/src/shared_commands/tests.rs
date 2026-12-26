use super::*;
use fuxx_agent::providers::{AgentCommand, CommandKind};

fn all_known() -> Abilities {
    Abilities {
        has_models: Some(true),
        has_efforts: Some(true),
        plan_available: Some(true),
        many_modes: Some(true),
        has_usage: true,
        fresh: true,
        compacts: true,
        in_lane: false,
    }
}

fn command(name: &str, kind: CommandKind, aliases: &[&str]) -> AgentCommand {
    AgentCommand {
        name: name.into(),
        about: String::new(),
        kind,
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
    }
}

#[test]
fn offered_when_all_known() {
    assert_eq!(offered(&all_known()), Shared::ALL.to_vec());
}

#[test]
fn loading_list_keeps_model_menu_commands() {
    let ab = Abilities {
        has_models: None,
        has_efforts: None,
        plan_available: None,
        many_modes: None,
        ..Abilities::default()
    };
    assert_eq!(
        offered(&ab),
        vec![Shared::Model, Shared::Effort, Shared::Plan, Shared::Mode]
    );
}

#[test]
fn ready_list_without_them_hides_them() {
    let ab = Abilities {
        has_models: Some(false),
        has_efforts: Some(false),
        plan_available: Some(false),
        many_modes: Some(false),
        has_usage: false,
        fresh: true,
        compacts: false,
        in_lane: false,
    };
    assert_eq!(
        offered(&ab),
        vec![
            Shared::New,
            Shared::Clear,
            Shared::Rename,
            Shared::FlyingFuxx
        ]
    );
}

#[test]
fn flying_fuxx_is_offered_in_the_main_box_only() {
    assert!(offered(&all_known()).contains(&Shared::FlyingFuxx));
    let lane = Abilities {
        in_lane: true,
        ..all_known()
    };
    assert!(!offered(&lane).contains(&Shared::FlyingFuxx));
    // An agent tab with no agent (its error tab) has nothing to reach.
    assert!(!offered(&Abilities::default()).contains(&Shared::FlyingFuxx));
}

#[test]
fn lane_offers_only_what_acts_on_the_tab() {
    let ab = Abilities {
        in_lane: true,
        ..all_known()
    };
    assert_eq!(
        offered(&ab),
        vec![Shared::Model, Shared::Effort, Shared::Usage, Shared::Rename]
    );
}

#[test]
fn bare_line_only() {
    assert_eq!(bare(" /model \n", &Shared::ALL), Some(Shared::Model));
    assert_eq!(bare("/model sonnet", &Shared::ALL), None);
    assert_eq!(bare("/mode", &[Shared::Model]), None);
    assert_eq!(bare("model", &Shared::ALL), None, "no slash");
    assert_eq!(
        bare("/mod", &Shared::ALL),
        None,
        "a prefix is not the command"
    );
}

#[test]
fn arguments_go_to_the_agent() {
    assert_eq!(
        bare("/compact please keep the API notes", &Shared::ALL),
        None
    );
}

/// `/rename` alone takes words of its own; every other command with words is the agent's.
#[test]
fn rename_takes_the_words_after_it() {
    let words = |typed| with_words(typed, &Shared::ALL);
    assert_eq!(
        words("/rename codex-api"),
        Some((Shared::Rename, "codex-api"))
    );
    assert_eq!(
        words("  /rename   My Tab \n"),
        Some((Shared::Rename, "My Tab"))
    );
    assert_eq!(words("/rename"), None, "bare: the box");
    assert_eq!(words("/rename  "), None);
    assert_eq!(words("/renamed x"), None);
    assert_eq!(words("rename x"), None);
    assert_eq!(words("/model sonnet"), None);
    assert_eq!(with_words("/rename x", &[Shared::Model]), None);
    assert_eq!(bare("/rename", &Shared::ALL), Some(Shared::Rename));
}

#[test]
fn hides_clashing_command_not_skill() {
    let shared = [Shared::Compact];
    assert!(hidden(
        &command("compact", CommandKind::Command, &[]),
        &shared
    ));
    assert!(!hidden(
        &command("compact", CommandKind::Skill, &[]),
        &shared
    ));
    assert!(!hidden(
        &command("compact", CommandKind::Agent, &[]),
        &shared
    ));
    assert!(!hidden(
        &command("compact", CommandKind::Command, &[]),
        &[Shared::Clear]
    ));
    assert!(hidden(
        &command("reset", CommandKind::Command, &["clear"]),
        &[Shared::Clear]
    ));
}

#[test]
fn names_and_abouts_are_the_specs() {
    let pairs: Vec<(&str, &str)> = Shared::ALL.iter().map(|s| (s.name(), s.about())).collect();
    assert_eq!(
        pairs,
        vec![
            ("model", "Choose the model"),
            ("effort", "Choose reasoning effort"),
            ("usage", "View usage"),
            ("plan", "Switch to Plan mode"),
            ("mode", "Choose the mode"),
            ("new", "Start a new conversation"),
            ("clear", "Clear the conversation and start fresh"),
            ("compact", "Compact the conversation"),
            ("rename", "Rename this tab"),
            ("flying-fuxx", "Reach this tab from Telegram"),
        ]
    );
}

#[test]
fn compact_route_prefers_the_agents_own_request() {
    assert_eq!(compact_route(true, false), Some(CompactRoute::Action));
    assert_eq!(compact_route(true, true), Some(CompactRoute::Action));
    assert_eq!(compact_route(false, true), Some(CompactRoute::Text));
    assert_eq!(compact_route(false, false), None);
}
