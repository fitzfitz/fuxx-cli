use super::*;

fn t(s: &str) -> Span {
    Span::Text(s.into())
}

#[test]
fn italic_needs_a_closing_marker_and_spares_snake_case() {
    assert_eq!(
        parse("*a* and _b_ in snake_case_name, a * b * c, **bold**"),
        vec![Md::Para(vec![
            Span::Italic("a".into()),
            t(" and "),
            Span::Italic("b".into()),
            t(" in snake_case_name, a * b * c, "),
            Span::Bold("bold".into()),
        ])]
    );
    assert_eq!(
        parse("an *open one"),
        vec![Md::Para(vec![t("an *open one")])]
    );
}

#[test]
fn escapes_images_and_autolinks() {
    assert_eq!(
        parse(r"\*not\* ![logo](a.png) <https://e.x/y>"),
        vec![Md::Para(vec![
            t("*not* "),
            Span::Image {
                alt: "logo".into(),
                url: "a.png".into()
            },
            t(" "),
            Span::Link {
                text: "https://e.x/y".into(),
                url: "https://e.x/y".into()
            },
        ])]
    );
}

#[test]
fn rules_setext_headings_and_closing_hashes() {
    assert_eq!(
        parse("Title\n=====\nSub\n---\n\npara\n\n---\n***\n_ _ _\n## Closed ##"),
        vec![
            Md::Heading(1, vec![t("Title")]),
            Md::Heading(2, vec![t("Sub")]),
            Md::Para(vec![t("para")]),
            Md::Rule,
            Md::Rule,
            Md::Rule,
            Md::Heading(2, vec![t("Closed")]),
        ]
    );
}

#[test]
fn block_quotes_hold_blocks() {
    assert_eq!(
        parse("> # T\n> - a\n>\n> b\nafter"),
        vec![
            Md::Quote(vec![
                Md::Heading(1, vec![t("T")]),
                Md::Bullet(vec![t("a")]),
                Md::Para(vec![t("b")]),
            ]),
            Md::Para(vec![t("after")]),
        ]
    );
}

#[test]
fn task_items_and_nesting_by_indent() {
    assert_eq!(
        parse(
            "- [ ] todo\n* [X] done\n  - inner\n    1. deep\n      more\n- back\n\ntext\n  - fresh"
        ),
        vec![
            Md::Task(false, vec![t("todo")]),
            Md::Task(true, vec![t("done")]),
            Md::Nested(1, Box::new(Md::Bullet(vec![t("inner")]))),
            Md::Nested(2, Box::new(Md::Numbered(1, vec![t("deep\nmore")]))),
            Md::Bullet(vec![t("back")]),
            Md::Para(vec![t("text")]),
            Md::Bullet(vec![t("fresh")]),
        ]
    );
}

#[test]
fn tables_with_alignment_and_short_rows() {
    let cell = |s: &str| vec![t(s)];
    assert_eq!(
        parse(
            "| A | B | C |\n|:--|:-:|--:|\n| `x` | **y** | z |\n| 1 |\n\na | b\n--- | ---\n1 | 2"
        ),
        vec![
            Md::Table {
                align: vec![Align::Left, Align::Center, Align::Right],
                head: vec![cell("A"), cell("B"), cell("C")],
                rows: vec![
                    vec![
                        vec![Span::Code("x".into())],
                        vec![Span::Bold("y".into())],
                        cell("z")
                    ],
                    vec![cell("1"), vec![], vec![]],
                ],
            },
            Md::Table {
                align: vec![Align::Default, Align::Default],
                head: vec![cell("a"), cell("b")],
                rows: vec![vec![cell("1"), cell("2")]],
            },
        ]
    );
}

#[test]
fn a_table_header_still_streaming_is_a_paragraph() {
    assert_eq!(parse("| a | b |"), vec![Md::Para(vec![t("| a | b |")])]);
}

/// Review fix: the inline scanners are linear. 1 MB of unclosed openers (`*a `, `_a `,
/// `[a`, `<a`, `[a](`, `![a](`) each parse within the budget: 100 ms in a release build,
/// 3 s in a debug one (unoptimised code is 10-30x slower; a quadratic scan of 1 MB takes
/// minutes either way, so the budget still tells them apart).
#[test]
fn a_megabyte_of_unclosed_markers_parses_quickly() {
    let budget = if cfg!(debug_assertions) {
        std::time::Duration::from_secs(3)
    } else {
        std::time::Duration::from_millis(100)
    };
    for unit in ["*a ", "_a ", "[a", "<a", "[a](", "![a](", "`a"] {
        let text = unit.repeat(1_000_000 / unit.len());
        let start = std::time::Instant::now();
        let blocks = parse(&text);
        let took = start.elapsed();
        assert_eq!(blocks.len(), 1, "{unit:?}: one paragraph");
        assert!(took < budget, "{unit:?}: {took:?}");
    }
}

/// How deep the quotes in `blocks` go.
fn quote_depth(blocks: &[Md]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            Md::Quote(inner) => 1 + quote_depth(inner),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}

/// Review fix: quotes nest at most `QUOTE_DEPTH` deep; a deeper `>` stays text, so a
/// crafted line of 50,000 `>` neither recurses past the cap nor overflows the stack.
#[test]
fn quotes_nest_at_most_sixteen_deep() {
    let line = ">".repeat(50_000);
    // On a small stack, as a release build's main thread has more room than this.
    let blocks = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || parse(&line))
        .unwrap()
        .join()
        .expect("no stack overflow");
    assert_eq!(quote_depth(&blocks), QUOTE_DEPTH);
    let mut inner = &blocks;
    for _ in 0..QUOTE_DEPTH {
        match &inner[..] {
            [Md::Quote(next)] => inner = next,
            other => panic!("one quote a level: {other:?}"),
        }
    }
    assert_eq!(
        inner[..],
        [Md::Para(vec![t(&">".repeat(50_000 - QUOTE_DEPTH))])]
    );
    // Two levels as before.
    assert_eq!(
        parse("> > a"),
        vec![Md::Quote(vec![Md::Quote(vec![Md::Para(vec![t("a")])])])]
    );
}
