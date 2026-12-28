//! Which part of the view a picture is of.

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
