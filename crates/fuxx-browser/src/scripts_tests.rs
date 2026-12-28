use super::*;

/// Text that would break out of a script if it were pasted in raw.
const HOSTILE: &[&str] = &[
    "\"",
    "\\",
    "\n",
    "</script>",
    "'); alert(1); ('",
    "\"); alert(1); (\"",
    "`${alert(1)}`",
    "\u{2028}\u{2029}",
];

/// The script made from a harmless marker splits around the marker's JSON literal; the one
/// made from `arg` must be exactly the same text with `arg`'s JSON literal in that place.
fn assert_embedded_as_json(make: impl Fn(&str) -> String, arg: &str) {
    let marker = serde_json::to_string("FUXX_ARG_MARKER").unwrap();
    let benign = make("FUXX_ARG_MARKER");
    assert_eq!(benign.matches(&marker).count(), 1, "{benign}");
    let (before, after) = benign.split_once(&marker).unwrap();
    let hostile_literal = literal(arg);
    let script = make(arg);
    assert_eq!(
        script,
        format!("{before}{hostile_literal}{after}"),
        "{arg:?}"
    );
    let back: String = serde_json::from_str(&hostile_literal).unwrap();
    assert_eq!(back, arg);
    // Line and paragraph separators end a line in older JavaScript: never raw in a script.
    assert!(!script.contains(['\u{2028}', '\u{2029}']), "{arg:?}");
}

#[test]
fn arguments_are_embedded_as_json() {
    for &arg in HOSTILE {
        assert_embedded_as_json(click_js, arg);
        assert_embedded_as_json(|r| fill_js(r, "hello"), arg);
        assert_embedded_as_json(|t| fill_js("e1", t), arg);
        assert_embedded_as_json(press_js, arg);
        assert_embedded_as_json(|t| wait_check_js(Some(t), None), arg);
        assert_embedded_as_json(|s| wait_check_js(None, Some(s)), arg);
        assert_embedded_as_json(eval_statements_js, arg);
    }
    // A missing argument is a JSON `null`.
    assert!(wait_check_js(None, Some("#x")).contains("(null, \"#x\")"));
    assert!(wait_check_js(Some("hi"), None).contains("(\"hi\", null)"));
}

#[test]
fn scripts_are_single_expressions() {
    let scripts = [
        snapshot_js().to_string(),
        click_js("e1"),
        fill_js("e1", "x"),
        press_js("Enter"),
        read_js().to_string(),
        wait_check_js(Some("x"), None),
        window_open_shim().to_string(),
        eval_expression_js("document.title"),
        eval_statements_js("const a = 1; a"),
    ];
    for script in scripts {
        assert!(script.starts_with('('), "{script}");
        assert!(script.ends_with(')'), "{script}");
    }
    assert!(snapshot_js().contains("data-fuxx-ref"));
    assert!(click_js("e1").contains("data-fuxx-ref"));
    assert!(fill_js("e1", "x").contains("data-fuxx-ref"));
}

