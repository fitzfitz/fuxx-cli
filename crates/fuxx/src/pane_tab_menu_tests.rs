use super::*;
use PaneTabAction::*;
use fuxx_terminal_ui::layout::TerminalData;
use fuxx_workspace::model::{PaneId, Tab};
use fuxx_workspace::tab::TabData;

/// The icons chore (2026-12-04): the tab menu's icons; its close rows in red.
#[test]
fn tab_menu_icons_and_danger() {
    use fuxx_ui::icons::Icon;
    let cases = [
        (Close, Some(Icon::Close), true),
        (CloseOthers, None, true),
        (Rename, Some(Icon::Pencil), false),
        (PopOut, Some(Icon::OpenExternal), false),
        (OpenClassic, Some(Icon::Terminal), false),
    ];
    for (action, icon, danger) in cases {
        assert_eq!(
            (action.icon(), action.danger()),
            (icon, danger),
            "{action:?}"
        );
    }
}

/// A pane of `kinds`, tab ids 1, 2, …, the first one active.
fn pane(kinds: &[Box<dyn TabData>]) -> Pane {
    Pane {
        id: PaneId(100),
        tabs: kinds
            .iter()
            .enumerate()
            .map(|(i, kind)| Tab {
                id: TabId(i as u64 + 1),
                data: kind.clone(),
            })
            .collect(),
        active: TabId(1),
    }
}

fn browser() -> Box<dyn TabData> {
    fuxx_browser_ui::tab::BrowserData::new(None).boxed()
}

#[test]
fn close_closes_the_tab_and_close_others_the_rest_of_its_pane() {
    let p = pane(&[
        TerminalData::boxed(1),
        browser(),
        TerminalData::boxed(2),
        TerminalData::boxed(3),
    ]);
    assert_eq!(closes(Close, &p, TabId(3)), [TabId(3)]);
    assert_eq!(
        closes(CloseOthers, &p, TabId(3)),
        [TabId(1), TabId(2), TabId(4)]
    );
    assert!(closes(Rename, &p, TabId(3)).is_empty());
    // A tab not in the pane closes nothing.
    assert!(closes(Close, &p, TabId(9)).is_empty());
    assert!(closes(CloseOthers, &p, TabId(9)).is_empty());
}

#[test]
fn the_sheet_says_how_many_tabs_and_who_is_busy() {
    assert_eq!(confirm_text(1, 0), ("Close 1 other tab?".to_string(), None));
    assert_eq!(
        confirm_text(3, 2),
        (
            "Close 3 other tabs?".to_string(),
            Some("2 agents are still working or waiting.".to_string())
        )
    );
}

/// What the asked tab can do, as its kind answers (a terminal and an agent rename, a browser pops out, an agent with a
/// conversation opens its classic view; the kinds' own tests pin each).
fn can(rename: bool, pop_out: bool, classic: bool) -> TabMenu {
    TabMenu {
        rename,
        pop_out: Some(pop_out),
        classic: Some(classic),
    }
}

#[test]
fn close_others_needs_another_tab_and_close_any_tab_of_the_pane() {
    let one = pane(&[TerminalData::boxed(1)]);
    assert!(enabled(Close, &one, TabId(1), TabMenu::default()));
    assert!(!enabled(CloseOthers, &one, TabId(1), TabMenu::default()));
    let two = pane(&[TerminalData::boxed(1), browser()]);
    assert!(enabled(CloseOthers, &two, TabId(1), TabMenu::default()));
    assert!(enabled(CloseOthers, &two, TabId(2), TabMenu::default()));
    assert!(enabled(Close, &two, TabId(2), TabMenu::default()));
    assert!(!enabled(Close, &two, TabId(9), can(true, true, true)));
    assert_eq!(closes(CloseOthers, &two, TabId(1)), [TabId(2)]);
}

#[test]
fn rename_pop_out_and_classic_follow_what_the_tab_can_do() {
    let two = pane(&[TerminalData::boxed(1), browser()]);
    for (action, flags) in [
        (Rename, can(true, false, false)),
        (PopOut, can(false, true, false)),
        (OpenClassic, can(false, false, true)),
    ] {
        assert!(enabled(action, &two, TabId(2), flags), "{action:?}");
        assert!(
            !enabled(action, &two, TabId(2), TabMenu::default()),
            "{action:?}"
        );
        assert!(
            !enabled(action, &two, TabId(9), flags),
            "{action:?}: not in the pane"
        );
        assert!(closes(action, &two, TabId(2)).is_empty(), "{action:?}");
    }
}
