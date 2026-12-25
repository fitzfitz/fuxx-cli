//! Tests for the terminal tabs in the layout and the saved file.

use super::*;
use crate::layout_test_kit::*;
use crate::restore::{self, SavedSession};
use crate::session_words;
use fuxx_ui::theme::tab_color::TabColor;
use fuxx_workspace::model::split_tree::*;
use fuxx_workspace::model::*;

#[test]
fn reconciling_closes_tabs_of_gone_terminals_and_shows_untabbed_ones() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.split(a.pane, Axis::Row, term(2)).unwrap();
    let b = m.new_workspace(1, term(3)).unwrap();
    m.add_tab(b.pane, web("https://kept.test")).unwrap();
    // Matching: nothing to repair, nothing changes.
    let before = m.clone();
    assert!(m.reconcile(&[1, 2, 3]).is_empty());
    assert_eq!(m, before);
    // A desync: terminal 2 is gone (its tab stayed) and 7 runs with no tab.
    let repaired = m.reconcile(&[1, 3, 7]);
    ok(&m);
    assert_eq!(repaired.len(), 2, "{repaired:?}");
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(1)]],
            vec![vec![term(3), web("https://kept.test")]],
            vec![vec![term(7)]]
        ]
    );
    assert!(m.reconcile(&[1, 3, 7]).is_empty());
}

#[test]
fn rollup_is_the_most_urgent_terminal() {
    use Status::*;
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    m.add_tab(a.pane, web("https://x.test")).unwrap();
    let b = m.split(a.pane, Axis::Row, term(2)).unwrap();
    m.add_tab(b.pane, term(3)).unwrap();
    let of = |statuses: [Status; 3]| move |id: u64| statuses[(id - 1) as usize];
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Idle, Idle])),
        Some((1, Idle))
    );
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Working, Idle])),
        Some((2, Working))
    );
    // A working terminal beats a finished one (your report, 2026-11-21).
    assert_eq!(
        m.rollup(a.workspace, of([Done, Working, Idle])),
        Some((2, Working))
    );
    assert_eq!(
        m.rollup(a.workspace, of([Done, Working, Waiting])),
        Some((3, Waiting))
    );
    // A tie goes to the first in reading order.
    assert_eq!(
        m.rollup(a.workspace, of([Idle, Done, Done])),
        Some((2, Done))
    );
    // The same order as a collapsed group's roll-up.
    for s in [
        [Idle, Working, Done],
        [Waiting, Done, Idle],
        [Working, Idle, Idle],
    ] {
        let (_, got) = m.rollup(a.workspace, of(s)).unwrap();
        assert_eq!(got, session_words::rolled_up(s));
    }
    // Browser tabs have no ring.
    let w = m.new_workspace(0, web("https://y.test")).unwrap();
    assert_eq!(m.rollup(w.workspace, of([Waiting; 3])), None);
    assert_eq!(m.rollup(WorkspaceId(999), of([Waiting; 3])), None);
}

