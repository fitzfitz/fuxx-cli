use super::*;

fn showing(tab_shown: bool, overlay_open: bool, dragging: bool) -> Showing {
    Showing {
        tab_shown,
        overlay_open,
        dragging,
    }
}

#[test]
fn the_page_shows_only_on_screen_with_nothing_over_it_and_nothing_dragged() {
    assert!(!page_hidden(showing(true, false, false)));
    // Its tab isn't the active tab of a pane on screen (another tab, another workspace).
    assert!(page_hidden(showing(false, false, false)));
    // An overlay is open: it would be drawn under the page, and the page would take its
    // clicks.
    assert!(page_hidden(showing(true, true, false)));
    // A divider, the sidebar's edge or a row is dragged (or the sidebar slides over it).
    assert!(page_hidden(showing(true, false, true)));
    assert!(page_hidden(showing(false, true, true)));
}

#[test]
fn every_overlay_hides_the_page() {
    let none = Overlays::default();
    assert!(!none.any());
    let each = [
        Overlays { open: true, ..none },
        Overlays {
            new_menu: true,
            ..none
        },
        Overlays {
            suggestions: true,
            ..none
        },
    ];
    for overlays in each {
        assert!(overlays.any(), "{overlays:?}");
        assert!(page_hidden(Showing {
            tab_shown: true,
            overlay_open: overlays.any(),
            dragging: false,
        }));
    }
}
