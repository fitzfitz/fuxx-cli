//! The compaction line's tests: its words, and one row that changes in place.

use super::*;
use crate::agent_conversation::{Conversation, Item};
use crate::providers::Event;

fn compaction(id: &str, state: Compaction) -> Event {
    Event::Compaction {
        id: id.into(),
        state,
    }
}

fn notices(c: &Conversation) -> Vec<String> {
    c.items()
        .iter()
        .filter_map(|i| match i {
            Item::Notice(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_words() {
    assert_eq!(COMPACTING, "Compacting conversation\u{2026}");
    assert_eq!(
        outcome(&Compaction::Done).as_deref(),
        Some("Conversation compacted \u{b7} earlier details are kept only as a summary")
    );
    assert_eq!(
        outcome(&Compaction::Failed("too long".into())).as_deref(),
        Some("Couldn't compact: too long")
    );
    assert_eq!(
        outcome(&Compaction::Failed(String::new())).as_deref(),
        Some("Couldn't compact")
    );
    assert_eq!(
        outcome(&Compaction::Stopped).as_deref(),
        Some("Compaction stopped")
    );
    assert_eq!(outcome(&Compaction::Running), None);
}

#[test]
fn one_line_changes_in_place() {
    let mut c = Conversation::new();
    c.apply(compaction("c1", Compaction::Running));
    assert_eq!(notices(&c), [COMPACTING]);
    c.apply(compaction("c1", Compaction::Done));
    assert_eq!(notices(&c), [COMPACTED]);
}

/// Focus 2: the same end twice (or another end after it) changes nothing.
#[test]
fn a_second_end_changes_nothing() {
    let mut c = Conversation::new();
    c.apply(compaction("c1", Compaction::Running));
    c.apply(compaction("c1", Compaction::Done));
    c.apply(compaction("c1", Compaction::Done));
    c.apply(compaction("c1", Compaction::Failed("x".into())));
    c.apply(compaction("c1", Compaction::Running));
    assert_eq!(notices(&c), [COMPACTED]);
}

/// Focus 3: an end with no start (a replay) adds its line, and no "Compacting…".
#[test]
fn an_end_without_a_start_adds_its_line() {
    let mut c = Conversation::new();
    c.apply(compaction("c1", Compaction::Done));
    assert_eq!(notices(&c), [COMPACTED]);
}

/// Focus 1: a compaction whose end never came stops with its turn.
#[test]
fn the_turns_end_stops_a_running_compaction() {
    let mut c = Conversation::new();
    c.apply(compaction("c1", Compaction::Running));
    c.apply(Event::TurnDone {
        ok: true,
        message: None,
    });
    assert_eq!(notices(&c), [STOPPED]);
    // Its late end changes nothing.
    c.apply(compaction("c1", Compaction::Done));
    assert_eq!(notices(&c), [STOPPED]);
}

/// The agent exits, is stopped from here, or is paused mid-compaction: no turn ends, yet the
/// line settles (it must not breathe on in a dead tab).
#[test]
fn a_gone_process_stops_a_running_compaction() {
    let ends: [fn(&mut Conversation); 3] = [
        |c| c.process_ended(Some(1), ""),
        |c| c.process_gone(),
        |c| c.paused_with("Paused"),
    ];
    for end in ends {
        let mut c = Conversation::new();
        c.apply(compaction("c1", Compaction::Running));
        end(&mut c);
        assert_eq!(notices(&c).first().map(String::as_str), Some(STOPPED));
    }
}

/// A history whose compaction never ended (the last run died mid-way) shows it stopped, and the
/// next live compaction still gets its line.
#[test]
fn a_replayed_compaction_with_no_end_reads_stopped() {
    let mut c = Conversation::new();
    c.past(vec![crate::providers::Past::Event(compaction(
        "c1",
        Compaction::Running,
    ))]);
    assert_eq!(notices(&c), [STOPPED]);
    c.apply(compaction("c2", Compaction::Running));
    assert_eq!(notices(&c), [STOPPED, COMPACTING]);
}

#[test]
fn a_second_compaction_gets_its_own_line() {
    let mut c = Conversation::new();
    c.apply(compaction("c1", Compaction::Running));
    c.apply(compaction("c1", Compaction::Done));
    c.apply(compaction("c2", Compaction::Running));
    c.apply(compaction("c2", Compaction::Failed("busy".into())));
    assert_eq!(notices(&c), [COMPACTED, "Couldn't compact: busy"]);
}

/// The "Compacting…" line breathes: full at the cycle's ends, dimmest halfway, never gone.
#[test]
fn the_pulse_breathes_and_never_vanishes() {
    assert!((pulse_opacity(0.0) - 1.0).abs() < 1e-4);
    assert!((pulse_opacity(1.0) - 1.0).abs() < 1e-4);
    assert!((pulse_opacity(0.5) - PULSE_LOW).abs() < 1e-4);
    for i in 0..=20 {
        let o = pulse_opacity(i as f32 / 20.0);
        assert!((PULSE_LOW - 1e-4..=1.0 + 1e-4).contains(&o), "{i}: {o}");
    }
}