#[test]
fn a_workspace_home_is_saved_and_an_old_save_has_none() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    m.set_home(a.workspace, Some(Placed::Folder("/x/api".into())));
    let (saved, active) = to_saved(&m, |_| Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(json.contains(r#""home":{"folder":"/x/api"}"#), "{json}");
    let m2 = from_saved(&saved, active, &[Some(11)]);
    assert_eq!(
        m2.workspaces()[0].home,
        Some(Placed::Folder("/x/api".into()))
    );
    let old: SavedWorkspace =
        serde_json::from_str(r#"{"layout": {"leaf": {"tabs": [{"kind": "browser"}]}}}"#).unwrap();
    assert_eq!(old.home, None);
}

#[test]
fn the_saved_shape_round_trips_through_json() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(11)).unwrap();
    m.add_tab(a.pane, web("http://localhost:3000")).unwrap();
    let b = m.split(a.pane, Axis::Column, term(12)).unwrap();
    m.set_ratio(a.workspace, &[], 0.3);
    m.set_name(a.workspace, Some("api".into()));
    m.set_color(a.workspace, Some(TabColor::Purple));
    let c = m.new_workspace(1, term(13)).unwrap();
    m.set_pinned(c.workspace, true);
    m.select_tab(a.tab);
    let session = |id: u64| Some((id - 11) as usize);
    let (saved, active) = to_saved(&m, session);
    assert_eq!(active, Some(0));
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        json.contains(r#""kind":"browser","url":"http://localhost:3000""#),
        "{json}"
    );
    assert!(json.contains(r#""kind":"terminal","session":0"#), "{json}");
    assert!(json.contains(r#""pinned":true"#), "{json}");
    let back: Vec<SavedWorkspace> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
    let m2 = from_saved(&back, active, &[Some(11), Some(12), Some(13)]);
    ok(&m2);
    assert_eq!(to_saved(&m2, session), (saved, active));
    assert_eq!(
        &m2.focused_tab().and_then(|t| m2.tab(t)).unwrap().data,
        &term(11)
    );
    assert_eq!(m2.workspaces()[0].panes.len(), 2);
    let _ = b;
    // A colour this fuxx doesn't know reads as none; missing fields take their defaults.
    let lenient: SavedWorkspace = serde_json::from_str(
        r#"{"color": "chartreuse", "layout": {"leaf": {"tabs": [{"kind": "browser"}]}}}"#,
    )
    .unwrap();
    assert_eq!(lenient.color, None);
    assert!(!lenient.pinned);
    assert_eq!(lenient.focused, 0);
    assert_eq!(SAVED_VERSION, 2);
}

#[test]
fn from_saved_drops_bad_references_without_losing_a_terminal() {
    let pane = |tabs: Vec<SavedTab>, active| SavedPane { tabs, active };
    let t = |session| crate::terminal_layout::saved_terminal(session);
    let saved = vec![
        SavedWorkspace {
            name: Some("w".into()),
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Split {
                axis: Axis::Row,
                ratio: 7.0, // clamped
                first: Box::new(Node::Leaf(pane(vec![t(0), t(9), t(0)], 2))),
                second: Box::new(Node::Leaf(pane(vec![t(1)], 0))), // didn't start
            },
            focused: 1,
        },
        // Every tab dropped: the workspace goes.
        SavedWorkspace {
            name: None,
            color: None,
            pinned: true,
            placed: None,
            home: None,
            layout: Node::Leaf(pane(vec![t(0), t(1)], 0)),
            focused: 0,
        },
        SavedWorkspace {
            name: None,
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Leaf(pane(vec![crate::browser_tab_item::saved(None)], 5)),
            focused: 4,
        },
    ];
    // Sessions 2 and 3 started but no tab shows them; 3 shares 0's terminal (a damaged file).
    let m = from_saved(&saved, Some(1), &[Some(10), None, Some(12), Some(10)]);
    ok(&m);
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(10)]],
            vec![vec![
                crate::browser_tab_item::BrowserData::new(None).boxed()
            ]],
            vec![vec![term(12)]],
        ]
    );
    assert!(matches!(m.workspaces()[0].layout, Node::Leaf(_)));
    // The focused workspace was dropped: the first in display order gets the focus.
    assert_eq!(m.focused_workspace(), Some(m.workspaces()[0].id));
    assert_eq!(from_saved(&[], Some(3), &[]), Model::new());
    let clamped = from_saved(
        &[SavedWorkspace {
            name: None,
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Split {
                axis: Axis::Row,
                ratio: f32::NAN,
                first: Box::new(Node::Leaf(pane(vec![t(0)], 0))),
                second: Box::new(Node::Leaf(pane(vec![t(1)], 0))),
            },
            focused: 1,
        }],
        None,
        &[Some(1), Some(2)],
    );
    ok(&clamped);
    assert!(matches!(clamped.workspaces()[0].layout, Node::Split { ratio, .. } if ratio == 0.5));
    assert_eq!(
        &clamped
            .focused_tab()
            .and_then(|t| clamped.tab(t))
            .unwrap()
            .data,
        &term(2)
    );
}

#[test]
fn from_saved_shows_a_shared_terminal_once_within_a_workspace() {
    // A damaged file: sessions 0 and 1 got the same terminal, in two panes of one workspace.
    let pane = |session| {
        Box::new(Node::Leaf(SavedPane {
            tabs: vec![crate::terminal_layout::saved_terminal(session)],
            active: 0,
        }))
    };
    let saved = [SavedWorkspace {
        name: None,
        color: None,
        pinned: false,
        placed: None,
        home: None,
        layout: Node::Split {
            axis: Axis::Row,
            ratio: 0.5,
            first: pane(0),
            second: pane(1),
        },
        focused: 1,
    }];
    let m = from_saved(&saved, Some(0), &[Some(10), Some(10)]);
    ok(&m);
    assert_eq!(shape(&m), [vec![vec![term(10)]]]);
}

#[test]
fn to_saved_leaves_out_only_the_terminals_without_a_session() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(1)).unwrap();
    let b = m.add_tab(a.pane, web("https://kept.test")).unwrap();
    m.add_tab(a.pane, term(2)).unwrap();
    m.select_tab(b.tab);
    let only = m.new_workspace(1, term(3)).unwrap();
    let (saved, active) = to_saved(&m, |id| (id == 2).then_some(0));
    assert_eq!(
        saved,
        [SavedWorkspace {
            name: None,
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Leaf(SavedPane {
                tabs: vec![
                    crate::browser_tab_item::saved(Some("https://kept.test".into())),
                    crate::terminal_layout::saved_terminal(0),
                ],
                active: 0,
            }),
            focused: 0,
        }]
    );
    // The focused workspace had nothing to save.
    assert_eq!(m.focused_workspace(), Some(only.workspace));
    assert_eq!(active, None);
}

