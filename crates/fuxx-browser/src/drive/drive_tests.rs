//! What goes into a page and what is read back, without a page (the self-test `fuxx __pane-browser-probe` has its side).

use super::*;

const HOSTILE: [&str; 5] = [
    "\"",
    "'); alert(1); ('",
    "`${alert(1)}`",
    "</script>",
    "\u{2028}\n",
];

fn reference(text: &str) -> Ref {
    text.parse().unwrap()
}

#[test]
fn a_ref_is_e_and_digits() {
    for good in ["e1", "e12", "e999999"] {
        assert_eq!(good.parse::<Ref>().unwrap().to_string(), good);
    }
    for bad in [
        "",
        "e",
        "12",
        "E1",
        "e1 ",
        "e-1",
        "e1.5",
        "[e1]",
        "e1'",
        "e٣",
        "e1234567890",
    ] {
        assert_eq!(
            bad.parse::<Ref>().unwrap_err(),
            "a ref is e and a number, as in e12 (take a snapshot to see them)",
            "{bad:?}"
        );
    }
}

/// Text reaches a page as an argument: the script around it is the same whatever it says.
#[test]
fn text_is_only_ever_an_argument() {
    let bodies = |text: &str| {
        let text = text.to_string();
        [
            act(&Act::Fill(reference("e1"), text.clone())),
            act(&Act::Press(text.clone())),
            act(&Act::Select(reference("e1"), text.clone())),
            act(&Act::Upload(
                reference("e1"),
                Upload {
                    name: text.clone(),
                    mime: text.clone(),
                    base64: "aGk=".into(),
                },
            )),
            find(&Find::Text(text.clone())),
            find(&Find::Label(text.clone())),
            find(&Find::TestId(text.clone())),
            find(&Find::Role {
                role: text.clone(),
                name: Some(text.clone()),
            }),
            shows(Some(&text), Some(&text)),
        ]
    };
    let plain = bodies("hello");
    for hostile in HOSTILE {
        for (script, same) in bodies(hostile).iter().zip(&plain) {
            assert_eq!(script.body, same.body);
            let args = serde_json::to_string(&script.args).unwrap();
            assert!(
                args.contains(serde_json::to_string(hostile).unwrap().trim_matches('"')),
                "{args}"
            );
        }
    }
}

#[test]
fn an_act_names_what_it_does_and_to_what() {
    let args = |a: Act| serde_json::Value::Object(act(&a).args);
    assert_eq!(
        args(Act::Click(reference("e3"))),
        json!({"act": "click", "what": {"ref": "e3"}})
    );
    assert_eq!(
        args(Act::Check(reference("e3"), false)),
        json!({"act": "check", "what": {"ref": "e3", "on": false}})
    );
    assert_eq!(
        args(Act::Scroll(Scroll::By {
            on: None,
            pages: -0.5
        })),
        json!({"act": "scroll", "what": {"ref": null, "pages": -0.5}})
    );
    assert_eq!(
        args(Act::Drag {
            from: reference("e1"),
            to: reference("e2")
        }),
        json!({"act": "drag", "what": {"ref": "e1", "to": "e2"}})
    );
}

/// The page's world holds the record, so the page can put anything there: the limits are kept here too.
#[test]
fn a_record_is_cut_to_its_limits() {
    let lines: Vec<_> = (0..300)
        .map(|n| json!({"n": n, "level": "error", "text": format!("{n} {}", "é".repeat(600))}))
        .collect();
    let requests: Vec<_> = (0..300)
        .map(|n| json!({"n": n, "method": "GET", "url": format!("http://a/{n}"), "status": 200, "ms": 3}))
        .collect();
    let read = Recorded::read(&json!({"last": 300, "console": lines, "requests": requests}));
    assert_eq!((read.last, read.console.len()), (300, 200));
    assert_eq!(read.requests.len(), 200);
    assert!(read.console[0].text.starts_with("100 "));
    assert_eq!(read.requests[0].url, "http://a/100");
    assert_eq!(read.console[0].text.chars().count(), 500);
}

#[test]
fn a_record_keeps_to_its_lines_and_hides_secrets() {
    let read = Recorded::read(&json!({
        "last": 9,
        "console": [
            {"n": 1, "level": "error\n+ button", "text": "a\nconsole error: b"},
            "not a line",
        ],
        "requests": [
            {"n": 2, "method": "POST", "url": "http://a/login?token=abcdef0123456789", "status": 500, "ms": 12},
            {"n": 3, "method": "GET\nX", "url": "http://a/slow", "status": null},
            {"n": 4, "method": "GET", "url": "http://b/", "status": 0, "error": "Load failed", "ms": 1},
        ],
    }));
    let texts: Vec<_> = read.console.iter().map(Line::to_string).collect();
    assert_eq!(texts, ["log: a console error: b"]);
    let requests: Vec<_> = read.requests.iter().map(Request::to_string).collect();
    assert_eq!(
        requests,
        [
            "POST http://a/login?token=••• 500 (12 ms)",
            "GET X http://a/slow still going",
            "GET http://b/ failed: Load failed (1 ms)",
        ]
    );
    // Whatever the page answers with, something is read.
    assert_eq!(Recorded::read(&json!("nonsense")), Recorded::default());
}

#[test]
fn a_page_s_part_is_found_by_one_thing() {
    let by = |f: Find| serde_json::Value::Object(find(&f).args);
    assert_eq!(
        by(Find::Role {
            role: "button".into(),
            name: None
        }),
        json!({"by": "role", "what": "button", "name": null})
    );
    assert_eq!(
        by(Find::TestId("save".into())),
        json!({"by": "testid", "what": "save", "name": null})
    );
}
