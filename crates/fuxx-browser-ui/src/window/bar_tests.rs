use super::*;

fn nav(can_back: bool, can_forward: bool, loading: bool) -> Nav {
    Nav {
        can_back,
        can_forward,
        loading,
    }
}

#[test]
fn the_mark_is_the_64_px_logo() {
    // A PNG: its signature, then the IHDR chunk's width and height (big-endian) at bytes 16..24.
    assert_eq!(&MARK_PNG[..8], b"\x89PNG\r\n\x1a\n");
    let side = |at: usize| u32::from_be_bytes(MARK_PNG[at..at + 4].try_into().unwrap());
    assert_eq!((side(16), side(20)), (64, 64));
}

#[test]
fn buttons_follow_the_page() {
    assert_eq!(
        buttons(nav(false, false, false)),
        Buttons {
            back: false,
            forward: false,
            reload: ReloadButton::Reload
        }
    );
    assert_eq!(
        buttons(nav(true, false, false)),
        Buttons {
            back: true,
            forward: false,
            reload: ReloadButton::Reload
        }
    );
    assert_eq!(
        buttons(nav(true, true, true)),
        Buttons {
            back: true,
            forward: true,
            reload: ReloadButton::Stop
        }
    );
    assert_eq!(
        buttons(nav(false, true, true)),
        Buttons {
            back: false,
            forward: true,
            reload: ReloadButton::Stop
        }
    );
}

#[test]
fn the_field_shows_the_page_unless_it_is_being_edited() {
    let url = "http://127.0.0.1:3000/x";
    assert_eq!(field_text(url, None, false), Some(url.to_string()));
    // A page that came from a redirect or a link: the page's own address, not the asked one.
    assert_eq!(
        field_text(url, Some("http://127.0.0.1:3000/"), false),
        Some(url.to_string())
    );
    // The person's typing stays.
    assert_eq!(field_text(url, None, true), None);
    assert_eq!(field_text("", Some(url), true), None);
    // No page yet (or a blank one): what was asked for, if it never came (a failed load),
    // else nothing, so the placeholder shows.
    assert_eq!(field_text("", Some(url), false), Some(url.to_string()));
    assert_eq!(
        field_text("about:blank", Some(url), false),
        Some(url.to_string())
    );
    assert_eq!(field_text("", None, false), Some(String::new()));
    assert_eq!(field_text("about:blank", None, false), Some(String::new()));
}

#[test]
fn the_mark_comes_last_with_or_without_the_address_field() {
    assert_eq!(bar_items(true), [BACK, FORWARD, RELOAD, ADDRESS, MARK]);
    assert_eq!(bar_items(false), [BACK, FORWARD, RELOAD, MARK]);
}

#[test]
fn the_loading_line_shows_progress_only_while_loading() {
    assert_eq!(loading_line(false, 0.5, 1100.0), None);
    assert_eq!(loading_line(false, 1.0, 1100.0), None);
    assert_eq!(loading_line(true, 0.5, 1100.0), Some(550.0));
    assert_eq!(loading_line(true, 0.1, 1000.0), Some(100.0));
    // WebKit's estimate stays within 0 and 1; the line within the window anyway.
    assert_eq!(loading_line(true, 1.5, 1000.0), Some(1000.0));
    assert_eq!(loading_line(true, -0.5, 1000.0), Some(0.0));
}

#[test]
fn the_field_opens_only_what_agents_may() {
    assert_eq!(
        entered_address(" 127.0.0.1:8080/x "),
        Ok("http://127.0.0.1:8080/x".to_string())
    );
    assert_eq!(
        entered_address("example.com"),
        Ok("https://example.com".to_string())
    );
    for refused in [
        "javascript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,hi",
        "",
    ] {
        assert!(entered_address(refused).is_err(), "{refused}");
    }
}