/// A version-1 file as fuxx M11 wrote it: three lone sessions, an M8 layout of four panes
/// (with a session named in it), and a two-pane layout; the third session is active.
const RECORDED_V1: &str = r#"{
  "version": 1,
  "active": 7,
  "collapsed": ["/w/api"],
  "collapsed_hosts": [],
  "sessions": [
    {"name": null, "project": "/w/api", "preset": {"name": "claude", "command": "claude"}},
    {"name": "notes", "project": "/w/api", "preset": null},
    {"name": null, "project": "/w/web", "preset": null, "color": "teal"},
    {"name": null, "project": "/w/web", "preset": null},
    {"name": null, "project": null, "preset": null, "ssh": {"host": "devbox", "tmux": true, "tmux_name": "devbox-0a0b0c"}},
    {"name": null, "project": "/w/web", "preset": null},
    {"name": "logs", "project": "/w/web", "preset": null, "color": "purple"},
    {"name": "tests", "project": "/w/web", "preset": null},
    {"name": null, "project": null, "preset": null}
  ],
  "layouts": [
    {"leaf": 0},
    {"leaf": 1},
    {"split": {"axis": "row", "ratio": 0.5,
      "first": {"split": {"axis": "column", "ratio": 0.5, "first": {"leaf": 2}, "second": {"leaf": 7}}},
      "second": {"split": {"axis": "column", "ratio": 0.4, "first": {"leaf": 6}, "second": {"leaf": 3}}}}},
    {"leaf": 4},
    {"split": {"axis": "row", "ratio": 0.5, "first": {"leaf": 5}, "second": {"leaf": 8}}}
  ],
  "sidebar_width": 260.0,
  "sidebar_hidden": false,
  "hint_dismissed": true,
  "browser_data_kept": false
}"#;

#[test]
fn a_recorded_old_file_becomes_workspaces_of_one_tab_panes() {
    let state = restore::decode(RECORDED_V1).expect("the recorded file loads");
    let m = from_old(&state, &started(9));
    ok(&m);
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(100)]],
            vec![vec![term(101)]],
            vec![
                vec![term(102)],
                vec![term(107)],
                vec![term(106)],
                vec![term(103)]
            ],
            vec![vec![term(104)]],
            vec![vec![term(105)], vec![term(108)]],
        ]
    );
    // The split kept its axes and ratios.
    let ws = &m.workspaces()[2];
    let Node::Split {
        axis,
        ratio,
        second,
        ..
    } = &ws.layout
    else {
        panic!("a split")
    };
    assert_eq!((*axis, *ratio), (Axis::Row, 0.5));
    assert!(matches!(**second, Node::Split { axis: Axis::Column, ratio, .. } if ratio == 0.4));
    // The row's name and colour: the first its sessions had (row order: 2, 7, 6, 3).
    assert_eq!(ws.name.as_deref(), Some("tests"));
    assert_eq!(ws.color, Some(TabColor::Teal));
    assert_eq!(m.workspaces()[1].name.as_deref(), Some("notes"));
    assert_eq!(m.workspaces()[0].name, None);
    assert!(m.workspaces().iter().all(|w| !w.pinned));
    // The active session (7) is focused, in its workspace's pane.
    assert_eq!(m.focused_workspace(), Some(ws.id));
    assert_eq!(m.focused_tab(), m.terminal_tab(107));
    // Every session became exactly one terminal tab.
    assert_eq!(all_terminals(&m), (100..109).collect());
}

