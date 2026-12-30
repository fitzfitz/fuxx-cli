use super::*;
use crate::accounts::AccountId;
use crate::agent_tab::layout::AgentLayout;
use crate::layout_test_kit::*;
use crate::restore;
use fuxx_terminal_ui::layout::{self as terminal_layout, TerminalData, TerminalLayout};
use fuxx_workspace::model::groups;
use fuxx_workspace::model::split_tree::*;
use fuxx_workspace::model::*;
use fuxx_workspace::tab::SavedTab;
use fuxx_workspace::tab::TabData;

fn data(m: &Model, tab: TabId) -> AgentData {
    agent_of(m.tab(tab).expect("known").data.as_ref())
        .expect("an agent tab")
        .clone()
}

/// An agent tab's classic view's session and its account live in its own data: the file saves them from there
/// (System unwritten), a restore reads them back (no account: System), and they go with the tab.
#[test]
fn agent_classic_and_account_save_from_the_tab() {
    let mut m = Model::new();
    let a = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    let g = m
        .add_tab(a.pane, AgentData::new("claude", "/w".into()).boxed())
        .unwrap();
    let work = AccountId::from_file("a1");
    assert!(m.set_agent_classic(g.tab, Some(7)));
    assert!(m.set_agent_account(g.tab, Some(work.clone())));
    assert_eq!(data(&m, g.tab).classic, Some(7));
    assert_eq!(data(&m, g.tab).account, Some(work.clone()));
    let (saved, _) = terminal_layout::to_saved(&m, |_| Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        json.contains(
            r#"{"kind":"agent","provider":"claude","cwd":"/w","classic":7,"account":"a1"}"#
        ),
        "{json}"
    );
    assert!(m.set_agent_account(g.tab, Some(AccountId::system())));
    let (saved, _) = terminal_layout::to_saved(&m, |_| Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains("account"), "System is not written: {json}");
    let old: SavedTab =
        serde_json::from_str(r#"{"kind":"agent","provider":"claude","cwd":"/w"}"#).unwrap();
    let back = load(&old.data).expect("it reads");
    let back = fuxx_workspace::tab::data_as::<AgentData>(back.as_ref()).expect("an agent's");
    assert_eq!(
        back.account,
        Some(AccountId::system()),
        "a tab from before runs on System"
    );
    assert_eq!(back.classic, None);
}

/// What the bar shows for an agent tab follows its slot as `set_agent_status` leaves it (whatever pane has the focus):
/// its mark and since when, its tooltip's words (asleep: Idle), a fork's line; before its view, its provider's look.
#[test]
fn agent_status_change_shows_in_facts() {
    use fuxx_term::status::Status;
    let agent = AgentData::new("claude", "/w".into());
    let before = agent_facts(&agent, None, None, None);
    assert_eq!((before.status, before.since), (Status::Idle, None));
    let since = std::time::Instant::now();
    let look = AgentLook {
        id: 4,
        label: "Claude Code".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: None,
        status: Status::Waiting,
        since,
        asleep: false,
        running: 0,
        attachable: false,
    };
    let waiting = agent_facts(&agent, Some(&look), None, Some("Forked from fix tests"));
    assert_eq!(waiting.title.as_ref(), "Claude Code");
    assert_eq!(
        (waiting.status, waiting.worded),
        (Status::Waiting, Status::Waiting)
    );
    assert_eq!(waiting.since, Some(since));
    assert_eq!(waiting.note.as_deref(), Some("Forked from fix tests"));
    let asleep = AgentLook {
        status: Status::Done,
        asleep: true,
        ..look
    };
    let done = agent_facts(&agent, Some(&asleep), None, None);
    assert_eq!((done.status, done.worded), (Status::Done, Status::Idle));
    let titled = AgentData {
        title: Some("fix tests".into()),
        ..agent
    };
    assert_eq!(
        agent_facts(&titled, Some(&asleep), None, None)
            .title
            .as_ref(),
        "fix tests"
    );
}

/// M11bl: what still runs is said beside the status, which stays what it was (so the done banner, the unseen mark and
/// scripts behave as before).
#[test]
fn the_status_underneath_stays() {
    use fuxx_term::status::Status;
    let agent = AgentData::new("claude", "/w".into());
    let look = AgentLook {
        id: 4,
        label: "Claude Code".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: None,
        status: Status::Done,
        since: std::time::Instant::now(),
        asleep: false,
        running: 2,
        attachable: false,
    };
    let facts = agent_facts(&agent, Some(&look), None, None);
    assert_eq!((facts.status, facts.worded), (Status::Done, Status::Done));
    assert_eq!(facts.running, 2);
    assert_eq!(agent_facts(&agent, None, None, None).running, 0);
}

/// The chrome's other questions, as an agent tab answers them: the palette's agent rows; the right sidebar follows its
/// folder; Open in Classic View only with a conversation; its mark is its slot's `aN` (none before its view); it
/// attaches while its slot says so; it never pops out.
#[test]
fn agent_facts_answer_the_chrome_questions() {
    use crate::palette_items::Focused;
    use crate::right_sidebar::Follow;
    use fuxx_term::status::Status;
    let agent = AgentData::new("claude", "/w/api".into());
    let before = agent_facts(&agent, None, None, None);
    assert_eq!(before.scope, Focused::Agent);
    assert_eq!(before.follow, Follow::Folder("/w/api".into()));
    assert_eq!(before.classic, Some(false));
    assert!(!before.pops_out && !before.attachable);
    assert_eq!(before.mark, None);
    let look = AgentLook {
        id: 4,
        label: "Claude Code".into(),
        badge: "CC",
        rgb: 0x7a4a2a,
        logo: None,
        status: Status::Working,
        since: std::time::Instant::now(),
        asleep: false,
        running: 0,
        attachable: true,
    };
    let talked = AgentData {
        conversation: Some("c1".into()),
        ..agent
    };
    let now = agent_facts(&talked, Some(&look), None, None);
    assert_eq!(now.classic, Some(true));
    assert!(now.attachable);
    assert_eq!(now.mark, Some((crate::sidebar::AGENT_MARK, 4)));
}

#[test]
fn an_agent_only_workspace_is_regrouped_with_its_home_folder() {
    // The sidebar draws an agent-only workspace under its home folder, so the regroup must
    // keep it there too, not in the ungrouped run (else its folder header shows twice).
    let mut m = Model::new();
    let lone = m.new_workspace(0, term(1)).unwrap().workspace;
    let agent_a = m
        .new_workspace(1, agent(Some("a"), None))
        .unwrap()
        .workspace;
    m.set_home(agent_a, Some(Placed::Folder("/x/a".into())));
    let agent_b = m
        .new_workspace(2, agent(Some("b"), None))
        .unwrap()
        .workspace;
    m.set_home(agent_b, Some(Placed::Folder("/x/b".into())));
    let term_a = m.new_workspace(3, term(2)).unwrap().workspace;
    let term_b = m.new_workspace(4, term(3)).unwrap().workspace;
    let folder = |id: u64| match id {
        2 => Some(groups::GroupKey::Folder("/x/a".into())),
        3 => Some(groups::GroupKey::Folder("/x/b".into())),
        _ => None,
    };
    assert_eq!(
        m.shown_group_of(agent_a, folder, |key| key),
        Some(groups::GroupKey::Folder("/x/a".into()))
    );
    assert!(m.regroup(folder, |key| key));
    let order: Vec<_> = m.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(order, [lone, agent_a, term_a, agent_b, term_b]);
    ok(&m);
}

/// M11bm: a terminal and an agent-only workspace in worktrees are shown with their project; what they remember stays.
#[test]
fn a_worktree_s_workspaces_are_in_their_project_s_group() {
    let app = || groups::GroupKey::Folder("/app".into());
    let project = |key| match key {
        groups::GroupKey::Folder(p) if p.starts_with("/wt") => app(),
        key => key,
    };
    let mut m = Model::new();
    let main = m.new_workspace(0, term(1)).unwrap().workspace;
    let web = m.new_workspace(1, term(2)).unwrap().workspace;
    let shell = m.new_workspace(2, term(3)).unwrap().workspace;
    let lone = m.new_workspace(3, agent(Some("a"), None)).unwrap();
    let home = Placed::Folder("/wt/two".into());
    m.set_home(lone.workspace, Some(home.clone()));
    let folder = |id: u64| {
        let at = ["/app", "/web", "/wt/one"][id as usize - 1];
        Some(groups::GroupKey::Folder(at.into()))
    };
    for ws in [main, shell, lone.workspace] {
        assert_eq!(m.shown_group_of(ws, folder, project), Some(app()));
    }
    assert!(m.regroup(folder, project));
    let order: Vec<_> = m.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(order, [main, shell, lone.workspace, web]);
    assert_eq!(
        m.workspace(lone.workspace).unwrap().home,
        Some(home.clone())
    );

    // Dragged there before its group was the project's.
    m.set_placed(web, Some(home));
    assert_eq!(m.shown_group_of(web, folder, project), Some(app()));
    ok(&m);
}

/// `kind` as a restore gives it back: an agent tab saved with no account runs on System (M11aw).
fn on_system(kind: Box<dyn TabData>) -> Box<dyn TabData> {
    match crate::agent_tab::tab_item::agent_of(kind.as_ref()) {
        Some(agent) => crate::agent_tab::tab_item::AgentData {
            account: Some(crate::accounts::AccountId::system()),
            ..agent.clone()
        }
        .boxed(),
        None => kind,
    }
}

/// `shape` as a restore gives it back (`on_system`).
fn on_system_all(shape: Vec<Vec<Vec<Box<dyn TabData>>>>) -> Vec<Vec<Vec<Box<dyn TabData>>>> {
    let tabs = |p: Vec<Box<dyn TabData>>| p.into_iter().map(on_system).collect();
    shape
        .into_iter()
        .map(|w| w.into_iter().map(tabs).collect())
        .collect()
}

#[test]
fn agent_tab_round_trips_through_saved() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, agent(Some("c1"), Some("fix")))
        .unwrap();
    let session = |id: u64| Some((id - 1) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""kind":"agent""#), "{json}");
    assert!(json.contains(r#""cwd":"/w/app""#), "{json}");
    assert!(json.contains(r#""conversation":"c1""#), "{json}");
    assert!(!json.contains("mode"), "{json}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(1)]);
    ok(&m2);
    assert_eq!(
        shape(&m2),
        [vec![
            vec![term(1)],
            vec![on_system(agent(Some("c1"), Some("fix")))]
        ]]
    );
    assert_eq!(shape(&m2), on_system_all(shape(&m)));
    assert_eq!(terminal_layout::to_saved(&m2, session), (saved, active));
}

/// R13: an agent tab's classic view in a background-service terminal is kept across a
/// restart (by that session's id); without one the file reads as before, and an older file
/// (no such field) loads with none.
#[test]
fn agent_tab_keeps_its_classic_view_across_a_restart() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let g = m.split(a.pane, Axis::Row, agent(Some("c1"), None)).unwrap();
    let session = |id: u64| Some((id - 1) as usize);
    // None: written as before (no field), and read back as none.
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let old = serde_json::to_string(&saved).unwrap();
    assert!(!old.contains("classic"), "{old}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&old).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(1)]);
    let tab = crate::agent_tab::tab_item::agent_tabs(&m2, m2.workspaces()[0].id)[0];
    assert_eq!(m2.agent_classic(tab), None);
    // Noted: saved with the tab, and back after a restart.
    assert!(m.set_agent_classic(g.tab, Some(7)));
    assert!(!m.set_agent_classic(g.tab, Some(7)), "already so");
    assert!(!m.set_agent_classic(TabId(999), Some(7)), "no such tab");
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""classic":7"#), "{json}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(1)]);
    ok(&m2);
    let tab = crate::agent_tab::tab_item::agent_tabs(&m2, m2.workspaces()[0].id)[0];
    assert_eq!(m2.agent_classic(tab), Some(7));
    assert_eq!(terminal_layout::to_saved(&m2, session), (saved, active));
    // Forgotten, and gone with its tab.
    assert!(m.set_agent_classic(g.tab, None));
    assert_eq!(m.agent_classic(g.tab), None);
    m.set_agent_classic(g.tab, Some(7));
    m.close_tab(g.tab).unwrap();
    assert_eq!(m.agent_classic(g.tab), None);
}

/// R13: when the background-service terminal an agent tab's classic view opened in closes,
/// the tab forgets it (a reused id after a service restart would hold it for nothing), and
/// the next save writes no `classic`.
#[test]
fn an_agent_tab_forgets_its_classic_view_when_that_terminal_closes() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let g = m.split(a.pane, Axis::Row, agent(Some("c1"), None)).unwrap();
    let h = m.split(g.pane, Axis::Row, agent(Some("c2"), None)).unwrap();
    m.set_agent_classic(g.tab, Some(7));
    m.set_agent_classic(h.tab, Some(8));
    let session = |id: u64| Some((id - 1) as usize);
    // Another terminal closing: nothing forgotten.
    assert!(!m.forget_agent_classics_in(9));
    assert_eq!(m.agent_classic(g.tab), Some(7));
    // Its terminal closing: forgotten, the other tab's kept.
    assert!(m.forget_agent_classics_in(7));
    assert_eq!(m.agent_classic(g.tab), None);
    assert_eq!(m.agent_classic(h.tab), Some(8));
    assert!(!m.forget_agent_classics_in(7), "already forgotten");
    let (saved, _) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(!json.contains(r#""classic":7"#), "{json}");
    assert!(json.contains(r#""classic":8"#), "{json}");
}

/// R5: an agent tab is not a terminal, so two fresh ones in one folder are both kept.
#[test]
fn two_fresh_agent_tabs_in_one_folder_both_restore() {
    let fresh = || {
        crate::agent_tab::tab_item::AgentData {
            provider: "claude".into(),
            cwd: PathBuf::from("/w"),
            conversation: None,
            mode: None,
            title: None,
            model: None,
            effort: None,
            classic: None,
            account: None,
            handle: None,
            renamed: None,
            worked: None,
        }
        .boxed()
    };
    let mut m = Model::new();
    let a = m.new_workspace(0, fresh()).unwrap();
    m.add_tab(a.pane, fresh()).unwrap();
    let (saved, active) = terminal_layout::to_saved(&m, |_| None);
    let back = crate::terminal_host::from_saved(&saved, active, &[]);
    ok(&back);
    assert_eq!(
        shape(&back),
        [vec![vec![on_system(fresh()), on_system(fresh())]]]
    );
}

#[test]
fn unknown_provider_restores_as_error_tab() {
    let saved = vec![SavedWorkspace {
        name: None,
        color: None,
        pinned: false,
        placed: None,
        home: None,
        layout: Node::Leaf(SavedPane {
            tabs: vec![crate::agent_tab::tab_item::saved(
                crate::agent_tab::tab_item::AgentData::new("gone", PathBuf::from("/w")),
            )],
            active: 0,
        }),
        focused: 0,
    }];
    let m = crate::terminal_host::from_saved(&saved, Some(0), &[]);
    ok(&m);
    let gone = crate::agent_tab::tab_item::AgentData::new("gone", PathBuf::from("/w"));
    assert_eq!(shape(&m), [vec![vec![on_system(gone.boxed())]]]);
}

#[test]
fn agent_tabs_lists_only_agents() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let g = m.add_tab(a.pane, agent(None, None)).unwrap();
    m.add_tab(a.pane, file("/w/a.rs")).unwrap();
    assert_eq!(
        crate::agent_tab::tab_item::agent_tabs(&m, a.workspace),
        [g.tab]
    );
    assert_eq!(m.terminals(a.workspace), [1]);
    assert!(crate::agent_tab::tab_item::agent_tabs(&m, WorkspaceId(999)).is_empty());
}

#[test]
fn a_focused_agent_tab_is_saved_focus_agent() {
    let json = r#"{"version": 2, "sessions": [{"name": null, "project": "/w", "preset": null}],
          "workspaces": [{"layout": {"leaf": {"tabs": [{"kind": "terminal", "session": 0},
            {"kind": "agent", "provider": "claude", "cwd": "/w"}], "active": 1}}}],
          "active_workspace": 0}"#;
    let state = restore::decode(json).expect("an agent tab decodes");
    assert_eq!(
        crate::terminal_host::saved_focus(&state),
        Some(crate::terminal_host::SavedFocus::Tab("agent".into()))
    );
}

#[test]
fn an_agent_tab_keeps_its_model_and_effort() {
    let chosen = crate::agent_tab::tab_item::AgentData {
        provider: "claude".into(),
        cwd: PathBuf::from("/w/app"),
        conversation: Some("c1".into()),
        mode: None,
        title: None,
        model: Some("sonnet".into()),
        effort: Some("low".into()),
        classic: None,
        account: None,
        handle: None,
        renamed: None,
        worked: None,
    }
    .boxed();
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, chosen.clone()).unwrap();
    let session = |id: u64| Some((id - 1) as usize);
    let (saved, active) = terminal_layout::to_saved(&m, session);
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""model":"sonnet""#), "{json}");
    assert!(json.contains(r#""effort":"low""#), "{json}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    let m2 = crate::terminal_host::from_saved(&back, active, &[Some(1)]);
    assert_eq!(shape(&m2), [vec![vec![term(1)], vec![on_system(chosen)]]]);
    // Without them nothing is written, and an older file (none) loads with none.
    let (plain, _) = {
        let mut m = Model::new();
        let a = m.new_workspace(0, term(1)).unwrap();
        m.split(a.pane, Axis::Row, agent(Some("c1"), None)).unwrap();
        terminal_layout::to_saved(&m, session)
    };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(
        !json.contains("model") && !json.contains("effort"),
        "{json}"
    );
    let old: SavedTab =
        serde_json::from_str(r#"{"kind":"agent","provider":"claude","cwd":"/w"}"#).unwrap();
    let old = crate::agent_tab::tab_item::load(&old.data).expect("it reads");
    let old = fuxx_workspace::tab::data_as::<crate::agent_tab::tab_item::AgentData>(old.as_ref());
    assert!(old.is_some_and(|a| a.model.is_none() && a.effort.is_none()));
}

/// A tab's handle and your name for it are saved after everything else, each only when set.
#[test]
fn a_handle_is_saved_only_when_set() {
    let plain = AgentData::new("claude", "/w".into());
    let json = |a: &AgentData| serde_json::to_string(&saved(a.clone())).unwrap();
    assert_eq!(
        json(&plain),
        r#"{"kind":"agent","provider":"claude","cwd":"/w"}"#
    );
    let named = AgentData {
        handle: Some("fix-retry-logic".into()),
        renamed: Some("api".into()),
        ..plain
    };
    let text = json(&named);
    assert!(
        text.ends_with(r#""handle":"fix-retry-logic","renamed":"api"}"#),
        "{text}"
    );
    let back: SavedTab = serde_json::from_str(&text).unwrap();
    let back = load(&back.data).expect("it reads");
    let back = agent_of(back.as_ref()).expect("an agent's");
    assert_eq!(
        (&back.handle, &back.renamed),
        (&named.handle, &named.renamed)
    );
}

/// Its handle goes beside its title, whoever gave it the handle; the title stays its own.
#[test]
fn facts_carry_the_handle_beside_the_title() {
    let agent = AgentData {
        title: Some("can you fix the retry logic".into()),
        ..AgentData::new("claude", "/w".into())
    };
    let named = agent_facts(&agent, None, Some("fix-retry-logic"), None);
    assert_eq!(named.handle.as_deref(), Some("fix-retry-logic"));
    assert_eq!(named.title.as_ref(), "can you fix the retry logic");
    assert_eq!(agent_facts(&agent, None, None, None).handle, None);
}

/// Where its agent worked is saved with the tab; one from before it was reads as not known, and saves as it did.
#[test]
fn where_an_agent_worked_is_saved_with_its_tab() {
    let mut agent = AgentData::new("claude", "/r/app".into());
    let old = serde_json::to_value(&agent).unwrap();
    assert!(old.get("worked").is_none());
    agent.worked = Some(vec![vec!["/r/app/.worktrees/b".into()]]);
    let saved = serde_json::to_value(&agent).unwrap();
    let back: AgentData = serde_json::from_value(saved).unwrap();
    assert_eq!(back.worked, agent.worked);
    let old: AgentData = serde_json::from_value(old).unwrap();
    assert_eq!(old.worked, None);
}

#[test]
fn another_conversation_has_worked_nowhere_yet() {
    let worked = || Some(vec![vec![PathBuf::from("/r/app")]]);
    let mut agent = AgentData {
        worked: worked(),
        ..AgentData::new("claude", "/r/app".into())
    };
    agent.now_in(Some("one"));
    assert_eq!(agent.worked, worked(), "its first");
    agent.now_in(Some("one"));
    assert_eq!(agent.worked, worked(), "the same");
    agent.now_in(Some("two"));
    assert_eq!(agent.worked, Some(Vec::new()), "cleared");
    agent.worked = worked();
    agent.now_in(None);
    assert_eq!((agent.conversation, agent.worked), (None, Some(Vec::new())));
}
