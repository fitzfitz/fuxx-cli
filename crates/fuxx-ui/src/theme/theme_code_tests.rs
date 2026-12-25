//! How each theme colours code (Arch 2a): the highlighter and the diff view given a real theme's colours.
//! These need the app's themes, so they live here rather than beside the text code.

use super::*;
use fuxx_base::config::parse;
use fuxx_text::color::{MARK_MIN, TEXT_MIN, contrast, ensure_contrast};
use fuxx_text::diff::rows::dim;
use fuxx_text::highlight::{Highlighter, syntect_theme};
use std::collections::HashSet;
use std::path::Path;
use syntect::parsing::Scope;

#[test]
fn dimmed_text_stays_readable_on_every_theme() {
    for (name, theme) in every_theme() {
        let (fg, bg) = (theme.foreground, theme.background);
        let d = dim(fg, bg);
        assert!(
            contrast(d, bg) >= TEXT_MIN,
            "{name}: dimmed {}",
            contrast(d, bg)
        );
        assert!(contrast(d, bg) < contrast(fg, bg), "{name}: not dimmer");
        for (i, &ink) in theme.palette.iter().enumerate().take(7).skip(1) {
            let c = ensure_contrast(ink, bg, MARK_MIN);
            assert!(contrast(dim(c, bg), bg) >= 3.0, "{name}: palette {i}");
        }
    }
}

fn named(name: &str) -> Theme {
    let mut t = Theme::default();
    apply(&mut t, &parse(builtin_theme(name).unwrap()));
    t
}

#[test]
fn rust_snippet_has_several_colours_and_covers_every_byte() {
    let theme = named("Catppuccin Mocha");
    let h = Highlighter::load(&theme.code_colors());
    let text = "// hi\nfn main() {\n    let s = \"x\";\n    let n = 42;\n}\n";
    let lines = h.colour(Path::new("a.rs"), text).spans;
    let mut colours = HashSet::new();
    for (spans, line) in lines.iter().zip(text.split_inclusive('\n')) {
        let mut at = 0;
        for (r, c) in spans {
            assert_eq!(r.start, at);
            at = r.end;
            colours.insert((c.r, c.g, c.b));
        }
        assert_eq!(at, line.len());
    }
    assert!(colours.len() >= 3, "{colours:?}");
}

#[test]
fn unknown_extension_is_one_foreground_span_per_line() {
    let theme = named("Catppuccin Mocha");
    let h = Highlighter::load(&theme.code_colors());
    let lines = h.colour(Path::new("a.zzzzz"), "one two\nthree\n").spans;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0], vec![(0..8, theme.foreground)]);
    assert_eq!(lines[1], vec![(0..6, theme.foreground)]);
}

#[test]
fn empty_file_is_one_empty_line() {
    let h = Highlighter::load(&Theme::default().code_colors());
    let lines = h.colour(Path::new("a.rs"), "").spans;
    assert_eq!(lines.len(), 1);
    assert!(lines[0].is_empty());
}

#[test]
fn syntax_name_follows_the_highlight_lookup() {
    let h = Highlighter::load(&Theme::default().code_colors());
    assert_eq!(h.syntax_name(Path::new("a.rs"), ""), "Rust");
    assert_eq!(h.syntax_name(Path::new("Makefile"), ""), "Makefile");
    assert_eq!(
        h.syntax_name(Path::new("x"), "#!/bin/bash"),
        "Bourne Again Shell (bash)"
    );
    assert_eq!(h.syntax_name(Path::new("x.zzz"), ""), "Plain Text");
}

fn style_fg(st: &syntect::highlighting::Theme, scope: &str) -> Rgb {
    let h = syntect::highlighting::Highlighter::new(st);
    let c = h.style_for_stack(&[Scope::new(scope).unwrap()]).foreground;
    Rgb {
        r: c.r,
        g: c.g,
        b: c.b,
    }
}

#[test]
fn strings_and_comments_take_the_fuxx_colours_pushed_to_3_to_1() {
    for name in ["Catppuccin Mocha", "Catppuccin Latte"] {
        let theme = named(name);
        let st = syntect_theme(&theme.code_colors());
        let string = style_fg(&st, "string.quoted.double");
        let comment = style_fg(&st, "comment.line");
        assert_eq!(
            string,
            ensure_contrast(theme.palette[2], theme.background, MARK_MIN),
            "{name}"
        );
        assert_eq!(
            comment,
            ensure_contrast(theme.palette[8], theme.background, MARK_MIN),
            "{name}"
        );
        assert_ne!(style_fg(&st, "source"), string);
    }
}

