use super::*;
use crate::cli;

#[test]
fn a_screen_not_arrived_yet_is_waited_for_never_read_blank() {
    // (id, drawn, lost)
    assert_eq!(
        screens_to_wait_for(&[(1, true, false)], false).unwrap(),
        Vec::<u64>::new()
    );
    assert_eq!(
        screens_to_wait_for(&[(1, false, false)], false).unwrap(),
        [1]
    );
    // Lost before it arrived: it never will.
    let err = screens_to_wait_for(&[(1, false, true)], false).unwrap_err();
    assert_eq!(err.code, ApiError::unavailable("").code);
    assert!(err.message.contains("s1"), "{}", err.message);
    // Lost after it arrived: its last screen can still be read.
    assert!(
        screens_to_wait_for(&[(1, true, true)], false)
            .unwrap()
            .is_empty()
    );
    // Any session: every one not drawn yet, lost ones left out.
    let any = [
        (1, true, false),
        (2, false, false),
        (3, false, true),
        (4, false, false),
    ];
    assert_eq!(screens_to_wait_for(&any, true).unwrap(), [2, 4]);
}

#[test]
fn list_entry_shape_and_how_ls_prints_it() {
    let e = ListEntry {
        id: 4,
        number: 2,
        workspace: 1,
        pane: 2,
        name: "api",
        title: Some("claude"),
        status: Status::Waiting,
        project: Some(Path::new("/x/api")),
        preset: Some("claude"),
        focused: true,
        on_screen: true,
        note: Some("tests"),
        progress: Some(&(40, Some("build".into()))),
        live: true,
        ssh: None,
        color: None,
    };
    let v = list_entry(&e);
    assert_eq!(
        v,
        json!({
            "id": "s4", "number": 2, "name": "api", "title": "claude", "status": "waiting",
            "project": "/x/api", "preset": "claude", "focused": true, "on_screen": true,
            "note": "tests", "progress": {"percent": 40, "label": "build"},
            "live": true, "workspace": 1, "pane": 2, "kind": "terminal",
        })
    );
    assert_eq!(
        cli::render("ls", &json!([v]), false),
        "s4  #2*  waiting  api  [/x/api]  (claude)  40% build · tests"
    );
    let bare = list_entry(&ListEntry {
        title: None,
        project: None,
        preset: None,
        focused: false,
        on_screen: false,
        note: None,
        progress: None,
        ..e
    });
    assert_eq!(
        (
            &bare["title"],
            &bare["project"],
            &bare["preset"],
            &bare["note"],
            &bare["progress"]
        ),
        (
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null
        )
    );
}

#[test]
fn list_entry_names_its_tab_color_only_when_set() {
    let e = ListEntry {
        workspace: 1,
        pane: 1,
        id: 4,
        number: 2,
        name: "api",
        title: None,
        status: Status::Idle,
        project: None,
        preset: None,
        focused: false,
        on_screen: false,
        note: None,
        progress: None,
        live: true,
        ssh: None,
        color: Some(TabColor::Orange),
    };
    assert_eq!(list_entry(&e)["color"], json!("orange"));
    let plain = list_entry(&ListEntry { color: None, ..e });
    assert!(plain.get("color").is_none(), "{plain}");
}

#[test]
fn api_new_ssh_validates_host() {
    assert_eq!(ssh_param(&json!({})), Ok(None));
    assert_eq!(ssh_param(&json!({"ssh": null})), Ok(None));
    let t = ssh_param(&json!({"ssh": {"host": " me@dev ", "tmux": true}}))
        .unwrap()
        .unwrap();
    assert_eq!(
        (t.host.as_str(), t.tmux, t.tmux_name),
        ("me@dev", true, None)
    );
    let t = ssh_param(&json!({"ssh": {"host": "dev"}}))
        .unwrap()
        .unwrap();
    assert!(!t.tmux);
    for bad in ["", "-oProxyCommand=x", "a b"] {
        let e = ssh_param(&json!({"ssh": {"host": bad}})).unwrap_err();
        assert_eq!(e.code, "bad_request", "{bad}");
        assert_eq!(e.message, validate_host(bad).unwrap_err(), "{bad}");
    }
    for odd in [
        json!({"ssh": "dev"}),
        json!({"ssh": {}}),
        json!({"ssh": {"host": 3}}),
        json!({"ssh": {"host": "d", "tmux": "yes"}}),
    ] {
        assert_eq!(ssh_param(&odd).unwrap_err().code, "bad_request", "{odd}");
    }
}

