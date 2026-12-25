use super::*;
use crate::groups::{self, GroupKey};
use crate::layout_model::{SavedPane, SavedTab, SavedWorkspace, TabKind};
use crate::split_tree::Axis;
use fuxx_agent::presets::builtins;
use fuxx_term::ssh_target::SshTarget;
use fuxx_wire::daemon::{Dims, Progress};

fn s(name: &str, id: Option<u64>) -> SavedSession {
    SavedSession {
        name: Some(name.into()),
        daemon_id: id,
        ..Default::default()
    }
}
fn in_project(mut s: SavedSession, project: &str) -> SavedSession {
    s.project = Some(project.into());
    s
}
fn live(id: u64) -> LiveInfo {
    LiveInfo {
        id,
        name: None,
        project: None,
        preset: None,
        title: None,
        status: Status::Idle,
        note: None,
        progress: None,
    }
}
fn state(sessions: Vec<SavedSession>, layouts: Vec<Node<usize>>, active: usize) -> SavedState {
    // A version-1 file: sessions and their layouts.
    SavedState {
        version: 1,
        active: Some(active),
        collapsed: vec![PathBuf::from("/w/api")],
        collapsed_hosts: Vec::new(),
        sessions,
        layouts,
        daemon_instance: Some(INSTANCE),
        ..SavedState::default()
    }
}
fn split(axis: Axis, first: Node<usize>, second: Node<usize>) -> Node<usize> {
    Node::Split {
        axis,
        ratio: 0.3,
        first: Box::new(first),
        second: Box::new(second),
    }
}
/// `s<id>` for a live slot, `+name` for one started again.
fn shown(p: &Placement) -> Vec<String> {
    p.slots
        .iter()
        .map(|slot| match slot {
            Slot::Live(a) => format!("s{}", a.id),
            Slot::Restore(l) => format!("+{}", l.saved.name.as_deref().unwrap_or("?")),
        })
        .collect()
}
/// The workspaces a placement comes back as, as fuxx lays them out: a live slot shows its
/// own id, a slot started again gets 100 + its place.
fn model(saved: &SavedState, p: &Placement) -> Model {
    let ids: Vec<u64> = p
        .slots
        .iter()
        .enumerate()
        .map(|(i, slot)| match slot {
            Slot::Live(a) => a.id,
            Slot::Restore(_) => 100 + i as u64,
        })
        .collect();
    workspaces(saved, p, &ids)
}
/// Each workspace's panes (reading order), each pane's terminals (tab order).
fn shape(m: &Model) -> Vec<Vec<Vec<u64>>> {
    m.workspaces()
        .iter()
        .map(|w| {
            w.layout
                .leaves()
                .into_iter()
                .map(|p| {
                    m.pane(p)
                        .unwrap()
                        .tabs
                        .iter()
                        .filter_map(|t| match t.kind {
                            TabKind::Terminal(id) => Some(id),
                            TabKind::Browser { .. }
                            | TabKind::File { .. }
                            | TabKind::Agent { .. } => None,
                        })
                        .collect()
                })
                .collect()
        })
        .collect()
}
/// The terminal the focused tab shows.
fn focused(m: &Model) -> Option<u64> {
    match m.tab(m.focused_tab()?)?.kind {
        TabKind::Terminal(id) => Some(id),
        TabKind::Browser { .. } | TabKind::File { .. } | TabKind::Agent { .. } => None,
    }
}
const INSTANCE: u64 = 0xfeed;
fn place_all(saved: &SavedState, live: &[LiveInfo], mode: RestoreMode) -> Placement {
    place(saved, live, Some(INSTANCE), mode, &builtins())
}