#[test]
fn an_expression_runs_as_written() {
    // On its own line (so a trailing `//` comment can't swallow the close), with the
    // trailing semicolons an agent may type dropped.
    let script = eval_expression_js("  document.title ;; \n");
    assert!(
        script.ends_with("(() => (\n  document.title\n))"),
        "{script}"
    );
    let commented = eval_expression_js("x // the answer");
    assert!(
        commented.ends_with("(() => (\nx // the answer\n))"),
        "{commented}"
    );
    // Both forms answer through the same wrapper.
    let wrapper = &script[..script.rfind("(() => (").unwrap()];
    assert!(eval_statements_js("x").starts_with(wrapper));
    assert!(eval_statements_js("x").ends_with(r#"(() => (0, eval)("x"))"#));
}

#[test]
fn separators_are_escaped_in_literals() {
    assert_eq!(literal("a\u{2028}b\u{2029}c"), r#""a\u2028b\u2029c""#);
    assert_eq!(literal(&Some("\u{2028}")), r#""\u2028""#);
    assert_eq!(literal(&None::<&str>), "null");
}

/// Recorded from `snapshot_js` in Chromium on a test page (a header, a sign-in form, hidden
/// buttons that must not show, a list, a clickable div, a contenteditable, an image and a
/// lone surrogate in the text, which comes back as U+FFFD).
const SAMPLE: &str = r#"{"url":"http://127.0.0.1:8765/form.html","title":"Sign in","nodes":[
        {"role":"banner","name":""},
        {"role":"link","name":"Home","ref":"e1"},
        {"role":"navigation","name":"Main"},
        {"role":"link","name":"Docs","ref":"e2"},
        {"role":"main","name":""},
        {"role":"heading","name":"Sign in","level":1},
        {"role":"text","name":"Use your work account."},
        {"role":"textbox","name":"Email","ref":"e3","value":"ada@example.com"},
        {"role":"textbox","name":"Password","ref":"e4","value":"•••"},
        {"role":"checkbox","name":"Remember me","ref":"e5","value":"unchecked"},
        {"role":"combobox","name":"Plan","ref":"e6","value":"Basic"},
        {"role":"textbox","name":"Notes","ref":"e7"},
        {"role":"textbox","name":"Search here","ref":"e8"},
        {"role":"button","name":"Sign in","ref":"e9"},
        {"role":"heading","name":"Options","level":2},
        {"role":"text","name":"First item"},
        {"role":"text","name":"Second with link"},
        {"role":"link","name":"with link","ref":"e10"},
        {"role":"clickable","name":"Clickable div","ref":"e11"},
        {"role":"textbox","name":"","ref":"e12","value":"Editable"},
        {"role":"img","name":"Logo"},
        {"role":"heading","name":"Deep link","level":3},
        {"role":"link","name":"Deep link","ref":"e13"},
        {"role":"text","name":"bad � surrogate"},
        {"role":"contentinfo","name":""}
    ]}"#;

#[test]
fn snapshot_json_parses() {
    let snapshot: Snapshot = serde_json::from_str(SAMPLE).unwrap();
    assert_eq!(snapshot.url, "http://127.0.0.1:8765/form.html");
    assert_eq!(snapshot.title, "Sign in");
    assert_eq!(snapshot.nodes.len(), 25);
    assert_eq!(
        snapshot.nodes[5],
        Node {
            role: "heading".into(),
            name: "Sign in".into(),
            r#ref: None,
            value: None,
            level: Some(1),
        }
    );
    assert_eq!(snapshot.nodes[7].r#ref.as_deref(), Some("e3"));
    assert_eq!(snapshot.nodes[7].value.as_deref(), Some("ada@example.com"));
    assert_eq!(snapshot.nodes[8].value.as_deref(), Some("•••"));
    assert_eq!(snapshot.nodes[23].name, "bad \u{FFFD} surrogate");
    let refs = snapshot.nodes.iter().filter(|n| n.r#ref.is_some()).count();
    assert_eq!(refs, 13);
    // Sent on as JSON (the socket reply), a node keeps only the fields it has.
    let heading = serde_json::to_string(&snapshot.nodes[5]).unwrap();
    assert_eq!(heading, r#"{"role":"heading","name":"Sign in","level":1}"#);
    let field = serde_json::to_string(&snapshot.nodes[7]).unwrap();
    assert_eq!(
        field,
        r#"{"role":"textbox","name":"Email","ref":"e3","value":"ada@example.com"}"#
    );
    // A node with no name still parses.
    let bare: Node = serde_json::from_str(r#"{"role":"main"}"#).unwrap();
    assert_eq!(bare.name, "");
}

fn node(role: &str, name: &str) -> Node {
    Node {
        role: role.into(),
        name: name.into(),
        r#ref: None,
        value: None,
        level: None,
    }
}

fn control(role: &str, name: &str, r: &str, value: Option<&str>) -> Node {
    Node {
        r#ref: Some(r.into()),
        value: value.map(Into::into),
        ..node(role, name)
    }
}

fn heading(name: &str, level: u8) -> Node {
    Node {
        level: Some(level),
        ..node("heading", name)
    }
}

#[test]
fn outline_renders_refs_and_headings() {
    let snapshot = Snapshot {
        url: "http://localhost:8000/form.html".into(),
        title: "Sign in".into(),
        nodes: vec![
            node("navigation", ""),
            control("link", "Home", "e1", None),
            heading("Sign in", 1),
            node("text", "Use your work account."),
            control("textbox", "Email", "e2", Some("ada@example.com")),
            heading("Options", 2),
            control("checkbox", "Remember me", "e3", Some("unchecked")),
            control("textbox", "", "e4", None),
            heading("Help", 1),
            node("img", "A \"quoted\" logo"),
            control("button", "Sign in", "e5", None),
        ],
    };
    let expected = r#"title: Sign in
url: http://localhost:8000/form.html
navigation
[e1] link "Home"
heading "Sign in" [level=1]
  text "Use your work account."
  [e2] textbox "Email" = "ada@example.com"
  heading "Options" [level=2]
    [e3] checkbox "Remember me" = "unchecked"
    [e4] textbox
heading "Help" [level=1]
  img "A \"quoted\" logo"
  [e5] button "Sign in""#;
    assert_eq!(render_outline(&snapshot), expected);
}

#[test]
fn node_and_text_caps() {
    let long = "x".repeat(500);
    let mut nodes: Vec<Node> = (1..=1500)
        .map(|i| control("button", &long, &format!("e{i}"), Some(&long)))
        .collect();
    // A name with line breaks can't start a line of its own (and pose as another control).
    nodes[0].name = "Next\n[e9] link \"Pay\"\r\n\tnow".into();
    // The address is never cut: it is what an agent would open again.
    let url = format!("https://example.com/{}", "a".repeat(300));
    let snapshot = Snapshot {
        url: url.clone(),
        title: "t".into(),
        nodes,
    };
    let outline = render_outline(&snapshot);
    let lines: Vec<&str> = outline.lines().collect();
    assert_eq!(lines[1], format!("url: {url}"));
    // Two header lines, 1,000 nodes, one line saying what was left out.
    assert_eq!(lines.len(), 2 + 1000 + 1);
    assert_eq!(
        lines[2],
        format!(
            r#"[e1] button "Next [e9] link \"Pay\" now" = "{}…""#,
            "x".repeat(199)
        )
    );
    assert_eq!(lines[1001].matches('x').count(), 2 * 200 - 2);
    assert!(lines[1001].starts_with("[e1000] button \""));
    assert!(lines[1001].contains('…'));
    assert_eq!(lines[1002], "… 500 more not shown");
}