#[test]
fn old_lone_sessions_and_files_without_layouts_load() {
    // Before M8 there were no layouts: every session is a workspace of its own.
    let state = restore::decode(
        r#"{"version": 1, "active": 1, "sessions": [{"name": "a"}, {}, {"color": "blue"}]}"#,
    )
    .unwrap();
    let m = from_old(&state, &started(3));
    ok(&m);
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(100)]],
            vec![vec![term(101)]],
            vec![vec![term(102)]]
        ]
    );
    assert_eq!(m.workspaces()[0].name.as_deref(), Some("a"));
    assert_eq!(m.workspaces()[2].color, Some(TabColor::Blue));
    assert_eq!(m.focused_tab(), m.terminal_tab(101));
    // No sessions: no workspaces.
    let empty = from_old(&restore::decode(r#"{"version": 1}"#).unwrap(), &[]);
    ok(&empty);
    assert!(empty.workspaces().is_empty());
    assert_eq!(empty.focused_workspace(), None);
}

#[test]
fn old_layouts_with_bad_indices_are_dropped_safely() {
    let leaf = |i| Box::new(Node::Leaf(i));
    let state = SavedState {
        active: Some(9), // out of range: the first workspace is focused
        sessions: vec![SavedSession::default(); 4],
        layouts: vec![
            Node::Split {
                axis: Axis::Row,
                ratio: 0.5,
                first: leaf(0),
                second: leaf(7),
            },
            Node::Split {
                axis: Axis::Column,
                ratio: 0.5,
                first: leaf(1),
                second: leaf(2),
            },
            Node::Split {
                axis: Axis::Row,
                ratio: 0.5,
                first: leaf(2),
                second: leaf(3),
            },
            Node::Split {
                axis: Axis::Row,
                ratio: 0.5,
                first: leaf(3),
                second: leaf(3),
            },
        ],
        ..SavedState::default()
    };
    let m = from_old(&state, &started(4));
    ok(&m);
    // Only (1 over 2) is good; 0 and 3 stand alone, as version 1 did. The workspaces are in
    // the old sidebar's order: by the first row each one held.
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(100)]],
            vec![vec![term(101)], vec![term(102)]],
            vec![vec![term(103)]],
        ]
    );
    assert_eq!(m.focused_workspace(), Some(m.workspaces()[0].id));
}

#[test]
fn old_sessions_that_did_not_start_leave_their_neighbours_the_space() {
    let state = restore::decode(RECORDED_V1).unwrap();
    let mut terminals = started(9);
    terminals[7] = None; // the active one
    terminals[4] = None; // a lone one
    let m = from_old(&state, &terminals);
    ok(&m);
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(100)]],
            vec![vec![term(101)]],
            vec![vec![term(102)], vec![term(106)], vec![term(103)]],
            vec![vec![term(105)], vec![term(108)]],
        ]
    );
    // The active session's workspace is still focused, on its first pane.
    assert_eq!(m.focused_workspace(), Some(m.workspaces()[2].id));
    // Fewer terminals than sessions: the rest didn't start.
    let short = from_old(&state, &started(2));
    ok(&short);
    assert_eq!(
        shape(&short),
        [vec![vec![term(100)]], vec![vec![term(101)]]]
    );
}

#[test]
fn old_layouts_come_back_in_the_old_sidebar_order() {
    // Layouts were kept in the order they were made; the sidebar listed sessions in order.
    let state = restore::decode(
        r#"{"version": 1, "active": 0, "sessions": [{}, {}, {}],
                "layouts": [{"leaf": 2}, {"split": {"axis": "row", "ratio": 0.5,
                  "first": {"leaf": 1}, "second": {"leaf": 0}}}]}"#,
    )
    .unwrap();
    let m = from_old(&state, &started(3));
    ok(&m);
    assert_eq!(
        shape(&m),
        [
            vec![vec![term(101)], vec![term(100)]],
            vec![vec![term(102)]]
        ]
    );
}

