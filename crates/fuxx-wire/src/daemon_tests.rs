use super::*;

#[test]
fn an_older_daemon_s_hello_and_info_have_no_instance() {
    let ok: HelloOk =
        serde_json::from_str(r#"{"proto":1,"daemon_version":"0.1","pid":3}"#).unwrap();
    assert_eq!(ok.instance, None);
    let info: DaemonInfo =
        serde_json::from_str(r#"{"pid":3,"version":"0.1","proto":1,"uptime_secs":1,"sessions":0}"#)
            .unwrap();
    assert_eq!(info.instance, None);
}

fn dims() -> Dims {
    Dims { cols: 80, rows: 24 }
}

fn info() -> SessionInfo {
    SessionInfo {
        id: 3,
        name: "agent".into(),
        project: Some("fuxx".into()),
        preset: None,
        title: Some("vim".into()),
        status: "running".into(),
        note: Some("n".into()),
        progress: Some(Progress {
            percent: 40,
            label: Some("half".into()),
        }),
        dims: dims(),
        alive: true,
        created_at: 1_700_000_000,
        pid: None,
    }
}

/// Every frame kind, client frames then daemon frames (the order the pins rely on).
fn all_frames() -> Vec<Frame> {
    let mut frames = client_frames();
    frames.extend(daemon_frames());
    frames
}

fn client_frames() -> Vec<Frame> {
    let mut env = BTreeMap::new();
    env.insert("PATH".to_string(), "/usr/bin".to_string());
    vec![
        Frame::Hello(Hello {
            proto_min: 1,
            proto_max: 2,
            app_version: "0.1".into(),
            role: Role::Ui,
        }),
        Frame::List,
        Frame::Create(Create {
            cwd: Some("/tmp".into()),
            startup: None,
            env,
            dims: dims(),
            cell_px: CellPx { w: 9, h: 18 },
            name: Some("a".into()),
            project: None,
            preset: Some("claude".into()),
            program: None,
        }),
        Frame::Attach { id: 7 },
        Frame::Detach { id: 7 },
        Frame::Input {
            id: 7,
            bytes: vec![0, 1, 255, b'\n'],
        },
        Frame::Write {
            id: 7,
            bytes: vec![0x1b, b'[', b'M', 255],
        },
        Frame::Resize(Resize {
            id: 7,
            cols: 100,
            rows: 30,
            cell_w: 9,
            cell_h: 18,
        }),
        Frame::SetTheme {
            palette: serde_json::json!({"fg": "#fff", "ansi": [1, 2]}),
        },
        Frame::SetMeta(SetMeta {
            id: 7,
            name: Some(Some("n".into())),
            project: None,
            preset: Some(None),
            note: Some(Some("x".into())),
            progress: Some(Some(Progress {
                percent: 10,
                label: None,
            })),
        }),
        Frame::Close { id: 7 },
        Frame::ReadText(ReadText {
            id: 7,
            scope: "screen".into(),
        }),
    ]
}

fn daemon_frames() -> Vec<Frame> {
    vec![
        Frame::HelloOk(HelloOk {
            proto: 1,
            daemon_version: "0.1".into(),
            pid: 42,
            instance: Some(u64::MAX),
        }),
        Frame::HelloOk(HelloOk {
            proto: 1,
            daemon_version: "0.1".into(),
            pid: 42,
            instance: None,
        }),
        Frame::Incompatible(IncompatibleInfo {
            proto_min: 1,
            proto_max: 1,
        }),
        Frame::Sessions(vec![info()]),
        Frame::Sessions(vec![]),
        Frame::Created { id: 9 },
        Frame::Snapshot(Snapshot {
            id: 7,
            seq: u64::MAX,
            dims: dims(),
            title: Some("t".into()),
            vt_bytes: (0..=255).collect(),
        }),
        Frame::Output {
            id: 7,
            seq: 12,
            notifications: 2,
            bytes: b"\x1b[31mhi\x00".to_vec(),
        },
        Frame::Output {
            id: 7,
            seq: 13,
            notifications: 0,
            bytes: vec![],
        },
        Frame::Resized(Resized {
            id: 7,
            seq: 14,
            cols: 90,
            rows: 20,
        }),
        Frame::Status {
            id: 7,
            status: "waiting".into(),
        },
        Frame::Title { id: 7, title: None },
        Frame::Title {
            id: 7,
            title: Some("x".into()),
        },
        Frame::Bell { id: 7 },
        Frame::Exited { id: 7 },
        Frame::Resync { id: 7 },
        Frame::Text(Text {
            id: 7,
            text: "hello\n".into(),
        }),
        Frame::Info,
        Frame::DaemonInfo(DaemonInfo {
            pid: 42,
            version: "0.2.0".into(),
            proto: 1,
            uptime_secs: 75,
            sessions: 3,
            instance: Some(7),
        }),
        Frame::Stop { force: true },
        Frame::Stop { force: false },
        Frame::StopReply(StopReply {
            stopping: false,
            sessions: vec![info()],
        }),
        Frame::Error {
            id: Some(7),
            message: "no such session".into(),
        },
        Frame::Error {
            id: None,
            message: "expected Hello".into(),
        },
    ]
}

fn drain(d: &mut Decoder) -> Vec<Result<Frame, ProtoError>> {
    std::iter::from_fn(|| d.next()).collect()
}

#[test]
fn every_frame_kind_round_trips() {
    for f in all_frames() {
        let mut d = Decoder::new();
        d.push(&encode(&f));
        assert_eq!(d.next(), Some(Ok(f.clone())), "{f:?}");
        assert_eq!(d.next(), None);
    }
}

#[test]
fn split_across_many_pushes_decodes_once() {
    let f = Frame::Output {
        id: 1,
        seq: 2,
        notifications: 0,
        bytes: vec![7; 300],
    };
    let bytes = encode(&f);
    let mut d = Decoder::new();
    let mut got = vec![];
    for b in &bytes {
        d.push(std::slice::from_ref(b));
        got.extend(drain(&mut d));
    }
    assert_eq!(got, vec![Ok(f)]);
}

#[test]
fn two_frames_in_one_push() {
    let (a, b) = (Frame::Attach { id: 1 }, Frame::Bell { id: 2 });
    let mut bytes = encode(&a);
    bytes.extend(encode(&b));
    let mut d = Decoder::new();
    d.push(&bytes);
    assert_eq!(drain(&mut d), vec![Ok(a), Ok(b)]);
}

#[test]
fn oversize_length_is_an_error_and_stays_one() {
    let mut d = Decoder::new();
    d.push(&((MAX_FRAME as u32) + 1).to_be_bytes());
    assert_eq!(d.next(), Some(Err(ProtoError::BadLength(MAX_FRAME + 1))));
    d.push(&[0; 8]);
    assert!(matches!(d.next(), Some(Err(ProtoError::BadLength(_)))));
}

#[test]
fn max_size_length_is_accepted_but_zero_is_not() {
    let mut d = Decoder::new();
    d.push(&(MAX_FRAME as u32).to_be_bytes());
    assert_eq!(d.next(), None, "waits for the body");
    let mut z = Decoder::new();
    z.push(&0u32.to_be_bytes());
    assert_eq!(z.next(), Some(Err(ProtoError::BadLength(0))));
}

#[test]
fn unknown_kind_is_unknown_frame_and_stream_continues() {
    let mut bytes = vec![0, 0, 0, 4, 0xEE, 1, 2, 3];
    bytes.extend(encode(&Frame::Bell { id: 5 }));
    let mut d = Decoder::new();
    d.push(&bytes);
    assert_eq!(
        drain(&mut d),
        vec![Ok(Frame::Unknown { kind: 0xEE }), Ok(Frame::Bell { id: 5 })]
    );
}

#[test]
fn json_with_extra_fields_decodes() {
    let body = br#"{"id":3,"future":{"a":1}}"#;
    let mut bytes = ((body.len() + 1) as u32).to_be_bytes().to_vec();
    bytes.push(kind::ATTACH);
    bytes.extend_from_slice(body);
    let hello = br#"{"proto_min":1,"proto_max":1,"app_version":"x","role":"robot","extra":true}"#;
    bytes.extend(((hello.len() + 1) as u32).to_be_bytes());
    bytes.push(kind::HELLO);
    bytes.extend_from_slice(hello);
    let mut d = Decoder::new();
    d.push(&bytes);
    assert_eq!(
        drain(&mut d),
        vec![
            Ok(Frame::Attach { id: 3 }),
            Ok(Frame::Hello(Hello {
                proto_min: 1,
                proto_max: 1,
                app_version: "x".into(),
                role: Role::Other
            })),
        ]
    );
}

#[test]
fn bad_payload_errors_that_frame_only() {
    let mut bytes = vec![0, 0, 0, 4, kind::ATTACH, b'n', b'o', b'!'];
    bytes.extend([0, 0, 0, 3, kind::INPUT, 1, 2]); // Input shorter than its header
    bytes.extend(encode(&Frame::Bell { id: 1 }));
    let mut d = Decoder::new();
    d.push(&bytes);
    let got = drain(&mut d);
    assert!(matches!(got[0], Err(ProtoError::Json(_))));
    assert!(matches!(got[1], Err(ProtoError::Malformed(_))));
    assert_eq!(got[2], Ok(Frame::Bell { id: 1 }));
}

#[test]
fn binary_layouts_are_as_documented() {
    let out = encode(&Frame::Output {
        id: 1,
        seq: 2,
        notifications: 3,
        bytes: b"ab".to_vec(),
    });
    let mut want = vec![0, 0, 0, 23, kind::OUTPUT];
    want.extend(1u64.to_be_bytes());
    want.extend(2u64.to_be_bytes());
    want.extend(3u32.to_be_bytes());
    want.extend(b"ab");
    assert_eq!(out, want);
    let inp = encode(&Frame::Input {
        id: 1,
        bytes: b"x".to_vec(),
    });
    assert_eq!(
        inp,
        [
            vec![0, 0, 0, 10, kind::INPUT],
            1u64.to_be_bytes().to_vec(),
            b"x".to_vec()
        ]
        .concat()
    );
    let write = encode(&Frame::Write {
        id: 1,
        bytes: b"x".to_vec(),
    });
    assert_eq!(
        write,
        [
            vec![0, 0, 0, 10, kind::WRITE],
            1u64.to_be_bytes().to_vec(),
            b"x".to_vec()
        ]
        .concat()
    );
}

#[test]
fn negotiation_picks_highest_common_or_incompatible() {
    assert_eq!(negotiate(1, 1), Ok(1));
    assert_eq!(negotiate(0, 5), Ok(PROTO_MAX));
    assert_eq!(negotiate(PROTO_MAX, PROTO_MAX + 3), Ok(PROTO_MAX));
    assert!(matches!(
        negotiate(PROTO_MAX + 1, PROTO_MAX + 2),
        Err(ProtoError::Incompatible { .. })
    ));
    assert!(
        matches!(negotiate(5, 2), Err(ProtoError::Incompatible { .. })),
        "inverted range"
    );
}

#[test]
fn negotiate_2_and_1_both_work() {
    assert_eq!((PROTO_MIN, PROTO_MAX), (1, 2));
    assert_eq!(negotiate(1, 1), Ok(1), "a version-1 peer");
    assert_eq!(negotiate(1, 2), Ok(2));
    assert_eq!(negotiate(2, 2), Ok(2));
    assert_eq!(negotiate(1, 7), Ok(2), "a newer peer");
    assert!(negotiate(3, 7).is_err());
}

#[test]
fn show_frame_round_trips() {
    for f in [Frame::Show { id: 3 }, Frame::Show { id: u64::MAX }] {
        let bytes = encode(&f);
        assert_eq!(bytes[4], kind::SHOW);
        assert_eq!(one(&bytes), Ok(f));
    }
}

#[test]
fn exit_code_frame_round_trips() {
    for f in [
        Frame::ExitCode {
            id: 7,
            code: Some(255),
        },
        Frame::ExitCode { id: 7, code: None },
        Frame::ExitCode {
            id: u64::MAX,
            code: Some(u32::MAX),
        },
    ] {
        let bytes = encode(&f);
        assert_eq!(bytes[4], kind::EXIT_CODE);
        assert_eq!(one(&bytes), Ok(f));
    }
    // A program goes in a Create only when there is one; one from an older client (no
    // field) has none.
    let create = |program: Option<Vec<String>>| Create {
        cwd: None,
        startup: None,
        env: BTreeMap::new(),
        dims: dims(),
        cell_px: CellPx { w: 9, h: 18 },
        name: None,
        project: None,
        preset: None,
        program,
    };
    let argv = Some(vec!["ssh".to_string(), "h;b".to_string()]);
    let with = Frame::Create(create(argv));
    assert_eq!(one(&encode(&with)), Ok(with));
    let plain = encode(&Frame::Create(create(None)));
    assert!(!String::from_utf8_lossy(&plain).contains("program"));
    let old = br#"{"cwd":null,"startup":null,"env":{},"dims":{"cols":80,"rows":24},"cell_px":{"w":9,"h":18},"name":null,"project":null,"preset":null}"#;
    assert_eq!(
        one(&raw(kind::CREATE, old)),
        Ok(Frame::Create(create(None)))
    );
}

fn raw(k: u8, payload: &[u8]) -> Vec<u8> {
    let mut v = ((payload.len() + 1) as u32).to_be_bytes().to_vec();
    v.push(k);
    v.extend_from_slice(payload);
    v
}

fn one(bytes: &[u8]) -> Result<Frame, ProtoError> {
    let mut d = Decoder::new();
    d.push(bytes);
    d.next().unwrap()
}

#[test]
fn set_meta_absent_leaves_null_clears_value_sets() {
    let m = |j: &str| match one(&raw(kind::SET_META, j.as_bytes())) {
        Ok(Frame::SetMeta(m)) => m,
        other => panic!("{other:?}"),
    };
    let leave = m(r#"{"id":1}"#);
    assert_eq!(
        (&leave.name, &leave.note, &leave.progress),
        (&None, &None, &None)
    );
    let clear = m(r#"{"id":1,"name":null,"note":null,"progress":null}"#);
    assert_eq!(
        (clear.name, clear.note, clear.progress),
        (Some(None), Some(None), Some(None))
    );
    let set = m(r#"{"id":1,"name":"a","note":"b","progress":{"percent":5,"label":null}}"#);
    assert_eq!(set.name, Some(Some("a".into())));
    assert_eq!(set.note, Some(Some("b".into())));
    assert_eq!(
        set.progress,
        Some(Some(Progress {
            percent: 5,
            label: None
        }))
    );
}

#[test]
fn object_forms_on_the_wire() {
    let f = encode(&Frame::Create(Create {
        cwd: None,
        startup: None,
        env: BTreeMap::new(),
        dims: dims(),
        cell_px: CellPx { w: 9, h: 18 },
        name: None,
        project: None,
        preset: None,
        program: None,
    }));
    assert!(String::from_utf8_lossy(&f).contains(r#""cell_px":{"w":9,"h":18}"#));
}

#[test]
fn fatal_decoder_stops_buffering() {
    let mut d = Decoder::new();
    d.push(&0u32.to_be_bytes());
    assert!(d.next().is_some());
    d.push(&[1; 1000]);
    assert!(d.buf.len() <= 4);
    assert!(matches!(d.next(), Some(Err(ProtoError::BadLength(0)))));
}

#[test]
fn short_binary_headers_are_malformed() {
    assert!(matches!(
        one(&raw(kind::SNAPSHOT, &[0; 19])),
        Err(ProtoError::Malformed(_))
    ));
    assert!(matches!(
        one(&raw(kind::OUTPUT, &[0; 19])),
        Err(ProtoError::Malformed(_))
    ));
    assert_eq!(
        one(&raw(kind::WRITE, &[0; 7])),
        Err(ProtoError::Malformed("Write header"))
    );
    assert_eq!(
        one(&raw(kind::INPUT, &[0; 7])),
        Err(ProtoError::Malformed("Input header"))
    );
    // meta_len claims more than the frame holds
    let mut p = vec![0; 16];
    p.extend(100u32.to_be_bytes());
    p.extend(b"{}");
    assert!(matches!(
        one(&raw(kind::SNAPSHOT, &p)),
        Err(ProtoError::Malformed(_))
    ));
}

#[test]
fn snapshot_byte_layout_is_pinned() {
    let meta = br#"{"dims":{"cols":80,"rows":24},"title":null}"#;
    let got = encode(&Frame::Snapshot(Snapshot {
        id: 1,
        seq: 2,
        dims: dims(),
        title: None,
        vt_bytes: b"vt".to_vec(),
    }));
    let mut want = ((1 + 20 + meta.len() + 2) as u32).to_be_bytes().to_vec();
    want.push(kind::SNAPSHOT);
    want.extend(1u64.to_be_bytes());
    want.extend(2u64.to_be_bytes());
    want.extend((meta.len() as u32).to_be_bytes());
    want.extend(meta);
    want.extend(b"vt");
    assert_eq!(got, want);
}

/// Pins the daemon's frame bytes and protocol versions (Arch 2a): a daemon started by the previous fuxx
/// must still understand this one after the protocol moves into its own crate.
#[test]
fn daemon_frames_encode_as_before() {
    let mut lines = vec![format!(
        "versions {PROTO_MIN} {PROTO_MAX} {PROTO_PROGRAMS} max_frame {MAX_FRAME}"
    )];
    for frame in all_frames() {
        let hex: String = encode(&frame).iter().map(|b| format!("{b:02x}")).collect();
        lines.push(hex);
    }
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("daemon_frames", lines.join("\n"));
    });
}

#[test]
fn session_info_without_pid_decodes() {
    let mut value = serde_json::to_value(info()).unwrap();
    value.as_object_mut().unwrap().remove("pid");
    let back: SessionInfo = serde_json::from_value(value).unwrap();
    assert_eq!(back.pid, None);
}

#[test]
fn session_info_pid_round_trips() {
    let f = Frame::Sessions(vec![SessionInfo {
        pid: Some(4242),
        ..info()
    }]);
    let mut d = Decoder::new();
    d.push(&encode(&f));
    assert_eq!(d.next(), Some(Ok(f)));
}

/// An app from before M11bb reads a new service's entry: fields it doesn't know (`pid` to it)
/// are skipped, not an error.
#[test]
fn session_info_with_a_field_it_doesnt_know_decodes() {
    let mut value = serde_json::to_value(SessionInfo {
        pid: Some(4242),
        ..info()
    })
    .unwrap();
    value
        .as_object_mut()
        .unwrap()
        .insert("later".into(), serde_json::json!(1));
    let back: SessionInfo = serde_json::from_value(value).unwrap();
    assert_eq!(back.pid, Some(4242));
}
