use super::*;
use fuxx_terminal_ui::layout::TerminalData;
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
                fuxx_browser_ui::tab::BrowserData::new(None)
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
pub(crate) fn row(
    preset: usize,
    name: &str,
    provider: Option<&'static str>,
    found: Found,
) -> AgentRow {
    AgentRow {
        preset,
        name: name.into(),
        provider,
        found,
    }
}

/// The built-in four: claude and agy have providers; opencode isn't installed.
pub(crate) fn four() -> Vec<AgentRow> {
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
