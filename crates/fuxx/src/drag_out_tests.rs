use super::*;
use gpui::{point, px};

#[test]
fn web_and_mail_links_drag_as_addresses() {
    let cwd = Path::new("/w/my-app");
    assert_eq!(
        drag_out_of(cwd, "https://x.dev/a"),
        Some(DragOut::Url("https://x.dev/a".into()))
    );
    assert_eq!(
        drag_out_of(cwd, "mailto:a@b.c"),
        Some(DragOut::Url("mailto:a@b.c".into()))
    );
}

#[test]
fn only_a_file_on_disk_drags_as_a_file() {
    let dir = fuxx_base::test_temp::dir("drag-out");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let file = dir.join("src/api.rs");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    assert_eq!(drag_out_of(&dir, "src/api.rs"), Some(DragOut::File(file)));
    assert_eq!(drag_out_of(&dir, "src/gone.rs"), None, "not on disk");
    assert_eq!(drag_out_of(&dir, "src"), None, "a folder");
    assert_eq!(drag_out_of(&dir, "#setup"), None, "a heading");
    assert_eq!(drag_out_of(&dir, "ftp://x.dev"), None, "another scheme");
}

fn link() -> Option<String> {
    Some("https://x.dev/pr/12".into())
}

/// The review's Important 1 and minor 7: a press on a link drags it once past the slop;
/// within it, the move is the link's (no selection starts on it).
#[test]
fn a_held_press_drags_its_link_once() {
    let mut p = LinkPress::default();
    p.press(link(), point(px(10.), px(10.)));
    assert_eq!(p.moved(point(px(12.), px(10.)), true), Moved::Held);
    assert_eq!(
        p.moved(point(px(15.), px(10.)), true),
        Moved::Drag("https://x.dev/pr/12".into(), point(px(10.), px(10.)))
    );
    assert_eq!(
        p.moved(point(px(30.), px(10.)), true),
        Moved::NotLink,
        "once"
    );
}

#[test]
fn a_press_off_a_link_or_let_go_is_nothing() {
    let mut p = LinkPress::default();
    p.press(None, point(px(10.), px(10.)));
    assert_eq!(p.moved(point(px(40.), px(10.)), true), Moved::NotLink);
    p.press(link(), point(px(10.), px(10.)));
    assert_eq!(
        p.moved(point(px(40.), px(10.)), false),
        Moved::NotLink,
        "button up"
    );
    assert_eq!(
        p.moved(point(px(40.), px(10.)), true),
        Moved::NotLink,
        "forgotten"
    );
}

/// Minor 7: a mouse-up forgets the press, so a later drag elsewhere (the box) never drags
/// that link out.
#[test]
fn a_release_forgets_the_press() {
    let mut p = LinkPress::default();
    p.press(link(), point(px(10.), px(10.)));
    p.released();
    assert_eq!(p.moved(point(px(40.), px(10.)), true), Moved::NotLink);
}

/// Important 1: the drag ends with a made-up mouse-up on the link (GPUI never saw the real
/// one); the click it makes is swallowed, once, and a new press ends the swallowing.
#[test]
fn the_click_after_a_drag_out_is_swallowed_once() {
    let mut p = LinkPress::default();
    assert!(p.click(), "a plain click opens");
    p.dragged_out();
    assert!(!p.click(), "the drag's own mouse-up");
    assert!(p.click(), "then clicks open again");
    p.dragged_out();
    p.press(link(), point(px(1.), px(1.)));
    assert!(p.click(), "a new press: no stale swallowing");
}

#[test]
fn a_drag_needs_the_slop() {
    let from = point(px(100.), px(100.));
    assert!(!drags(from, point(px(103.), px(100.))), "3 pt: a click");
    assert!(drags(from, point(px(104.), px(100.))), "4 pt across");
    assert!(drags(from, point(px(100.), px(96.))), "4 pt up");
    assert!(!drags(from, point(px(103.), px(103.))), "3 pt each way");
}