#[test]
fn list_marks_terminal_rows() {
    let e = ListEntry {
        workspace: 1,
        pane: 1,
        id: 4,
        number: 2,
        name: "api",
        title: None,
        status: Status::Idle,
        project: None,
        preset: None,
        focused: false,
        on_screen: false,
        note: None,
        progress: None,
        live: true,
        ssh: None,
        color: None,
    };
    assert_eq!(list_entry(&e)["kind"], json!("terminal"));
}

#[test]
fn list_rows_for_agent_tabs() {
    let v = agent_list_entry(&AgentListEntry {
        id: 3,
        provider: "claude",
        name: "Fix the build",
        status: Status::Waiting,
        workspace: 2,
        pane: 1,
    });
    assert_eq!(
        v,
        json!({
            "id": "a3", "kind": "agent", "provider": "claude", "protocol": "terminal",
            "name": "Fix the build", "status": "waiting", "workspace": 2, "pane": 1,
        })
    );
    // An ACP tab (M11av): the agent's name, and its protocol beside it.
    let acp = agent_list_entry(&AgentListEntry {
        id: 4,
        provider: "claude+acp",
        name: "Fix the build",
        status: Status::Waiting,
        workspace: 2,
        pane: 1,
    });
    assert_eq!(
        (acp["provider"].as_str(), acp["protocol"].as_str()),
        (Some("claude"), Some("native"))
    );
    assert_eq!(
        cli::render("ls", &json!([v]), false),
        "a3  waiting  Fix the build"
    );
}

#[test]
fn an_agent_tab_has_no_screen() {
    assert_eq!(subject_screen(Subject::Agent(1), |_| "PASS".into()), "");
    assert_eq!(
        subject_screen(Subject::Terminal(1), |_| "PASS".into()),
        "PASS"
    );
}

#[test]
fn not_waiting_names_the_subject() {
    let e = not_waiting(Subject::Agent(2), Status::Working);
    assert_eq!(e.code, "refused");
    assert_eq!(e.message, "a2 is not waiting (it is working)");
}

#[test]
fn list_shows_ssh_host_only_for_ssh() {
    let mut e = ListEntry {
        workspace: 1,
        pane: 1,
        id: 4,
        number: 2,
        name: "api",
        title: None,
        status: Status::Idle,
        project: None,
        preset: None,
        focused: false,
        on_screen: false,
        note: None,
        progress: None,
        live: true,
        ssh: None,
        color: None,
    };
    assert!(list_entry(&e).get("ssh").is_none());
    e.ssh = Some("me@dev");
    assert_eq!(list_entry(&e)["ssh"], json!("me@dev"));
}

#[test]
fn a_lost_session_is_listed_as_not_live_and_refuses_input() {
    let e = ListEntry {
        workspace: 1,
        pane: 1,
        id: 4,
        number: 2,
        name: "api",
        title: None,
        status: Status::Waiting,
        project: None,
        preset: None,
        focused: false,
        on_screen: false,
        note: None,
        progress: None,
        live: false,
        ssh: None,
        color: None,
    };
    let v = list_entry(&e);
    assert_eq!(v["live"], json!(false));
    assert_eq!(cli::render("ls", &json!([v]), false), "s4  #2  lost  api");
    assert_eq!(refuse_lost(4, false), Ok(()));
    let e = refuse_lost(4, true).unwrap_err();
    assert_eq!(e.code, "unavailable");
    assert!(e.message.contains("s4"), "{}", e.message);
}

#[test]
fn input_to_a_disconnected_ssh_session_is_refused() {
    assert_eq!(refuse_disconnected(4, false), Ok(()));
    let e = refuse_disconnected(4, true).unwrap_err();
    assert_eq!(e.code, "refused");
    assert_eq!(e.message, "s4: disconnected \u{2014} reconnect first");
}

#[test]
fn note_text_is_trimmed_capped_or_cleared() {
    assert_eq!(
        note_param(&json!({"text": "  hi  "})),
        Ok(Some("hi".into()))
    );
    assert_eq!(note_param(&json!({"text": "   "})), Ok(None));
    assert_eq!(note_param(&json!({"text": ""})), Ok(None));
    assert_eq!(note_param(&json!({"text": null})), Ok(None));
    for bad in [json!({}), json!({"text": 5}), json!({"text": true})] {
        assert_eq!(note_param(&bad).unwrap_err().code, "bad_request", "{bad}");
    }
    let long = "é".repeat(300);
    let got = note_param(&json!({ "text": long })).unwrap().unwrap();
    assert_eq!(got.chars().count(), NOTE_MAX_CHARS);
    assert_eq!(clean_note(&"a".repeat(120)).unwrap().len(), 120);
    // One line in the sidebar: control characters become spaces.
    assert_eq!(clean_note("build\nok\tnow"), Some("build ok now".into()));
    assert_eq!(clean_note("\n\r\t"), None);
}

