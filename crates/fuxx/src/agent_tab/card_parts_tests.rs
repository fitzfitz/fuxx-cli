/// Chore 30: no card draws its fold or open arrow as a text glyph (the keyboard legends and
/// the answers sent to the agent keep theirs, and live elsewhere).
#[test]
fn the_cards_draw_no_arrow_glyphs() {
    let glyphs = [
        "\u{25be}", "\u{25b4}", "\u{203a}", "\u{25b8}", "\u{25b2}", "\u{25bc}", "\u{25b6}",
        "\u{25c2}", "\u{2039}", "\u{25b6}", "\u{25bd}", "\u{25b3}",
    ];
    let literal = [
        '\u{25be}', '\u{25b4}', '\u{203a}', '\u{25b8}', '\u{25b2}', '\u{25bc}',
    ];
    let mut files = vec![
        (
            "agent_plan_card.rs".to_string(),
            include_str!("plan_card.rs").to_string(),
        ),
        (
            "agent_permission_card.rs".to_string(),
            include_str!("permission_card.rs").to_string(),
        ),
    ];
    // Every file a shell's cards take their words from, one added later too.
    let shell =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuxx-terminal-ui/src/cards");
    for entry in std::fs::read_dir(shell).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with("tests.rs") {
            files.push((name, std::fs::read_to_string(entry.path()).unwrap()));
        }
    }
    assert!(
        files.iter().any(|(name, _)| name == "state.rs"),
        "{files:?}"
    );
    for (name, text) in files {
        for g in glyphs {
            assert!(!text.contains(g), "{name}: {g}");
        }
        for g in literal {
            assert!(!text.contains(g), "{name}: {g}");
        }
    }
}
