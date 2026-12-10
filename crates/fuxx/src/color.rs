//! Colour maths for text (Arch 2a): mixing two colours, the WCAG contrast ratio, and pushing a colour
//! until it reads on a background, with the contrast floors. Pure; used by the highlighter and the diff
//! view, and re-exported by the design tokens and the theme.

use alacritty_terminal::vte::ansi::Rgb;

/// Text on its background (WCAG AA for normal text).
pub const TEXT_MIN: f32 = 4.5;

/// Status marks and focus/accent lines on their background (WCAG non-text contrast).
pub const MARK_MIN: f32 = 3.0;

const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

/// WCAG relative luminance (0 black, 1 white): each sRGB channel linearised, then weighted.
pub fn relative_luminance(c: Rgb) -> f32 {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// The WCAG 2.x contrast ratio of two colours, from 1 (same) to 21 (black on white).
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `fg` if it already has `min` contrast on `bg`; otherwise `fg` mixed toward black or white (so
/// its hue stays the same) just far enough to reach `min`. When even black and white fall short,
/// whichever of them contrasts more.
pub fn ensure_contrast(fg: Rgb, bg: Rgb, min: f32) -> Rgb {
    if contrast(fg, bg) >= min {
        return fg;
    }
    // Away from the background first; if that end can't reach `min`, the other end may.
    let (away, back) = if relative_luminance(fg) >= relative_luminance(bg) {
        (WHITE, BLACK)
    } else {
        (BLACK, WHITE)
    };
    let target = if contrast(away, bg) >= min {
        away
    } else if contrast(back, bg) >= min {
        back
    } else if contrast(away, bg) >= contrast(back, bg) {
        return away;
    } else {
        return back;
    };
    // Mixing toward black or white scales every channel difference by the same factor, so the
    // hue is kept. Along the way the contrast only falls below `min` before some point and stays
    // above it after, so a binary search finds the smallest mix that reaches it.
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if contrast(mix(fg, target, mid), bg) >= min {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    mix(fg, target, hi)
}

/// Linear blend per channel: `t = 0` gives `a`, `t = 1` gives `b`.
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Rgb {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
    }
}
