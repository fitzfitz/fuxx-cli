use super::*;
use std::path::PathBuf;

fn t(s: &str) -> Span {
    Span::Text(s.to_string())
}
fn img(alt: &str, url: &str) -> Span {
    Span::Image {
        alt: alt.to_string(),
        url: url.to_string(),
    }
}
fn linked(alt: &str, src: &str, url: &str) -> Span {
    Span::LinkedImage {
        alt: alt.to_string(),
        src: src.to_string(),
        url: url.to_string(),
    }
}
fn pair(k: &str, v: &str) -> (String, String) {
    (k.to_string(), v.to_string())
}
fn table(rows: Vec<(String, String)>, more: usize) -> Option<Front> {
    Some(Front::Table(FrontTable { rows, more }))
}
fn quote(text: &str) -> Vec<Md> {
    match agent_markdown::parse(text).remove(0) {
        Md::Quote(inner) => inner,
        other => panic!("not a quote: {other:?}"),
    }
}

#[test]
fn front_matter_reads_key_value_pairs() {
    let text = "---\ntitle: Setup guide\nstatus: draft\ntags: [docs, setup]\n---\n# Hi";
    let (front, body) = front_matter(text);
    assert_eq!(
        front,
        table(
            vec![
                pair("title", "Setup guide"),
                pair("status", "draft"),
                pair("tags", "docs, setup")
            ],
            0
        )
    );
    assert_eq!(body, "# Hi");

    let (front, _) = front_matter("---\ntags:\n  - item\n  - item\n---\nA");
    assert_eq!(front, table(vec![pair("tags", "item, item")], 0));
    let (front, _) = front_matter("---\ntags:\n- a\n- b\n---\nA");
    assert_eq!(front, table(vec![pair("tags", "a, b")], 0));
    // A list of maps under a key: its items, not new keys `- name`.
    let (front, _) =
        front_matter("---\nowners:\n- name: Ann\n  role: lead\n- name: Bo\nstatus: draft\n---\nA");
    assert_eq!(
        front,
        table(
            vec![
                pair("owners", "name: Ann, role: lead, name: Bo"),
                pair("status", "draft")
            ],
            0
        )
    );
    let (front, _) = front_matter("---\ntitle: \"Quoted\"\n---\nA");
    assert_eq!(front, table(vec![pair("title", "Quoted")], 0));
    let (front, body) = front_matter("---\ntitle: x\n...\nA");
    assert_eq!(front, table(vec![pair("title", "x")], 0));
    assert_eq!(body, "A");
    let (front, _) = front_matter("---\nnote: |\n  one\n  two\n---\nA");
    assert_eq!(front, table(vec![pair("note", "one two")], 0));

    let many: String = (0..25).map(|i| format!("k{i}: v\n")).collect();
    let (front, _) = front_matter(&format!("---\n{many}---\nA"));
    let Some(Front::Table(tbl)) = front else {
        panic!("not a table")
    };
    assert_eq!((tbl.rows.len(), tbl.more), (20, 5));
}

#[test]
fn front_matter_needs_its_closing_line() {
    let whole = "---\ntitle: x\n\nSome text";
    assert_eq!(front_matter(whole), (None, whole));
    assert_eq!(front_matter("---\n---\nA"), (table(vec![], 0), "A"));
    let (front, body) = front_matter("\u{feff}---\ntitle: x\n---\nA");
    assert_eq!(front, table(vec![pair("title", "x")], 0));
    assert_eq!(body, "A");
    let (front, _) = front_matter("---  \ntitle: x\n---\nA");
    assert!(front.is_some());
}

#[test]
fn a_rule_then_text_is_not_front_matter() {
    let whole = "Intro\n\n---\n\nMore";
    assert_eq!(front_matter(whole), (None, whole));
}

#[test]
fn front_matter_that_is_not_pairs_is_raw() {
    let (front, body) = front_matter("---\njust some words\n---\n");
    assert_eq!(front, Some(Front::Raw("just some words".to_string())));
    assert_eq!(body, "");
}