#[test]
fn ids_from_another_service_match_nothing() {
    let saved = state(
        vec![s("a", Some(1)), s("b", Some(2))],
        vec![split(Axis::Row, Node::Leaf(0), Node::Leaf(1))],
        1,
    );
    let live_now = [live(1), live(2)];
    // A new service (after a reboot) reuses the numbers: they are other sessions.
    let other = place(&saved, &live_now, Some(1), RestoreMode::Agents, &builtins());
    assert_eq!(shown(&other), ["+a", "+b", "s1", "s2"]);
    let off = place(&saved, &live_now, Some(1), RestoreMode::Off, &builtins());
    assert_eq!(shown(&off), ["s1", "s2"]);
    let Slot::Live(one) = &off.slots[0] else {
        panic!()
    };
    assert_eq!(one.saved.name, None, "not the saved session's name");
    // A file from before instance ids, or a service without them: no match either.
    let mut old = saved.clone();
    old.daemon_instance = None;
    let p = place(
        &old,
        &live_now,
        Some(INSTANCE),
        RestoreMode::Off,
        &builtins(),
    );
    assert_eq!(shown(&p), ["s1", "s2"]);
    assert!(matches!(&p.slots[0], Slot::Live(a) if a.saved.name.is_none()));
    let p = place(&saved, &live_now, None, RestoreMode::Off, &builtins());
    assert!(matches!(&p.slots[0], Slot::Live(a) if a.saved.name.is_none()));
    // The same service: matched.
    assert_eq!(
        shown(&place_all(&saved, &live_now, RestoreMode::Off)),
        ["s1", "s2"]
    );
    let Slot::Live(a) = &place_all(&saved, &live_now, RestoreMode::Off).slots[0] else {
        panic!()
    };
    assert_eq!(a.saved.name.as_deref(), Some("a"));
}

#[test]
fn an_adopted_session_keeps_its_tab_color() {
    let mut a = s("a", Some(1));
    a.color = Some(fuxx_ui::theme::tab_color::TabColor::Pink);
    let saved = state(vec![a, s("b", Some(2))], vec![], 0);
    let p = place_all(&saved, &[live(1), live(9)], RestoreMode::Agents);
    let colors: Vec<_> = p
        .slots
        .iter()
        .map(|slot| match slot {
            Slot::Live(a) => a.saved.color,
            Slot::Restore(l) => l.saved.color,
        })
        .collect();
    // a (still running) keeps pink; b (started again) and newcomer 9 have none.
    assert_eq!(shown(&p), ["s1", "+b", "s9"]);
    assert_eq!(
        colors,
        [Some(fuxx_ui::theme::tab_color::TabColor::Pink), None, None]
    );
}

#[test]
fn every_saved_session_still_running_is_shown_in_its_place() {
    let saved = state(
        vec![s("a", Some(1)), s("b", Some(2)), s("c", Some(3))],
        vec![
            split(Axis::Row, Node::Leaf(0), Node::Leaf(1)),
            Node::Leaf(2),
        ],
        2,
    );
    // The service lists them in its own order.
    let p = place_all(&saved, &[live(3), live(1), live(2)], RestoreMode::Agents);
    assert_eq!(shown(&p), ["s1", "s2", "s3"]);
    let m = model(&saved, &p);
    assert_eq!(shape(&m), [vec![vec![1], vec![2]], vec![vec![3]]]);
    assert_eq!(focused(&m), Some(3));
    assert_eq!(p.collapsed, saved.collapsed);
    let Slot::Live(b) = &p.slots[1] else { panic!() };
    assert_eq!(b.saved.name.as_deref(), Some("b"));
    assert_eq!(b.saved.daemon_id, Some(2));
}

#[test]
fn a_saved_session_no_longer_running_is_started_again_per_the_mode() {
    let claude = Preset {
        name: "claude".into(),
        command: "claude".into(),
    };
    let mut b = s("b", Some(2));
    b.preset = Some(claude.clone());
    // `c` is from a run without the service: it never had an id.
    let saved = state(vec![s("a", Some(1)), b, s("c", None)], vec![], 0);
    let agents = place_all(&saved, &[live(1)], RestoreMode::Agents);
    assert_eq!(shown(&agents), ["s1", "+b", "+c"]);
    let Slot::Restore(launch) = &agents.slots[1] else {
        panic!()
    };
    assert!(launch.run_preset, "agents re-runs the preset");
    assert_eq!(launch.saved.preset, Some(claude));
    let layout = place_all(&saved, &[live(1)], RestoreMode::Layout);
    assert_eq!(shown(&layout), ["s1", "+b", "+c"]);
    assert!(layout.slots.iter().all(|slot| match slot {
        Slot::Restore(l) => !l.run_preset,
        Slot::Live(_) => true,
    }));
}