#[test]
fn every_rule_colour_reaches_3_to_1_on_the_background() {
    for name in ["Catppuccin Mocha", "Catppuccin Latte"] {
        let theme = named(name);
        for item in &syntect_theme(&theme.code_colors()).scopes {
            let c = item.style.foreground.unwrap();
            let rgb = Rgb {
                r: c.r,
                g: c.g,
                b: c.b,
            };
            let ratio = crate::theme::tokens::contrast(rgb, theme.background);
            assert!(ratio >= MARK_MIN - 0.01, "{name}: {rgb:?} {ratio}");
        }
    }
}

#[test]
fn with_theme_recolours_and_keeps_the_syntaxes() {
    let (mocha, latte) = (named("Catppuccin Mocha"), named("Catppuccin Latte"));
    let dark = Highlighter::load(&mocha.code_colors());
    let light = dark.with_theme(&latte.code_colors());
    let text = "let s = \"x\";\n";
    let string = |h: &Highlighter| {
        let lines = h.colour(Path::new("a.rs"), text).spans;
        let at = text.find('"').unwrap();
        lines[0].iter().find(|(r, _)| r.contains(&at)).unwrap().1
    };
    assert_eq!(
        string(&light),
        ensure_contrast(latte.palette[2], latte.background, MARK_MIN)
    );
    assert_eq!(
        string(&dark),
        ensure_contrast(mocha.palette[2], mocha.background, MARK_MIN)
    );
}

#[test]
fn a_file_without_an_extension_is_found_by_name() {
    let h = Highlighter::load(&named("Catppuccin Mocha").code_colors());
    let text = "all:\n\techo hi\n";
    let lines = h.colour(Path::new("Makefile"), text).spans;
    let mut colours = HashSet::new();
    for spans in &lines {
        for (_, c) in spans {
            colours.insert((c.r, c.g, c.b));
        }
    }
    assert!(colours.len() >= 2, "{colours:?}");
}

/// M11ai: a fence's language picks the syntax (`find_syntax_by_token`: an extension or a
/// name, any case).
#[test]
fn the_fence_s_first_word_is_the_language() {
    let theme = named("Catppuccin Mocha");
    let h = Highlighter::load(&theme.code_colors());
    let keyword = ensure_contrast(theme.palette[5], theme.background, MARK_MIN);
    for lang in ["rust", "RUST", "rs"] {
        let lines = h.highlight_lang(lang, "fn main() {}").expect(lang);
        assert_eq!(lines.len(), 1, "{lang}");
        let fn_colour = lines[0].iter().find(|(r, _)| r.contains(&0)).unwrap().1;
        assert_eq!(fn_colour, keyword, "{lang}: `fn` in the keyword colour");
    }
    for (lang, text) in [
        ("ts", "export const port = 8080;\n"),
        ("sh", "cd ~/code/my-app && ./install.sh --prefix ~/.local\n"),
    ] {
        let lines = h.highlight_lang(lang, text).expect(lang);
        assert!(
            lines.iter().flatten().any(|(_, c)| *c != theme.foreground),
            "{lang}: some colour besides the text's: {lines:?}"
        );
    }
}

#[test]
fn an_unknown_language_is_plain() {
    let h = Highlighter::load(&named("Catppuccin Mocha").code_colors());
    assert!(h.highlight_lang("foo", "fn main() {}").is_none());
}

#[test]
fn named_lines_come_with_the_colours() {
    let h = Highlighter::load(&named("Catppuccin Mocha").code_colors());
    let text = "impl S {\n    fn r() {\n        x();\n    }\n}\n";
    let coloured = h.colour(Path::new("a.rs"), text);
    assert_eq!(coloured.named, vec![0, 1]);
    assert_eq!(coloured.spans.len(), 5);
    // Markdown headings are named; a `#` line inside a fence is a comment, not a heading.
    let md = h.colour(
        Path::new("a.md"),
        "# Setup\n\n```sh\n# install\nmake\n```\n\n## Next\n",
    );
    assert_eq!(md.named, vec![0, 7]);
    // No syntax, no text: nothing named.
    assert!(
        h.colour(Path::new("a.zzzzz"), "fn r() {}\n")
            .named
            .is_empty()
    );
    assert!(h.colour(Path::new("a.rs"), "").named.is_empty());
}
