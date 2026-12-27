use super::*;
use crate::terminal_layout::TerminalData;
use fuxx_text::row_map::FileMode;
use fuxx_workspace::tab::TabData;

fn agent(provider: &str) -> Box<dyn TabData> {
    crate::agent_tab::tab_item::AgentData {
        provider: provider.into(),
        cwd: PathBuf::from("/Users/me/code/my-app"),
        conversation: Some("c1".into()),
        mode: Some("plan".into()),
        title: Some("Fix the build".into()),
        model: Some("opus".into()),
        effort: Some("high".into()),
        classic: None,
        account: None,
        handle: None,
        renamed: None,
    }
    .boxed()
}

#[test]
fn command_t_follows_the_last_tab() {
    assert_eq!(
        plan_like(Some(TerminalData::boxed(3).as_ref()), true),
        NewTabPlan::Terminal
    );
    assert_eq!(
        plan_like(Some(TerminalData::boxed(3).as_ref()), false),
        NewTabPlan::Terminal
    );
    assert_eq!(
        plan_like(
            Some(
                crate::browser_tab_item::BrowserData::new(None)
                    .boxed()
                    .as_ref()
            ),
            true
        ),
        NewTabPlan::Browser
    );
    let file = crate::file_tab::data::FileData::new(
        PathBuf::from("fuxx-cli/src/main.rs"),
        FileMode::Plain,
    )
    .boxed();
    assert_eq!(plan_like(Some(file.as_ref()), true), NewTabPlan::Terminal);
    assert_eq!(plan_like(None, true), NewTabPlan::Terminal);
}

#[test]
fn command_t_in_an_agent_tab_makes_the_same_agent_in_its_folder() {
    // Its folder, model and effort carried; its mode isn't (the provider's default).
    for provider in ["claude", "agy"] {
        assert_eq!(
            plan_like(Some(agent(provider).as_ref()), true),
            NewTabPlan::Agent {
                provider: fuxx_agent::providers::by_name(provider)
                    .unwrap()
                    .info()
                    .name,
                cwd: PathBuf::from("/Users/me/code/my-app"),
                model: Some("opus".into()),
                effort: Some("high".into()),
            },
            "{provider}"
        );
    }
    // An agent fuxx doesn't know, or one in a workspace not on this Mac: a terminal.
    assert_eq!(
        plan_like(Some(agent("aider").as_ref()), true),
        NewTabPlan::Terminal
    );
    assert_eq!(
        plan_like(Some(agent("claude").as_ref()), false),
        NewTabPlan::Terminal
    );
}
use std::time::Duration;

fn row(preset: usize, name: &str, provider: Option<&'static str>, found: Found) -> AgentRow {
    AgentRow {
        preset,
        name: name.into(),
        provider,
        found,
    }
}

/// The built-in four: claude and agy have providers; opencode isn't installed.
fn four() -> Vec<AgentRow> {
    vec![
        row(0, "claude", Some("claude"), Found::Yes),
        row(1, "agy", Some("agy"), Found::Checking),
        row(2, "opencode", None, Found::No),
        row(3, "codex", None, Found::Unknown),
    ]
}

fn claude_plan() -> NewTabPlan {
    NewTabPlan::Agent {
        provider: "claude",
        cwd: PathBuf::from("/Users/me/code/my-app"),
        model: None,
        effort: None,
    }
}

#[test]
fn the_icon_row_is_terminal_browser_file() {
    assert_eq!(
        NewKind::ALL.map(NewKind::name),
        ["Terminal", "Browser", "File"]
    );
    assert_eq!(
        NewKind::ALL.map(NewKind::tooltip),
        [
            "New terminal tab",
            "New browser tab",
            "Open a file in a tab…"
        ]
    );
}

#[test]
fn it_opens_lit_on_what_command_t_makes() {
    let m = MenuModel::new(four(), &NewTabPlan::Terminal);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Terminal)));
    assert_eq!(m.like, Some(Lit::Icon(NewKind::Terminal)));
    let m = MenuModel::new(four(), &NewTabPlan::Browser);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Browser)));
    let m = MenuModel::new(four(), &claude_plan());
    assert_eq!(m.lit, Some(Lit::Agent(0)));
    // Enter with nothing typed is ⌘T.
    assert_eq!(m.chosen(), Some(Choice::Like));
    // An agent with no preset row (or one not installed): nothing lit, Enter still ⌘T.
    let m = MenuModel::new(vec![row(2, "opencode", None, Found::No)], &claude_plan());
    assert_eq!((m.like.clone(), m.lit.clone()), (None, None));
    assert_eq!(m.chosen(), Some(Choice::Like));
}

