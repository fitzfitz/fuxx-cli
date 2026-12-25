use super::*;
use crate::layout_model::{PaneId, Tab};
use PaneTabAction::*;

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
fn pane(kinds: &[TabKind]) -> Pane {
    Pane {
        id: PaneId(100),
        tabs: kinds
            .iter()
            .enumerate()
            .map(|(i, kind)| Tab {
                id: TabId(i as u64 + 1),
                kind: kind.clone(),
            })
            .collect(),
        active: TabId(1),
    }
}

fn browser() -> TabKind {
    crate::browser_tab_item::BrowserData::new(None).kind()
}

#[test]
fn close_closes_the_tab_and_close_others_the_rest_of_its_pane() {
    let p = pane(&[
        TabKind::Terminal(1),
        browser(),
        TabKind::Terminal(2),
        TabKind::Terminal(3),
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
fn a_file_tab_closes_but_is_neither_renamed_nor_popped_out() {
    let file = crate::file_tab::data::FileData::new(
        "/w/a.rs".into(),
        crate::layout_model::FileMode::Plain,
    )
    .kind();
    let p = pane(&[file, TabKind::Terminal(1)]);
    assert!(enabled(Close, &p, TabId(1)));
    assert!(enabled(CloseOthers, &p, TabId(1)));
    assert!(!enabled(Rename, &p, TabId(1)));
    assert!(!enabled(PopOut, &p, TabId(1)));
    assert_eq!(closes(CloseOthers, &p, TabId(1)), [TabId(2)]);
}

#[test]
fn close_others_needs_another_tab_and_rename_a_terminal() {
    let one = pane(&[TabKind::Terminal(1)]);
    assert!(enabled(Close, &one, TabId(1)));
    assert!(!enabled(CloseOthers, &one, TabId(1)));
    assert!(enabled(Rename, &one, TabId(1)));
    let two = pane(&[TabKind::Terminal(1), browser()]);
    assert!(enabled(CloseOthers, &two, TabId(1)));
    assert!(enabled(CloseOthers, &two, TabId(2)));
    // A browser tab has no terminal to name (its title is the page's).
    assert!(!enabled(Rename, &two, TabId(2)));
    assert!(enabled(Close, &two, TabId(2)));
}

#[test]
fn only_a_browser_tab_pops_out_and_that_closes_nothing_else() {
    let two = pane(&[TabKind::Terminal(1), browser()]);
    assert!(enabled(PopOut, &two, TabId(2)));
    assert!(!enabled(PopOut, &two, TabId(1)));
    assert!(!enabled(PopOut, &two, TabId(9)));
    assert!(closes(PopOut, &two, TabId(2)).is_empty());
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

#[test]
fn an_agent_tab_renames_and_opens_classic_only_with_a_conversation() {
    let agent = |conversation: Option<&str>| {
        crate::agent_tab::tab_item::AgentData {
            provider: "claude".into(),
            cwd: "/w".into(),
            conversation: conversation.map(Into::into),
            mode: None,
            title: None,
            model: None,
            effort: None,
            classic: None,
            account: None,
        }
        .kind()
    };
    let p = pane(&[agent(Some("c1")), agent(None), TabKind::Terminal(1)]);
    assert!(enabled(Rename, &p, TabId(1)));
    assert!(enabled(Rename, &p, TabId(2)));
    assert!(enabled(OpenClassic, &p, TabId(1)));
    assert!(!enabled(OpenClassic, &p, TabId(2)));
    assert!(!enabled(OpenClassic, &p, TabId(3)));
    assert!(!enabled(PopOut, &p, TabId(1)));
    assert!(enabled(Close, &p, TabId(1)));
    assert!(closes(OpenClassic, &p, TabId(1)).is_empty());
}
