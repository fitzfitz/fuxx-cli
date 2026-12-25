use super::*;
use TabAction::*;

/// The icons chore (2026-12-04): the workspace menu's icons; its close rows in red.
#[test]
fn workspace_menu_icons_and_danger() {
    use fuxx_ui::icons::Icon;
    let cases = [
        (Close, Some(Icon::Close), true),
        (CloseOthers, None, true),
        (CloseToRight, None, true),
        (ShowAll, Some(Icon::Eye), false),
        (Rename, Some(Icon::Pencil), false),
        (Pin(true), Some(Icon::Pin), false),
        (Pin(false), Some(Icon::PinOff), false),
        (Color(None), None, false),
    ];
    for (action, icon, danger) in cases {
        assert_eq!(
            (action.icon(), action.danger()),
            (icon, danger),
            "{action:?}"
        );
    }
}

#[test]
fn the_no_colour_slash_fits_inside_the_swatch_ring() {
    let inside = SWATCH - 2.0;
    assert_eq!(
        fuxx_ui::icons::view_box(fuxx_ui::icons::Icon::SwatchSlash),
        (0.0, 0.0, inside, inside)
    );
}

/// Every one of `n` sessions has a row (no group closed).
fn all(n: usize) -> Vec<usize> {
    (0..n).collect()
}

#[test]
fn closes_pick_the_right_sessions() {
    // Five sessions, the menu on the second (index 1).
    assert_eq!(closes(Close, &all(5), 5, 1), [1]);
    assert_eq!(closes(CloseOthers, &all(5), 5, 1), [0, 2, 3, 4]);
    assert_eq!(closes(CloseToRight, &all(5), 5, 1), [2, 3, 4]);
    // The last one has nothing to its right; the only one, no others.
    assert!(closes(CloseToRight, &all(5), 5, 4).is_empty());
    assert!(closes(CloseOthers, &all(1), 1, 0).is_empty());
    // The rest close nothing.
    for action in [
        ShowAll,
        Rename,
        Pin(true),
        Pin(false),
        Color(None),
        Color(Some(TabColor::Red)),
    ] {
        assert!(closes(action, &all(5), 5, 1).is_empty(), "{action:?}");
    }
}

#[test]
fn the_pin_item_pins_an_unpinned_workspace_and_unpins_a_pinned_one() {
    assert_eq!(pin_item(false), ("Pin Workspace", Pin(true)));
    assert_eq!(pin_item(true), ("Unpin Workspace", Pin(false)));
    assert!(enabled(Pin(true), &all(1), 1, 0));
}

#[test]
fn close_to_the_right_leaves_a_closed_group_below_alone() {
    // Seven sessions; 3..6 are in a closed group below, so only 0, 1, 2 and 6 have rows.
    let shown = [0, 1, 2, 6];
    assert_eq!(closes(CloseToRight, &shown, 7, 0), [1, 2, 6]);
    assert_eq!(closes(CloseToRight, &shown, 7, 2), [6]);
    // Only the closed group below: nothing to close, so it's disabled.
    let shown = [0, 1, 2];
    assert!(closes(CloseToRight, &shown, 7, 2).is_empty());
    assert!(!enabled(CloseToRight, &shown, 7, 2));
    // Close Other Tabs still means every other session, folded or not.
    assert_eq!(closes(CloseOthers, &shown, 7, 2), [0, 1, 3, 4, 5, 6]);
}

#[test]
fn bulk_closes_are_disabled_when_they_would_close_nothing() {
    assert!(enabled(CloseOthers, &all(2), 2, 0));
    assert!(!enabled(CloseOthers, &all(1), 1, 0));
    assert!(enabled(CloseToRight, &all(3), 3, 1));
    assert!(!enabled(CloseToRight, &all(3), 3, 2));
    for action in [Close, ShowAll, Rename, Color(None)] {
        assert!(enabled(action, &all(1), 1, 0), "{action:?}");
    }
    // Enabled exactly when it closes something.
    for (len, at) in [(1, 0), (2, 0), (2, 1), (5, 2), (5, 4)] {
        for action in [CloseOthers, CloseToRight] {
            assert_eq!(
                enabled(action, &all(len), len, at),
                !closes(action, &all(len), len, at).is_empty()
            );
        }
    }
}

#[test]
fn the_confirm_says_how_many_and_who_is_busy() {
    assert_eq!(
        confirm_text(3, 0),
        ("Close 3 workspaces?".to_string(), None)
    );
    assert_eq!(
        confirm_text(4, 2),
        (
            "Close 4 workspaces?".to_string(),
            Some("2 agents are still working or waiting.".to_string())
        )
    );
    assert_eq!(
        confirm_text(1, 1),
        (
            "Close 1 workspace?".to_string(),
            Some("1 agent is still working or waiting.".to_string())
        )
    );
}

#[test]
fn closing_an_agent_or_terminal_tab_asks() {
    assert!(asks_to_close_tab(true, true));
    assert!(
        !asks_to_close_tab(false, true),
        "a browser or file tab never"
    );
    assert!(!asks_to_close_tab(true, false), "asking turned off");
    assert_eq!(
        close_tab_text("api", None),
        ("Close api?".to_string(), None)
    );
    assert_eq!(
        close_tab_text("api", Some("Claude is still working.".into())).1,
        Some("Claude is still working.".to_string())
    );
    assert_eq!(CLOSE_TAB_BUTTONS[2], "Don't Ask Again");
}

#[test]
fn closing_a_workspace_asks_with_any_session_while_asking_is_on() {
    assert!(!asks_to_close(0, true));
    assert!(asks_to_close(1, true));
    // Off: as before, two or more terminals.
    assert!(!asks_to_close(1, false));
    assert!(asks_to_close(2, false));
}

#[test]
fn closing_a_workspace_asks_only_with_two_or_more_terminals() {
    assert!(!asks_to_close(0, false));
    assert!(!asks_to_close(1, false));
    assert!(asks_to_close(2, false));
    assert!(asks_to_close(7, false));
    assert_eq!(
        confirm_workspace_text(3, 0),
        ("Close workspace with 3 terminals?".to_string(), None)
    );
    assert_eq!(
        confirm_workspace_text(2, 1),
        (
            "Close workspace with 2 terminals?".to_string(),
            Some("1 agent is still working or waiting.".to_string())
        )
    );
}
