//! What the picker says, read; and its scripts' shape. That they work is the self-test's to show
//! (`fuxx __pane-browser-probe`).

use super::*;

fn button() -> Value {
    json!({
        "selector": "#save", "tag": "button", "role": "button", "name": "Save", "text": "Save",
        "html": "<button id=\"save\">Save</button>", "styles": [["color", "rgb(0, 0, 0)"]],
        "rect": { "x": 10.5, "y": 20, "width": 123, "height": 32 },
    })
}

fn said(kind: &str, target: &str, value: Value) -> Value {
    let mut pick = json!({ "url": "http://a.test/", "title": "A", "window": [800, 600] });
    pick[target] = value;
    json!({ "kind": kind, "pick": pick })
}

fn expected() -> Picked {
    Picked {
        url: "http://a.test/".into(),
        title: "A".into(),
        window: (800.0, 600.0),
        scroll: (0.0, 0.0),
        target: Target::Element(Box::new(Element {
            selector: "#save".into(),
            tag: "button".into(),
            role: "button".into(),
            name: "Save".into(),
            text: "Save".into(),
            html: "<button id=\"save\">Save</button>".into(),
            styles: vec![("color".into(), "rgb(0, 0, 0)".into())],
            rect: PageRect {
                x: 10.5,
                y: 20.0,
                width: 123.0,
                height: 32.0,
            },
            source: None,
        })),
    }
}

#[test]
fn each_thing_the_picker_says_is_read() {
    let read = |kind| parse(&said(kind, "element", button()));
    assert_eq!(read("selected"), Some(Said::Selected(expected())));
    assert_eq!(read("ask"), Some(Said::Ask(expected())));
    assert_eq!(read("comment"), Some(Said::Comment(expected())));
    assert_eq!(parse(&json!({ "kind": "cleared" })), Some(Said::Cleared));
    assert_eq!(parse(&json!({ "kind": "stopped" })), Some(Said::Stopped));
}

#[test]
fn a_box_is_read_with_the_elements_in_it() {
    let rect = json!({ "x": 0, "y": 0, "width": 50, "height": 40 });
    let area = json!({ "rect": rect, "inside": vec![button(); 9] });
    let Some(Said::Selected(picked)) = parse(&said("selected", "area", area)) else {
        panic!("a box isn't read");
    };
    let Target::Area { rect, inside } = picked.target else {
        panic!("not a box");
    };
    assert_eq!((rect.width, rect.height), (50.0, 40.0));
    assert_eq!(inside.len(), 8, "at most eight are listed");
}

#[test]
fn what_isn_t_the_picker_s_is_nothing() {
    let changed = |field: &str, value: Value| {
        let mut element = button();
        element[field] = value;
        parse(&said("selected", "element", element))
    };
    assert_eq!(parse(&said("sent", "element", button())), None);
    assert_eq!(parse(&json!({ "kind": "selected" })), None);
    assert_eq!(parse(&json!("selected")), None);
    assert_eq!(parse(&said("selected", "neither", button())), None);
    assert_eq!(changed("selector", json!("")), None);
    assert_eq!(changed("selector", json!(null)), None);
    // JSON has no infinity: what a page's becomes is `null`.
    let endless = json!({ "x": null, "y": 0, "width": 1, "height": 1 });
    assert_eq!(changed("rect", endless), None);
    let inside_out = json!({ "x": 0, "y": 0, "width": -1, "height": 1 });
    assert_eq!(changed("rect", inside_out), None);
    // One broken element spoils the box it is in.
    let rect = json!({ "x": 0, "y": 0, "width": 50, "height": 40 });
    let area = json!({ "rect": rect, "inside": [button(), {}] });
    assert_eq!(parse(&said("selected", "area", area)), None);
}

#[test]
fn a_page_s_endless_texts_are_cut() {
    let mut element = button();
    for field in ["selector", "name", "text", "html"] {
        element[field] = json!("é".repeat(100_000));
    }
    element["styles"] = json!(vec![["color", "red"]; 500]);
    let mut said = said("ask", "element", element);
    said["pick"]["url"] = json!("u".repeat(100_000));
    let Some(Said::Ask(picked)) = parse(&said) else {
        panic!("not read");
    };
    assert_eq!(picked.url.chars().count(), MAX_URL);
    let Target::Element(element) = picked.target else {
        panic!("not an element");
    };
    for text in [&element.selector, &element.name, &element.text] {
        assert_eq!(text.chars().count(), MAX_LINE);
    }
    assert_eq!(element.html.chars().count(), MAX_HTML);
    assert_eq!(element.styles.len(), MAX_STYLES);
}

