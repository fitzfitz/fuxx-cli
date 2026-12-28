//! `sessions.json` byte for byte (Arch 3b): files with every tab kind and every optional field load and save exactly
//! as before the tab registry, and a file naming a kind this build doesn't know reads as absent, as it always did.

use super::{SavedState, VERSION, decode, encode};
use fuxx_terminal_ui::layout as terminal_layout;

/// `text` loaded into the model (saved session `i` started as terminal `i + 1`) and saved again.
fn round_trip(text: &str) -> String {
    saved_with(text, |id| usize::try_from(id - 1).ok())
}

/// As `round_trip`, `session` giving each terminal's place in the saved sessions (none: it has none).
fn saved_with(text: &str, session: impl Fn(u64) -> Option<usize>) -> String {
    let state = decode(text).expect("the fixture reads");
    let terminals: Vec<Option<u64>> = (1..=state.sessions.len() as u64).map(Some).collect();
    let model = crate::terminal_host::from_state(&state, &terminals);
    let (workspaces, active_workspace) = terminal_layout::to_saved(&model, session);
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

/// A terminal with no saved session (between two files): its tab isn't saved, and the shown tab is still the shown one.
#[test]
fn golden_a_terminal_without_a_session_is_left_out() {
    assert_eq!(
        saved_with(include_str!("fixtures/sessions/left_out.json"), |_| None),
        include_str!("fixtures/sessions/left_out_saved.json")
    );
}

/// A session that started but is in no tab gets a workspace at the end; the focus stays where the file had it.
#[test]
fn golden_an_untabbed_session_gets_a_workspace() {
    assert_eq!(
        round_trip(include_str!("fixtures/sessions/untabbed.json")),
        include_str!("fixtures/sessions/untabbed_saved.json")
    );
}
