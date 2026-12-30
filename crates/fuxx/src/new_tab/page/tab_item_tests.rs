use super::*;
use crate::layout_test_kit::{agent, file, term, web};
use fuxx_workspace::model::Model;
use fuxx_workspace::model::split_tree::Node;
use fuxx_workspace::tab::SaveSink;

fn whereabouts() -> Whereabouts {
    Whereabouts {
        project: Some("/w/app".into()),
        folder: Some("/w/app/src".into()),
        ssh: None,
    }
}

fn devbox() -> SshTarget {
    SshTarget {
        host: "devbox".into(),
        tmux: false,
        tmux_name: None,
    }
}

/// A page opened from a terminal.
fn page() -> Box<dyn TabData> {
    let shown = term(1);
    NewTabData::new(Origin::at(
        Some((TabId(1), shown.as_ref())),
        whereabouts(),
        true,
    ))
    .boxed()
}

#[test]
fn the_page_is_new_tab_with_a_plus() {
    let f = page_facts();
    assert_eq!(f.title, "New Tab");
    assert_eq!(f.icon, TabIcon::New);
    assert_eq!(f.scope, crate::palette_items::Focused::Nothing);
    assert!(!f.pops_out && !f.attachable && !f.says_busy);
}

#[test]
fn the_page_is_not_saved() {
    // Beside a terminal: the terminal alone.
    let mut m = Model::new();
    let one = m.new_workspace(0, term(1)).unwrap();
    m.add_tab(one.pane, page()).unwrap();
    // Alone in a split's right pane: the left pane alone.
    m.split(
        one.pane,
        fuxx_workspace::model::split_tree::Axis::Row,
        page(),
    )
    .unwrap();
    // Alone in a workspace: that workspace isn't saved, and the focus is still told right.
    m.new_workspace(0, page()).unwrap();
    m.focus_workspace(one.workspace);
    // A terminal is saved only with its session, so files stand in for it.
    m.set_data(one.tab, file("/w/a.rs")).unwrap();
    let (saved, active) = m.to_saved(&mut SaveSink::default());
    assert_eq!(saved.len(), 1);
    assert_eq!(active, Some(0));
    let Node::Leaf(pane) = &saved[0].layout else {
        panic!("one pane");
    };
    assert_eq!((pane.tabs.len(), pane.active), (1, 0));
    assert_eq!(pane.tabs[0].kind, "file");
}

#[test]
fn the_origin_is_the_shown_tab() {
    let at = |data: Box<dyn TabData>, local| {
        Origin::at(Some((TabId(4), data.as_ref())), whereabouts(), local)
    };
    let claude = at(agent(None, None), true);
    assert_eq!(claude.tab, Some(TabId(4)));
    assert_eq!(
        claude.plan,
        NewTabPlan::Agent {
            provider: "claude",
            cwd: "/w/app".into(),
            model: None,
            effort: None
        }
    );
    let shell = at(term(1), true);
    assert_eq!(shell.plan, NewTabPlan::Terminal);
    assert_eq!(shell.folder, Some("/w/app/src".into()));
    assert_eq!(shell.project, Some("/w/app".into()));
    assert!(shell.local);
    assert_eq!(at(web("https://a.dev"), true).plan, NewTabPlan::Browser);
    assert_eq!(at(file("/w/a.rs"), true).plan, NewTabPlan::Terminal);
    assert!(!at(term(1), false).local);
    // No tab at all (a pane is never empty, but the answer is still a terminal).
    assert_eq!(
        Origin::at(None, whereabouts(), true).plan,
        NewTabPlan::Terminal
    );
}

#[test]
fn the_origin_outlives_its_tab() {
    let shown = term(1);
    let ssh = Whereabouts {
        ssh: Some(devbox()),
        ..Whereabouts::default()
    };
    let data = NewTabData::new(Origin::at(Some((TabId(1), shown.as_ref())), ssh, false)).boxed();
    // The terminal closed since: the pane knows of no host any more, and calls itself local.
    let now = Origin::at(
        Some((TabId(2), data.as_ref())),
        Whereabouts::default(),
        true,
    );
    assert_eq!(now.ssh, Some(devbox()));
    assert!(!now.local);
    assert_eq!(now.tab, Some(TabId(1)));
}

#[test]
fn a_page_for_a_folder_starts_everything_there() {
    let claude = agent(None, None);
    let from = Origin::at(Some((TabId(4), claude.as_ref())), whereabouts(), true);
    let there = from.clone().in_folder("/w/other".into());
    assert_eq!(
        there.plan,
        NewTabPlan::Agent {
            provider: "claude",
            cwd: "/w/other".into(),
            model: None,
            effort: None
        }
    );
    assert_eq!(there.project, Some("/w/other".into()));
    assert_eq!(there.folder, None, "not where you came from is now");
    assert_eq!(there.tab, from.tab, "Escape goes back there");
    // From a host's workspace: the folder is on this Mac.
    let mut far = from;
    (far.local, far.ssh) = (false, Some(devbox()));
    let there = far.in_folder("/w/other".into());
    assert!(there.local && there.ssh.is_none());
}

#[test]
fn a_page_for_a_host_has_no_agent_or_folder() {
    let claude = agent(None, None);
    let from = Origin::at(Some((TabId(4), claude.as_ref())), whereabouts(), true);
    let there = from.on_host(devbox());
    assert_eq!(there.plan, NewTabPlan::Terminal);
    assert_eq!((there.project, there.folder), (None, None));
    assert_eq!(there.ssh, Some(devbox()));
    assert!(!there.local);
    let page = web("https://a.dev");
    let from = Origin::at(Some((TabId(4), page.as_ref())), whereabouts(), true);
    assert_eq!(from.on_host(devbox()).plan, NewTabPlan::Browser);
}

#[test]
fn a_fresh_page_is_a_terminal_in_the_workspaces_folder() {
    let claude = agent(None, None);
    let from = Origin::at(Some((TabId(4), claude.as_ref())), whereabouts(), true);
    let fresh = from.fresh();
    assert_eq!(fresh.plan, NewTabPlan::Terminal);
    assert_eq!(fresh.project, Some("/w/app".into()));
    assert_eq!(fresh.folder, None);
    assert_eq!(fresh.clone().fresh(), fresh, "the same key again is Enter");
}
