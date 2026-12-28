//! When a page failed, and when it has settled.

use super::*;

#[test]
fn a_part_of_the_page_is_cut_to_the_view() {
    let view = NSSize::new(800.0, 600.0);
    let part = |x, y, width, height, zoom| {
        let rect = PageRect {
            x,
            y,
            width,
            height,
        };
        on_screen(rect, zoom, view).map(|r| (r.origin.x, r.origin.y, r.size.width, r.size.height))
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
fn a_load_that_never_left_the_blank_page_failed() {
    let url = "http://localhost:3000/";
    let failed = Some(format!("the page failed to load: {url}"));
    assert_eq!(load_error(Some(url), "", false, None), failed);
    assert_eq!(load_error(Some(url), "about:blank", false, None), failed);
    // Still loading, or nothing asked for yet: no verdict.
    assert_eq!(load_error(Some(url), "", true, None), None);
    assert_eq!(load_error(None, "", false, None), None);
    // A page arrived (even after a redirect elsewhere).
    assert_eq!(
        load_error(Some(url), "http://localhost:3000/login", false, None),
        None
    );
}

#[test]
fn a_failed_navigation_gives_its_reason() {
    let url = "http://localhost:3000/";
    let refused = Some("Could not connect to the server.");
    let failed = Some("the page failed to load: Could not connect to the server.".to_string());
    // The old page is still showing: only WebKit's reason tells.
    assert_eq!(
        load_error(Some(url), "https://example.com/", false, refused),
        failed
    );
    assert_eq!(load_error(Some(url), "", false, refused), failed);
    // Not while something is still loading (a redirect or the next try).
    assert_eq!(
        load_error(Some(url), "https://example.com/", true, refused),
        None
    );
}
