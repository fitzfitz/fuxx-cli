use super::*;

/// Chore 43: inline code's fill is cut where the chat selection covers it (the wash shows
/// through); the rest keeps its fill.
#[test]
fn code_fill_is_cut_under_the_selection() {
    // Code at 5..14; nothing selected: one filled part.
    assert_eq!(code_parts(&(5..14), None), vec![(5..14, true)]);
    // Selected 0..40 (all of it): no fill.
    assert_eq!(code_parts(&(5..14), Some(&(0..40))), vec![(5..14, false)]);
    // Selected 8..20 (its end): filled 5..8, then clear.
    assert_eq!(
        code_parts(&(5..14), Some(&(8..20))),
        vec![(5..8, true), (8..14, false)]
    );
    // Selected 7..10 (inside): filled, clear, filled.
    assert_eq!(
        code_parts(&(5..14), Some(&(7..10))),
        vec![(5..7, true), (7..10, false), (10..14, true)]
    );
    // Selected elsewhere: untouched.
    assert_eq!(code_parts(&(5..14), Some(&(20..30))), vec![(5..14, true)]);
}

/// The 2026-11-25 chores ("no copy icon to copy the command"): a chat code block's copy
/// takes its text as written (tabs kept, nothing added).
#[test]
fn chat_code_copies_its_raw_text() {
    assert_eq!(code_copy_text("a\tb\n"), "a\tb\n");
    assert_eq!(
        code_copy_text("docker compose build api\ndocker compose up -d api"),
        "docker compose build api\ndocker compose up -d api"
    );
}

/// Its ✓ shows on the block copied, for `COPIED_FOR`, then the copy icon is back.
#[test]
fn copied_shows_for_its_block_for_a_while() {
    let t = std::time::Instant::now();
    let key = code_key("ls");
    assert!(shows_copied(Some((key, t)), key, t));
    assert!(
        !shows_copied(Some((key, t)), code_key("pwd"), t),
        "another block"
    );
    assert!(!shows_copied(Some((key, t)), key, t + COPIED_FOR), "over");
    assert!(!shows_copied(None, key, t));
}

#[test]
fn a_links_tooltip_is_its_address() {
    let i = inline(&[
        Span::Text("see ".into()),
        Span::Link {
            text: "the docs".into(),
            url: "https://a.dev/docs".into(),
        },
        Span::Text(" now".into()),
    ]);
    assert_eq!(link_under(&i.links, 5), Some("https://a.dev/docs"));
    assert_eq!(link_under(&i.links, 11), Some("https://a.dev/docs"));
    assert_eq!(link_under(&i.links, 12), None);
    assert_eq!(link_under(&i.links, 1), None);
}

#[test]
fn a_linked_image_reads_as_its_alt_linked() {
    let i = inline(&[Span::LinkedImage {
        alt: "ci".into(),
        src: "s".into(),
        url: "u".into(),
    }]);
    assert_eq!(i.text, "[ci]");
    assert_eq!(i.looks, vec![(0..4, Look::Link(0))]);
    assert_eq!(i.links, vec![(0..4, "u".to_string())]);
}

fn t(s: &str) -> Span {
    Span::Text(s.into())
}

/// Every built-in theme: the reader's text, dim text, links and code meet the text floor
/// on what they're drawn on.
#[test]
fn the_reader_s_colours_meet_the_text_floor_in_every_theme() {
    use fuxx_ui::theme::tokens::contrast;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colours::of(&theme);
        let bg = theme.background;
        for (what, fg, on) in [
            ("text", c.text, bg),
            ("dim", c.dim, bg),
            ("link", c.link, bg),
            ("code", c.code_text, c.code_bg),
            ("table header", c.header_text, c.header_bg),
            ("code header", c.code_header_text, c.code_header_bg),
            ("table text on a stripe", c.text, c.stripe),
            ("link on a stripe", c.stripe_link, c.stripe),
            ("dim on a stripe", c.stripe_dim, c.stripe),
            ("pill", c.pill_text, c.pill_bg),
            ("pill value", c.pill_text, c.pill_value_bg),
            ("empty pill", c.pill_dim, c.pill_bg),
        ] {
            let got = contrast(fg, on);
            assert!(got >= TEXT_MIN - 0.01, "{name}: {what} {got}");
        }
        // The code header is a shade off the code's fill.
        assert_ne!(c.code_header_bg, c.code_bg, "{name}");
    }
}