#[test]
fn live_sessions_the_file_does_not_know_join_their_group() {
    let saved = state(
        vec![
            s("free", Some(1)),
            in_project(s("api", Some(2)), "/w/api"),
            in_project(s("web", Some(3)), "/w/web"),
        ],
        vec![
            Node::Leaf(0),
            split(Axis::Row, Node::Leaf(1), Node::Leaf(2)),
        ],
        2,
    );
    let mut api = live(9);
    api.project = Some("/w/api".into());
    let mut new_group = live(11);
    new_group.project = Some("/w/new".into());
    let p = place_all(
        &saved,
        &[live(1), live(2), live(3), api, live(10), new_group],
        RestoreMode::Agents,
    );
    // After the saved ones, in the service's order.
    assert_eq!(shown(&p), ["s1", "s2", "s3", "s9", "s10", "s11"]);
    let Slot::Live(nine) = &p.slots[3] else {
        panic!()
    };
    assert_eq!(nine.saved.project, Some(PathBuf::from("/w/api")));
    assert_eq!(nine.saved.daemon_id, Some(9));
    // The saved split still holds api and web; each newcomer is a workspace of its own.
    let mut m = model(&saved, &p);
    assert_eq!(
        shape(&m),
        [
            vec![vec![1]],
            vec![vec![2], vec![3]],
            vec![vec![9]],
            vec![vec![10]],
            vec![vec![11]]
        ]
    );
    // The active session (web) is still the focused one.
    assert_eq!(focused(&m), Some(3));
    // Each joins its group as the sidebar keeps them (by the workspace's first terminal):
    // after its group; ungrouped ones in the leading run; a new group at the end.
    let group = |id: u64| -> Option<GroupKey> {
        p.slots.iter().find_map(|slot| match slot {
            Slot::Live(a) if a.id == id => groups::key(None, a.saved.project.as_deref()),
            _ => None,
        })
    };
    m.group_together(|w| group(shape_first(w)));
    assert_eq!(
        shape(&m),
        [
            vec![vec![1]],
            vec![vec![10]],
            vec![vec![2], vec![3]],
            vec![vec![9]],
            vec![vec![11]]
        ]
    );
}

#[test]
fn a_layout_loses_a_dead_pane_and_keeps_the_rest() {
    let saved = state(
        vec![s("a", Some(1)), s("b", Some(2)), s("c", Some(3))],
        vec![split(
            Axis::Row,
            Node::Leaf(0),
            split(Axis::Column, Node::Leaf(1), Node::Leaf(2)),
        )],
        0,
    );
    let p = place_all(&saved, &[live(1), live(3)], RestoreMode::Off);
    assert_eq!(shown(&p), ["s1", "s3"]);
    // b's neighbour takes its space.
    let m = model(&saved, &p);
    assert_eq!(shape(&m), [vec![vec![1], vec![3]]]);
    assert!(matches!(
        m.workspaces()[0].layout,
        Node::Split {
            axis: Axis::Row,
            ..
        }
    ));
}

#[test]
fn broken_saved_layouts_are_sanitized() {
    let mut bad = split(Axis::Row, Node::Leaf(0), Node::Leaf(1));
    if let Node::Split { ratio, .. } = &mut bad {
        *ratio = 7.0;
    }
    let saved = state(
        vec![s("a", Some(1)), s("b", Some(2)), s("c", Some(3))],
        // A ratio out of range, then a repeat of a pane already shown.
        vec![bad, Node::Leaf(1)],
        0,
    );
    let p = place_all(&saved, &[live(1), live(2), live(3)], RestoreMode::Agents);
    let m = model(&saved, &p);
    m.check().unwrap();
    let Node::Split { ratio, .. } = &m.workspaces()[0].layout else {
        panic!("{:?}", m.workspaces()[0].layout)
    };
    assert!(*ratio <= crate::split_tree::MAX_RATIO);
    // Every session in exactly one tab.
    assert_eq!(shape(&m), [vec![vec![1], vec![2]], vec![vec![3]]]);
}