#[test]
fn a_file_loads_by_its_workspaces_or_else_its_old_layouts() {
    let old = restore::decode(RECORDED_V1).unwrap();
    assert_eq!(from_state(&old, &started(9)), from_old(&old, &started(9)));
    let mut m = Model::new();
    let a = m.new_workspace(0, term(100)).unwrap();
    m.split(a.pane, Axis::Column, term(101)).unwrap();
    m.new_workspace(1, term(102)).unwrap();
    let (workspaces, active) = to_saved(&m, |id| Some((id - 100) as usize));
    let state = SavedState {
        sessions: vec![SavedSession::default(); 3],
        workspaces,
        active_workspace: active,
        ..SavedState::default()
    };
    let back = from_state(
        &restore::decode(&restore::encode(&state)).unwrap(),
        &started(3),
    );
    ok(&back);
    assert_eq!(shape(&back), shape(&m));
    assert_eq!(
        back.focused_workspace(),
        Some(back.workspaces()[1].id),
        "the focused workspace comes back"
    );
}

#[test]
fn renumbering_saved_sessions_drops_the_ones_left_out() {
    let mut m = Model::new();
    let a = m.new_workspace(0, term(0)).unwrap();
    let b = m.split(a.pane, Axis::Row, term(1)).unwrap();
    m.add_tab(b.pane, term(2)).unwrap();
    m.new_workspace(1, term(3)).unwrap();
    m.focus_pane(b.pane);
    let (saved, active) = to_saved(&m, |id| Some(id as usize));
    // Sessions 1 and 3 are left out; 0 and 2 are now 0 and 1.
    let map = |i: usize| match i {
        0 => Some(0),
        2 => Some(1),
        _ => None,
    };
    let (kept, kept_active) = renumber(&saved, active, map);
    let back = from_saved(&kept, kept_active, &[Some(10), Some(12)]);
    ok(&back);
    assert_eq!(shape(&back), [vec![vec![term(10)], vec![term(12)]]]);
    // The focus stays on the pane that held 1, now showing 2.
    assert_eq!(back.focused_tab(), back.terminal_tab(12));
    // The focused workspace's own sessions all left: no focused one.
    let (_, none) = renumber(&saved, Some(1), map);
    assert_eq!(none, None);
}

/// A version-2 file as fuxx wrote it before file tabs: a pane of a terminal and a page, and
/// a pane of one terminal.
const RECORDED_V2: &str = r#"{
  "version": 2,
  "sessions": [
    {"name": null, "project": "/w/api", "preset": null},
    {"name": "logs", "project": "/w/api", "preset": null}
  ],
  "workspaces": [
    {"name": "api", "layout": {"split": {"axis": "row", "ratio": 0.5,
      "first": {"leaf": {"tabs": [{"kind": "terminal", "session": 0},
                                  {"kind": "browser", "url": "http://localhost:3000"}],
                         "active": 1}},
      "second": {"leaf": {"tabs": [{"kind": "terminal", "session": 1}]}}}},
     "focused": 1}
  ],
  "active_workspace": 0
}"#;

#[test]
fn files_from_before_file_tabs_still_load() {
    // Version 1 (sessions and layouts).
    let old = restore::decode(RECORDED_V1).expect("the v1 file loads");
    let m = from_state(&old, &started(9));
    ok(&m);
    assert_eq!(m.workspaces().len(), 5);
    // Version 2 with terminal and browser tabs only.
    let v2 = restore::decode(RECORDED_V2).expect("the v2 file loads");
    let m = from_state(&v2, &started(2));
    ok(&m);
    assert_eq!(
        shape(&m),
        [vec![
            vec![term(100), web("http://localhost:3000")],
            vec![term(101)]
        ]]
    );
    assert_eq!(m.focused_tab(), m.terminal_tab(101));
}

#[test]
fn old_files_without_agent_tabs_still_load() {
    let state = restore::decode(RECORDED_V2).expect("the v2 file loads");
    assert_eq!(state.version, 2);
    let m = from_state(&state, &started(2));
    ok(&m);
    assert!(crate::agent_tab::tab_item::agent_tabs(&m, m.workspaces()[0].id).is_empty());
    let with_file = RECORDED_V2.replace(
        r#"{"kind": "browser", "url": "http://localhost:3000"}"#,
        r#"{"kind": "file", "path": "/w/a.rs"}"#,
    );
    let state = restore::decode(&with_file).expect("terminal/file tabs load");
    let m = from_state(&state, &started(2));
    ok(&m);
    assert_eq!(
        shape(&m),
        [vec![vec![term(100), file("/w/a.rs")], vec![term(101)]]]
    );
}