#[test]
fn progress_percent_is_clamped_rounded_or_cleared() {
    let pr = |v: Value| progress_param(&json!({ "percent": v }));
    assert_eq!(pr(json!(40)), Ok(Some((40, None))));
    assert_eq!(pr(json!(0)), Ok(Some((0, None))));
    assert_eq!(pr(json!(250)), Ok(Some((100, None))));
    assert_eq!(pr(json!(-5)), Ok(Some((0, None))));
    assert_eq!(pr(json!(40.6)), Ok(Some((41, None))));
    assert_eq!(pr(Value::Null), Ok(None));
    for bad in [json!("40"), json!(true), json!([1])] {
        assert_eq!(pr(bad.clone()).unwrap_err().code, "bad_request", "{bad}");
    }
    assert_eq!(progress_param(&json!({})).unwrap_err().code, "bad_request");
    assert_eq!(
        progress_param(&json!({"percent": 5, "label": " build "})),
        Ok(Some((5, Some("build".into()))))
    );
    assert_eq!(
        progress_param(&json!({"percent": 5, "label": " "})),
        Ok(Some((5, None)))
    );
    assert_eq!(
        progress_param(&json!({"percent": 5, "label": 3}))
            .unwrap_err()
            .code,
        "bad_request"
    );
    assert_eq!(
        progress_param(&json!({"percent": null, "label": "x"})),
        Ok(None)
    );
}

#[test]
fn caller_is_a_number_or_absent() {
    assert_eq!(caller_param(&json!({"caller": 3})), Ok(Some(3)));
    assert_eq!(caller_param(&json!({"caller": null})), Ok(None));
    assert_eq!(caller_param(&json!({})), Ok(None));
    assert_eq!(caller_param(&Value::Null), Ok(None));
    for bad in [json!("s7"), json!("7"), json!(-1), json!(1.5), json!(true)] {
        assert_eq!(
            caller_param(&json!({ "caller": bad })).unwrap_err().code,
            "bad_request",
            "{bad}"
        );
    }
}

#[test]
fn params_text_and_switches() {
    let p = json!({"text": "hi", "n": 3, "enter": true, "no": false, "off": null});
    assert_eq!(opt_str(&p, "text"), Ok(Some("hi")));
    assert_eq!(opt_str(&p, "off"), Ok(None));
    assert_eq!(opt_str(&p, "missing"), Ok(None));
    assert_eq!(opt_str(&p, "n").unwrap_err().code, "bad_request");
    assert_eq!(required_str(&p, "text"), Ok("hi"));
    assert_eq!(required_str(&p, "off").unwrap_err().code, "bad_request");
    assert_eq!(bool_param(&p, "enter"), Ok(true));
    assert_eq!(bool_param(&p, "no"), Ok(false));
    assert_eq!(bool_param(&p, "missing"), Ok(false));
    assert_eq!(bool_param(&p, "off"), Ok(false));
    assert_eq!(bool_param(&p, "text").unwrap_err().code, "bad_request");
    assert_eq!(bool_param(&p, "n").unwrap_err().code, "bad_request");
}

#[test]
fn wait_timeouts() {
    assert_eq!(timeout_param(&json!({})), Ok(None));
    assert_eq!(timeout_param(&json!({"timeout_ms": null})), Ok(None));
    assert_eq!(
        timeout_param(&json!({"timeout_ms": 1500})),
        Ok(Some(Duration::from_millis(1500)))
    );
    assert_eq!(
        timeout_param(&json!({"timeout_ms": 0})),
        Ok(Some(Duration::ZERO))
    );
    for bad in [json!(-1), json!(1.5), json!("30"), json!(true)] {
        assert_eq!(
            timeout_param(&json!({ "timeout_ms": bad }))
                .unwrap_err()
                .code,
            "bad_request",
            "{bad}"
        );
    }
}

