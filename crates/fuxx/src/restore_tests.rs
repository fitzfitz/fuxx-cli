use super::*;
use fuxx_agent::presets::builtins;
use fuxx_term::ssh_target::SshTarget;
use fuxx_workspace::model::split_tree::Axis;
use fuxx_workspace::model::{SavedPane, SavedWorkspace};
use fuxx_workspace::tab::TabData;

/// A version-2 file of two workspaces: "build" shows saved session 0 (a terminal), "docs"
/// a page; "build" was focused.
fn a_terminal_and_pages() -> SavedState {
    let workspace = |name: &str, tab| SavedWorkspace {
        name: Some(name.into()),
        color: None,
        pinned: false,
        placed: None,
        home: None,
        layout: Node::Leaf(SavedPane {
            tabs: vec![tab],
            active: 0,
        }),
        focused: 0,
    };
    SavedState {
        sessions: vec![SavedSession::default()],
        workspaces: vec![
            workspace("build", fuxx_terminal_ui::layout::saved_terminal(0)),
            workspace(
                "docs",
                fuxx_browser_ui::tab::saved(Some("https://docs.rs/gpui".into())),
            ),
        ],
        active_workspace: Some(0),
        ..SavedState::default()
    }
}

/// The one workspace `model` shows, by name, and its focused tab's kind.
fn shown(model: &Model) -> Vec<(Option<String>, Box<dyn TabData>)> {
    model
        .workspaces()
        .iter()
        .map(|w| {
            let pane = model.pane(w.focused).expect("its pane");
            let tab = model.tab(pane.active).expect("its tab");
            (w.name.clone(), tab.data.clone_box())
        })
        .collect()
}

#[test]
fn a_file_of_pages_only_comes_back_with_its_urls() {
    // The terminal tab closed before quitting, the page stayed: no session is saved.
    let mut state = a_terminal_and_pages();
    state.sessions.clear();
    state.workspaces.remove(0);
    state.active_workspace = Some(0);
    let state = decode(&encode(&state)).expect("it loads");
    assert!(has_anything(&state), "a workspace of pages is something");
    let model = crate::terminal_host::from_state(&state, &[]);
    model.check().unwrap();
    assert!(shows_anything(&model, false), "no plain session instead");
    let page = fuxx_browser_ui::tab::BrowserData::new(Some("https://docs.rs/gpui".into())).boxed();
    assert_eq!(shown(&model), [(Some("docs".into()), page.clone())]);
    assert_eq!(
        &model.tab(model.focused_tab().unwrap()).unwrap().data,
        &page
    );
}

#[test]
fn a_dead_terminals_workspace_goes_and_the_pages_one_comes_back() {
    let state = a_terminal_and_pages();
    assert!(has_anything(&state));
    // Session 0 didn't start again: its workspace goes, the focus goes to the pages'.
    let model = crate::terminal_host::from_state(&state, &[None]);
    model.check().unwrap();
    assert!(shows_anything(&model, false), "no plain session instead");
    let page = fuxx_browser_ui::tab::BrowserData::new(Some("https://docs.rs/gpui".into())).boxed();
    assert_eq!(shown(&model), [(Some("docs".into()), page.clone())]);
    assert_eq!(
        &model.tab(model.focused_tab().unwrap()).unwrap().data,
        &page
    );
    // A file with nothing in it shows nothing: then one plain session opens.
    assert!(!has_anything(&SavedState::default()));
    assert!(!shows_anything(
        &crate::terminal_host::from_state(&SavedState::default(), &[]),
        false
    ));
}

#[test]
fn a_file_of_file_tabs_only_comes_back_with_its_paths() {
    // The terminal tab closed before quitting, a file tab stayed: no session is saved.
    let mut state = a_terminal_and_pages();
    state.sessions.clear();
    state.workspaces.remove(0);
    if let Node::Leaf(pane) = &mut state.workspaces[0].layout {
        pane.tabs = vec![
            crate::file_tab::data::FileData {
                path: "/w/api/src/main.rs".into(),
                mode: fuxx_text::row_map::FileMode::Plain,
                preview: false,
                side_by_side: false,
            }
            .saved(),
        ];
    }
    state.active_workspace = Some(0);
    let text = encode(&state);
    assert!(text.contains("\"kind\": \"file\""), "{text}");
    let state = decode(&text).expect("it loads");
    assert!(has_anything(&state));
    let model = crate::terminal_host::from_state(&state, &[]);
    model.check().unwrap();
    assert!(shows_anything(&model, false), "no plain session instead");
    let file = crate::file_tab::data::FileData::new(
        "/w/api/src/main.rs".into(),
        fuxx_text::row_map::FileMode::Plain,
    )
    .boxed();
    assert_eq!(shown(&model), [(Some("docs".into()), file.clone())]);
    assert_eq!(
        &model.tab(model.focused_tab().unwrap()).unwrap().data,
        &file
    );
}