#[test]
fn the_active_session_is_kept_or_falls_back_to_the_first_live_one() {
    let two = || vec![s("a", None), s("b", Some(2)), s("c", Some(3))];
    // Kept, past a session that isn't coming back.
    let saved = state(two(), vec![], 2);
    let kept = place_all(&saved, &[live(2), live(3)], RestoreMode::Off);
    assert_eq!(shown(&kept), ["s2", "s3"]);
    assert_eq!(focused(&model(&saved, &kept)), Some(3));
    // Started again (as 100): still the focused one.
    let saved = state(two(), vec![], 0);
    let again = place_all(&saved, &[live(2), live(3)], RestoreMode::Agents);
    assert_eq!(focused(&model(&saved, &again)), Some(100));
    // Gone (restore off): the first live one.
    let gone = place_all(&saved, &[live(2), live(3)], RestoreMode::Off);
    assert_eq!(focused(&model(&saved, &gone)), Some(2));
    // None saved (or out of range): the first live one, not the first restored.
    let mut none = state(two(), vec![], 0);
    none.active = None;
    let p = place_all(&none, &[live(3)], RestoreMode::Agents);
    assert_eq!(shown(&p), ["+a", "+b", "s3"]);
    assert_eq!(focused(&model(&none, &p)), Some(3));
    none.active = Some(99);
    assert_eq!(focused(&model(&none, &p)), Some(3));
    // Nothing live: the first workspace.
    let p = place_all(&none, &[], RestoreMode::Agents);
    assert_eq!(focused(&model(&none, &p)), Some(100));
}

#[test]
fn restore_off_starts_nothing_again_but_shows_every_live_session() {
    let saved = state(vec![s("a", Some(1)), s("b", Some(2))], vec![], 0);
    let p = place_all(&saved, &[live(2), live(7)], RestoreMode::Off);
    assert_eq!(shown(&p), ["s2", "s7"]);
    // No sessions file at all: still every live one.
    let empty = state(vec![], vec![], 0);
    assert_eq!(
        shown(&place_all(&empty, &[live(4), live(5)], RestoreMode::Off)),
        ["s4", "s5"]
    );
    assert!(place_all(&empty, &[], RestoreMode::Agents).slots.is_empty());
}

#[test]
fn the_service_s_metadata_wins_where_it_has_it() {
    let claude = Preset {
        name: "claude".into(),
        command: "claude --continue".into(),
    };
    let mut b = in_project(s("old name", Some(2)), "/w/api");
    b.preset = Some(claude.clone());
    let saved = state(vec![b, s("kept name", Some(3))], vec![], 0);
    let mut two = live(2);
    two.name = Some("new name".into());
    two.title = Some("vim".into());
    two.status = Status::Waiting;
    two.note = Some("tests".into());
    two.progress = Some((40, Some("build".into())));
    let p = place_all(&saved, &[two, live(3)], RestoreMode::Agents);
    let Slot::Live(a) = &p.slots[0] else { panic!() };
    assert_eq!(a.saved.name.as_deref(), Some("new name"));
    assert_eq!(a.title.as_deref(), Some("vim"));
    assert_eq!(a.status, Status::Waiting);
    assert_eq!(a.note.as_deref(), Some("tests"));
    assert_eq!(a.progress, Some((40, Some("build".into()))));
    // What the service doesn't keep comes from the file.
    assert_eq!(a.saved.project, Some(PathBuf::from("/w/api")));
    assert_eq!(a.saved.preset, Some(claude));
    let Slot::Live(c) = &p.slots[1] else { panic!() };
    assert_eq!(c.saved.name.as_deref(), Some("kept name"));
}