/// Every theme (M11ai Task 8): "On this page"'s current entry (the accent) and the other
/// entries (dim) meet the text floor on the page and on a hovered entry's fill (the panel
/// hover); the current entry's bar the mark floor on the page.
#[test]
fn the_outline_s_colours_meet_their_floors_in_every_theme() {
    use fuxx_ui::theme::tokens::contrast;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colours::of(&theme);
        let bg = theme.background;
        assert_eq!(
            c.outline_hover,
            theme.ui().panel_hover,
            "{name}: the hover fill"
        );
        for (what, fg, on, min) in [
            ("current entry", c.outline_current, bg, TEXT_MIN),
            (
                "current entry hovered",
                c.outline_current,
                c.outline_hover,
                TEXT_MIN,
            ),
            ("entry", c.outline_dim, bg, TEXT_MIN),
            ("entry hovered", c.outline_dim, c.outline_hover, TEXT_MIN),
            ("current entry's bar", c.outline_bar, bg, MARK_MIN),
        ] {
            let got = contrast(fg, on);
            assert!(got >= min - 0.01, "{name}: {what} {got}");
        }
        assert_ne!(
            c.outline_current, c.outline_dim,
            "{name}: the current one stands out"
        );
    }
}

/// Every theme (M11ai Task 9): the narrow outline's panel (the overlay panel's fill) holds
/// its current entry and the others to the text floor on the panel and on a hovered entry,
/// the current entry's bar to the mark floor on the panel; the reading-progress line is the
/// accent at the mark floor on the page.
#[test]
fn the_outline_panel_s_and_the_progress_line_s_colours_meet_their_floors() {
    use fuxx_ui::theme::tokens::contrast;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colours::of(&theme);
        let ui = theme.ui();
        let p = c.outline_panel;
        for (what, fg, on, min) in [
            ("panel entry current", p.current, ui.panel, TEXT_MIN),
            ("panel entry current hovered", p.current, p.hover, TEXT_MIN),
            ("panel entry", p.dim, ui.panel, TEXT_MIN),
            ("panel entry hovered", p.dim, p.hover, TEXT_MIN),
            ("panel bar", p.bar, ui.panel, MARK_MIN),
            ("progress line", c.progress, theme.background, MARK_MIN),
        ] {
            let got = contrast(fg, on);
            assert!(got >= min - 0.01, "{name}: {what} {got}");
        }
        assert_eq!(p.hover, ui.panel_hover, "{name}: the hover fill");
        assert_eq!(
            c.progress,
            ensure_contrast(ui.accent, theme.background, MARK_MIN),
            "{name}: the progress line is the accent"
        );
        assert_ne!(p.current, p.dim, "{name}: the current one stands out");
    }
}

/// Every theme (spec C): a stripe is the text at `STRIPE` over the page; the pills' fills
/// show and the value's is a step stronger than the label's (further from the page, toward
/// the text).
#[test]
fn stripes_and_pills_are_tints_of_the_text() {
    use fuxx_ui::theme::tokens::contrast;
    use fuxx_ui::theme::tokens::reader::STRIPE;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colours::of(&theme);
        let bg = theme.background;
        assert_eq!(c.stripe, mix(bg, theme.ui().text, STRIPE), "{name}");
        assert_ne!(c.stripe, bg, "{name}: the stripe shows");
        let (label, value) = (contrast(c.pill_bg, bg), contrast(c.pill_value_bg, bg));
        assert!(label > 1.0, "{name}: the pill's fill shows ({label})");
        assert!(
            value > label,
            "{name}: the value's fill {value} not over {label}"
        );
    }
}

/// Body rows 2, 4, … (1, 3, … from 0) are striped; the 1st is not.
#[test]
fn every_second_body_row_is_striped() {
    let got: Vec<bool> = (0..5).map(striped).collect();
    assert_eq!(got, [false, true, false, true, false]);
}

#[test]
fn the_front_matter_s_rest_reads_plus_n_more() {
    assert_eq!(more_label(5), "+ 5 more");
    assert_eq!(more_label(1), "+ 1 more");
}