fn r(value: &str) -> Entry {
    Entry {
        key: "session-restore".into(),
        value: value.into(),
    }
}
/// A version-1 file (sessions and their layouts).
fn sample() -> SavedState {
    SavedState {
        version: 1,
        active: Some(1),
        collapsed: vec![PathBuf::from("/w/api")],
        collapsed_hosts: Vec::new(),
        sessions: vec![
            SavedSession::default(),
            SavedSession {
                name: Some("🖕 api".into()),
                project: Some(PathBuf::from("/w/api")),
                preset: Some(Preset {
                    name: "claude".into(),
                    command: "claude".into(),
                }),
                daemon_id: Some(4),
                ssh: None,
                color: Some(TabColor::Teal),
                cwd: None,
                agent: None,
            },
        ],
        layouts: vec![
            Node::Leaf(0),
            Node::Split {
                axis: Axis::Row,
                ratio: 0.5,
                first: Box::new(Node::Leaf(0)),
                second: Box::new(Node::Leaf(1)),
            },
        ],
        daemon_instance: Some(u64::MAX),
        ..SavedState::default()
    }
}

#[test]
fn restore_mode_parses_and_defaults_to_agents() {
    assert_eq!(RestoreMode::parse(" Layout "), Some(RestoreMode::Layout));
    assert_eq!(RestoreMode::parse("nope"), None);
    assert_eq!(RestoreMode::from_entries(&[]).0, RestoreMode::Agents);
    assert_eq!(RestoreMode::from_entries(&[r("off")]).0, RestoreMode::Off);
    assert_eq!(
        RestoreMode::from_entries(&[r("off"), r("")]).0,
        RestoreMode::Agents
    );
    let (mode, warnings) = RestoreMode::from_entries(&[r("layout"), r("bogus")]);
    assert_eq!((mode, warnings.len()), (RestoreMode::Layout, 1));
    assert_eq!(RestoreMode::Off.as_str(), "off");
}

#[test]
fn layouts_round_trip_and_default_to_none() {
    let mut s = sample();
    s.layouts = vec![Node::Split {
        axis: Axis::Column,
        ratio: 0.3,
        first: Box::new(Node::Leaf(0)),
        second: Box::new(Node::Leaf(1)),
    }];
    assert_eq!(decode(&encode(&s)), Some(s));
    assert_eq!(decode("{\"version\": 1}").unwrap().layouts, vec![]);
}

#[test]
fn encode_then_decode_round_trips() {
    assert_eq!(decode(&encode(&sample())), Some(sample()));
}

#[test]
fn decode_rejects_garbage_and_other_versions() {
    assert_eq!(decode(""), None);
    assert_eq!(decode("{\"version\": 1, \"sessions\": [tru"), None);
    assert_eq!(decode("{\"version\": 3}"), None);
    assert_eq!(decode("{\"version\": 0}"), None);
}