#[test]
fn the_command_t_marks_follow_the_plan() {
    let m = MenuModel::new(four(), &NewTabPlan::Terminal);
    assert_eq!(m.tooltip(NewKind::Terminal), "New terminal tab (⌘T)");
    assert_eq!(m.tooltip(NewKind::Browser), "New browser tab");
    assert_eq!(m.agent_slot(&four()[0]), None);
    let m = MenuModel::new(four(), &claude_plan());
    assert_eq!(m.tooltip(NewKind::Terminal), "New terminal tab");
    assert_eq!(m.agent_slot(&four()[0]), Some("⌘T"));
    assert_eq!(m.agent_slot(&four()[1]), None);
    assert_eq!(m.agent_slot(&four()[2]), Some(NOT_INSTALLED));
    // The icon row's words: the lit button's name and its key.
    let m = MenuModel::new(four(), &NewTabPlan::Terminal);
    assert_eq!(m.icon_meta(), Some(("Terminal", Some("⌘T"))));
    let m = MenuModel::new(four(), &NewTabPlan::Browser);
    assert_eq!(m.icon_meta(), Some(("Browser", Some("⌘T"))));
    let m = MenuModel::new(four(), &claude_plan());
    assert_eq!(m.icon_meta(), None, "an agent row is lit");
}

#[test]
fn up_and_down_step_over_the_icon_row_and_the_installed_agents() {
    let mut m = MenuModel::new(four(), &NewTabPlan::Terminal);
    m.step(1);
    assert_eq!(m.lit, Some(Lit::Agent(0)));
    m.step(1);
    assert_eq!(m.lit, Some(Lit::Agent(1)), "checking reads as installed");
    m.step(1);
    assert_eq!(
        m.lit,
        Some(Lit::Agent(3)),
        "opencode isn't installed: skipped"
    );
    m.step(1);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Terminal)), "wraps");
    m.step(-1);
    assert_eq!(m.lit, Some(Lit::Agent(3)), "and back");
    // ← → move along the icon row (not past its ends); back on it, the same button.
    let mut m = MenuModel::new(four(), &NewTabPlan::Terminal);
    assert!(m.side(1));
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Browser)));
    assert!(m.side(1));
    assert!(!m.side(1), "File is the last");
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::File)));
    m.step(1);
    m.step(-1);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::File)));
    assert_eq!(m.chosen(), Some(Choice::New(NewKind::File)));
    // Off the icon row, ← → aren't the menu's.
    m.step(1);
    assert!(!m.side(1));
    assert_eq!(m.lit, Some(Lit::Agent(0)));
}

#[test]
fn the_pointer_lights_only_what_can_be_chosen() {
    let mut m = MenuModel::new(four(), &NewTabPlan::Terminal);
    assert!(m.hover(Lit::Agent(1)));
    assert!(!m.hover(Lit::Agent(1)), "no change, no redraw");
    assert!(!m.hover(Lit::Agent(2)), "not installed");
    assert_eq!(m.lit, Some(Lit::Agent(1)));
    assert_eq!(m.chosen(), Some(Choice::Agent(1)));
    // A click on the row ⌘T would open does what ⌘T does.
    let mut m = MenuModel::new(four(), &claude_plan());
    m.hover(Lit::Icon(NewKind::Browser));
    assert_eq!(m.chosen(), Some(Choice::New(NewKind::Browser)));
    m.hover(Lit::Agent(0));
    assert_eq!(m.chosen(), Some(Choice::Like));
}

#[test]
fn found_answers_grey_out_rows_and_move_the_light_off_them() {
    let mut m = MenuModel::new(four(), &NewTabPlan::Terminal);
    m.hover(Lit::Agent(1));
    m.set_found(&[Found::Yes, Found::No, Found::No, Found::Yes]);
    assert_eq!(m.agents[1].found, Found::No);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Terminal)), "back on ⌘T's");
    // Answers for other presets (the list changed meanwhile) are dropped.
    m.set_found(&[Found::Yes]);
    assert_eq!(m.agents[1].found, Found::No);
}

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
fn found_is_checked_again_only_when_stale_or_changed() {
    let now = Instant::now();
    let cmds = vec!["claude".to_string(), "agy".to_string()];
    assert!(needs_check(None, &cmds, now));
    let fresh = AgentsFound {
        commands: cmds.clone(),
        found: vec![Found::Yes, Found::No],
        checked: Some(now),
        running: false,
    };
    assert!(!needs_check(
        Some(&fresh),
        &cmds,
        now + Duration::from_secs(5)
    ));
    assert!(needs_check(Some(&fresh), &cmds, now + RECHECK));
    assert!(needs_check(Some(&fresh), &["claude".to_string()], now));
    let running = AgentsFound {
        checked: None,
        running: true,
        ..fresh.clone()
    };
    assert!(!needs_check(Some(&running), &cmds, now + RECHECK * 2));
    // What the rows show: the answers for these commands, else checking.
    assert_eq!(found_for(Some(&fresh), &cmds), fresh.found);
    assert_eq!(found_for(None, &cmds), [Found::Checking, Found::Checking]);
    assert_eq!(
        found_for(Some(&fresh), &["codex".to_string()]),
        [Found::Checking]
    );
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