/// In the reader, an image whose source is a badge's shows as its alt text (no brackets)
/// with the badge look, still linked when it is; any other image keeps today's look, and
/// chat keeps today's look for every image (`inline`).
#[test]
fn a_badge_in_a_sentence_has_the_badge_look_in_the_reader_only() {
    let spans = vec![
        t("CI "),
        Span::LinkedImage {
            alt: "build: passing".into(),
            src: "https://img.shields.io/badge/build-passing-green".into(),
            url: "https://example.com/ci".into(),
        },
        t(" and "),
        Span::Image {
            alt: "".into(),
            url: "https://example.com/docs/badge.svg".into(),
        },
        t(" "),
        Span::Image {
            alt: "logo".into(),
            url: "logo.png".into(),
        },
    ];
    let got = inline_with(&spans, true);
    assert_eq!(got.text, "CI build: passing and badge [logo]");
    assert_eq!(
        got.looks,
        vec![
            (3..17, Look::Badge),
            (22..27, Look::Badge),
            (28..34, Look::Image)
        ]
    );
    assert_eq!(
        got.links,
        vec![(3..17, "https://example.com/ci".to_string())]
    );
    let chat = inline(&spans);
    assert_eq!(chat.text, "CI [build: passing] and [] [logo]");
    assert!(chat.looks.iter().all(|(_, l)| *l != Look::Badge));
}

/// Every kind in every theme: a callout's title and body meet the text floor on its wash, its
/// bar and icon the mark floor.
#[test]
fn callout_colours_meet_their_floors_in_every_theme() {
    use fuxx_ui::theme::tokens::contrast;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let colours = Colours::of(&theme);
        for kind in Callout::ALL {
            let c = colours.callout(kind);
            for (what, fg, min) in [
                ("title", c.title, TEXT_MIN),
                ("body", c.body, TEXT_MIN),
                ("link", c.link, TEXT_MIN),
                ("dim", c.dim, TEXT_MIN),
                ("bar", c.bar, MARK_MIN),
            ] {
                let got = contrast(fg, c.wash);
                assert!(got >= min - 0.01, "{name}: {} {what} {got}", kind.title());
            }
            assert_ne!(c.wash, theme.background, "{name}: {} wash", kind.title());
        }
    }
}

/// The code header strip is a shade darker than the code's fill in every theme (spec A,
/// "Code blocks"), dark ones too.
#[test]
fn the_code_header_is_darker_than_the_code_in_every_theme() {
    use fuxx_ui::theme::tokens::relative_luminance;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colours::of(&theme);
        let (header, code) = (
            relative_luminance(c.code_header_bg),
            relative_luminance(c.code_bg),
        );
        assert!(
            header < code,
            "{name}: header {header} not below code {code}"
        );
    }
}

/// A chat row's links get ids from its own base, so two rows' links never share one.
#[test]
fn column_link_ids_start_at_base() {
    let theme = fuxx_ui::theme::every_theme()
        .into_iter()
        .next()
        .expect("a theme")
        .1;
    let draw = Draw {
        colours: Colours::of(&theme),
        code_font: "Menlo".into(),
        on_link: Rc::new(|_, _, _| {}),
        links: Cell::new(0),
        mermaid: Rc::new(Vec::new()),
        sizes: Sizes::CHAT,
        reader: None,
        select: None,
        copied: None,
    };
    let blocks = fuxx_text::markdown::parse(
        "See [the docs](https://e.x) and [more](https://f.x).\n\n- [a](https://g.x)",
    );
    let _ = column(&blocks, 3, &draw);
    assert!(draw.links.get() >= 3 << 20, "{}", draw.links.get());
    assert!(draw.links.get() < 4 << 20, "{}", draw.links.get());
    // Two linked blocks: two ids taken past the base.
    assert_eq!(draw.links.get(), (3 << 20) + 2);
}

#[test]
fn markdown_is_md_or_markdown_in_any_case() {
    for yes in [
        "README.md",
        "a/b/Notes.MD",
        "x.Markdown",
        "/w/.github/c.markdown",
    ] {
        assert!(is_markdown(Path::new(yes)), "{yes}");
    }
    for no in ["main.rs", "md", "README", "a.mdx", "a.md.txt", "/w/md/"] {
        assert!(!is_markdown(Path::new(no)), "{no}");
    }
}

