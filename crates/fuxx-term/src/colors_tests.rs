use super::*;

const fn hex(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

use crate::term_colors::TermColors;
use alacritty_terminal::vte::ansi::NamedColor;

#[test]
fn palette_and_cube_and_gray_ramp() {
    assert_eq!(indexed_rgb(1, &TermColors::default()), hex(0xcc6666));
    assert_eq!(
        indexed_rgb(196, &TermColors::default()),
        Rgb { r: 255, g: 0, b: 0 }
    );
    assert_eq!(
        indexed_rgb(231, &TermColors::default()),
        Rgb {
            r: 255,
            g: 255,
            b: 255
        }
    );
    assert_eq!(
        indexed_rgb(232, &TermColors::default()),
        Rgb { r: 8, g: 8, b: 8 }
    );
    assert_eq!(
        indexed_rgb(255, &TermColors::default()),
        Rgb {
            r: 238,
            g: 238,
            b: 238
        }
    );
}

#[test]
fn named_defaults() {
    let none = Colors::default();
    let t = TermColors::default();
    assert_eq!(
        resolve(Color::Named(NamedColor::Foreground), &none, &t),
        t.foreground
    );
    assert_eq!(
        resolve(Color::Named(NamedColor::Background), &none, &t),
        t.background
    );
    assert_eq!(
        resolve(Color::Named(NamedColor::Red), &none, &t),
        hex(0xcc6666)
    );
}

#[test]
fn spec_colors_pass_through_and_overrides_win() {
    let mut colors = Colors::default();
    let pink = Rgb { r: 1, g: 2, b: 3 };
    assert_eq!(
        resolve(Color::Spec(pink), &colors, &TermColors::default()),
        pink
    );
    colors[NamedColor::Red] = Some(pink);
    assert_eq!(
        resolve(
            Color::Named(NamedColor::Red),
            &colors,
            &TermColors::default()
        ),
        pink
    );
}

#[test]
fn named_colors_and_palette_follow_the_theme() {
    let mut t = TermColors {
        background: hex(0x000000),
        ..TermColors::default()
    };
    t.palette[1] = hex(0xff0000);
    let none = Colors::default();
    assert_eq!(
        resolve(Color::Named(NamedColor::Background), &none, &t),
        hex(0x000000)
    );
    assert_eq!(indexed_rgb(1, &t), hex(0xff0000));
    assert_eq!(indexed_rgb(196, &t), hex(0xff0000));
    assert_eq!(indexed_rgb(232, &t), hex(0x080808));
}
