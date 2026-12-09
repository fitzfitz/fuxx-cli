use super::*;

#[test]
fn a_refused_default_starts_new_tabs_in_the_mode_it_ran_in() {
    let mut refused = Refused::new();
    assert_eq!(
        start_mode(&refused, "agy", Some("auto")).as_deref(),
        Some("auto"),
        "nothing refused: the default as asked"
    );
    refused
        .entry("agy".into())
        .or_default()
        .insert("auto".into(), "accept-edits".into());
    assert_eq!(
        start_mode(&refused, "agy", Some("auto")).as_deref(),
        Some("accept-edits")
    );
    assert_eq!(
        start_mode(&refused, "claude", Some("default")).as_deref(),
        Some("default"),
        "another agent's memory is its own"
    );
    assert_eq!(start_mode(&refused, "agy", None), None);
    // The file round-trips; anything unreadable remembers nothing.
    let text = serde_json::to_string(&refused).unwrap();
    assert_eq!(read(&text), refused);
    assert_eq!(read("not json"), Refused::new());
    assert_eq!(
        path_for(Path::new("/Users/me"), false),
        Path::new("/Users/me/Library/Application Support/fuxx/agent-modes.json")
    );
    assert!(memory_path().is_none(), "tests never touch yours");
}

#[test]
fn the_refused_notice_names_both_modes() {
    assert_eq!(
        refused_notice("Auto", "agy", "Accept edits"),
        "Auto isn't available on this agy account \u{2014} running in Accept edits"
    );
}
