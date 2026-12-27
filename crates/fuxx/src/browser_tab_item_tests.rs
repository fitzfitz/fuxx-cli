use super::*;

/// A browser tab pops out, takes the palette's page rows, and leaves the right sidebar on what it followed.
#[test]
fn a_browser_tab_pops_out_and_keeps_what_was_followed() {
    let f = browser_facts(None);
    assert_eq!(f.scope, crate::palette_items::Focused::Browser);
    assert_eq!(f.follow, crate::right_sidebar::Follow::Keep);
    assert!(f.pops_out && !f.attachable);
    assert_eq!(f.classic, None);
    assert_eq!(f.mark, None);
}