#[test]
fn links_go_to_the_web_a_file_beside_it_a_heading_or_nowhere() {
    let base = Path::new("/w/docs");
    let web = |u: &str| LinkTarget::Web(u.into());
    assert_eq!(link_target(base, "https://e.x/a"), web("https://e.x/a"));
    assert_eq!(link_target(base, "http://e.x"), web("http://e.x"));
    assert_eq!(link_target(base, "mailto:a@e.x"), web("mailto:a@e.x"));
    let file =
        |p: &str, part: Option<&str>| LinkTarget::File(PathBuf::from(p), part.map(str::to_string));
    assert_eq!(
        link_target(base, "guide.md"),
        file("/w/docs/guide.md", None)
    );
    assert_eq!(
        link_target(base, "guide.md#install"),
        file("/w/docs/guide.md", Some("install"))
    );
    assert_eq!(
        link_target(base, "../src/main.rs#L3"),
        file("/w/docs/../src/main.rs", Some("L3"))
    );
    // An empty part is no part.
    assert_eq!(
        link_target(base, "guide.md#"),
        file("/w/docs/guide.md", None)
    );
    assert_eq!(link_target(base, "/etc/hosts"), file("/etc/hosts", None));
    assert_eq!(
        link_target(base, "my%20notes.md"),
        file("/w/docs/my notes.md", None)
    );
    assert_eq!(
        link_target(base, "#install"),
        LinkTarget::Here("install".into())
    );
    assert_eq!(
        link_target(base, " #caf%C3%A9 "),
        LinkTarget::Here("caf%C3%A9".into())
    );
    // A bare `#` (an empty part) goes nowhere.
    for nowhere in ["#", "", "javascript:alert(1)", "ftp://e.x/f", "file:///etc"] {
        assert_eq!(link_target(base, nowhere), LinkTarget::Nowhere, "{nowhere}");
    }
}

#[test]
fn a_paragraph_is_one_string_with_its_looks_and_links() {
    let spans = vec![
        t("Hi\nthere "),
        Span::Bold("b".into()),
        t(" "),
        Span::Italic("i".into()),
        Span::Code("c".into()),
        Span::Link {
            text: "é".into(),
            url: "https://e.x".into(),
        },
        Span::Image {
            alt: "logo".into(),
            url: "a.png".into(),
        },
    ];
    let got = inline(&spans);
    assert_eq!(got.text, "Hi there b icé[logo]");
    assert_eq!(
        got.looks,
        vec![
            (9..10, Look::Bold),
            (11..12, Look::Italic),
            (12..13, Look::Code),
            (13..15, Look::Link(0)),
            (15..21, Look::Image),
        ]
    );
    assert_eq!(got.links, vec![(13..15, "https://e.x".to_string())]);
}

#[test]
fn markers_by_kind_and_depth() {
    let b = Md::Bullet(vec![]);
    assert_eq!(marker(&b, 0).as_deref(), Some("•"));
    assert_eq!(marker(&b, 1).as_deref(), Some("◦"));
    assert_eq!(marker(&b, 2).as_deref(), Some("▪"));
    assert_eq!(marker(&b, 5).as_deref(), Some("▪"));
    assert_eq!(marker(&Md::Numbered(12, vec![]), 0).as_deref(), Some("12."));
    assert_eq!(marker(&Md::Task(false, vec![]), 0).as_deref(), Some("☐"));
    assert_eq!(marker(&Md::Task(true, vec![]), 3).as_deref(), Some("☑"));
    assert_eq!(marker(&Md::Para(vec![]), 0), None);
}

