//! A placeholder in its cells.

/// A placeholder in `cols` cells: whole when it fits, else cut with "…" in the last cell;
/// nothing when there's no room.
#[test]
fn a_placeholder_fits_its_cells_with_an_ellipsis() {
    use super::fit_words;
    assert_eq!(fit_words("Type a command", 20), "Type a command");
    assert_eq!(fit_words("Type a command", 14), "Type a command");
    assert_eq!(fit_words("Type a command", 8), "Type a \u{2026}");
    assert_eq!(fit_words("Ask éé", 5), "Ask \u{2026}");
    assert_eq!(fit_words("Type", 1), "\u{2026}");
    assert_eq!(fit_words("Type", 0), "");
}

#[test]
fn the_tab_step_svgs_are_the_steps_radius() {
    use crate::icons::{Icon, view_box};
    for i in [Icon::TabStepFill, Icon::TabStepEdge] {
        assert_eq!(
            view_box(i),
            (
                0.0,
                0.0,
                crate::components::folder_tab::TAB_STEP,
                crate::components::folder_tab::TAB_STEP
            ),
            "{i:?}"
        );
    }
}