#[test]
fn the_look_goes_in_as_an_argument_never_as_code() {
    let hostile = "\"); alert(1); (\"";
    let look = Look {
        ask: hostile.into(),
        agents: vec![(3, hostile.into())],
        to: Some(3),
        colors: Colors {
            accent: "1, 2, 3".into(),
            on_accent: String::new(),
            panel: String::new(),
            hover: String::new(),
            border: String::new(),
            text: String::new(),
            dim: String::new(),
        },
    };
    let args = look.args();
    assert_eq!(args["look"]["ask"], json!(hostile));
    assert_eq!(args["look"]["colors"]["accent"], json!("1, 2, 3"));
    assert_eq!(args["look"]["agents"], json!([[3, hostile]]));
    // What stage.js names `--on-accent`.
    assert!(args["look"]["colors"].get("on-accent").is_some());
    let guard = guard_js().trim_end();
    assert!(guard.contains("(() => {") && guard.ends_with("})()"));
    // `parse` knows each kind the script says.
    let script = start_js();
    for kind in ["selected", "cleared", "stopped", "ask", "comment", "card"] {
        assert!(script.contains(&format!("'{kind}'")), "{kind}");
    }
}

#[test]
fn a_source_in_short_and_put_on_its_element() {
    let source = |component: Option<&str>, file: Option<&str>, line| Source {
        component: component.map(String::from),
        file: file.map(PathBuf::from),
        line,
    };
    let card = source(Some("Card"), Some("src/ui/Card.tsx"), Some(8));
    assert_eq!(card.short(), "Card.tsx:8");
    assert_eq!(source(None, Some("a/B.vue"), None).short(), "B.vue");
    assert_eq!(source(Some("Card"), None, None).short(), "Card");
    let mut picked = expected();
    picked.set_sources(vec![Some(card.clone()), None]);
    let Target::Element(element) = picked.target else {
        panic!("not an element");
    };
    assert_eq!(element.source, Some(card), "one too many changes nothing");
}

#[test]
fn what_is_done_in_a_card_is_read() {
    let said = json!({ "kind": "card", "card": 5, "url": "http://a.test/#b", "does": "send-all", "number": 3, "intent": "question",
        "words": "é".repeat(20_000), "to": null });
    let Some(Said::Card(card)) = parse(&said) else {
        panic!("not read");
    };
    assert_eq!(
        (card.id, card.does, card.number, card.to),
        (5, Does::SendAll, Some(3), None)
    );
    assert_eq!(card.intent, crate::comments::Intent::Question);
    assert_eq!(card.words.chars().count(), 10_000);
    for (field, value) in [("does", "burn"), ("intent", "praise"), ("number", "3")] {
        let mut wrong = said.clone();
        wrong[field] = json!(value);
        assert_eq!(parse(&wrong), None, "{field}");
    }
    // `card.js` says each by its name.
    let script = kept_js();
    for does in ["add", "send", "send-all", "edit", "delete", "closed"] {
        assert!(script.contains(&format!("'{does}'")), "{does}");
    }
}

/// Letters taller than their line reach out of their element, and an edge says what it is against.
#[test]
fn an_element_s_picture_has_a_little_around_it_and_a_box_s_is_the_box() {
    let rect = PageRect {
        x: 30.0,
        y: 4.0,
        width: 100.0,
        height: 20.0,
    };
    let element = Target::Element(Box::new(Element {
        rect,
        ..Element::default()
    }));
    let pictured = element.pictured();
    assert_eq!((pictured.x, pictured.y), (22.0, -4.0));
    assert_eq!((pictured.width, pictured.height), (116.0, 36.0));
    let area = Target::Area {
        rect,
        inside: vec![],
    };
    assert_eq!(area.pictured(), rect);
}

#[test]
fn a_part_of_the_page_is_cut_to_the_view() {
    let part = |x, y, width, height, zoom| {
        let rect = PageRect {
            x,
            y,
            width,
            height,
        };
        rect.on_screen(zoom, 800.0, 600.0)
            .map(|r| (r.x, r.y, r.width, r.height))
    };
    assert_eq!(
        part(10.0, 20.0, 30.0, 40.0, 1.0),
        Some((10.0, 20.0, 30.0, 40.0))
    );
    // Zoomed, a CSS pixel is that many points; parts of a point are taken whole.
    assert_eq!(
        part(10.0, 20.0, 30.0, 40.0, 1.5),
        Some((15.0, 30.0, 45.0, 60.0))
    );
    assert_eq!(
        part(0.4, 0.4, 10.0, 10.0, 1.0),
        Some((0.0, 0.0, 11.0, 11.0))
    );
    // What runs off an edge is left out; all of it off the view is no part.
    assert_eq!(
        part(-20.0, 590.0, 100.0, 50.0, 1.0),
        Some((0.0, 590.0, 80.0, 10.0))
    );
    assert_eq!(part(-20.0, 0.0, 20.0, 50.0, 1.0), None);
    assert_eq!(part(0.0, 700.0, 20.0, 50.0, 1.0), None);
    assert_eq!(part(5.0, 5.0, 0.0, 0.0, 1.0), None);
    assert_eq!(part(f64::NAN, 5.0, 10.0, 10.0, 1.0), None);
}

#[test]
fn a_page_that_is_left_stops_the_picking() {
    assert_eq!(parse(&left()), Some(Said::Stopped));
}