/// Agent chat's sizes (the lead designer's spec B-B, chores after M11ab): smaller headings
/// with more room above them, roomier lists and code.
#[test]
fn chat_sizes_are_the_designers() {
    assert_eq!(
        Sizes::CHAT,
        Sizes {
            body: 14.0,
            line: 1.5,
            headings: [18.0, 16.0, 15.0, 14.0, 14.0, 13.0],
            heading_line: 1.35,
            code: 12.5,
            code_line: 1.5,
            block_gap: 12.0,
            item_gap: 6.0,
            heading_above: 20.0,
            heading_below: 6.0,
            rule_below: 6.0,
            code_pad: (12.0, 10.0),
            code_radius: 8.0,
            indent: 22.0,
            marker_gap: 6.0,
            quote_pad: 12.0,
            quote_bar: 3.0,
            rule_margin: 8.0,
            rule_line: 1.0,
            table_cell: (10.0, 5.0),
        }
    );
    let chat = &Sizes::CHAT;
    let item = Md::Bullet(vec![]);
    let nested = Md::Nested(1, Box::new(Md::Task(false, vec![])));
    let para = Md::Para(vec![]);
    let heading = Md::Heading(2, vec![]);
    assert_eq!(gap_between(chat, None, &para), 0.0);
    assert_eq!(gap_between(chat, Some(&item), &nested), 6.0);
    assert_eq!(gap_between(chat, Some(&nested), &item), 6.0);
    assert_eq!(gap_between(chat, Some(&para), &item), 12.0);
    assert_eq!(gap_between(chat, Some(&item), &para), 12.0);
    assert_eq!(gap_between(chat, Some(&para), &para), 12.0);
    assert_eq!(gap_between(chat, Some(&para), &heading), 20.0);
    assert_eq!(gap_between(chat, Some(&heading), &para), 6.0);
}

/// The reader's spacing (spec A): 1 em between blocks, 32 pt above a heading and 12 under
/// it, list items 6 apart, nothing over the first block.
#[test]
fn the_reader_s_gaps() {
    let r = &Sizes::reader();
    let para = Md::Para(vec![]);
    let heading = Md::Heading(2, vec![]);
    let item = Md::Bullet(vec![]);
    let nested = Md::Nested(1, Box::new(Md::Bullet(vec![])));
    assert_eq!(gap_between(r, Some(&para), &para), 16.0);
    assert_eq!(gap_between(r, Some(&para), &heading), 32.0);
    assert_eq!(gap_between(r, Some(&heading), &para), 12.0);
    assert_eq!(gap_between(r, Some(&item), &nested), 6.0);
    assert_eq!(gap_between(r, Some(&item), &item), 6.0);
    assert_eq!(gap_between(r, None, &para), 0.0);
    assert_eq!(gap_between(r, None, &heading), 0.0);
    assert_eq!(r.body, 16.0);
    assert_eq!(r.line, 1.65);
    assert_eq!(r.headings, [30.0, 24.0, 20.0, 17.0, 16.0, 15.0]);
    assert_eq!((r.code, r.code_line, r.rule_below), (14.0, 1.5, 8.0));
    assert_eq!((r.code_pad, r.code_radius), ((12.0, 10.0), 6.0));
}

/// Every size the reader draws with is a `fuxx_ui::theme::tokens::reader` token (spec: every size a named
/// token), and today's values are kept: the list's indent and a number's gap, a quote's
/// padding and bar, a rule's margin and line, a table cell's padding.
#[test]
fn the_reader_s_sizes_are_its_tokens() {
    use fuxx_ui::theme::tokens::reader as t;
    let r = Sizes::reader();
    assert_eq!((r.indent, r.marker_gap), (t::LIST_INDENT, t::MARKER_GAP));
    assert_eq!((r.quote_pad, r.quote_bar), (t::QUOTE_PAD, t::QUOTE_BAR));
    assert_eq!((r.rule_margin, r.rule_line), (t::RULE_MARGIN, t::RULE_LINE));
    assert_eq!(r.table_cell, t::TABLE_CELL);
    assert_eq!((t::LIST_INDENT, t::MARKER_GAP), (20.0, 6.0));
    assert_eq!((t::QUOTE_PAD, t::QUOTE_BAR), (12.0, 3.0));
    assert_eq!((t::RULE_MARGIN, t::RULE_LINE), (4.0, 1.0));
    assert_eq!(t::CALLOUT_GAP, 6.0);
    assert_eq!(t::CODE_BORDER, 1.0);
    assert_eq!(
        (t::DIAGRAM_RADIUS, t::NOTE_GAP, t::NOTE_TEXT, t::NOTE_LINE),
        (6.0, 4.0, 12.0, 1.4)
    );
}
