//! The bar follows the theme.

use super::*;

#[test]
fn the_bar_follows_the_theme_and_the_setting() {
    let dark = Theme::default();
    assert_eq!(
        bar_look(&dark, true),
        BarLook {
            dark: true,
            accent: dark.ui().accent,
            address_bar: true,
        }
    );
    let light = Theme {
        background: Rgb {
            r: 0xff,
            g: 0xff,
            b: 0xff,
        },
        foreground: Rgb { r: 0, g: 0, b: 0 },
        ..Theme::default()
    };
    assert_eq!(
        bar_look(&light, false),
        BarLook {
            dark: false,
            accent: light.ui().accent,
            address_bar: false,
        }
    );
}