#[test]
fn a_newcomer_s_preset_is_today_s_by_name() {
    let mut known = live(5);
    known.preset = Some("claude".into());
    let mut unknown = live(6);
    unknown.preset = Some("gone".into());
    let empty = state(vec![], vec![], 0);
    let p = place_all(&empty, &[known, unknown], RestoreMode::Agents);
    let preset = |i: usize| match &p.slots[i] {
        Slot::Live(a) => a.saved.preset.clone(),
        Slot::Restore(_) => panic!(),
    };
    assert_eq!(
        preset(0),
        builtins().into_iter().find(|p| p.name == "claude")
    );
    // Not in the settings any more: its name still labels the row.
    assert_eq!(preset(1).map(|p| p.name), Some("gone".into()));
}

#[test]
fn one_live_session_is_shown_once_even_if_the_file_names_it_twice() {
    let saved = state(vec![s("a", Some(1)), s("dup", Some(1))], vec![], 0);
    let p = place_all(&saved, &[live(1)], RestoreMode::Off);
    assert_eq!(shown(&p), ["s1"]);
    assert_eq!(shape(&model(&saved, &p)), [vec![vec![1]]]);
}

#[test]
fn slots_that_could_not_start_leave_the_rest_in_place() {
    let saved = state(
        vec![s("a", None), s("b", Some(2)), s("c", None)],
        vec![
            split(Axis::Row, Node::Leaf(0), Node::Leaf(1)),
            Node::Leaf(2),
        ],
        0,
    );
    let p = place_all(&saved, &[live(2)], RestoreMode::Agents);
    assert_eq!(shown(&p), ["+a", "s2", "+c"]);
    // `a`, the active one, didn't start.
    let p = p.without(&[0]);
    assert_eq!(shown(&p), ["s2", "+c"]);
    assert_eq!(p.origins, [Some(1), Some(2)]);
    // b takes a's space; the focus falls back to the first workspace.
    let m = model(&saved, &p);
    assert_eq!(shape(&m), [vec![vec![2]], vec![vec![101]]]);
    assert_eq!(focused(&m), Some(2));
    let none = p.without(&[0, 1]);
    assert!(none.slots.is_empty() && none.origins.is_empty());
}

#[test]
fn adoption_keeps_the_ssh_target() {
    let dev = SshTarget {
        host: "devbox".into(),
        tmux: true,
        tmux_name: Some("devbox-0a0b0c".into()),
    };
    let ssh = |mut s: SavedSession| {
        s.ssh = Some(dev.clone());
        s
    };
    let mut saved = state(
        vec![
            s("plain", Some(3)),
            ssh(s("a", Some(1))),
            ssh(s("b", Some(2))),
        ],
        vec![],
        0,
    );
    saved.collapsed_hosts = vec!["devbox".into()];
    let p = place_all(&saved, &[live(1), live(3), live(9)], RestoreMode::Agents);
    // The newcomer after the saved ones (the sidebar then puts it with the ungrouped ones).
    assert_eq!(shown(&p), ["s3", "s1", "+b", "s9"]);
    let Slot::Live(a) = &p.slots[1] else { panic!() };
    assert_eq!(
        a.saved.ssh.as_ref(),
        Some(&dev),
        "still running: shown with its host"
    );
    let Slot::Restore(b) = &p.slots[2] else {
        panic!()
    };
    assert_eq!(
        b.saved.ssh.as_ref(),
        Some(&dev),
        "restarted: connects again"
    );
    let Slot::Live(nine) = &p.slots[3] else {
        panic!()
    };
    assert_eq!(nine.saved.ssh, None, "the service doesn't know hosts");
    assert_eq!(p.collapsed_hosts, ["devbox"]);
}

