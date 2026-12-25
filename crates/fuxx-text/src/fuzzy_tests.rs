use super::*;

fn rank<'a>(items: &[&'a str], f: impl Fn(&str) -> Option<Match>) -> Vec<&'a str> {
    let mut v: Vec<(i32, &str)> = items
        .iter()
        .filter_map(|t| f(t).map(|m| (m.score, *t)))
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.into_iter().map(|(_, t)| t).collect()
}

#[test]
fn palette_fuzzy_finds_letters_in_order() {
    assert_eq!(fuzzy("sr", "Split Right").unwrap().positions, vec![0, 6]);
    assert!(fuzzy("SPLIT", "Split Right").is_some());
    assert!(fuzzy("zz", "Split Right").is_none());
    assert!(fuzzy("rs", "Split Right").is_none());
    let blank = fuzzy("  ", "Split Right").unwrap();
    assert_eq!(blank.score, 0);
    assert!(blank.positions.is_empty());
}

#[test]
fn palette_word_starts_and_runs_rank_higher() {
    let r = rank(&["Toggle Right Sidebar", "Toggle Sidebar"], |t| {
        fuzzy("tsb", t)
    });
    assert_eq!(r, vec!["Toggle Sidebar", "Toggle Right Sidebar"]);
    assert!(
        fuzzy("split", "Split Right").unwrap().score > fuzzy("split", "Show Splits").unwrap().score
    );
}

#[test]
fn palette_exact_and_prefix_bonuses() {
    let d = fuzzy("paste", "Paste").unwrap().score - fuzzy("paste", "Paste All").unwrap().score;
    assert!(d >= EXACT - 10, "diff {d}");
    assert!(
        fuzzy("new", "New Tab").unwrap().score > fuzzy("new", "Renew").unwrap().score + PREFIX - 1
    );
}

#[test]
fn palette_words_match_independently() {
    let a = fuzzy("left pane", "Focus Pane Left").unwrap();
    let b = fuzzy("pane left", "Focus Pane Left").unwrap();
    assert_eq!(a.positions, b.positions);
    assert_eq!(a.positions, vec![6, 7, 8, 9, 11, 12, 13, 14]);
}

#[test]
fn palette_paths_prefer_the_file_name() {
    let r = rank(
        &["src/domain/mod.rs", "docs/maintenance.md", "src/main.rs"],
        |t| fuzzy_path("main", t),
    );
    assert_eq!(
        r,
        vec!["src/main.rs", "docs/maintenance.md", "src/domain/mod.rs"]
    );
    assert!(fuzzy_path("ü", "new dir/ü.txt").is_some());
    assert_eq!(fuzzy_path("ü", "new dir/ü.txt").unwrap().positions, vec![8]);
}

#[test]
fn palette_loose_matches_every_word_somewhere() {
    assert!(loose("api auth", &["api", "edit auth.rs?"]));
    assert!(!loose("web", &["api"]));
}

#[test]
fn palette_byte_ranges_follow_chars() {
    assert_eq!(byte_ranges("Split Right", &[0, 1, 6]), vec![0..2, 6..7]);
    assert_eq!(byte_ranges("ü.txt", &[0]), vec![0..2]);
    assert_eq!(byte_ranges("aüb", &[1, 2]), vec![1..4]);
}

#[test]
fn palette_fuzzy_takes_the_best_placement() {
    // "a_ab": a@0 (start, 40), a@2 (after `_`: 40, gap -1), b@3 (16, run +16) = 111. The
    // only placement: b must be 3, and the one `a` between 0 and 3 is 2.
    let m = fuzzy("aab", "a_ab").unwrap();
    assert_eq!(m.positions, vec![0, 2, 3]);
    assert_eq!(m.score, 40 + (40 - 1) + (16 + 16));
    // "xa_ab": the leftmost a@1 (16, lead -1) then b@4 (gap -2) is 29; a@3 (start, 40, lead
    // -3) then b@4 (run) is 69, so the later `a` wins.
    let m = fuzzy("ab", "xa_ab").unwrap();
    assert_eq!(m.positions, vec![3, 4]);
    assert_eq!(m.score, (40 - 3) + (16 + 16));
}

/// The O(n) check run before each word's placement: a case-insensitive subsequence.
#[test]
fn palette_subsequence_precheck() {
    let chars = |s: &str| s.chars().collect::<Vec<char>>();
    assert!(is_subsequence(&chars("sr"), "Split Right"));
    assert!(is_subsequence(&chars("SPLIT"), "Split Right"));
    assert!(!is_subsequence(&chars("rs"), "Split Right"));
    assert!(!is_subsequence(&chars("abc"), "ab"));
    assert!(is_subsequence(&chars("ü"), "new dir/Ü.txt"));
    assert!(is_subsequence(&[], "x"));
}

#[test]
fn palette_long_gaps_cap_and_still_match() {
    let text = format!("a{}b", "x".repeat(40));
    let far = fuzzy("ab", &text).unwrap();
    assert_eq!(far.positions, vec![0, 41]);
    // letters 16+24, 16 (b, not a word start) - gap capped at 12
    assert_eq!(far.score, 40 + 16 - 12);
    assert_eq!(
        fuzzy("ab", &format!("a{}b", "x".repeat(5))).unwrap().score,
        40 + 16 - 5
    );
}

#[test]
fn needle_ignores_case() {
    let n = Needle::new("ApI");
    assert!(n.in_text("my-api-server"));
    assert!(n.in_text("MY-API"));
    assert!(!n.in_text("ap-i"));
}

#[test]
fn needle_empty_matches_all() {
    let n = Needle::new("");
    assert!(n.is_empty());
    assert!(n.in_text("anything"));
    assert!(n.in_text(""));
    assert!(n.starts("x"));
}

/// Non-ASCII letters lowercase as `to_lowercase` did (the rows' old test).
#[test]
fn needle_non_ascii_lowercases_as_today() {
    let n = Needle::new("ÄBC");
    assert!(n.in_text("xäbcx"));
    assert_eq!(
        n.in_text("xäbcx"),
        "xäbcx".to_lowercase().contains(&"ÄBC".to_lowercase())
    );
    assert!(!n.in_text("xabcx"));
}

#[test]
fn needle_starts() {
    let n = Needle::new("Ma");
    assert!(n.starts("main"));
    assert!(n.starts("MAIN"));
    assert!(!n.starts("amain"));
}

/// Every row matches as `str::to_lowercase` + `contains` did, final sigma and dotted I included.
#[test]
fn needle_matches_as_to_lowercase_does() {
    let rows = [
        "ΟΔΟΣ",
        "ΟΔΟΣ ΑΘΗΝΑ",
        "İstanbul",
        "xäbcx",
        "Main.rs",
        "straße",
    ];
    let queries = [
        "ΟΔΟΣ", "οδος", "οδοσ", "İst", "i̇st", "ist", "ÄB", "main", "STRASSE", "ße",
    ];
    for row in rows {
        for q in queries {
            let old = row.to_lowercase().contains(&q.to_lowercase());
            assert_eq!(Needle::new(q).in_text(row), old, "{q:?} in {row:?}");
            let old = row.to_lowercase().starts_with(&q.to_lowercase());
            assert_eq!(Needle::new(q).starts(row), old, "{q:?} starts {row:?}");
        }
    }
}
