//! The agent's markdown as Telegram HTML (and as plain text when Telegram refuses it), fitted without breaking tags.

use super::*;
use crate::RemoteError;

const MAX: usize = 4096;

#[test]
fn bold_italic_code_link() {
    assert_eq!(
        html("**a** *b* `c` [d](https://e.f)", MAX),
        "<b>a</b> <i>b</i> <code>c</code> <a href=\"https://e.f\">d</a>"
    );
}

#[test]
fn lists_and_headings() {
    assert_eq!(html("# T\n- x\n1. y", MAX), "<b>T</b>\n• x\n1. y");
}

#[test]
fn paragraphs_keep_a_blank_line() {
    assert_eq!(html("one\n\ntwo", MAX), "one\n\ntwo");
}

#[test]
fn fenced_code_with_language() {
    assert_eq!(
        html("```rust\nlet a = 1;\n```", MAX),
        "<pre><code class=\"language-rust\">let a = 1;</code></pre>"
    );
    assert_eq!(html("```\nx\n```", MAX), "<pre>x</pre>");
}

#[test]
fn an_unterminated_fence_is_closed() {
    assert_eq!(
        html("Look:\n```sh\nls -la", MAX),
        "Look:\n\n<pre><code class=\"language-sh\">ls -la</code></pre>"
    );
}

#[test]
fn angle_brackets_and_ampersands_escaped() {
    assert_eq!(
        html("Vec<String> && x", MAX),
        "Vec&lt;String&gt; &amp;&amp; x"
    );
    assert_eq!(html("`a<b>&c`", MAX), "<code>a&lt;b&gt;&amp;c</code>");
    assert_eq!(
        html("[q](https://x.y/?a=1&b=\"2\")", MAX),
        "<a href=\"https://x.y/?a=1&amp;b=&quot;2&quot;\">q</a>"
    );
}

#[test]
fn a_link_that_isnt_a_web_address_is_its_text() {
    assert_eq!(html("[main](src/main.rs)", MAX), "main");
}

#[test]
fn quote_table_rule() {
    assert_eq!(html("> hi", MAX), "<blockquote>hi</blockquote>");
    assert_eq!(html("a\n\n---\n\nb", MAX), "a\n\n———\n\nb");
    insta::assert_snapshot!(
        html("| Name | Size |\n|---|--:|\n| a | 1 |\n| bbb | 22 |", MAX),
        @r"
    <pre>Name | Size
    a    |    1
    bbb  |   22</pre>
    "
    );
}

/// Characters a person sees: the HTML without its tags, entities as one.
fn visible(html: &str) -> usize {
    let mut n = 0;
    let (mut tag, mut entity) = (false, false);
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            '&' if !tag => {
                entity = true;
                n += 1;
            }
            ';' if entity => entity = false,
            _ if tag || entity => {}
            _ => n += 1,
        }
    }
    n
}

#[test]
fn fits_without_breaking_tags() {
    let long = format!(
        "{}\n\n```rust\n{}\n```\n\n**after**",
        "word ".repeat(700),
        "let x = 1;\n".repeat(200)
    );
    let out = html(&long, MAX);
    assert!(visible(&out) <= MAX, "{}", visible(&out));
    assert!(out.ends_with('…'));
    for (open, close) in [("<pre>", "</pre>"), ("<code", "</code>"), ("<b>", "</b>")] {
        assert_eq!(
            out.matches(open).count(),
            out.matches(close).count(),
            "{open}"
        );
    }
    assert!(out.contains("</code></pre>…"));
}

#[test]
fn short_text_is_never_cut() {
    assert!(!html("all green", 20).ends_with('…'));
    assert_eq!(html("abcdef", 4), "abc…");
}

#[test]
fn plain_text_has_no_markup() {
    assert_eq!(plain_text("**a** `b`", MAX), "a b");
    assert_eq!(
        plain_text("Vec<String> & [d](https://e.f)", MAX),
        "Vec<String> & d (https://e.f)"
    );
}

#[test]
fn refused_formatting_is_the_400() {
    let refused = RemoteError::Api {
        code: 400,
        about: "Bad Request: can't parse entities: Unsupported start tag \"x\" at byte offset 0"
            .into(),
    };
    assert!(refused_formatting(&refused));
    let other = RemoteError::Api {
        code: 400,
        about: "Bad Request: message is too long".into(),
    };
    assert!(!refused_formatting(&other));
    assert!(!refused_formatting(&RemoteError::TooFast { wait: 3 }));
}
