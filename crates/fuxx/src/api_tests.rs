use super::*;

fn refs() -> Vec<SessionRef> {
    vec![
        SessionRef {
            id: 1,
            label: "🖕".into(),
        },
        SessionRef {
            id: 4,
            label: "api".into(),
        },
        SessionRef {
            id: 7,
            label: "🖕".into(),
        },
    ]
}

#[test]
fn parse_target_kinds() {
    assert_eq!(parse_target("s4"), Target::Id(4));
    assert_eq!(parse_target("#2"), Target::Number(2));
    assert_eq!(parse_target("api"), Target::Name("api".into()));
    assert_eq!(parse_target("s"), Target::Name("s".into()));
}

#[test]
fn agent_targets_parse() {
    assert_eq!(parse_target("a3"), Target::Agent(3));
    assert_eq!(parse_target("s3"), Target::Id(3));
    assert_eq!(parse_target("a"), Target::Name("a".into()));
    assert_eq!(parse_target("api"), Target::Name("api".into()));
}

#[test]
fn an_agent_target_is_not_a_terminal() {
    let e = resolve(Some(&Target::Agent(3)), &refs(), None, None).unwrap_err();
    assert_eq!(e.code, "bad_request");
    assert_eq!(e.message, "a3 is an agent tab, not a terminal");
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

#[test]
fn resolve_by_id_number_name_and_default() {
    let r = refs();
    assert_eq!(resolve(Some(&Target::Id(4)), &r, None, None), Ok(4));
    assert_eq!(resolve(Some(&Target::Number(3)), &r, None, None), Ok(7));
    assert_eq!(
        resolve(Some(&Target::Name("API".into())), &r, None, None),
        Ok(4)
    );
    assert_eq!(resolve(None, &r, Some(7), Some(1)), Ok(7));
    // No caller (outside fuxx): the focused one.
    assert_eq!(resolve(None, &r, None, Some(1)), Ok(1));
    // A caller that's gone is an error, never whatever happens to be focused.
    let gone = resolve(None, &r, Some(99), Some(1)).unwrap_err();
    assert_eq!(gone.code, "not_found");
    assert_eq!(gone.message, "your session s99 is gone");
}

#[test]
fn resolve_errors() {
    let r = refs();
    assert_eq!(
        resolve(Some(&Target::Id(9)), &r, None, None)
            .unwrap_err()
            .code,
        "not_found"
    );
    assert_eq!(
        resolve(Some(&Target::Number(0)), &r, None, None)
            .unwrap_err()
            .code,
        "not_found"
    );
    let e = resolve(Some(&Target::Name("🖕".into())), &r, None, None).unwrap_err();
    assert_eq!(e.code, "ambiguous");
    assert!(e.message.contains("s1") && e.message.contains("s7"));
    assert_eq!(
        resolve(None, &[], None, None).unwrap_err().code,
        "not_found"
    );
}

#[test]
fn key_names_to_bytes() {
    assert_eq!(key_bytes("enter", false), Some(b"\r".to_vec()));
    assert_eq!(key_bytes("ctrl-c", false), Some(vec![3]));
    assert_eq!(key_bytes("up", false), Some(b"\x1b[A".to_vec()));
    assert_eq!(key_bytes("up", true), Some(b"\x1bOA".to_vec()));
    assert_eq!(key_bytes("esc", false), Some(vec![0x1b]));
    assert_eq!(key_bytes("f5", false), Some(b"\x1b[15~".to_vec()));
    assert_eq!(key_bytes("nope", false), None);
}

#[test]
fn wait_conditions() {
    assert_eq!(parse_wait(None, None), Ok(WaitFor::Status(Status::Waiting)));
    assert_eq!(
        parse_wait(Some("done"), Some("ok")),
        Ok(WaitFor::Text("ok".into()))
    );
    assert_eq!(
        parse_wait(Some("bogus"), None).unwrap_err().code,
        "bad_request"
    );
    assert!(wait_met(
        &WaitFor::Status(Status::Done),
        Status::Working,
        Status::Done,
        "",
        false
    ));
    assert!(!wait_met(
        &WaitFor::Change,
        Status::Working,
        Status::Working,
        "",
        false
    ));
    assert!(wait_met(
        &WaitFor::Change,
        Status::Working,
        Status::Working,
        "",
        true
    ));
    assert!(wait_met(
        &WaitFor::Text("PASS".into()),
        Status::Idle,
        Status::Idle,
        "tests PASS\n",
        false
    ));
}

#[test]
fn key_table() {
    let cases: &[(&str, bool, Option<&[u8]>)] = &[
        ("alt-x", false, Some(b"\x1bx")),
        ("shift-tab", false, Some(b"\x1b[Z")),
        ("f1", false, Some(b"\x1bOP")),
        ("f12", false, Some(b"\x1b[24~")),
        ("space", false, Some(b" ")),
        ("tab", false, Some(b"\t")),
        ("backspace", false, Some(b"\x7f")),
        ("delete", false, Some(b"\x1b[3~")),
        ("pageup", false, Some(b"\x1b[5~")),
        ("home", true, Some(b"\x1bOH")),
        ("escape", false, Some(b"\x1b")),
        ("CTRL-C", false, None),
        ("ctrl-alt-x", false, None),
    ];
    for (name, app, want) in cases {
        assert_eq!(key_bytes(name, *app).as_deref(), *want, "{name}");
    }
}

#[test]
fn wait_met_negatives_and_parse_names() {
    assert!(!wait_met(
        &WaitFor::Status(Status::Done),
        Status::Idle,
        Status::Working,
        "",
        false
    ));
    assert!(!wait_met(
        &WaitFor::Text("PASS".into()),
        Status::Idle,
        Status::Idle,
        "tests fail",
        false
    ));
    assert!(wait_met(
        &WaitFor::Exit,
        Status::Idle,
        Status::Idle,
        "",
        true
    ));
    assert!(!wait_met(
        &WaitFor::Exit,
        Status::Idle,
        Status::Idle,
        "",
        false
    ));
    assert_eq!(parse_wait(Some("change"), None), Ok(WaitFor::Change));
    assert_eq!(parse_wait(Some("exit"), None), Ok(WaitFor::Exit));
    assert_eq!(
        parse_wait(Some("done"), None),
        Ok(WaitFor::Status(Status::Done))
    );
}

#[test]
fn empty_wait_text_counts_as_absent() {
    assert_eq!(
        parse_wait(None, Some("")),
        Ok(WaitFor::Status(Status::Waiting))
    );
    assert_eq!(parse_wait(Some("exit"), Some("")), Ok(WaitFor::Exit));
}

#[test]
fn methods_match_the_spec() {
    let mut want = vec![
        "system.ping",
        "system.version",
        "session.list",
        "session.new",
        "session.close",
        "session.focus",
        "session.rename",
        "session.send",
        "session.key",
        "session.paste",
        "session.read",
        "session.status",
        "session.question",
        "session.answer",
        "session.wait",
        "session.note",
        "session.progress",
        "pane.equalize",
        "preset.list",
        "notify",
        "link.open",
        "events.subscribe",
    ];
    want.sort();
    let mut got = METHODS.to_vec();
    got.sort();
    assert_eq!(got, want);
}

#[test]
fn reply_shapes() {
    let v = |s: String| serde_json::from_str::<serde_json::Value>(&s).unwrap();
    assert_eq!(
        v(reply(Some(1), Ok(serde_json::json!({"pong": true})))),
        serde_json::json!({"id": 1, "result": {"pong": true}})
    );
    let line = reply(None, Err(ApiError::not_found("no session s9")));
    assert!(!line.contains('\n'));
    assert_eq!(
        v(line),
        serde_json::json!({"id": null, "error": {"code": "not_found", "message": "no session s9"}})
    );
}