#[test]
fn slugs_follow_github() {
    assert_eq!(slug("Getting Started!"), "getting-started");
    assert_eq!(slug("Café au lait"), "café-au-lait");
    assert_eq!(slug("🚀 Launch"), "-launch");
    assert_eq!(slug("API_v2 - notes"), "api_v2---notes");
    let spans = vec![
        Span::Code("fn".to_string()),
        t(" & "),
        Span::Link {
            text: "docs".to_string(),
            url: "u".to_string(),
        },
        img("skip", "a.png"),
    ];
    assert_eq!(heading_text(&spans), "fn & docs");
    assert_eq!(slug(&heading_text(&spans)), "fn--docs");
}

#[test]
fn repeated_and_empty_slugs_stay_unique() {
    let texts: Vec<String> = ["Intro", "Intro", "!!!", "!!!", "Intro"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(slugs(&texts), ["intro", "intro-1", "", "-1", "intro-2"]);
}

#[test]
fn callouts_by_marker() {
    for (marker, kind) in [
        ("[!NOTE]", Callout::Note),
        ("[!tip]", Callout::Tip),
        ("[!IMPORTANT]", Callout::Important),
        ("[!WARNING]", Callout::Warning),
        ("[!CAUTION]", Callout::Caution),
    ] {
        let inner = quote(&format!("> {marker}\n> Body text."));
        let (got, body) = callout(&inner).expect(marker);
        assert_eq!(got, kind);
        assert_eq!(body, vec![Md::Para(vec![t("Body text.")])]);
    }
    let inner = quote(">   [!Note]  \n> Body");
    assert_eq!(callout(&inner).map(|c| c.0), Some(Callout::Note));
    assert_eq!(callout(&quote("> [!FOO]\n> x")), None);
    assert_eq!(callout(&quote("> [!NOTE] text")), None);
    assert_eq!(callout(&quote("> plain quote")), None);
    let (kind, body) = callout(&quote("> [!TIP]")).unwrap();
    assert_eq!((kind, body), (Callout::Tip, vec![]));
    // later blocks of the quote follow the first paragraph's rest
    let (_, body) = callout(&quote("> [!NOTE]\n> a\n>\n> b")).unwrap();
    assert_eq!(body.len(), 2);
    assert_eq!(Callout::Caution.title(), "Caution");
    // a marker inside a quote stays plain: only a top-level quote can be a callout
    let blocks = agent_markdown::parse("> > [!NOTE]\n> > x");
    let plan = ReaderPlan::of(None, &blocks);
    assert!(plan.looks.iter().all(|l| *l == BlockLook::Plain));
}

#[test]
fn badges_by_source_or_by_company() {
    for src in [
        "https://img.shields.io/badge/a-b-green",
        "https://badgen.net/npm/v/x",
        "https://badge.fury.io/js/x.svg",
        "https://codecov.io/gh/a/b/branch/main/graph/badge.png",
        "https://example.com/ci/badge.svg?branch=main",
    ] {
        assert!(is_badge_src(src), "{src}");
    }
    assert!(!is_badge_src("logo.png"));
    assert!(!is_badge_src("https://example.com/img.shields.io.png"));

    let shields = "https://img.shields.io/badge/license-MIT-blue";
    let row = badge_row(&[
        linked("build: passing", shields, "https://example.com/ci"),
        t(" "),
        img("license: MIT", shields),
    ])
    .unwrap();
    assert_eq!(row.len(), 2);
    assert_eq!(row[0].url.as_deref(), Some("https://example.com/ci"));
    assert_eq!(row[0].value.as_deref(), Some("passing"));
    assert_eq!(row[1].url, None);
    assert_eq!(
        badge_row(&[img("a", "a.png"), t(" "), img("b", "b.png")])
            .unwrap()
            .len(),
        2
    );
    assert_eq!(badge_row(&[img("a", "a.png")]), None);
    assert!(badge_row(&[img("a", shields)]).is_some());
    assert_eq!(
        badge_row(&[img("a", "a.png"), t(" and words"), img("b", "b.png")]),
        None
    );
    assert_eq!(badge_row(&[t(" ")]), None);
}

#[test]
fn pills_split_at_colon_space() {
    assert_eq!(
        pill("license: MIT"),
        ("license".to_string(), Some("MIT".to_string()))
    );
    assert_eq!(pill("build"), ("build".to_string(), None));
    assert_eq!(pill("a:b"), ("a:b".to_string(), None));
    assert_eq!(pill(""), ("badge".to_string(), None));
}

#[test]
fn the_plan_maps_rows_headings_and_outline() {
    let text = "---\ntitle: Doc\n---\n# Title\n\n## A\n\n### B\n\n## A\n\n> [!NOTE]\n> hi\n\n\
                    ![a](x.png) ![b](y.png)\n";
    let (blocks, plan) = read(text);
    assert_eq!(blocks.len(), 6);
    assert_eq!(plan.rows(), 7);
    assert_eq!(plan.front_rows(), 1);
    assert_eq!(plan.row_kind(0), RowKind::Front);
    assert_eq!(plan.row_kind(1), RowKind::Block(0));
    assert_eq!(plan.row_of_block(0), 1);
    let slugs: Vec<&str> = plan.headings.iter().map(|h| h.slug.as_str()).collect();
    assert_eq!(slugs, ["title", "a", "b", "a-1"]);
    assert_eq!(plan.outline.len(), 3);
    assert_eq!(plan.outline[0].heading, 1);
    assert!(plan.outline[1].indent && !plan.outline[0].indent);
    assert_eq!(plan.outline_rows, [2, 3, 4]);
    assert_eq!(plan.anchor_row("A-1"), Some(plan.row_of_block(3)));
    assert_eq!(plan.anchor_row("a-1"), Some(plan.row_of_block(3)));
    assert_eq!(plan.anchor_row("nope"), None);
    assert!(matches!(
        plan.looks[4],
        BlockLook::Callout(Callout::Note, _)
    ));
    assert!(matches!(plan.looks[5], BlockLook::Badges(_)));
    assert_eq!(plan.looks.len(), 6);

    let (_, one) = read("## Only\n\ntext");
    assert!(one.outline.is_empty());
    assert_eq!(one.rows(), 2);
    // an empty front matter block draws nothing
    let (_, empty) = read("---\n---\nA");
    assert_eq!(empty.rows(), 1);
    // percent-decoded anchors
    let (_, caf) = read("# Top\n\n## Café\n\n## Two\n");
    assert_eq!(caf.anchor_row("caf%C3%A9"), Some(1));
}

#[test]
fn the_current_entry_is_the_last_one_reached() {
    let rows = [2, 10, 30];
    assert_eq!(current_entry(&rows, false, |r| r <= 12, |_| false), Some(1));
    assert_eq!(current_entry(&rows, false, |_| false, |_| true), None);
    assert_eq!(
        current_entry(&rows, true, |r| r <= 12, |r| r >= 25),
        Some(2)
    );
    assert_eq!(current_entry(&[], false, |_| true, |_| true), None);
}

/// A few thousand entries: the same answers, found by binary search (a scroll frame asks
/// each predicate about log2 of the entries, not one per entry), as the Preview's
/// predicates are shaped: rows above the view's top reached and not in view; in view from
/// the top row down to the view's bottom; reached down to the reach line.
#[test]
fn the_current_entry_of_thousands_is_a_binary_search() {
    use std::cell::Cell;
    let rows: Vec<usize> = (0..4000).map(|i| i * 3 + 1).collect();
    let (top, reach, bottom) = (6000, 6030, 6120);
    let asked = Cell::new(0);
    let reached = |r: usize| {
        asked.set(asked.get() + 1);
        r < top || r <= reach
    };
    let in_view = |r: usize| {
        asked.set(asked.get() + 1);
        (top..bottom).contains(&r)
    };
    // Row 6028 (entry 2009) is the last at or above the reach line; 6118 (entry 2039)
    // the last over the bottom.
    assert_eq!(current_entry(&rows, false, reached, in_view), Some(2009));
    assert!(asked.get() <= 30, "asked {} times", asked.get());
    asked.set(0);
    assert_eq!(current_entry(&rows, true, reached, in_view), Some(2039));
    assert!(asked.get() <= 30, "asked {} times", asked.get());
    // Nothing reached yet: none; at the end with nothing below the reached rows in view,
    // the last reached row in view.
    assert_eq!(current_entry(&rows, false, |_| false, |_| false), None);
    assert_eq!(
        current_entry(&rows, true, |r| r <= reach, |r| (top..=reach).contains(&r)),
        Some(2009)
    );
    assert_eq!(
        current_entry(&rows, true, |r| r < top, |_| false),
        Some(1999)
    );
    // Every entry reached and in view (a short page scrolled to its end): the last.
    assert_eq!(current_entry(&rows, true, |_| true, |_| true), Some(3999));
}

#[test]
fn a_jump_leaves_room_above_the_heading() {
    assert_eq!(jump_offset(32.0), 16.0);
    assert_eq!(jump_offset(12.0), 0.0);
}

#[test]
fn heading_links_are_repo_relative() {
    let path = PathBuf::from("/h/code/my-app/docs/guide.md");
    assert_eq!(
        heading_link(Some(Path::new("docs/guide.md")), &path, None, "install"),
        "docs/guide.md#install"
    );
    let notes = PathBuf::from("/h/notes/a.md");
    assert_eq!(
        heading_link(None, &notes, Some(Path::new("/h")), "install"),
        "~/notes/a.md#install"
    );
    let far = PathBuf::from("/srv/a.md");
    assert_eq!(
        heading_link(None, &far, Some(Path::new("/h")), "install"),
        "/srv/a.md#install"
    );
}

#[test]
fn fence_lang_is_the_first_word() {
    assert_eq!(fence_lang(Some("rust,ignore")), Some("rust"));
    assert_eq!(fence_lang(Some("{.python}")), Some("python"));
    assert_eq!(fence_lang(Some("sh title=\"x\"")), Some("sh"));
    assert_eq!(fence_lang(Some("")), None);
    assert_eq!(fence_lang(None), None);
}

#[test]
fn read_plans_a_megabyte_quickly() {
    use std::time::Instant;
    let mut text = String::from("---\ntitle: Big\n---\n");
    let mut n = 0;
    while text.len() < 1_000_000 {
        text.push_str(&format!(
            "## Section {n}\n\nSome *words* and `code` with a [link](a.md#x) in it.\n\n\
                 > [!NOTE]\n> A callout {n}.\n\n- one\n- two\n\n```rust\nfn f() {{}}\n```\n\n\
                 ![a](https://img.shields.io/b.svg) ![b](c.png)\n\n"
        ));
        n += 1;
    }
    let t0 = Instant::now();
    let (front, body) = front_matter(&text);
    let blocks = agent_markdown::parse(body);
    let parse = t0.elapsed();
    let t1 = Instant::now();
    let plan = ReaderPlan::of(front, &blocks);
    let planned = t1.elapsed();
    println!(
        "read_plans_a_megabyte_quickly: {} blocks, parse {parse:?}, plan {planned:?}",
        blocks.len()
    );
    assert_eq!(plan.rows(), blocks.len() + 1);
    assert!(planned.as_secs_f64() <= parse.as_secs_f64() * 1.5);
}

#[test]
fn code_runs_widen_tabs_and_keep_colours() {
    let (red, blue) = (Rgb { r: 200, g: 0, b: 0 }, Rgb { r: 0, g: 0, b: 200 });
    let fitted = Rgb { r: 1, g: 2, b: 3 };
    // `let` (bytes 1..4 after the tab), the rest of the line, and `foo`.
    let lines = vec![
        vec![(0..1, blue), (1..4, red), (4..8, blue)],
        vec![(0..3, blue)],
    ];
    let fit = |c: Rgb| if c == red { fitted } else { c };
    let (shown, runs) = code_runs("\tlet x;\nfoo", &lines, fit);
    assert_eq!(shown, "    let x;\nfoo");
    assert_eq!(
        runs,
        vec![(0..4, blue), (4..7, fitted), (7..10, blue), (11..14, blue)]
    );
    assert_eq!(&shown[4..7], "let");
    // A trailing `\r\n` is dropped as `lines` drops it; no spans: no runs.
    let (shown, runs) = code_runs("a\r\nb", &[], |c| c);
    assert_eq!((shown.as_str(), runs), ("a\nb", vec![]));
}
