//! What an action is answered with at once (the M11ay chore): the tab takes it right after writing, not with the
//! agent's next line.

use super::{decode, start, translator};
use crate::providers::{Action, Event};

#[test]
fn a_codex_mode_change_is_answered_at_once() {
    let mut codex = translator("codex", &start(None));
    decode(
        &mut codex,
        "{\"id\":1,\"result\":{}}\n{\"id\":4,\"result\":{\"thread\":{\"id\":\"t1\"}}}",
    );
    codex.encode(&Action::SetMode {
        mode: "plan".into(),
    });
    let events = codex.take_events();
    assert!(events.contains(&Event::Mode("plan".into())), "{events:?}");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Applied { .. }) || matches!(e, Event::Catalog(_))),
        "{events:?}"
    );
    // Taken once: the next line doesn't bring them again.
    let (later, _) = decode(&mut codex, "{\"method\":\"thread/started\",\"params\":{}}");
    assert!(!later.contains(&Event::Mode("plan".into())), "{later:?}");
}
