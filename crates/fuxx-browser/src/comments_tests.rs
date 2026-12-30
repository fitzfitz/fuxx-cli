//! Comments kept and as they are sent.

use super::*;

fn part(name: &str) -> PagePart {
    PagePart {
        label: format!("{name} · a.test"),
        text: format!("From the page http://a.test/.\nElement: #{name} (button)"),
        png: Some(name.as_bytes().to_vec()),
    }
}

fn add(comments: &mut Comments, page: &str, words: &str) -> Result<u32, Full> {
    comments.add(
        page,
        Intent::Fix,
        words.into(),
        part("save"),
        Place::At("#save".into()),
    )
}

fn numbers(comments: &Comments, page: &str) -> Vec<u32> {
    comments.on(page).iter().map(|c| c.number).collect()
}

#[test]
fn a_page_keeps_twenty() {
    let mut comments = Comments::default();
    for n in 1..=20 {
        assert_eq!(add(&mut comments, "a", "x"), Ok(n));
    }
    assert_eq!(add(&mut comments, "a", "x"), Err(Full));
    assert_eq!(comments.on("a").len(), 20);
    assert_eq!(add(&mut comments, "b", "x"), Ok(1), "another page has room");
    assert_eq!(Full.to_string(), "20 comments is the most a page keeps");
}

#[test]
fn a_number_is_used_once() {
    let mut comments = Comments::default();
    for _ in 0..3 {
        add(&mut comments, "a", "x").expect("room");
    }
    assert!(comments.remove("a", 3) && comments.remove("a", 1));
    assert!(!comments.remove("a", 1), "it is gone");
    assert_eq!(add(&mut comments, "a", "x"), Ok(4));
    assert_eq!(numbers(&comments, "a"), [2, 4]);
}

#[test]
fn two_pages_stay_apart() {
    let mut comments = Comments::default();
    add(&mut comments, "a", "one").expect("room");
    add(&mut comments, "b", "two").expect("room");
    assert!(comments.edit("a", 1, Intent::Question, "why?".into()));
    assert!(!comments.edit("a", 2, Intent::Fix, "no such".into()));
    let of = |page| {
        let c = &comments.on(page)[0];
        (c.intent, c.words.as_str())
    };
    assert_eq!(of("a"), (Intent::Question, "why?"));
    assert_eq!(of("b"), (Intent::Fix, "two"));
    assert!(comments.on("c").is_empty());
}

#[test]
fn a_page_is_its_address_without_the_place_in_it() {
    for (url, page) in [
        ("http://a.test/b?c=1#top", "http://a.test/b?c=1"),
        ("http://a.test/b?c=1", "http://a.test/b?c=1"),
        ("http://a.test/b#", "http://a.test/b"),
        // A route of the page's own.
        ("http://a.test/#/users", "http://a.test/#/users"),
        ("http://a.test/#!users", "http://a.test/#!users"),
        // A page on disk is its file: an agent opens it again as `?v=2` (2026-12-30).
        ("file:///x/a.html?v=2#top", "file:///x/a.html"),
        ("file:///x/a.html?v=2", "file:///x/a.html"),
        ("file:///x/a.html?v=2#/users", "file:///x/a.html#/users"),
    ] {
        assert_eq!(page_key(url), page);
    }
}

fn comment(intent: Intent, words: &str, name: &str) -> Comment {
    Comment {
        number: 7,
        intent,
        words: words.into(),
        part: part(name),
        place: Place::At(String::new()),
    }
}

#[test]
fn one_comment_is_your_words_and_its_part() {
    let one = comment(Intent::Change, " make it blue\n", "save");
    let (text, parts) = message(&[&one]);
    assert_eq!(text, "Change: make it blue");
    assert_eq!(parts, [part("save")]);
    // An approval needs no words.
    let fine = comment(Intent::Approve, "", "save");
    assert_eq!(message(&[&fine]).0, "Approve");
}

#[test]
fn three_comments_are_numbered_with_their_parts() {
    let all = [
        comment(Intent::Fix, "too low\nand too small", "save"),
        comment(Intent::Question, "why two?", "row"),
        comment(Intent::Approve, "", "card"),
    ];
    let (text, parts) = message(&all.iter().collect::<Vec<_>>());
    let parts: Vec<String> = parts
        .iter()
        .map(|p| format!("[{}] {}\n{}", p.label, p.png.is_some(), p.text))
        .collect();
    insta::assert_snapshot!(format!("{text}\n---\n{}", parts.join("\n---\n")));
}

#[test]
fn a_box_is_kept_from_the_page_s_top() {
    let rect = PageRect {
        x: 10.0,
        y: 20.0,
        width: 5.0,
        height: 6.0,
    };
    let picked = Picked {
        url: "http://a.test/".into(),
        title: String::new(),
        window: (800.0, 600.0),
        scroll: (0.0, 300.0),
        target: Target::Area {
            rect,
            inside: vec![],
        },
    };
    let kept = PageRect { y: 320.0, ..rect };
    assert_eq!(Place::of(&picked), Place::Area(kept));
}

#[test]
fn a_listed_one_s_page_has_no_secret() {
    let listed = Listed::of(
        &comment(Intent::Fix, "a", "b"),
        "http://a.test/x?token=abc&page=2",
    );
    assert_eq!(listed.page, "http://a.test/x?token=•••&page=2");
}
