use super::*;

fn at(r: &str) -> Ref {
    r.parse().unwrap()
}

#[test]
fn an_agent_s_words_are_one_short_line_and_only_an_argument() {
    let say = |why: &str| {
        let why = Some(why.to_string());
        Cursor {
            why,
            ..Cursor::default()
        }
        .to(Some(&at("e1")), false)
    };
    let long = say(&format!("Signing in\n`${{alert(1)}}` {}", "x".repeat(200)));
    let why = long.args["to"]["why"].as_str().unwrap();
    assert_eq!(why.chars().count(), 80);
    assert!(
        why.starts_with("Signing in `${alert(1)}` x") && why.ends_with('…'),
        "{why}"
    );
    assert_eq!(long.body, say("Signing in").body);
}

#[test]
fn it_goes_to_all_an_act_touches() {
    let (one, two) = (at("e1"), at("e2"));
    let drag = Act::Drag {
        from: one.clone(),
        to: two.clone(),
    };
    assert_eq!(drag.touches(), [Some(&one), Some(&two)]);
    assert_eq!(Act::Press("Enter".into()).touches(), [None]);
    let page = Act::Scroll(Scroll::By {
        on: None,
        pages: 1.0,
    });
    assert_eq!(page.touches(), []);
}

/// The page glides as long as fuxx waits for it.
#[test]
fn the_script_glides_as_long_as_fuxx_waits() {
    let line = format!("const GLIDE = {};", GLIDE.as_millis());
    assert!(include_str!("cursor.js").contains(&line));
}
