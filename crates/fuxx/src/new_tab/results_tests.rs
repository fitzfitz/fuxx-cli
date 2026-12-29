use super::super::model::tests::four;
use super::super::model::{Choice, Lit, MenuModel, NewTabPlan};
use super::*;

fn tabs() -> Vec<TabEntry> {
    vec![
        TabEntry {
            tab: TabId(7),
            title: "cargo test".into(),
            workspace: "fuxx-cli".into(),
            icon: TabIcon::Terminal,
        },
        TabEntry {
            tab: TabId(8),
            title: "Claude".into(),
            workspace: "my-app".into(),
            icon: TabIcon::Terminal,
        },
    ]
}

fn rows(lines: &[Line]) -> Vec<String> {
    lines
        .iter()
        .map(|l| match l {
            Line::Heading(h) => format!("# {h}"),
            Line::Row(r) => r.label.clone(),
        })
        .collect()
}

#[test]
fn typing_lists_url_agents_new_tabs_history_and_files_in_that_order() {
    let agents = four();
    let tabs = tabs();
    let history = vec![("https://docs.rs/gpui".to_string(), "gpui docs".to_string())];
    let s = Sources {
        agents: &agents,
        tabs: &tabs,
        history: &history,
        files: true,
    };
    // Words: a web search; "c" matches claude, codex, opencode, cargo test and Claude; the
    // history rows are already the history's suggestions.
    let got = results("c", &s);
    assert_eq!(
        rows(&got),
        [
            "# Open URL",
            &fuxx_browser_ui::history::search_label("c"),
            "# Agents",
            "claude",
            "codex",
            "codex in a terminal",
            "opencode",
            "opencode in a terminal",
            "# Tabs",
            "cargo test",
            "Claude",
            "# History",
            "gpui docs",
            "# Files",
            "Search files for \u{201c}c\u{201d}",
        ]
    );
    // The new tabs by their names.
    let got = rows(&results("term", &s));
    assert!(
        got.windows(2).any(|w| w == ["# New", "Terminal"]),
        "{got:?}"
    );
    // An address: Open it.
    let got = results("docs.rs", &s);
    let Line::Row(open) = &got[1] else {
        panic!("{got:?}")
    };
    assert_eq!(open.label, "Open docs.rs");
    assert_eq!(open.item, Item::Url("https://docs.rs".into()));
    // The tabs' rows say their workspace; the matched letters are kept.
    let got = results("cargo", &s);
    let tab = got
        .iter()
        .find_map(|l| match l {
            Line::Row(r) if r.item == Item::Tab(TabId(7)) => Some(r),
            _ => None,
        })
        .expect("the tab");
    assert_eq!(tab.meta.as_deref(), Some("fuxx-cli"));
    assert_eq!(tab.positions, [0, 1, 2, 3, 4]);
    // No files row in a workspace on another host; agents not installed can't be chosen.
    let ssh = Sources {
        agents: &[],
        files: false,
        ..s
    };
    assert!(!rows(&results("c", &ssh)).contains(&"# Files".to_string()));
    let got = results("open", &s);
    let open = got
        .iter()
        .find_map(|l| match l {
            Line::Row(r) if r.item == Item::Agent(2) => Some(r),
            _ => None,
        })
        .expect("opencode");
    assert!(!open.enabled);
}

#[test]
fn at_most_five_tabs_and_five_history_rows() {
    let tabs: Vec<TabEntry> = (0..9)
        .map(|n| TabEntry {
            tab: TabId(n),
            title: format!("zsh {n}"),
            workspace: "w".into(),
            icon: TabIcon::Terminal,
        })
        .collect();
    let history: Vec<(String, String)> = (0..9)
        .map(|n| (format!("https://z{n}.dev"), format!("z {n}")))
        .collect();
    let s = Sources {
        agents: &[],
        tabs: &tabs,
        history: &history,
        files: false,
    };
    let got = results("z", &s);
    let count = |f: fn(&Item) -> bool| {
        got.iter()
            .filter(|l| matches!(l, Line::Row(r) if f(&r.item)))
            .count()
    };
    assert_eq!(count(|i| matches!(i, Item::Tab(_))), 5);
    // Five history rows and the web search.
    assert_eq!(count(|i| matches!(i, Item::Url(_))), 6);
}

#[test]
fn typed_the_first_result_is_lit_and_up_down_skip_headings() {
    let agents = four();
    let tabs = tabs();
    let s = Sources {
        agents: &agents,
        tabs: &tabs,
        history: &[],
        files: true,
    };
    let mut m = MenuModel::new(agents.clone(), &NewTabPlan::Terminal);
    m.set_results("open", results("open", &s));
    // The web search, then opencode (not installed: skipped), then the files row.
    assert_eq!(m.lit, Some(Lit::Line(1)));
    assert!(matches!(m.chosen(), Some(Choice::Url(_))));
    m.step(1);
    assert_eq!(
        m.chosen(),
        Some(Choice::Files("open".into())),
        "{:?}",
        rows(&m.lines)
    );
    m.step(1);
    assert!(matches!(m.chosen(), Some(Choice::Url(_))), "wraps");
    // Cleared: back to the icon row on ⌘T's.
    m.set_results("", Vec::new());
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Terminal)));
}

#[test]
fn a_native_only_preset_offers_run_in_terminal() {
    let agents = [
        AgentRow {
            preset: 0,
            name: "claude".into(),
            provider: Some("claude"),
            found: crate::agent_detect::Found::Yes,
        },
        AgentRow {
            preset: 1,
            name: "codex".into(),
            provider: Some("codex"),
            found: crate::agent_detect::Found::Yes,
        },
    ];
    let lines = results(
        "c",
        &Sources {
            agents: &agents,
            tabs: &[],
            history: &[],
            files: false,
        },
    );
    let rows: Vec<(&Item, &str)> = lines
        .iter()
        .filter_map(|l| match l {
            Line::Row(r) => Some((&r.item, r.label.as_str())),
            Line::Heading(_) => None,
        })
        .collect();
    assert!(rows.contains(&(&Item::AgentInTerminal(1), "codex in a terminal")));
    assert!(!rows.iter().any(|(i, _)| **i == Item::AgentInTerminal(0)));
}
