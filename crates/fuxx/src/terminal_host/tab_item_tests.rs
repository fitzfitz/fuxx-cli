//! Tests for what the chrome shows for a terminal tab.

use std::time::Duration;

use super::*;
use crate::tab_bar::bar_tabs;
use fuxx_terminal_ui::layout::TerminalData;

fn look(label: &str, title: Option<&str>, status: Status, since: Instant) -> TerminalLook {
    TerminalLook {
        label: label.to_string().into(),
        title: title.map(|t| t.to_string().into()),
        status,
        since,
    }
}

/// What the tab bar, the palette and the right sidebar said of a terminal before it was on the registry (Arch 3c).
#[test]
fn terminal_facts_say_what_the_bar_said() {
    let since = Instant::now();
    let facts = terminal_facts(
        7,
        Some(look("api", Some("✳ Fix the tests"), Status::Working, since)),
    );
    assert_eq!(facts.title.as_ref(), "api");
    assert_eq!(facts.icon, TabIcon::Terminal);
    assert_eq!(
        (facts.status, facts.worded),
        (Status::Working, Status::Working)
    );
    assert_eq!(facts.since, Some(since));
    assert_eq!(facts.note.as_deref(), Some("✳ Fix the tests"));
    assert_eq!(facts.mark, Some(("tab", 7)));
    assert_eq!(facts.scope, Focused::Terminal);
    assert_eq!(facts.follow, Follow::Terminal(7));
    // A page's, a file's and an agent's menu rows aren't a terminal's; it takes no drop from the shell.
    assert!(!facts.pops_out && facts.classic.is_none() && !facts.attachable);
    // Its close question doesn't say it is busy, and a double click renames it.
    assert!(!facts.says_busy && facts.click_renames);
    // The same as its name: no second line.
    let same = terminal_facts(7, Some(look("vim", Some("vim"), Status::Idle, since)));
    assert_eq!(same.note, None);
    // One whose session is gone (never): an idle "Terminal" without a mark, followed all the same.
    let gone = terminal_facts(9, None);
    assert_eq!(gone.title.as_ref(), "Terminal");
    assert_eq!((gone.status, gone.mark), (Status::Idle, None));
    assert_eq!(gone.follow, Follow::Terminal(9));
}

/// Its tooltip in the bar: the name, the status and its age, then the program's own title.
#[test]
fn a_busy_terminal_s_tooltip_has_its_age_and_title() {
    let now = Instant::now();
    let pane = fuxx_workspace::model::Pane {
        id: fuxx_workspace::model::PaneId(1),
        tabs: vec![fuxx_workspace::model::Tab {
            id: TabId(10),
            data: TerminalData::boxed(7),
        }],
        active: TabId(10),
    };
    let since = now - Duration::from_secs(4 * 60 + 12);
    let tabs = bar_tabs(
        &pane,
        |_, data| {
            let id = terminal_in(data)?;
            let look = look("claude", Some("me@mac"), Status::Waiting, since);
            Some(terminal_facts(id, Some(look)))
        },
        now,
    );
    assert_eq!(tabs[0].tip, "claude — waiting 4m\nme@mac");
}

/// The registry knows a terminal's saved fields read, and never makes its view (the workspace seats it).
#[test]
fn a_terminal_is_seated_not_made() {
    let kinds = crate::workspace_tabs::kinds();
    let kind = kinds.kind(KIND).expect("registered");
    assert!(kind.make_view().is_none());
    let saved = fuxx_terminal_ui::layout::saved_terminal(3);
    assert!(kinds.reads(KIND, &saved.data));
    assert!(!kinds.reads(KIND, &fuxx_workspace::tab::Fields::default()));
}
