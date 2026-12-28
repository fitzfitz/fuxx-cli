use super::*;
use proptest::prelude::*;

/// The map Vite 8 serves a small React component with (recorded 2026-12-28): `Card.tsx`.
const VITE: &str = include_str!("fixtures/vite-card.js.map");

#[test]
fn a_vite_map_leads_to_each_elements_line() {
    let map = SourceMap::parse(VITE).unwrap();
    // Where the served script makes `<section>`, `<h2>` and `<div>`, and the lines they are written on.
    assert_eq!(map.lookup(5, 25), Some(("Card.tsx", 8)));
    assert_eq!(map.lookup(8, 30), Some(("Card.tsx", 9)));
    assert_eq!(map.lookup(12, 29), Some(("Card.tsx", 10)));
    // The dev server's own first line, a line past the end, places no stack has.
    assert_eq!(map.lookup(1, 1), None);
    assert_eq!(map.lookup(9999, 1), None);
    assert_eq!(map.lookup(0, 5), None);
    assert_eq!(map.lookup(5, 0), None);
}

#[test]
fn a_map_in_sections_is_read_as_one() {
    // `a.ts` from the script's first line; `b.ts` from its third, ten columns in.
    let json = r#"{"version":3,"sections":[
        {"offset":{"line":0,"column":0},"map":{"version":3,"sources":["a.ts"],"mappings":"AAAA;AACA"}},
        {"offset":{"line":2,"column":10},"map":{"version":3,"sources":["b.ts"],"mappings":"AAEA;AACA"}}]}"#;
    let map = SourceMap::parse(json).unwrap();
    assert_eq!(map.lookup(1, 1), Some(("a.ts", 1)));
    assert_eq!(map.lookup(2, 7), Some(("a.ts", 2)));
    assert_eq!(map.lookup(3, 10), None, "before the section's column");
    assert_eq!(map.lookup(3, 11), Some(("b.ts", 3)));
    assert_eq!(
        map.lookup(4, 1),
        Some(("b.ts", 4)),
        "the column is the first line's only"
    );
}

#[test]
fn a_source_root_goes_before_each_source() {
    for root in ["/src", "/src/"] {
        let json = format!(
            r#"{{"version":3,"sourceRoot":"{root}","sources":["a.ts"],"mappings":"AAAA"}}"#
        );
        let map = SourceMap::parse(&json).unwrap();
        assert_eq!(map.lookup(1, 1), Some(("/src/a.ts", 1)));
    }
}

#[test]
fn a_part_of_no_source_is_none() {
    // `a.ts` from column 0, nothing of a source from column 4.
    let map = SourceMap::parse(r#"{"version":3,"sources":["a.ts"],"mappings":"AAAA,I"}"#).unwrap();
    assert_eq!(map.lookup(1, 4), Some(("a.ts", 1)));
    assert_eq!(map.lookup(1, 5), None);
}

#[test]
fn a_broken_map_is_no_map() {
    for json in [
        "",
        "<!doctype html><title>Not found</title>",
        "[]",
        "{}",
        r#"{"version":3,"sources":[],"mappings":"AAAA"}"#,
        // Not base 64; a number cut short, or too long; two numbers; a source there isn't; before the first line.
        r#"{"version":3,"sources":["a.ts"],"mappings":"A!AA"}"#,
        r#"{"version":3,"sources":["a.ts"],"mappings":"AAAg"}"#,
        r#"{"version":3,"sources":["a.ts"],"mappings":"gggggggggggggggA"}"#,
        r#"{"version":3,"sources":["a.ts"],"mappings":"AA"}"#,
        r#"{"version":3,"sources":["a.ts"],"mappings":"ACAA"}"#,
        r#"{"version":3,"sources":["a.ts"],"mappings":"AADA"}"#,
        r#"{"version":3,"sections":[{"offset":{"line":4000000000,"column":0},
            "map":{"version":3,"sources":["a.ts"],"mappings":"AAAA"}}]}"#,
    ] {
        assert!(SourceMap::parse(json).is_none(), "{json}");
    }
    // The line against running it as a script is no fault.
    let guarded = ")]}'\n{\"version\":3,\"sources\":[\"a.ts\"],\"mappings\":\"AAAA\"}";
    assert!(SourceMap::parse(guarded).is_some());
}

/// `value` in a map's own digits.
fn digits(value: i64) -> String {
    let table = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut rest = (value.unsigned_abs() << 1) | u64::from(value < 0);
    let mut out = String::new();
    loop {
        let more = rest >> 5;
        out.push(table[((rest & 31) | if more > 0 { 32 } else { 0 }) as usize] as char);
        rest = more;
        if rest == 0 {
            return out;
        }
    }
}

proptest! {
    /// Each place told is found again, from its own column up to the next one's.
    #[test]
    fn what_is_written_is_read(
        lines in prop::collection::vec(prop::collection::btree_map(0u32..5000, 0u32..90_000, 0..6), 1..8)
    ) {
        let (mut text, mut before) = (vec![], 0i64);
        for line in &lines {
            let mut column = 0i64;
            let segments: Vec<String> = line.iter().map(|(&c, &l)| {
                let s = [i64::from(c) - column, 0, i64::from(l) - before, 0].map(digits).concat();
                (column, before) = (i64::from(c), i64::from(l));
                s
            }).collect();
            text.push(segments.join(","));
        }
        let json = serde_json::json!({ "version": 3, "sources": ["a.ts"], "mappings": text.join(";") });
        let map = SourceMap::parse(&json.to_string()).unwrap();
        for (i, line) in lines.iter().enumerate() {
            for column in line.keys().flat_map(|&c| [c, c + 1]) {
                let own = line.range(..=column).next_back().map(|(_, &l)| ("a.ts", l + 1));
                prop_assert_eq!(map.lookup(i as u32 + 1, column + 1), own);
            }
        }
    }

    #[test]
    fn whatever_a_page_serves_never_panics(mappings in "[A-Za-z0-9+/,;!]{0,200}", line in 0u32..9, column in 0u32..99) {
        let json = serde_json::json!({ "version": 3, "sources": ["a.ts", null], "mappings": mappings });
        if let Some(map) = SourceMap::parse(&json.to_string()) {
            map.lookup(line, column);
        }
    }
}