#[test]
fn files_hold_workspaces_now_and_older_ones_still_load() {
    assert_eq!(VERSION, 2);
    assert_eq!(SavedState::default().version, 2);
    // Version 2: workspaces, panes and tabs, and which workspace is focused.
    let state = SavedState {
        workspaces: vec![SavedWorkspace {
            name: Some("api".into()),
            color: Some(TabColor::Teal),
            pinned: true,
            placed: None,
            home: None,
            layout: Node::Leaf(SavedPane {
                tabs: vec![fuxx_terminal_ui::layout::saved_terminal(1)],
                active: 0,
            }),
            focused: 0,
        }],
        active_workspace: Some(0),
        layouts: Vec::new(),
        version: VERSION,
        ..sample()
    };
    let text = encode(&state);
    assert_eq!(decode(&text), Some(state));
    assert!(text.contains("\"version\": 2"), "{text}");
    // A version-2 file has no old layouts.
    assert!(!text.contains("\"layouts\""), "{text}");
    // Version 1 still loads, with no workspaces (its layouts are read instead).
    let old = decode(r#"{"version": 1, "sessions": [{}], "layouts": [{"leaf": 0}]}"#).unwrap();
    assert_eq!(old.version, 1);
    assert!(old.workspaces.is_empty() && old.active_workspace.is_none());
    assert_eq!(old.layouts, vec![Node::Leaf(0)]);
}

#[test]
fn a_daemon_id_round_trips_and_is_absent_from_older_files() {
    let state = decode(&encode(&sample())).unwrap();
    assert_eq!(state.sessions[1].daemon_id, Some(4));
    assert_eq!(state.daemon_instance, Some(u64::MAX));
    assert_eq!(decode("{\"version\": 1}").unwrap().daemon_instance, None);
    assert_eq!(state.sessions[0].daemon_id, None);
    // A file from before persistence: no field, so none.
    let old = decode("{\"version\": 1, \"sessions\": [{\"name\": \"a\"}]}").unwrap();
    assert_eq!(old.sessions[0].daemon_id, None);
    // Not written for a session the service doesn't run.
    assert!(!encode(&sample()).contains("\"daemon_id\": null"));
}

#[test]
fn browser_data_flag_round_trips_and_old_files_load() {
    let state = SavedState {
        browser_data_kept: true,
        ..sample()
    };
    assert_eq!(decode(&encode(&state)), Some(state));
    let old = decode(r#"{"version":1,"sessions":[{}]}"#).expect("an old file loads");
    assert!(!old.browser_data_kept);
}

#[test]
fn ui_state_round_trips_and_old_files_load() {
    let state = SavedState {
        sidebar_width: Some(312.0),
        sidebar_hidden: true,
        hint_dismissed: true,
        ..sample()
    };
    assert_eq!(decode(&encode(&state)), Some(state));
    // A file from before M11: the sidebar at its default width, shown, with the hint.
    let old = decode(r#"{"version":1,"sessions":[{}]}"#).expect("an old file loads");
    assert_eq!(old.sidebar_width, None);
    assert!(!old.sidebar_hidden);
    assert!(!old.hint_dismissed);
    assert_eq!(old.sessions.len(), 1);
}

#[test]
fn the_right_sidebar_round_trips_and_a_file_without_it_starts_it_closed() {
    let state = SavedState {
        right_sidebar_hidden: false,
        right_sidebar_width: Some(410.0),
        ..sample()
    };
    assert_eq!(decode(&encode(&state)), Some(state));
    // A file from before M11g: the right sidebar closed, at its default width.
    let old = decode(r#"{"version":2,"sessions":[{}]}"#).expect("an old file loads");
    assert!(old.right_sidebar_hidden);
    assert_eq!(old.right_sidebar_width, None);
    assert!(SavedState::default().right_sidebar_hidden);
}

/// The GRAPH's share of the Changes panel (chore 2026-11-20): kept; a file from before it
/// has none (the panel then gives 1/3).
#[test]
fn the_graph_fraction_round_trips_and_an_old_file_has_none() {
    let state = SavedState {
        graph_fraction: Some(0.4),
        ..sample()
    };
    assert_eq!(decode(&encode(&state)), Some(state));
    let old = decode(r#"{"version":2,"sessions":[{}]}"#).expect("an old file loads");
    assert_eq!(old.graph_fraction, None);
}

#[test]
fn the_worktree_folds_round_trip_and_an_old_file_has_none() {
    let state = SavedState {
        worktree_folds: vec![SavedFold {
            project: "/w/api".into(),
            used: false,
            unused: true,
        }],
        ..sample()
    };
    assert_eq!(decode(&encode(&state)), Some(state));
    let old = decode(r#"{"version":2,"sessions":[{}]}"#).expect("an old file loads");
    assert!(old.worktree_folds.is_empty());
}

#[test]
fn the_right_sidebar_panel_round_trips_and_an_old_file_shows_files() {
    let state = SavedState {
        right_sidebar_panel: Some("changes".into()),
        ..sample()
    };
    let text = encode(&state);
    assert!(text.contains("\"right_sidebar_panel\""), "{text}");
    assert_eq!(decode(&text), Some(state));
    // A file from before M11h: no panel, so Files; and none isn't written.
    let old = decode(r#"{"version":2,"sessions":[{}]}"#).expect("an old file loads");
    assert_eq!(old.right_sidebar_panel, None);
    assert_eq!(
        crate::workspace_panels::panel_list().known(old.right_sidebar_panel.as_deref()),
        crate::files_panel::KEY
    );
    assert!(!encode(&SavedState::default()).contains("right_sidebar_panel"));
}

#[test]
fn recent_folders_round_trip() {
    let state = SavedState {
        recent_folders: vec![PathBuf::from("/w/scratch"), PathBuf::from("/w/my-app")],
        ..sample()
    };
    let text = encode(&state);
    assert!(text.contains("\"recent_folders\""), "{text}");
    assert_eq!(decode(&text), Some(state));
    // A file from before M11ak: no Recent.
    let old = decode(r#"{"version":2,"sessions":[{}]}"#).expect("an old file loads");
    assert!(old.recent_folders.is_empty());
    assert!(SavedState::default().recent_folders.is_empty());
}

#[test]
fn decode_fills_missing_fields() {
    let state = decode("{\"version\": 1, \"sessions\": [{}]}").unwrap();
    assert_eq!(state.active, None);
    assert_eq!(state.sessions, vec![SavedSession::default()]);
}

#[test]
fn launches_follow_the_mode() {
    let s = sample();
    assert!(launches(&s, RestoreMode::Off, &builtins()).is_empty());
    let layout = launches(&s, RestoreMode::Layout, &builtins());
    assert_eq!(layout.len(), 2);
    assert!(layout.iter().all(|l| !l.run_preset));
    let agents = launches(&s, RestoreMode::Agents, &builtins());
    assert_eq!(
        agents.iter().map(|l| l.run_preset).collect::<Vec<_>>(),
        [false, true]
    );
    assert_eq!(agents[1].saved, s.sessions[1]);
}

#[test]
fn launches_use_the_current_preset_by_name() {
    let edited = Preset {
        name: "claude".into(),
        command: "claude --continue".into(),
    };
    let agents = launches(
        &sample(),
        RestoreMode::Agents,
        std::slice::from_ref(&edited),
    );
    assert_eq!(agents[1].saved.preset, Some(edited));
    assert!(agents[1].run_preset);
    // A preset that's no longer in the settings comes back as a plain shell.
    let gone = launches(&sample(), RestoreMode::Agents, &[]);
    assert_eq!(gone[1].saved.preset, None);
    assert!(!gone[1].run_preset);
}

/// An agent typed at the prompt (no preset) is saved by its preset's name and started again
/// by "agents" restore (M11u, 2026-11-11); never by Layout, and never anything that isn't
/// a preset.
#[test]
fn an_agent_typed_at_the_prompt_comes_back_with_agents_restore() {
    let typed = SavedSession {
        project: Some("/w/api".into()),
        cwd: Some("/w/api/src".into()),
        agent: Some("claude".into()),
        ..SavedSession::default()
    };
    let agents = launch(&typed, RestoreMode::Agents, &builtins()).unwrap();
    assert!(agents.run_preset);
    assert_eq!(
        agents.saved.preset.map(|p| p.command),
        Some("claude".into())
    );
    let layout = launch(&typed, RestoreMode::Layout, &builtins()).unwrap();
    assert!(!layout.run_preset);
    // A name no preset has (a stale file, a removed preset): a plain shell.
    let stale = SavedSession {
        agent: Some("make".into()),
        ..typed.clone()
    };
    assert!(
        !launch(&stale, RestoreMode::Agents, &builtins())
            .unwrap()
            .run_preset
    );
    // The folder round-trips; an old file without it loads.
    let state = SavedState {
        sessions: vec![typed.clone()],
        ..sample()
    };
    let back = decode(&encode(&state)).unwrap();
    assert_eq!(back.sessions[0].cwd, typed.cwd);
    assert_eq!(back.sessions[0].agent, typed.agent);
    let old = SavedSession::default();
    assert!(
        !encode(&SavedState {
            sessions: vec![old],
            ..sample()
        })
        .contains("\"cwd\"")
    );
}

fn devbox(tmux: bool) -> SshTarget {
    SshTarget {
        host: "devbox".into(),
        tmux,
        tmux_name: tmux.then(|| "devbox-0a0b0c".into()),
    }
}

#[test]
fn saved_ssh_round_trips_and_old_files_load() {
    let mut s = sample();
    s.sessions[0].ssh = Some(devbox(true));
    s.collapsed_hosts = vec!["devbox".into()];
    assert_eq!(decode(&encode(&s)), Some(s));
    // Not written for a local session.
    assert!(!encode(&sample()).contains("\"ssh\""));
    // A file from before SSH sessions: none, and no collapsed hosts.
    let old = decode("{\"version\": 1, \"sessions\": [{\"name\": \"a\"}]}").unwrap();
    assert_eq!(old.sessions[0].ssh, None);
    assert!(old.collapsed_hosts.is_empty());
    // tmux left out reads as off.
    let bare = decode(r#"{"version": 1, "sessions": [{"ssh": {"host": "devbox"}}]}"#).unwrap();
    assert_eq!(bare.sessions[0].ssh, Some(devbox(false)));
}

#[test]
fn restore_reopens_ssh_in_layout_and_agents_not_off() {
    let mut s = sample();
    s.sessions[0].ssh = Some(devbox(true));
    assert!(launches(&s, RestoreMode::Off, &builtins()).is_empty());
    for mode in [RestoreMode::Layout, RestoreMode::Agents] {
        let l = launches(&s, mode, &builtins());
        assert_eq!(l[0].saved.ssh, Some(devbox(true)), "{mode:?}");
        // Connecting is the place, not a program: nothing is typed in.
        assert!(!l[0].run_preset, "{mode:?}");
        assert_eq!(l[1].saved.ssh, None, "{mode:?}");
    }
}

#[test]
fn a_tab_color_round_trips_and_old_or_odd_files_load() {
    let state = decode(&encode(&sample())).unwrap();
    assert_eq!(state.sessions[1].color, Some(TabColor::Teal));
    assert!(encode(&sample()).contains("\"color\": \"teal\""));
    // None isn't written.
    assert_eq!(state.sessions[0].color, None);
    assert!(!encode(&SavedState::default()).contains("color"));
    // A file from before tab colours: none.
    let old = decode(r#"{"version": 1, "sessions": [{"name": "a"}]}"#).unwrap();
    assert_eq!(old.sessions[0].color, None);
    // A colour this fuxx doesn't know, or not a name: no colour, and the rest still loads.
    let odd =
        decode(r#"{"version": 1, "sessions": [{"name": "a", "color": "brown"}, {"color": 3}]}"#)
            .expect("still loads");
    assert_eq!(odd.sessions[0].name.as_deref(), Some("a"));
    assert_eq!((odd.sessions[0].color, odd.sessions[1].color), (None, None));
    // Restored as saved.
    let back = launches(&sample(), RestoreMode::Layout, &builtins());
    assert_eq!(back[1].saved.color, Some(TabColor::Teal));
}

/// The released app keeps `sessions.json`; a test build (`cargo run`, debug) its own
/// `sessions-dev.json`, so testing never overwrites your real sessions (2026-11-11, your
/// report: a reopen came back with another state).
#[test]
fn state_path_is_in_application_support_and_a_test_build_has_its_own() {
    let home = Path::new("/Users/me");
    assert_eq!(
        state_path_for(home, false),
        PathBuf::from("/Users/me/Library/Application Support/fuxx/sessions.json")
    );
    assert_eq!(
        state_path_for(home, true),
        PathBuf::from("/Users/me/Library/Application Support/fuxx/sessions-dev.json")
    );
    assert_eq!(
        state_path(home),
        state_path_for(home, cfg!(debug_assertions))
    );
}

#[test]
fn an_older_sessions_file_counts_as_welcomed() {
    assert!(decode(r#"{"version":2}"#).unwrap().welcomed);
}

#[test]
fn a_fresh_state_is_not_welcomed() {
    assert!(!SavedState::default().welcomed);
}

#[test]
fn welcomed_survives_a_round_trip() {
    let state = SavedState {
        welcomed: false,
        ..Default::default()
    };
    assert!(!decode(&encode(&state)).unwrap().welcomed);
    let state = SavedState {
        welcomed: true,
        ..Default::default()
    };
    assert!(decode(&encode(&state)).unwrap().welcomed);
}

#[test]
fn welcome_due_only_without_a_record() {
    assert!(welcome_due(None));
    assert!(welcome_due(Some(&SavedState::default())));
    assert!(!welcome_due(Some(&SavedState {
        welcomed: true,
        ..Default::default()
    })));
}
