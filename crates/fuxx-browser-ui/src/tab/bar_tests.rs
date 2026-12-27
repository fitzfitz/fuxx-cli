//! The bar's buttons in every theme.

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
