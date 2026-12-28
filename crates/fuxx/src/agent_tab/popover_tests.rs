use super::*;

#[test]
fn the_marks_are_the_corner_popovers() {
    assert_eq!(Mark::Done.glyph(), "\u{2713}");
    assert_eq!(Mark::Failed.glyph(), "\u{2715}");
    assert_eq!(Mark::Stopped.glyph(), "\u{2715}");
    assert_eq!(Mark::Building.glyph(), "\u{25d0}");
    assert_eq!(Mark::Next.glyph(), "\u{25cb}");
    assert_eq!(Mark::NoVerdict.glyph(), "\u{2013}");
}

/// The five popovers draw through this module: none hangs its own frame or sets its own row
/// height (chore 19's deferred "the subagents and shells popovers repeat one frame shape").
#[test]
fn the_five_popovers_share_one_look() {
    let plan = include_str!("../agent_box/menus.rs");
    let plan = &plan[plan
        .find("fn plan_popover")
        .expect("plan_popover in agent_box_menus.rs")..];
    let plan = &plan[..plan.find("\n    }\n").expect("its end")];
    for (name, text) in [
        ("agent_subagents_view.rs", include_str!("subagents_view.rs")),
        ("shells_view/mod.rs", include_str!("shells_view/mod.rs")),
        ("shells_view/row.rs", include_str!("shells_view/row.rs")),
        ("agent_ledger_view.rs", include_str!("ledger_view.rs")),
        ("plan_popover", plan),
    ] {
        for own in ["menu_frame_at(", "h(px(26.", "h(px(ROW_H", ".h(px(24."] {
            assert!(!text.contains(own), "{name} draws its own {own}");
        }
    }
}