#[test]
fn the_list_s_entries_become_live_infos() {
    let info = SessionInfo {
        id: 4,
        name: String::new(),
        project: Some("/w/api".into()),
        preset: Some("claude".into()),
        title: Some("t".into()),
        status: "waiting".into(),
        note: Some("n".into()),
        progress: Some(Progress {
            percent: 30,
            label: None,
        }),
        dims: Dims { cols: 80, rows: 24 },
        alive: true,
        created_at: 0,
        pid: None,
    };
    let l = LiveInfo::from_list(&info).unwrap();
    assert_eq!(l.name, None, "empty means no name");
    assert_eq!(l.project, Some(PathBuf::from("/w/api")));
    assert_eq!(l.status, Status::Waiting);
    assert_eq!(l.progress, Some((30, None)));
    let named = SessionInfo {
        name: "api".into(),
        ..info.clone()
    };
    assert_eq!(
        LiveInfo::from_list(&named).unwrap().name.as_deref(),
        Some("api")
    );
    let ended = SessionInfo {
        alive: false,
        ..info
    };
    assert_eq!(LiveInfo::from_list(&ended), None);
}

fn names(state: &SavedState) -> Vec<&str> {
    state
        .sessions
        .iter()
        .map(|s| s.name.as_deref().unwrap_or("?"))
        .collect()
}

/// `held` (s1) split with `gone` (s2, no longer running), then `plain` (from an off-mode
/// run) alone and active after `held`.
fn with_held() -> SavedState {
    state(
        vec![s("held", Some(1)), s("gone", Some(2)), s("plain", None)],
        vec![
            split(Axis::Row, Node::Leaf(0), Node::Leaf(1)),
            Node::Leaf(2),
        ],
        2,
    )
}

#[test]
fn sessions_the_service_still_runs_are_not_started_again_and_the_file_is_kept() {
    let found = Probe::Found {
        instance: Some(INSTANCE),
        live: vec![1, 7],
    };
    let (state, hold) = without_service(with_held(), &found);
    assert!(hold, "the file keeps the mapping until the user decides");
    assert_eq!(names(&state), ["gone", "plain"]);
    // The split loses its held pane; indices follow the shorter list.
    assert_eq!(state.layouts, vec![Node::Leaf(0), Node::Leaf(1)]);
    assert_eq!(state.active, Some(1), "still `plain`");
    assert_eq!(state.collapsed, with_held().collapsed);
    // The active one was held: no active index (the first is shown).
    let mut held_active = with_held();
    held_active.active = Some(0);
    assert_eq!(without_service(held_active, &found).0.active, None);
}

#[test]
fn another_service_or_none_restores_everything_as_before() {
    let other = Probe::Found {
        instance: Some(INSTANCE + 1),
        live: vec![1, 2],
    };
    assert_eq!(without_service(with_held(), &other), (with_held(), false));
    // An older service has no instance: its ids mean nothing either.
    let older = Probe::Found {
        instance: None,
        live: vec![1, 2],
    };
    assert_eq!(without_service(with_held(), &older), (with_held(), false));
    assert_eq!(
        without_service(with_held(), &Probe::Absent),
        (with_held(), false)
    );
    // The right service, but none of the saved sessions runs any more.
    let ended = Probe::Found {
        instance: Some(INSTANCE),
        live: vec![9],
    };
    assert_eq!(without_service(with_held(), &ended), (with_held(), false));
}

#[test]
fn a_service_that_did_not_answer_keeps_every_session_it_ran() {
    let (state, hold) = without_service(with_held(), &Probe::NoAnswer);
    assert!(hold);
    assert_eq!(names(&state), ["plain"]);
    assert_eq!(state.layouts, vec![Node::Leaf(0)]);
    assert_eq!(state.active, Some(0));
    // A file written without the service: nothing to keep, everything restores.
    let mut local = with_held();
    local.daemon_instance = None;
    assert_eq!(
        without_service(local.clone(), &Probe::NoAnswer),
        (local, false)
    );
}