#[test]
fn read_scopes() {
    assert_eq!(text_scope(&json!({})), Ok(TextScope::Screen));
    assert_eq!(
        text_scope(&json!({"lines": null, "all": false})),
        Ok(TextScope::Screen)
    );
    assert_eq!(text_scope(&json!({"all": true})), Ok(TextScope::All));
    assert_eq!(text_scope(&json!({"lines": 5})), Ok(TextScope::Last(5)));
    assert_eq!(
        text_scope(&json!({"lines": 5, "all": true})),
        Ok(TextScope::Last(5))
    );
    assert_eq!(
        text_scope(&json!({"all": "yes"})).unwrap_err().code,
        "bad_request"
    );
    assert_eq!(
        text_scope(&json!({"lines": "5"})).unwrap_err().code,
        "bad_request"
    );
    assert_eq!(
        text_scope(&json!({"lines": -1})).unwrap_err().code,
        "bad_request"
    );
}

#[test]
fn split_directions() {
    assert_eq!(split_axis("right"), Ok(Axis::Row));
    assert_eq!(split_axis("down"), Ok(Axis::Column));
    assert_eq!(split_axis("left").unwrap_err().code, "bad_request");
}

#[test]
fn keys_all_or_nothing() {
    assert_eq!(
        key_sequence(Some(&json!(["ctrl-c", "enter"])), false),
        Ok(vec![3, b'\r'])
    );
    assert_eq!(
        key_sequence(Some(&json!(["up"])), true),
        Ok(b"\x1bOA".to_vec())
    );
    let e = key_sequence(Some(&json!(["enter", "nope"])), false).unwrap_err();
    assert_eq!(e.code, "bad_request");
    assert!(e.message.contains("nope"), "{}", e.message);
    for bad in [json!([]), json!("enter"), json!([1]), Value::Null] {
        assert_eq!(
            key_sequence(Some(&bad), false).unwrap_err().code,
            "bad_request",
            "{bad}"
        );
    }
    assert_eq!(key_sequence(None, false).unwrap_err().code, "bad_request");
}

#[test]
fn presets_by_name() {
    let presets = vec![
        Preset {
            name: "claude".into(),
            command: "claude".into(),
        },
        Preset {
            name: "Claude".into(),
            command: "claude --resume".into(),
        },
    ];
    assert_eq!(
        find_preset(&presets, "Claude").unwrap().command,
        "claude --resume"
    );
    assert_eq!(find_preset(&presets, "CLAUDE").unwrap().command, "claude");
    assert_eq!(
        find_preset(&presets, "codex").unwrap_err().code,
        "not_found"
    );
}

#[test]
fn folders_must_exist_and_be_absolute() {
    let tmp = std::env::temp_dir();
    assert_eq!(check_folder(&tmp), Ok(()));
    assert_eq!(
        check_folder(Path::new("relative/dir")).unwrap_err().code,
        "bad_request"
    );
    assert_eq!(
        check_folder(&tmp.join("fuxx-no-such-folder-9f3a"))
            .unwrap_err()
            .code,
        "not_found"
    );
}

#[test]
fn a_new_session_goes_in_a_workspace_a_pane_or_a_tab() {
    use super::{NewPlace, new_place};
    // As before: a workspace of its own, or a split (with or without of).
    assert_eq!(new_place(None, false, false), Ok(NewPlace::Workspace));
    assert_eq!(
        new_place(Some(Axis::Row), false, true),
        Ok(NewPlace::Split(Axis::Row))
    );
    assert_eq!(
        new_place(Some(Axis::Column), false, false),
        Ok(NewPlace::Split(Axis::Column))
    );
    // New: a tab in of's pane (or the caller's / focused one's).
    assert_eq!(new_place(None, true, true), Ok(NewPlace::Tab));
    assert_eq!(new_place(None, true, false), Ok(NewPlace::Tab));
    // Not both; and of needs one of them.
    let err = |r: Result<NewPlace, ApiError>| r.unwrap_err().message;
    assert_eq!(
        err(new_place(Some(Axis::Row), true, false)),
        "split and tab can't be combined"
    );
    assert_eq!(err(new_place(None, false, true)), "of needs split or tab");
}

#[test]
fn answer_words_map_to_actions() {
    assert_eq!(answer_action(" Yes "), Answer::Allowed);
    assert_eq!(answer_action("y"), Answer::Allowed);
    assert_eq!(answer_action("ALLOW"), Answer::Allowed);
    assert_eq!(answer_action("always"), Answer::AlwaysAllowed);
    assert_eq!(
        answer_action("not now"),
        Answer::Denied(Some("not now".into()))
    );
    assert_eq!(answer_action("  "), Answer::Denied(None));
}
