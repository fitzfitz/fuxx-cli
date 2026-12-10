use super::*;

#[test]
fn a_linked_image_is_one_span() {
    let img = |a: &str, u: &str| Span::Image {
        alt: a.into(),
        url: u.into(),
    };
    assert_eq!(
        spans("[![build: passing](https://img.shields.io/b.svg)](https://example.com/ci) after"),
        vec![
            Span::LinkedImage {
                alt: "build: passing".into(),
                src: "https://img.shields.io/b.svg".into(),
                url: "https://example.com/ci".into()
            },
            t(" after")
        ]
    );
    assert_eq!(spans("[![a](s)]"), vec![t("["), img("a", "s"), t("]")]);
    assert_eq!(spans("[![a](s)]("), vec![t("["), img("a", "s"), t("](")]);
    assert_eq!(
        spans("[x](y)"),
        vec![Span::Link {
            text: "x".into(),
            url: "y".into()
        }]
    );
    assert_eq!(spans("![x](y)"), vec![img("x", "y")]);
}

fn t(s: &str) -> Span {
    Span::Text(s.into())
}

fn linked(text: &str) -> Vec<Md> {
    let mut blocks = parse(text);
    link_bare_urls(&mut blocks);
    blocks
}

fn l(text: &str, url: &str) -> Span {
    Span::Link {
        text: text.into(),
        url: url.into(),
    }
}

#[test]
fn bare_urls_in_an_agents_words_become_links() {
    assert_eq!(
        linked("See https://example.com/a. Then go."),
        vec![Md::Para(vec![
            t("See "),
            l("https://example.com/a", "https://example.com/a"),
            t(". Then go.")
        ])]
    );
    assert_eq!(
        linked("- served on localhost:3000/app now"),
        vec![Md::Bullet(vec![
            t("served on "),
            l("localhost:3000/app", "http://localhost:3000/app"),
            t(" now")
        ])]
    );
    // In a quote and a table cell too.
    assert_eq!(
        linked("> (http://a.dev)"),
        vec![Md::Quote(vec![Md::Para(vec![
            t("("),
            l("http://a.dev", "http://a.dev"),
            t(")")
        ])])]
    );
}

#[test]
fn code_written_links_and_non_urls_stay_as_they_are() {
    assert_eq!(
        linked("`https://in.code` and [x](https://y.dev)"),
        vec![Md::Para(vec![
            Span::Code("https://in.code".into()),
            t(" and "),
            l("x", "https://y.dev")
        ])]
    );
    assert_eq!(
        linked("```\nhttps://a.dev\n```"),
        parse("```\nhttps://a.dev\n```")
    );
    // Not an address: no host, a word before it, a port with no digits.
    for plain in [
        "https:// nothing",
        "xhttps://a.dev",
        "localhost:abc",
        "mylocalhost:3000",
        // A scheme with nothing after it, which the trailing-punctuation trim makes shorter
        // than the scheme: it used to slice past the end and crash on launch.
        "sent a comment to localhost: here",
        "localhost:",
        "on localhost:.",
        "(http:)",
    ] {
        assert_eq!(linked(plain), parse(plain), "{plain}");
    }
}

#[test]
fn parses_the_subset() {
    let md = parse("Hi `x` **b**\n\n- one\n1. two\n```rust\nfn f(){}\n```\n[a](https://e.x)");
    assert_eq!(
        md,
        vec![
            Md::Para(vec![
                t("Hi "),
                Span::Code("x".into()),
                t(" "),
                Span::Bold("b".into())
            ]),
            Md::Bullet(vec![t("one")]),
            Md::Numbered(1, vec![t("two")]),
            Md::Code {
                lang: Some("rust".into()),
                text: "fn f(){}".into()
            },
            Md::Para(vec![Span::Link {
                text: "a".into(),
                url: "https://e.x".into()
            }]),
        ]
    );
}

#[test]
fn unterminated_fence_is_code_to_the_end() {
    assert_eq!(
        parse("```\nabc"),
        vec![Md::Code {
            lang: None,
            text: "abc".into()
        }]
    );
}

#[test]
fn headings_and_unclosed_inline_markers() {
    assert_eq!(
        parse("## Title\nsome `open and **bold"),
        vec![
            Md::Heading(2, vec![t("Title")]),
            Md::Para(vec![t("some `open and **bold")]),
        ]
    );
}

#[test]
fn non_ascii_text_survives() {
    assert_eq!(
        parse("héllo **wörld** é"),
        vec![Md::Para(vec![
            t("héllo "),
            Span::Bold("wörld".into()),
            t(" é")
        ])]
    );
}