/// The first terminal of a workspace (its group's).
fn shape_first(w: &crate::layout_model::Workspace) -> u64 {
    w.layout
        .leaves()
        .into_iter()
        .filter_map(|p| w.pane(p))
        .flat_map(|p| &p.tabs)
        .find_map(|t| match t.kind {
            TabKind::Terminal(id) => Some(id),
            TabKind::Browser { .. } | TabKind::File { .. } | TabKind::Agent { .. } => None,
        })
        .unwrap_or(0)
}

/// A version-2 file: workspace "api" holds a pane of two terminal tabs (the second shown)
/// and a browser, split with a pane of one; "notes" holds one; "notes" is focused.
fn with_tabs() -> SavedState {
    let terminal = |session| SavedTab::Terminal { session };
    SavedState {
        active: Some(3),
        sessions: vec![
            s("a", Some(1)),
            s("b", Some(2)),
            s("c", Some(3)),
            s("notes", None),
        ],
        daemon_instance: Some(INSTANCE),
        workspaces: vec![
            SavedWorkspace {
                name: Some("api".into()),
                color: None,
                pinned: true,
                placed: None,
                home: None,
                layout: Node::Split {
                    axis: Axis::Row,
                    ratio: 0.6,
                    first: Box::new(Node::Leaf(SavedPane {
                        tabs: vec![
                            terminal(0),
                            terminal(1),
                            SavedTab::Browser {
                                url: Some("http://localhost:3000".into()),
                            },
                        ],
                        active: 1,
                    })),
                    second: Box::new(Node::Leaf(SavedPane {
                        tabs: vec![terminal(2)],
                        active: 0,
                    })),
                },
                focused: 1,
            },
            SavedWorkspace {
                name: Some("notes".into()),
                color: None,
                pinned: false,
                placed: None,
                home: None,
                layout: Node::Leaf(SavedPane {
                    tabs: vec![terminal(3)],
                    active: 0,
                }),
                focused: 0,
            },
        ],
        active_workspace: Some(1),
        ..SavedState::default()
    }
}

#[test]
fn the_service_s_sessions_land_back_in_their_tabs() {
    let saved = with_tabs();
    // b no longer runs (started again as 101); a newcomer (9) is added.
    let p = place_all(&saved, &[live(3), live(1), live(9)], RestoreMode::Agents);
    assert_eq!(shown(&p), ["s1", "+b", "s3", "+notes", "s9"]);
    let m = model(&saved, &p);
    m.check().unwrap();
    assert_eq!(
        shape(&m),
        [vec![vec![1, 101], vec![3]], vec![vec![103]], vec![vec![9]]]
    );
    let api = &m.workspaces()[0];
    assert_eq!((api.name.as_deref(), api.pinned), (Some("api"), true));
    // The tab that was shown is shown again, the browser keeps its page.
    let first = m.pane(api.layout.leaves()[0]).unwrap();
    assert_eq!(m.tab(first.active).unwrap().kind, TabKind::Terminal(101));
    assert_eq!(
        first.tabs[2].kind,
        TabKind::Browser {
            url: Some("http://localhost:3000".into())
        }
    );
    assert_eq!(focused(&m), Some(103), "notes is focused");
    // Restore off: b and notes aren't started again; the rest of api stays where it was.
    let off = place_all(&saved, &[live(3), live(1)], RestoreMode::Off);
    let m = model(&saved, &off);
    assert_eq!(shape(&m), [vec![vec![1], vec![3]]]);
    // Notes is gone: the first live session.
    assert_eq!(focused(&m), Some(1));
}

#[test]
fn a_saved_focus_on_a_browser_tab_stays_there() {
    let mut saved = with_tabs();
    // api's first pane, showing its browser tab, had the focus.
    saved.active_workspace = Some(0);
    saved.workspaces[0].focused = 0;
    if let Node::Split { first, .. } = &mut saved.workspaces[0].layout
        && let Node::Leaf(pane) = first.as_mut()
    {
        pane.active = 2;
    }
    let p = place_all(&saved, &[live(3), live(1)], RestoreMode::Agents);
    let m = model(&saved, &p);
    let tab = m.tab(m.focused_tab().unwrap()).unwrap();
    assert_eq!(
        tab.kind,
        TabKind::Browser {
            url: Some("http://localhost:3000".into())
        },
        "not moved to the first live terminal"
    );
    assert_eq!(focused(&m), None);
}

