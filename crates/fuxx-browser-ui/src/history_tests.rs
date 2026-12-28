use super::*;

const DAY: u64 = 24 * 60 * 60;
const NOW: u64 = 1_800_000_000;

fn visit(url: &str, title: &str, days_ago: u64, visits: u32) -> Visit {
    Visit {
        url: url.into(),
        title: title.into(),
        last_visit: NOW - days_ago * DAY,
        visits,
    }
}

fn urls(found: Vec<&Visit>) -> Vec<&str> {
    found.into_iter().map(|v| v.url.as_str()).collect()
}

#[test]
fn host_and_address_prefixes_come_before_titles_then_frecency() {
    let list = vec![
        visit("https://docs.rs/gpui", "gpui - Rust", 1, 3),
        visit(
            "https://github.com/zed-industries/zed",
            "Zed: docs and more",
            0,
            9,
        ),
        visit("http://localhost:3000/", "My app", 0, 20),
        visit("https://www.docker.com/", "Docker", 2, 1),
        visit("https://doc.rust-lang.org/book/", "The Rust Book", 40, 50),
    ];
    // `doc`: three hosts start with it (www. ignored), by frecency: the book was visited
    // most but long ago (50 × 30), docs.rs lately (3 × 100), docker once (1 × 100). Then
    // Zed's title holds it.
    assert_eq!(
        urls(suggest(&list, "doc", NOW)),
        [
            "https://doc.rust-lang.org/book/",
            "https://docs.rs/gpui",
            "https://www.docker.com/",
            "https://github.com/zed-industries/zed",
        ]
    );
    // The address after the host, and with its scheme.
    assert_eq!(
        urls(suggest(&list, "localhost:3", NOW)),
        ["http://localhost:3000/"]
    );
    assert_eq!(
        urls(suggest(&list, "https://docs.rs/g", NOW)),
        ["https://docs.rs/gpui"]
    );
    // Any case; a title only matches inside it.
    assert_eq!(
        urls(suggest(&list, "RUST", NOW)),
        ["https://doc.rust-lang.org/book/", "https://docs.rs/gpui"]
    );
    // Nothing typed, or nothing matching: no rows.
    assert!(suggest(&list, "  ", NOW).is_empty());
    assert!(suggest(&list, "zzz", NOW).is_empty());
}

#[test]
fn at_most_eight_rows_and_a_tie_goes_to_the_more_recent() {
    let list: Vec<Visit> = (0..12)
        .map(|i| visit(&format!("https://site{i}.dev/"), "", i, 1))
        .collect();
    let found = urls(suggest(&list, "site", NOW));
    assert_eq!(found.len(), SUGGESTIONS);
    // Same visits and weight for the first four days: the more recent first.
    assert_eq!(
        &found[..4],
        [
            "https://site0.dev/",
            "https://site1.dev/",
            "https://site2.dev/",
            "https://site3.dev/"
        ]
    );
}

#[test]
fn visits_are_bumped_retitled_and_capped() {
    let mut list = Vec::new();
    record(&mut list, "https://a.dev/", "", NOW - 10);
    record(&mut list, "https://a.dev/", "A", NOW);
    assert_eq!(list, [visit("https://a.dev/", "A", 0, 2)]);
    // A blank title keeps the one known; blank pages aren't kept.
    record(&mut list, "https://a.dev/", " ", NOW);
    assert_eq!(list[0].title, "A");
    record(&mut list, "about:blank", "", NOW);
    record(&mut list, "", "", NOW);
    assert_eq!(list.len(), 1);
    assert!(retitle(&mut list, "https://a.dev/", "A page"));
    assert!(!retitle(&mut list, "https://a.dev/", "A page"));
    assert!(!retitle(&mut list, "https://b.dev/", "B"));
    assert_eq!(list[0].title, "A page");
    // Past the cap, the least recently visited go.
    for i in 0..HISTORY_MAX as u64 {
        record(&mut list, &format!("https://p{i}.dev/"), "", NOW + 1 + i);
    }
    assert_eq!(list.len(), HISTORY_MAX);
    assert!(!list.iter().any(|v| v.url == "https://a.dev/"));
}

#[test]
fn the_search_row_and_its_address() {
    assert_eq!(
        search_url("rust closures & café"),
        "https://www.google.com/search?q=rust%20closures%20%26%20caf%C3%A9"
    );
    assert_eq!(
        search_url(" a+b=c?/#~ "),
        "https://www.google.com/search?q=a%2Bb%3Dc%3F%2F%23~"
    );
    assert_eq!(
        search_label(" gpui canvas "),
        "Search Google for \u{201c}gpui canvas\u{201d}"
    );
}

#[test]
fn enter_opens_an_address_by_the_http_rule_or_searches() {
    // Addresses: the same rule agents get.
    assert_eq!(
        enter_target("localhost:3000").unwrap(),
        "http://localhost:3000"
    );
    assert_eq!(enter_target("localhost").unwrap(), "http://localhost");
    assert_eq!(
        enter_target("docs.rs/gpui").unwrap(),
        "https://docs.rs/gpui"
    );
    // With a space, it's words.
    assert_eq!(
        enter_target("https://example.com/a b").unwrap(),
        "https://www.google.com/search?q=https%3A%2F%2Fexample.com%2Fa%20b"
    );
    assert_eq!(
        enter_target("http://127.0.0.1:8080/x").unwrap(),
        "http://127.0.0.1:8080/x"
    );
    // A scheme other than http(s) is refused, not searched for.
    assert!(enter_target("javascript:alert(1)").is_err());
    assert!(enter_target("file:///etc/passwd").is_err());
    // Words: a search.
    assert_eq!(
        enter_target("rust closures").unwrap(),
        "https://www.google.com/search?q=rust%20closures"
    );
    assert_eq!(
        enter_target("gpui").unwrap(),
        "https://www.google.com/search?q=gpui"
    );
    assert!(enter_target("   ").is_err());
}
