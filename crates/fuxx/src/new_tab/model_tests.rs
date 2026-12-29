use super::super::last::LastThing;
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
        worked: None,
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

/// Claude is what ⌘T makes.
fn like_claude() -> NewTabPlan {
    plan_like(Some(agent("claude").as_ref()), true)
}

#[test]
fn late_answers_leave_the_light() {
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.hover(Lit::Icon(NewKind::Browser));
    m.set_found(&[Found::Yes; 4]);
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Browser)));
    // The one chosen isn't installed after all: ⌘T's.
    m.hover(Lit::Agent(1));
    m.set_found(&[Found::Yes, Found::No, Found::Yes, Found::Yes]);
    assert_eq!(m.lit, m.like);
    assert!(m.like.is_some());
    // Typed, the history arrives after you went down: the same thing stays chosen, wherever it is now.
    let line = |item: Item| {
        Line::Row(crate::new_tab::results::Row {
            item,
            icon: crate::new_tab::results::RowIcon::Icon(Icon::Globe),
            label: "a".into(),
            positions: Vec::new(),
            meta: None,
            enabled: true,
        })
    };
    let (terminal, files) = (Item::New(NewKind::Terminal), Item::Files);
    m.set_results("a", vec![line(terminal.clone()), line(files.clone())]);
    m.step(1);
    assert_eq!(m.lit, Some(Lit::Line(1)));
    let url = Item::Url("https://a.dev".into());
    let more = vec![line(terminal.clone()), line(url), line(files)];
    m.set_late_results(more);
    assert_eq!(m.lit, Some(Lit::Line(2)));
    m.set_late_results(vec![line(terminal)]);
    assert_eq!(m.lit, Some(Lit::Line(0)), "gone: the first");
}

#[test]
fn a_missing_agent_lights_terminal() {
    let missing = || {
        let mut agents = four();
        agents[0].found = Found::No;
        agents
    };
    let m = MenuModel::on_page(missing(), &like_claude());
    let terminal = Some(Lit::Icon(NewKind::Terminal));
    assert_eq!(
        (m.lit.clone(), m.chosen()),
        (terminal.clone(), Some(Choice::New(NewKind::Terminal)))
    );
    // Told while the page is open, too, and after typing and clearing.
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.set_found(&[Found::No, Found::Yes, Found::Yes, Found::Yes]);
    assert_eq!(m.lit, terminal);
    m.set_results("x", Vec::new());
    m.set_results("", Vec::new());
    assert_eq!(m.lit, terminal);
    // The + menu as it was: nothing lit.
    assert_eq!(MenuModel::new(missing(), &like_claude()).lit, None);
}

#[test]
fn an_agent_without_a_preset_still_opens() {
    let m = MenuModel::on_page(Vec::new(), &like_claude());
    assert_eq!((m.lit.clone(), m.chosen()), (None, Some(Choice::Like)));
}

#[test]
fn blanks_are_not_a_query() {
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.set_results("   ", Vec::new());
    assert_eq!(m.query, "");
    assert_eq!(m.chosen(), Some(Choice::Like));
}

fn page_row(url: &str) -> LastRow {
    LastRow {
        thing: LastThing::Page {
            url: url.into(),
            title: url.into(),
            seen: 1,
        },
        when: "Just now".into(),
    }
}

#[test]
fn what_you_did_last_can_be_chosen() {
    let mut m = MenuModel::on_page(four(), &like_claude());
    assert!(!m.hover(Lit::Last(0)), "nothing to go on with");
    m.set_last(vec![page_row("a"), page_row("b")]);
    assert_eq!(m.lit, m.like, "it coming lights nothing else");
    assert!(m.hover(Lit::Last(1)));
    assert_eq!(m.chosen(), Some(Choice::Url("b".into())));
    assert!(!m.can_light(&Lit::Last(2)));
}

#[test]
fn the_light_stays_on_what_it_is_on_when_the_list_changes() {
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.set_last(vec![page_row("a"), page_row("b")]);
    m.hover(Lit::Last(0));
    m.set_last(vec![page_row("new"), page_row("a")]);
    assert_eq!(m.lit, Some(Lit::Last(1)), "the same one, further on");
    m.set_last(vec![page_row("new")]);
    assert_eq!(m.lit, m.like, "gone: ⌘T's again");
}

/// The presets after a change in Settings: agy is gone, a new one is first.
fn changed() -> Vec<AgentRow> {
    vec![
        row(0, "aider", None, Found::Checking),
        row(1, "claude", Some("claude"), Found::Yes),
        row(2, "codex", None, Found::Yes),
    ]
}

#[test]
fn changed_presets_keep_the_light_on_the_same_agent() {
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.set_agents(changed(), &like_claude());
    assert_eq!(m.agents, changed());
    assert_eq!((&m.lit, &m.like), (&Some(Lit::Agent(1)), &m.lit), "claude");
    assert_eq!(m.chosen(), Some(Choice::Like));
    // One you moved to, by its name; gone, ⌘T's.
    for (name_at, now) in [(3, Lit::Agent(2)), (1, Lit::Agent(1))] {
        let mut m = MenuModel::on_page(four(), &like_claude());
        m.hover(Lit::Agent(name_at));
        m.set_agents(changed(), &like_claude());
        assert_eq!(m.lit, Some(now));
    }
    // Any other kind of thing isn't touched.
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.hover(Lit::Icon(NewKind::Browser));
    m.set_agents(changed(), &like_claude());
    assert_eq!(m.lit, Some(Lit::Icon(NewKind::Browser)));
    // ⌘T's agent has a row only now: it is lit, as it would have been.
    let mut m = MenuModel::on_page(Vec::new(), &like_claude());
    m.set_agents(changed(), &like_claude());
    assert_eq!(m.lit, Some(Lit::Agent(1)));
}

#[test]
fn changed_presets_light_the_first_result_again() {
    // The rows name agents by their place, so one of the old ones could be another agent now.
    let mut m = MenuModel::on_page(four(), &like_claude());
    m.set_results("c", vec![agent_line(0), agent_line(3)]);
    m.step(1);
    m.set_agents(changed(), &like_claude());
    m.set_late_results(vec![agent_line(1), agent_line(3)]);
    assert_eq!(m.lit, Some(Lit::Line(0)));
    // The same agents again: what you went down to stays.
    m.step(1);
    m.set_agents(changed(), &like_claude());
    m.set_late_results(vec![agent_line(1), agent_line(3)]);
    assert_eq!(m.lit, Some(Lit::Line(1)));
}

fn agent_line(preset: usize) -> Line {
    Line::Row(crate::new_tab::results::Row {
        item: Item::Agent(preset),
        icon: crate::new_tab::results::RowIcon::Icon(Icon::Globe),
        label: "agent".into(),
        positions: Vec::new(),
        meta: None,
        enabled: true,
    })
}