#[test]
fn a_saved_focus_on_a_file_tab_stays_there() {
    let mut saved = with_tabs();
    // api's first pane, showing a file tab in its browser tab's place, had the focus.
    saved.active_workspace = Some(0);
    saved.workspaces[0].focused = 0;
    if let Node::Split { first, .. } = &mut saved.workspaces[0].layout
        && let Node::Leaf(pane) = first.as_mut()
    {
        pane.tabs[2] = SavedTab::File {
            path: "/w/api/README.md".into(),
            mode: crate::layout_model::FileMode::Plain,
            preview: false,
            side_by_side: false,
        };
        pane.active = 2;
    }
    let p = place_all(&saved, &[live(3), live(1)], RestoreMode::Agents);
    let m = model(&saved, &p);
    let tab = m.tab(m.focused_tab().unwrap()).unwrap();
    assert_eq!(
        tab.kind,
        TabKind::File {
            path: "/w/api/README.md".into(),
            mode: crate::layout_model::FileMode::Plain,
        },
        "not moved to the first live terminal"
    );
    assert_eq!(focused(&m), None);
}

#[test]
fn with_no_terminal_back_a_pages_workspace_still_comes_back() {
    // "notes" (a terminal no longer running) was focused; "docs" holds a page.
    let mut saved = with_tabs();
    saved.sessions.truncate(1);
    saved.sessions[0] = s("notes", None);
    saved.workspaces = vec![
        saved.workspaces[1].clone(),
        SavedWorkspace {
            name: Some("docs".into()),
            color: None,
            pinned: false,
            placed: None,
            home: None,
            layout: Node::Leaf(SavedPane {
                tabs: vec![SavedTab::Browser {
                    url: Some("https://docs.rs/gpui".into()),
                }],
                active: 0,
            }),
            focused: 0,
        },
    ];
    if let Node::Leaf(pane) = &mut saved.workspaces[0].layout {
        pane.tabs = vec![SavedTab::Terminal { session: 0 }];
    }
    saved.active_workspace = Some(0);
    let page = TabKind::Browser {
        url: Some("https://docs.rs/gpui".into()),
    };
    // Restore off, nothing live: no terminal at all, the page's workspace still shows.
    let p = place_all(&saved, &[], RestoreMode::Off);
    assert!(p.slots.is_empty());
    let m = model(&saved, &p);
    m.check().unwrap();
    assert_eq!(shape(&m), [vec![Vec::<u64>::new()]]);
    assert_eq!(m.tab(m.focused_tab().unwrap()).unwrap().kind, page);
    assert!(
        crate::restore::shows_anything(&m, false),
        "no plain session instead"
    );
    // One still running that the file doesn't know: it gets the focus, as in M10a.
    let p = place_all(&saved, &[live(9)], RestoreMode::Off);
    let m = model(&saved, &p);
    m.check().unwrap();
    assert_eq!(shape(&m), [vec![vec![]], vec![vec![9]]]);
    assert_eq!(focused(&m), Some(9));
}

#[test]
fn without_the_service_held_sessions_leave_their_tabs_and_the_rest_renumber() {
    let found = Probe::Found {
        instance: Some(INSTANCE),
        live: vec![1, 3],
    };
    let (state, hold) = without_service(with_tabs(), &found);
    assert!(hold);
    assert_eq!(names(&state), ["b", "notes"]);
    let m = Model::from_state(&state, &[Some(20), Some(21)]);
    m.check().unwrap();
    assert_eq!(shape(&m), [vec![vec![20]], vec![vec![21]]]);
    assert_eq!(state.active_workspace, Some(1));
    assert_eq!(focused(&m), Some(21));
}
