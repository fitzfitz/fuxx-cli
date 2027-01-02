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
    assert_eq!(why.chars().count(), 160);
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

#[test]
fn only_a_click_looks_like_one() {
    let clicks =
        |act: Act| Cursor::default().for_act(&act).to(None, false).args["to"]["clicks"] == true;
    assert!(clicks(Act::Click(at("e1"))) && clicks(Act::Check(at("e1"), true)));
    assert!(clicks(Act::Select(at("e1"), "One".into())));
    assert!(!clicks(Act::Fill(at("e1"), "a".into())) && !clicks(Act::Hover(at("e1"))));
    assert!(!clicks(Act::Press("Enter".into())));
}

/// On a page it has touched nothing in yet, too: there as long as its agent uses it, and not a while.
#[test]
fn it_is_there_until_it_is_told_to_go() {
    let at = Cursor::place(&json!({ "ok": true, "glides": false, "at": [120, 40] }));
    assert_eq!(at, Some((120, 40)));
    assert_eq!(Cursor::place(&json!({ "ok": true })), None);
    let rests = Cursor::default().rests(at);
    assert_eq!(rests.args["at"]["at"], json!([120, 40]));
    assert!(Cursor::default().rests(None).args["at"]["at"].is_null());
    assert!(!include_str!("cursor.js").contains("STAYS"));
}
