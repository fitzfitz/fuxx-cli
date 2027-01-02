use super::*;
use crate::pick::{Said, guard_js, hide_js, parse};

#[test]
fn a_held_page_says_who_works() {
    let held = Held {
        mark: Mark::letters("C", 0),
        name: "Claude".into(),
        works: true,
        moves: false,
        few: true,
    };
    let script = held.script(Some((120, 40)));
    let how = &script.args["how"];
    assert_eq!(how["words"], "Claude is working…");
    assert_eq!(how["locked"], "Locked. Take over to use the page");
    assert_eq!(
        (&how["works"], &how["moves"], &how["few"]),
        (&true.into(), &false.into(), &true.into())
    );
    assert_eq!(how["mark"]["letters"], "C");
    assert_eq!(how["at"], json!([120, 40]));
    assert!(script.body.contains("globalThis.fuxxHold = {"));
}

/// A page with Trusted Types, or one that lets no picture in, draws it all the same.
#[test]
fn nothing_is_drawn_from_text_or_a_picture() {
    let body = super::super::outline().body;
    for how in [
        "innerHTML",
        "insertAdjacentHTML",
        "DOMParser",
        "<img",
        "createElement('img'",
        "<svg",
    ] {
        assert!(!body.contains(how), "{how}");
    }
}

#[test]
fn the_scripts_and_fuxx_agree() {
    assert!(hide_js(true).contains("globalThis.fuxxHold"));
    assert!(guard_js().contains("guard.lock(event)"));
    assert!(include_str!("hold.js").contains("kind: 'locked'"));
    assert_eq!(parse(&json!({ "kind": "locked" })), Some(Said::Locked));
}
