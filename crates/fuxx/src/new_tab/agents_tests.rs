use super::*;

#[test]
fn found_is_checked_again_only_when_stale_or_changed() {
    let now = Instant::now();
    let cmds = vec!["claude".to_string(), "agy".to_string()];
    assert!(needs_check(None, &cmds, now));
    let fresh = AgentsFound {
        commands: cmds.clone(),
        found: vec![Found::Yes, Found::No],
        checked: Some(now),
        running: false,
    };
    assert!(!needs_check(
        Some(&fresh),
        &cmds,
        now + Duration::from_secs(5)
    ));
    assert!(needs_check(Some(&fresh), &cmds, now + RECHECK));
    assert!(needs_check(Some(&fresh), &["claude".to_string()], now));
    let running = AgentsFound {
        checked: None,
        running: true,
        ..fresh.clone()
    };
    assert!(!needs_check(Some(&running), &cmds, now + RECHECK * 2));
    // What the rows show: the answers for these commands, else checking.
    assert_eq!(found_for(Some(&fresh), &cmds), fresh.found);
    assert_eq!(found_for(None, &cmds), [Found::Checking, Found::Checking]);
    assert_eq!(
        found_for(Some(&fresh), &["codex".to_string()]),
        [Found::Checking]
    );
}
