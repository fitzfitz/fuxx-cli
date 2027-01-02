//! The logos' tests.

use super::*;
use fuxx_ui::icons::sized_svg;

#[test]
fn a_sized_logo_keeps_its_drawing_and_takes_the_size() {
    let claude = sized_svg(CLAUDE_SVG, 14.0);
    assert!(
        claude.starts_with("<svg width=\"14\" height=\"14\" "),
        "{}",
        &claude[..80]
    );
    assert!(claude.contains("viewBox=\"0 0 24 24\""));
    // Antigravity's file has a size and no viewBox: its 96 × 96 becomes the viewBox.
    let agy = sized_svg(ANTIGRAVITY_SVG, 18.0);
    assert!(
        agy.starts_with("<svg width=\"18\" height=\"18\" "),
        "{}",
        &agy[..80]
    );
    assert!(agy.contains("viewBox=\"0 0 96 96\""));
    assert_eq!(
        agy.matches("width=\"96\"").count(),
        0,
        "its own size is replaced"
    );
}

#[test]
fn fill_svg_sets_the_root_fill() {
    let filled = fill_svg("<svg viewBox=\"0 0 24 24\"><path/></svg>", 0xECECEC);
    let root = &filled[..filled.find('>').unwrap()];
    assert!(root.contains("fill=\"#ececec\""), "{filled}");
    assert!(filled.contains("<path/>"), "{filled}");
}

#[test]
fn each_mark_has_its_drawing() {
    for logo in [
        Logo::Claude,
        Logo::Antigravity,
        Logo::Codex,
        Logo::Gemini,
        Logo::OpenCode,
    ] {
        for tone in [0, 1] {
            // Drawn at any size: a viewBox, its own or made from its size.
            let svg = sized_svg(&logo.svg(tone), 16.0);
            assert!(svg.contains("<svg") && svg.contains("viewBox"), "{logo:?}");
        }
    }
    assert!(Logo::Gemini.svg(0).to_uppercase().contains("8E75B2"));
    assert!(Logo::OpenCode.svg(1).contains("#131010"), "dark");
    assert!(Logo::OpenCode.svg(0).contains("#FDFCFC"), "light");
}

#[test]
fn codex_follows_the_theme_ink() {
    use alacritty_terminal::vte::ansi::Rgb;
    let theme = |bg: u8, fg: u8| fuxx_ui::theme::Theme {
        background: Rgb {
            r: bg,
            g: bg,
            b: bg,
        },
        foreground: Rgb {
            r: fg,
            g: fg,
            b: fg,
        },
        ..Default::default()
    };
    let (dark, light) = (theme(0x10, 0xe0), theme(0xf8, 0x20));
    let (d, l) = (Logo::Codex.tone(&dark), Logo::Codex.tone(&light));
    assert_ne!(d, l);
    assert!(Logo::Codex.svg(d).contains("#e0e0e0"));
    assert!(Logo::Codex.svg(l).contains("#202020"));
    assert_eq!(Logo::OpenCode.tone(&dark), 1);
    assert_eq!(Logo::OpenCode.tone(&light), 0);
    assert_eq!(Logo::Claude.tone(&dark), Logo::Claude.tone(&light));
}

/// opencode's marks are MIT: its copyright and permission notice ship beside them, and the
/// NOTICE points at it (the review, 2026-12-04).
#[test]
fn the_mit_marks_ship_their_licence() {
    let dir = crate::repo_root().join("assets/logos");
    let licence = std::fs::read_to_string(dir.join("opencode-LICENSE")).unwrap_or_default();
    assert!(
        licence.contains("Copyright (c) 2025 opencode"),
        "no copyright line"
    );
    assert!(
        licence.contains("Permission is hereby granted"),
        "no permission notice"
    );
    let notice = std::fs::read_to_string(dir.join("NOTICE.md")).unwrap();
    assert!(
        notice.contains("opencode-LICENSE"),
        "NOTICE doesn't point at it"
    );
}

/// A page draws it from its elements alone: one it couldn't would be its badge's letters.
#[test]
fn every_logo_is_a_cursor() {
    for logo in [
        Logo::Claude,
        Logo::Antigravity,
        Logo::Codex,
        Logo::Gemini,
        Logo::OpenCode,
    ] {
        assert!(logo.mark().is_some(), "{logo:?}");
    }
    let blurred = fuxx_browser::drive::Mark::svg(ANTIGRAVITY_SVG, 0, 0);
    assert_eq!(blurred, None, "its blurs are pixels in a page");
}
