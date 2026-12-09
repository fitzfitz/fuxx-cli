use super::*;

fn code(lang: Option<&str>, text: &str) -> Md {
    Md::Code {
        lang: lang.map(str::to_string),
        text: text.to_string(),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn a_mermaid_block_is_one_whose_first_word_is_mermaid_in_any_case() {
    for yes in [
        "mermaid",
        "Mermaid",
        "MERMAID",
        "mermaid {init: {}}",
        "mermaid{init}",
        "mermaid\tx",
    ] {
        assert!(is_mermaid(Some(yes)), "{yes:?}");
    }
    for no in [
        "",
        "rust",
        "mermaidx",
        "mer maid",
        "text mermaid",
        "{mermaid}",
    ] {
        assert!(!is_mermaid(Some(no)), "{no:?}");
    }
    assert!(!is_mermaid(None));
}

#[test]
fn the_parser_keeps_an_indented_info_string_mermaid() {
    // ` mermaid {...}` after the fence: the parser trims it.
    let blocks = crate::agent_markdown::parse("``` mermaid {theme: x}\ngraph TD\n```\n");
    let Some(Md::Code { lang, .. }) = blocks.first() else {
        panic!("{blocks:?}");
    };
    assert!(is_mermaid(lang.as_deref()));
}

#[test]
fn sha256_is_sha256() {
    assert_eq!(
        hex(&sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex(&sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

#[test]
fn the_key_is_the_source_s_sha_and_light_or_dark() {
    assert_eq!(key("graph TD", true), key("graph TD", true));
    assert_ne!(key("graph TD", true), key("graph TD", false));
    assert_ne!(key("graph TD", true), key("graph LR", true));
    assert_eq!(key("abc", false).sha, sha256(b"abc"));
}

/// The vendored file is the one its README names.
#[test]
fn the_bundled_mermaid_is_the_pinned_release() {
    assert_eq!(
        hex(&sha256(MERMAID_JS.as_bytes())),
        "a8a6a6f805b074a8261a2825c86f99c8054acb3b35f50bb7e24a4f9f2c3c3b9f"
    );
}

#[test]
fn the_plan_renders_the_first_twenty_and_keeps_large_ones_as_code() {
    let mut blocks = vec![
        Md::Para(vec![]),
        code(Some("rust"), "fn main() {}"),
        code(Some("mermaid"), "graph TD; A-->B"),
        code(Some("Mermaid"), &"x".repeat(MAX_SOURCE + 1)),
        code(Some("mermaid"), &"y".repeat(MAX_SOURCE)),
    ];
    for i in 0..20 {
        blocks.push(code(Some("mermaid"), &format!("graph TD; A-->B{i}")));
    }
    let got = plan(&blocks, true);
    assert_eq!(got.len(), blocks.len());
    assert_eq!(got[0], None);
    assert_eq!(got[1], None);
    assert_eq!(got[2], Some(Plan::Diagram(key("graph TD; A-->B", true))));
    assert_eq!(got[3], Some(Plan::TooLarge));
    assert_eq!(
        got[4],
        Some(Plan::Diagram(key(&"y".repeat(MAX_SOURCE), true)))
    );
    // Mermaid blocks 1–3 are the first three; 17 more render, then the rest are code.
    let diagrams = got
        .iter()
        .filter(|p| matches!(p, Some(Plan::Diagram(_))))
        .count();
    assert_eq!(diagrams, MAX_DIAGRAMS - 1, "20 counted, one too large");
    assert_eq!(
        got[4 + 17],
        Some(Plan::Diagram(key("graph TD; A-->B16", true)))
    );
    assert_eq!(got[4 + 18], Some(Plan::TooMany));
    assert_eq!(got[4 + 20], Some(Plan::TooMany));
}

#[test]
fn the_plan_of_light_and_dark_differ_only_in_the_key() {
    let blocks = vec![code(Some("mermaid"), "graph TD")];
    assert_eq!(
        plan(&blocks, false),
        vec![Some(Plan::Diagram(key("graph TD", false)))]
    );
}

#[test]
fn the_line_under_the_code_says_mermaid_and_why() {
    assert_eq!(note(TOO_LARGE), "Mermaid: too large");
    assert_eq!(
        note(CROWDED),
        "Mermaid: more than 64 diagrams on screen \u{2014} showing code"
    );
    assert_eq!(
        note(TOO_MUCH),
        "Mermaid: too many large diagrams on screen \u{2014} showing code"
    );
    assert_eq!(
        note(TOO_MANY),
        "Mermaid: more than 20 diagrams \u{2014} showing code"
    );
}

#[test]
fn an_error_is_its_first_line_trimmed_and_short() {
    assert_eq!(
        short_error("\n  Lexical error on line 2. Unrecognized text.\n...x\n--^"),
        "Lexical error on line 2. Unrecognized text."
    );
    assert_eq!(short_error("  "), "unknown error");
    let long = "e".repeat(300);
    let got = short_error(&long);
    assert_eq!(got.chars().count(), ERROR_MAX);
    assert!(got.ends_with('…'));
    // Characters, not bytes.
    let wide = "é".repeat(150);
    assert_eq!(short_error(&wide).chars().count(), ERROR_MAX);
}

/// Mermaid's parse error: its first line and what it found instead (the expected tokens,
/// a long list, and the drawing of the line are left out).
#[test]
fn a_parse_error_says_its_line_and_what_was_found() {
    let raw = "Parse error on line 3:\n...lowchart TD  A -->\n---------------------^\n\
                   Expecting 'AMP', 'COLON', 'PIPE', got 'EOF'";
    assert_eq!(short_error(raw), "Parse error on line 3: got 'EOF'");
    assert_eq!(
        short_error("Parse error on line 1:\nx\n^\nExpecting 'A', got 'NEWLINE'"),
        "Parse error on line 1: got 'NEWLINE'"
    );
    // No "got": the first line as it is.
    assert_eq!(
        short_error("Parse error on line 1:\nx"),
        "Parse error on line 1:"
    );
}

#[test]
fn the_cache_drops_the_least_recently_used() {
    let mut lru = Lru::new(3);
    assert!(lru.put(1, "a").is_empty());
    assert!(lru.put(2, "b").is_empty());
    assert!(lru.put(3, "c").is_empty());
    // 1 used: 2 is now the oldest.
    assert_eq!(lru.get(&1), Some(&"a"));
    assert_eq!(lru.put(4, "d"), vec![(2, "b")]);
    assert_eq!(lru.get(&2), None);
    assert_eq!(lru.len(), 3);
    // Replacing keeps the size and makes it the newest.
    assert!(lru.put(3, "C").is_empty());
    assert_eq!(lru.put(5, "e"), vec![(1, "a")]);
    assert_eq!(lru.get(&3), Some(&"C"));
    assert_eq!(lru.len(), 3);
}

#[test]
fn the_cache_holds_sixty_four() {
    let mut lru = Lru::new(CACHE_SIZE);
    for i in 0..CACHE_SIZE {
        assert!(lru.put(i, i).is_empty());
    }
    assert_eq!(lru.put(CACHE_SIZE, 0), vec![(0, 0)]);
    assert_eq!(lru.len(), 64);
}

/// Review fix: the page runs no script of its own (`script-src 'none'`: an inline event
/// handler Mermaid's sanitiser missed can't run either); mermaid.js comes in as a user
/// script, which the page's policy doesn't govern.
#[test]
fn the_page_allows_no_script_and_no_request() {
    for dark in [true, false] {
        let page = page_html(dark);
        assert!(page.contains(
            "default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; \
                 img-src data:; font-src data:"
        ));
        assert!(!page.contains("<script"), "no script in the page");
        assert!(page.contains(page_background(dark)));
        assert!(page.contains("id=\"out\""));
    }
    assert_ne!(page_background(true), page_background(false));
}

#[test]
fn the_user_script_is_mermaid_set_up_strict_in_the_theme() {
    for (dark, theme) in [(true, "dark"), (false, "default")] {
        let script = user_script(dark);
        assert!(script.starts_with(MERMAID_JS), "the bundled script");
        assert!(script.contains("startOnLoad: false"));
        assert!(script.contains("securityLevel: 'strict'"));
        assert!(script.contains(&format!("theme: '{theme}'")), "{theme}");
        assert_eq!(mermaid_theme(dark), theme);
    }
}

#[test]
fn only_the_page_s_own_load_may_navigate() {
    assert!(navigation_allowed(true, "about:blank"));
    assert!(!navigation_allowed(false, "about:blank"), "a frame");
    for url in [
        "http://127.0.0.1:8080/",
        "https://example.com",
        "file:///etc/hosts",
        "about:srcdoc",
        "data:text/html,x",
        "",
    ] {
        assert!(!navigation_allowed(true, url), "{url}");
    }
}

#[test]
fn the_cache_also_keeps_within_a_byte_budget() {
    let mut lru = Lru::with_budget(10, 100);
    assert!(lru.put_weighted(1, "a", 40).is_empty());
    assert!(lru.put_weighted(2, "b", 40).is_empty());
    assert_eq!(lru.weight(), 80);
    // 50 more: over 100, so the oldest goes.
    assert_eq!(lru.put_weighted(3, "c", 50), vec![(1, "a")]);
    assert_eq!(lru.weight(), 90);
    // One heavier than the budget stays alone (the newest always stays).
    assert_eq!(lru.put_weighted(4, "d", 500), vec![(2, "b"), (3, "c")]);
    assert_eq!((lru.len(), lru.weight()), (1, 500));
    // Replacing frees the old weight.
    assert!(lru.put_weighted(4, "D", 10).is_empty());
    assert_eq!(lru.weight(), 10);
}

fn k(n: u8) -> Key {
    Key {
        sha: [n; 32],
        dark: false,
    }
}

/// Review fix: the store's bookkeeping with a fake render step.
#[test]
fn a_diagram_is_queued_once_and_each_asker_told_once() {
    let t = Instant::now();
    let mut store: Store<&str, &str> = Store::new(64, usize::MAX);
    assert_eq!(store.ask(k(1), "a", 7, "tab 7", t), Asked::Waiting);
    // Asked again each frame, and by a second tab: still one job, two to tell.
    assert_eq!(store.ask(k(1), "a", 7, "tab 7 again", t), Asked::Waiting);
    assert_eq!(store.ask(k(1), "a", 8, "tab 8", t), Asked::Waiting);
    assert_eq!(store.counts().2, 1, "queued once");
    let job = store.next_job(|_, _| true);
    assert_eq!(job, Some((k(1), "a".to_string())));
    assert_eq!(store.next_job(|_, _| true), None);
    let (told, freed) = store.finish(k(1), Outcome::Drawn("img", 10), t);
    assert_eq!(told, ["tab 7", "tab 8"]);
    assert!(freed.is_empty());
    assert_eq!(store.ask(k(1), "a", 7, "x", t), Asked::Ready("img"));
    assert_eq!(store.counts(), (1, 10, 0));
}

#[test]
fn a_job_nobody_wants_any_more_is_dropped() {
    let t = Instant::now();
    let mut store: Store<&str, &str> = Store::new(64, usize::MAX);
    store.ask(k(1), "a", 1, "closed tab", t);
    store.ask(k(2), "b", 1, "closed tab", t);
    store.ask(k(2), "b", 2, "open tab", t);
    store.ask(k(3), "c", 2, "open tab", t);
    // Tab 1 is gone (or its file and theme no longer have the diagram).
    let mut wanted = |_: &Key, w: &&str| *w != "closed tab";
    assert_eq!(store.next_job(&mut wanted), Some((k(2), "b".to_string())));
    let (told, _) = store.finish(k(2), Outcome::Drawn("img", 1), t);
    assert_eq!(told, ["open tab"], "only the tab that still wants it");
    assert_eq!(store.next_job(&mut wanted), Some((k(3), "c".to_string())));
    assert_eq!(store.next_job(&mut wanted), None);
    // Dropped, not cached: asked for again, it's queued again.
    assert_eq!(store.ask(k(1), "a", 3, "new tab", t), Asked::Waiting);
    assert_eq!(store.counts().2, 1);
}

#[test]
fn mermaid_errors_are_kept_and_webkit_errors_retried_once() {
    let t = Instant::now();
    let mut store: Store<&str, &str> = Store::new(64, usize::MAX);
    store.ask(k(1), "bad", 1, "tab", t);
    store.next_job(|_, _| true);
    let (told, _) = store.finish(k(1), Outcome::Mermaid("Parse error".into()), t);
    assert_eq!(told, ["tab"]);
    assert_eq!(
        store.ask(k(1), "bad", 1, "tab", t),
        Asked::Failed("Parse error".into())
    );
    assert_eq!(store.counts().2, 0, "not rendered again");

    store.ask(k(2), "slow", 1, "tab", t);
    store.next_job(|_, _| true);
    let (told, _) = store.finish(k(2), Outcome::WebKit("timed out".into()), t);
    assert_eq!(told, ["tab"], "told, so it asks again");
    // Not kept: asked again, it renders once more.
    assert_eq!(store.ask(k(2), "slow", 1, "tab", t), Asked::Waiting);
    assert_eq!(
        store.next_job(|_, _| true),
        Some((k(2), "slow".to_string()))
    );
    store.finish(k(2), Outcome::WebKit("timed out".into()), t);
    // A second WebKit failure is kept: no endless retries.
    assert_eq!(
        store.ask(k(2), "slow", 1, "tab", t),
        Asked::Failed("timed out".into())
    );
    assert_eq!(store.counts().2, 0);
}

/// Re-review fix: each dropped entry says why when asked for during the pause.
#[test]
fn a_dropped_entry_says_why_during_the_pause() {
    let t = Instant::now();
    // Room for two entries, any size.
    let mut store: Store<&str, &str> = Store::new(2, usize::MAX);
    store.ask(k(1), "bad", 1, "tab", t);
    store.next_job(|_, _| true);
    store.finish(k(1), Outcome::Mermaid("Parse error".into()), t);
    for (n, img) in [(2, "two"), (3, "three"), (4, "four")] {
        store.ask(k(n), "src", 1, "tab", t);
        store.next_job(|_, _| true);
        store.finish(k(n), Outcome::Drawn(img, 10), t);
    }
    // The error keeps its error (not "too many large"); the image dropped for the count
    // says so; neither renders again during the pause.
    assert_eq!(
        store.ask(k(1), "bad", 1, "tab", t),
        Asked::Failed("Parse error".into())
    );
    assert_eq!(store.ask(k(2), "src", 1, "tab", t), Asked::Crowded);
    assert_eq!(store.counts().2, 0);
}

#[test]
fn the_pause_ends_when_the_latest_drop_s_does() {
    let t = Instant::now();
    let mut store: Store<&str, &str> = Store::new(1, usize::MAX);
    assert_eq!(store.pause_until(), None);
    for (n, at) in [(1, t), (2, t + Duration::from_secs(3))] {
        store.ask(k(n), "src", 1, "tab", at);
        store.next_job(|_, _| true);
        store.finish(k(n), Outcome::Drawn("img", 1), at);
    }
    let dropped_at = t + Duration::from_secs(3);
    assert_eq!(store.pause_until(), Some(dropped_at + REDRAW_PAUSE));
}

#[test]
fn a_diagram_dropped_for_room_isn_t_drawn_again_at_once() {
    let t = Instant::now();
    // Room for two images of 10 bytes.
    let mut store: Store<&str, &str> = Store::new(64, 20);
    for (n, img) in [(1, "one"), (2, "two")] {
        store.ask(k(n), "src", 1, "tab", t);
        store.next_job(|_, _| true);
        store.finish(k(n), Outcome::Drawn(img, 10), t);
    }
    store.ask(k(3), "src", 1, "tab", t);
    store.next_job(|_, _| true);
    let (_, freed) = store.finish(k(3), Outcome::Drawn("three", 10), t);
    assert_eq!(freed, ["one"], "its image freed");
    // Still on screen, asked for at once: code with a note, not a render loop.
    assert_eq!(store.ask(k(1), "src", 1, "tab", t), Asked::TooMuch);
    assert_eq!(store.counts().2, 0);
    // After the pause it may render again.
    let later = t + REDRAW_PAUSE + Duration::from_secs(1);
    assert_eq!(store.ask(k(1), "src", 1, "tab", later), Asked::Waiting);
}

#[test]
fn the_render_script_carries_the_source_as_a_string_and_the_theme() {
    let src = "graph TD\n  A[\"</script> `x` ${y}\"] --> B\u{2028}";
    let js = render_script(src, true);
    // The source goes in as a JSON string: quotes, backticks and line breaks escaped.
    assert!(js.contains(&serde_json::to_string(src).unwrap()));
    assert!(js.contains("mermaid.render("));
    assert!(js.contains("theme: 'dark'"));
    assert!(js.contains("securityLevel: 'strict'"));
    assert!(render_script(src, false).contains("theme: 'default'"));
}

#[test]
fn the_answer_is_a_size_or_an_error() {
    assert_eq!(read_answer(r#"{"w": 320.5, "h": 200}"#), Ok((320.5, 200.0)));
    assert_eq!(
        read_answer(r#"{"error": "Parse error on line 1"}"#),
        Err("Parse error on line 1".to_string())
    );
    assert!(read_answer("nonsense").is_err());
    assert!(
        read_answer(r#"{"w": 0, "h": 10}"#).is_err(),
        "an empty diagram"
    );
    assert!(read_answer(r#"{"w": 10}"#).is_err());
}

#[test]
fn snapshots_are_two_x_unless_huge() {
    assert_eq!(density(800.0, 600.0), 2.0);
    assert_eq!(density(4096.0, 100.0), 2.0);
    // A side over 4096 points: 8192 pixels at most.
    assert_eq!(density(8192.0, 100.0), 1.0);
    assert_eq!(density(100.0, 16384.0), 0.5);
    // A large square: the area cap.
    let d = density(4000.0, 4000.0);
    assert!((4000.0 * d * 4000.0 * d) <= MAX_AREA_PX + 1.0, "{d}");
    assert!(d > 1.0);
}
