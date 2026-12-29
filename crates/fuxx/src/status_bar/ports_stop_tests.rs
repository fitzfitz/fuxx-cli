use fuxx_term::resources::Usage;

use super::*;

fn usage(started: u64) -> Option<Usage> {
    Some(Usage {
        footprint: 1,
        started,
        ..Usage::default()
    })
}

#[test]
fn stop_sends_nothing_to_another_process() {
    assert!(same_process(5, usage(5)), "the very process the row showed");
    assert!(
        !same_process(5, usage(6)),
        "its pid reused by another since"
    );
    assert!(!same_process(5, None), "gone");
}
