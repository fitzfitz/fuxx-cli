use super::*;

#[test]
fn a_usable_button_and_one_that_isn_t_are_told_apart_in_every_theme() {
    use fuxx_ui::theme::tokens::{MARK_MIN, contrast};
    use fuxx_ui::theme::{BUILTIN_THEMES, Theme, apply, builtin_theme};
    let mut themes = vec![("default".to_string(), Theme::default())];
    for name in BUILTIN_THEMES {
        let mut t = Theme::default();
        apply(
            &mut t,
            &fuxx_base::config::parse(builtin_theme(name).unwrap()),
        );
        themes.push((name.to_string(), t));
    }
    for (name, theme) in themes {
        let ui = theme.ui();
        let (on, off) = button_colors(&ui);
        let (c_on, c_off) = (contrast(on, ui.panel), contrast(off, ui.panel));
        assert!(c_on >= MARK_MIN, "{name}: usable {c_on}");
        assert!(c_on >= 1.8 * c_off, "{name}: usable {c_on} vs not {c_off}");
    }
}

#[test]
fn zoom_moves_one_step_and_stops_at_the_ends() {
    assert_eq!(zoomed(1.0, Zoom::In), 1.1);
    assert_eq!(zoomed(1.0, Zoom::Out), 0.9);
    assert_eq!(zoomed(0.75, Zoom::Out), 0.67);
    assert_eq!(zoomed(2.5, Zoom::Reset), 1.0);
    assert_eq!(zoomed(0.5, Zoom::Reset), 1.0);
    // The ends: no further.
    assert_eq!(zoomed(3.0, Zoom::In), 3.0);
    assert_eq!(zoomed(0.5, Zoom::Out), 0.5);
    // ⌘= from the smallest visits every step, in order, then stays on the largest.
    let mut at = 0.5;
    let mut seen = vec![at];
    for _ in 0..ZOOM_STEPS.len() {
        at = zoomed(at, Zoom::In);
        seen.push(at);
    }
    assert_eq!(seen[..ZOOM_STEPS.len()], ZOOM_STEPS);
    assert_eq!(seen[ZOOM_STEPS.len()], 3.0);
}

#[test]
fn a_zoom_between_steps_or_outside_them_comes_to_a_step() {
    // WebKit hands back its own rounding of a step: still that step.
    assert_eq!(zoomed(1.100_000_023_841_858, Zoom::In), 1.25);
    assert_eq!(zoomed(0.899_999_976_158_142, Zoom::Out), 0.8);
    // Between steps: the next step that way.
    assert_eq!(zoomed(1.05, Zoom::In), 1.1);
    assert_eq!(zoomed(1.05, Zoom::Out), 1.0);
    // Outside them: clamped to the ends.
    assert_eq!(zoomed(5.0, Zoom::In), 3.0);
    assert_eq!(zoomed(5.0, Zoom::Out), 3.0);
    assert_eq!(zoomed(0.1, Zoom::Out), 0.5);
    assert_eq!(zoomed(0.1, Zoom::In), 0.5);
    // Nonsense: back to actual size.
    assert_eq!(zoomed(f64::NAN, Zoom::In), 1.0);
    assert_eq!(zoomed(0.0, Zoom::Out), 0.5);
}

#[test]
fn a_browser_tab_is_titled_by_its_page_then_its_host() {
    assert_eq!(
        browser_tab_title("https://docs.rs/gpui", "gpui - Rust"),
        "gpui - Rust"
    );
    assert_eq!(
        browser_tab_title("http://localhost:3000/a?b", " "),
        "localhost:3000"
    );
    assert_eq!(browser_tab_title("", ""), BROWSER_TITLE);
    assert_eq!(browser_tab_title("about:blank", ""), BROWSER_TITLE);
}
