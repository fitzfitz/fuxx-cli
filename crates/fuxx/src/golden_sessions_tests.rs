//! `sessions.json` byte for byte (Arch 3b): files with every tab kind and every optional field load and save exactly
//! as before the tab registry, and a file naming a kind this build doesn't know reads as absent, as it always did.

use super::{SavedState, VERSION, decode, encode};
use crate::layout_model::Model;

/// `text` loaded into the model (saved session `i` started as terminal `i + 1`) and saved again.
fn round_trip(text: &str) -> String {
    let state = decode(text).expect("the fixture reads");
    let terminals: Vec<Option<u64>> = (1..=state.sessions.len() as u64).map(Some).collect();
    let model = Model::from_state(&state, &terminals);
    let (workspaces, active_workspace) = model.to_saved(|id| usize::try_from(id - 1).ok());
    encode(&SavedState {
        version: VERSION,
        layouts: Vec::new(),
        workspaces,
        active_workspace,
        ..state
    })
}

#[test]
fn golden_sessions_round_trip_every_kind() {
    let text = include_str!("fixtures/sessions/every_kind.json");
    assert_eq!(round_trip(text), text);
}

#[test]
fn golden_sessions_round_trip_version_1() {
    let text = include_str!("fixtures/sessions/version_1.json");
    assert_eq!(
        round_trip(text),
        include_str!("fixtures/sessions/version_1_saved.json")
    );
}

#[test]
fn golden_unknown_kind_reads_as_absent() {
    assert_eq!(
        decode(include_str!("fixtures/sessions/unknown_kind.json")),
        None
    );
}
