use super::*;
use gpui::{point, px, size};

fn bounds(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(w), px(h)))
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

#[test]
fn the_top_is_measured_from_the_bottom() {
    // 80 from the top of a 600-high window, 300 high: its bottom edge is 220 up from the
    // window's bottom.
    assert_eq!(
        native_frame(bounds(100.0, 80.0, 400.0, 300.0), px(600.0)),
        rect(100.0, 220.0, 400.0, 300.0)
    );
}

#[test]
fn an_element_at_the_corners() {
    // The top-left corner: AppKit's top edge is the window's height.
    assert_eq!(
        native_frame(bounds(0.0, 0.0, 200.0, 100.0), px(600.0)),
        rect(0.0, 500.0, 200.0, 100.0)
    );
    // The bottom-left corner is AppKit's origin.
    assert_eq!(
        native_frame(bounds(0.0, 500.0, 200.0, 100.0), px(600.0)),
        rect(0.0, 0.0, 200.0, 100.0)
    );
    // The whole window.
    assert_eq!(
        native_frame(bounds(0.0, 0.0, 800.0, 600.0), px(600.0)),
        rect(0.0, 0.0, 800.0, 600.0)
    );
}

#[test]
fn the_same_element_moves_when_the_window_grows() {
    // A window 100 taller: the element keeps its distance from the top, so AppKit's y grows.
    let element = bounds(60.0, 120.0, 520.0, 260.0);
    assert_eq!(
        native_frame(element, px(600.0)),
        rect(60.0, 220.0, 520.0, 260.0)
    );
    assert_eq!(
        native_frame(element, px(700.0)),
        rect(60.0, 320.0, 520.0, 260.0)
    );
}

#[test]
fn only_control_tab_goes_to_fuxx() {
    let ctrl = NSEventModifierFlags::Control;
    let shift = NSEventModifierFlags::Shift;
    assert!(is_ctrl_tab(ctrl, KEY_TAB));
    assert!(is_ctrl_tab(ctrl | shift, KEY_TAB));
    assert!(!is_ctrl_tab(NSEventModifierFlags::empty(), KEY_TAB));
    assert!(!is_ctrl_tab(shift, KEY_TAB));
    assert!(!is_ctrl_tab(ctrl | NSEventModifierFlags::Command, KEY_TAB));
    assert!(!is_ctrl_tab(ctrl | NSEventModifierFlags::Option, KEY_TAB));
    assert!(!is_ctrl_tab(ctrl, 0x00));
}

#[test]
fn fractions_of_a_point_are_kept() {
    // GPUI lays out in fractional points; AppKit takes them as they are (a Retina display
    // shows half points), so nothing is rounded.
    assert_eq!(
        native_frame(bounds(10.5, 20.25, 300.5, 150.75), px(601.5)),
        rect(10.5, 430.5, 300.5, 150.75)
    );
}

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
        Overlays {
            rename: true,
            ..none
        },
        Overlays {
            host_picker: true,
            ..none
        },
        Overlays {
            address_box: true,
            ..none
        },
        Overlays {
            palette: true,
            ..none
        },
        Overlays {
            branch_switcher: true,
            ..none
        },
        Overlays {
            row_menu: true,
            ..none
        },
        Overlays {
            tab_menu: true,
            ..none
        },
        Overlays {
            new_tab_menu: true,
            ..none
        },
        Overlays {
            context_menu: true,
            ..none
        },
        Overlays {
            new_menu: true,
            ..none
        },
        Overlays {
            suggestions: true,
            ..none
        },
        Overlays {
            notifications: true,
            ..none
        },
        Overlays { help: true, ..none },
        Overlays {
            welcome: true,
            ..none
        },
        Overlays {
            preferences: true,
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
