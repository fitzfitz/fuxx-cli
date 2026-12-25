use super::*;
use fuxx_ui::theme::tokens::contrast;

/// An agent with no usage command (Codex) that says its windows while it works shows them, not "isn't available".
#[test]
fn live_windows_show_for_an_agent_without_a_usage_command() {
    let mut catalogs = crate::agent_catalog::Catalogs::default();
    catalogs.note_limit(
        "codex",
        fuxx_agent::providers::RateLimit {
            limit: "5h".into(),
            state: fuxx_agent::providers::LimitState::Fine,
            resets_at: None,
            used_pct: Some(30),
        },
    );
    let now = fuxx_base::clock::now_unix() as i64;
    let rows = agent_rows("codex", Some("Codex"), Some(&catalogs), now, 0);
    let unavailable =
        crate::agent_box::UsageRow::Quiet(crate::agent_box::usage_unavailable("Codex"));
    assert!(!rows.contains(&unavailable), "{rows:?}");
    assert!(
        rows.iter().any(|r| matches!(
            r,
            crate::agent_box::UsageRow::Limit {
                used_pct: Some(30),
                ..
            }
        )),
        "{rows:?}"
    );
    // Nothing said yet: it isn't available.
    let none = crate::agent_catalog::Catalogs::default();
    assert_eq!(
        agent_rows("codex", Some("Codex"), Some(&none), now, 0),
        vec![unavailable]
    );
}

#[test]
fn a_limit_says_how_much_is_used() {
    assert_eq!(pct_text(77), "77% used");
    assert_eq!(pct_text(0), "0% used");
}

#[test]
fn bars_and_numbers_meet_their_floors_in_every_theme() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let ink = UsageInk::of(&theme);
        let got = contrast(ink.track, ui.panel);
        assert!(got >= QUIET_LINE_MIN - 0.01, "{name}: track {got:.2}");
        for used in [10, 75, 95] {
            let (bar, pct) = ink.band(used);
            for (what, fg, on, min) in [
                ("bar on panel", bar, ui.panel, MARK_MIN),
                ("bar on track", bar, ink.track, MARK_MIN),
                ("percent on panel", pct, ui.panel, TEXT_MIN),
            ] {
                let got = contrast(fg, on);
                assert!(got >= min - 0.01, "{name}: {used}% {what} {got:.2}");
            }
        }
    }
}
