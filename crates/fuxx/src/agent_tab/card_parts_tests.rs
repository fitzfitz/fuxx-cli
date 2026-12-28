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
    for (name, text) in [
        ("agent_plan_card.rs", include_str!("plan_card.rs")),
        (
            "a shell card's words",
            include_str!("../../../fuxx-terminal-ui/src/cards/mod.rs"),
        ),
        (
            "a shell card's fold row",
            include_str!("../../../fuxx-terminal-ui/src/cards/frame.rs"),
        ),
        (
            "agent_permission_card.rs",
            include_str!("permission_card.rs"),
        ),
    ] {
        for g in glyphs {
            assert!(!text.contains(g), "{name}: {g}");
        }
        for g in literal {
            assert!(!text.contains(g), "{name}: {g}");
        }
    }
}
