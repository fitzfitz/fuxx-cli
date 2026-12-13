use super::*;
use fuxx_agent::providers::QOption;

fn option(label: &str, preview: Option<&str>) -> QOption {
    QOption {
        label: label.into(),
        description: String::new(),
        preview: preview.map(String::from),
    }
}

fn question(header: &str, labels: &[&str], multi: bool) -> Question {
    Question {
        header: header.into(),
        text: format!("{header}?"),
        options: labels.iter().map(|l| option(l, None)).collect(),
        multi,
    }
}

/// Three questions: single, multi, single.
fn card(now: Instant) -> AskUi {
    AskUi::new(
        "q".into(),
        vec![
            question("Test runner", &["Vitest", "Jest"], false),
            question("CI checks", &["Lint", "Types", "Tests"], true),
            question("Coverage", &["Yes", "No"], false),
        ],
        now,
    )
}

fn later(t0: Instant) -> Instant {
    t0 + GUARD + Duration::from_millis(1)
}

fn one(labels: &[&str]) -> QAnswer {
    QAnswer {
        labels: labels.iter().map(|l| l.to_string()).collect(),
        other: None,
    }
}

#[test]
fn cursor_starts_on_one_and_enter_sends_it() {
    let t0 = Instant::now();
    let mut ui = AskUi::new(
        "q".into(),
        vec![question("Test runner", &["Vitest", "Jest"], false)],
        t0,
    );
    assert_eq!((ui.step, ui.cursor), (0, 0));
    assert_eq!(
        ui.key(AskKey::Enter, later(t0)),
        Effect::Send(vec![one(&["Vitest"])])
    );
    // ↓ then Enter: the second.
    let mut ui = AskUi::new(
        "q".into(),
        vec![question("Test runner", &["Vitest", "Jest"], false)],
        t0,
    );
    assert_eq!(ui.key(AskKey::Down, later(t0)), Effect::Moved);
    assert_eq!(
        ui.key(AskKey::Enter, later(t0)),
        Effect::Send(vec![one(&["Jest"])])
    );
}

#[test]
fn digit_picks_and_advances_except_on_the_last() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    assert_eq!(ui.key(AskKey::Digit(2), t), Effect::Moved);
    assert_eq!(ui.picks[0], [1], "Jest");
    assert_eq!(ui.step, 1, "a single-select advances");
    assert_eq!(ui.key(AskKey::Digit(3), t), Effect::Moved);
    assert_eq!(ui.picks[1], [2]);
    assert_eq!(ui.step, 1, "a multi-select stays");
    ui.key(AskKey::Next, t);
    assert_eq!(ui.key(AskKey::Digit(1), t), Effect::Moved);
    assert_eq!(
        (ui.step, ui.picks[2].as_slice()),
        (2, &[0][..]),
        "the last stays"
    );
    // Up/Down stop at the ends: Other is the last row.
    ui.key(AskKey::Up, t);
    assert_eq!(ui.cursor, 0);
    for _ in 0..5 {
        ui.key(AskKey::Down, t);
    }
    assert_eq!(ui.cursor, 2, "two options, then Other");
    // ← goes back, its pick kept.
    ui.key(AskKey::Prev, t);
    ui.key(AskKey::Prev, t);
    assert_eq!((ui.step, ui.cursor), (0, 1), "the cursor on its pick");
    ui.key(AskKey::Prev, t);
    assert_eq!(ui.step, 0);
}

#[test]
fn space_toggles_in_multi_and_enter_needs_a_check() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    ui.key(AskKey::Next, t);
    assert!(ui.picks[1].is_empty(), "nothing checked at first");
    assert_eq!(ui.key(AskKey::Enter, t), Effect::None, "needs a check");
    assert_eq!(ui.step, 1);
    ui.key(AskKey::Space, t);
    ui.key(AskKey::Down, t);
    ui.key(AskKey::Down, t);
    ui.key(AskKey::Space, t);
    assert_eq!(ui.picks[1], [0, 2]);
    ui.key(AskKey::Space, t);
    assert_eq!(ui.picks[1], [0], "toggled off");
    ui.key(AskKey::Digit(2), t);
    assert_eq!(ui.picks[1], [0, 1], "in the options' order");
    assert_eq!(ui.key(AskKey::Enter, t), Effect::Moved);
    assert_eq!(ui.step, 2, "Next");
    // Space in a single-select picks without moving on.
    ui.key(AskKey::Down, t);
    assert_eq!(ui.key(AskKey::Space, t), Effect::Moved);
    assert_eq!((ui.step, ui.picks[2].as_slice()), (2, &[1][..]));
}

#[test]
fn tab_and_letters_go_to_the_box_and_a_letter_is_forwarded() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    assert_eq!(ui.key(AskKey::Tab, t), Effect::ToBox(None));
    assert_eq!(ui.key(AskKey::Letter('p'), t), Effect::ToBox(Some('p')));
    assert_eq!(
        ui.key(AskKey::Digit(3), t),
        Effect::ToBox(None),
        "Other's number"
    );
    assert_eq!(
        ui.key(AskKey::Digit(7), t),
        Effect::ToBox(Some('7')),
        "past Other"
    );
    ui.key(AskKey::Down, t);
    ui.key(AskKey::Down, t);
    assert_eq!(
        ui.key(AskKey::Enter, t),
        Effect::ToBox(None),
        "Enter on Other"
    );
    assert_eq!(ui.key(AskKey::Space, t), Effect::ToBox(None));
    assert!(ui.picks[0].is_empty(), "nothing picked");
}

/// The user's UX bar (2026-11-23): with two or more questions the last step is a review of
/// each header and its answer; Enter there sends (an unanswered one left out), a review row
/// jumps back to its question.
#[test]
fn a_review_step_follows_the_questions_and_enter_sends() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    assert_eq!(ui.steps(), 4, "three questions and the review");
    ui.key(AskKey::Digit(1), t); // Vitest, on to CI checks
    ui.key(AskKey::Next, t); // CI checks left unanswered
    assert_eq!(ui.key(AskKey::Enter, t), Effect::Moved, "Coverage: Yes, on");
    assert!(ui.on_review());
    assert!(ui.answered(0) && !ui.answered(1) && ui.answered(2));
    assert_eq!(
        ui.review(),
        vec![
            ("Test runner".to_string(), Some("Vitest".to_string())),
            ("CI checks".to_string(), None),
            ("Coverage".to_string(), Some("Yes".to_string())),
        ]
    );
    assert_eq!(ui.key(AskKey::Digit(1), t), Effect::None, "no options here");
    // The designer: an answer missing, the first Enter lights it ("Send anyway").
    assert!(!ui.send_anyway());
    assert_eq!(ui.key(AskKey::Enter, t), Effect::Moved);
    assert!(ui.on_review() && ui.send_anyway());
    assert_eq!(ui.cursor, 1, "the light on the missing one");
    // Space opens the lit row's question; Enter there comes back to the review.
    ui.key(AskKey::Space, t);
    assert_eq!((ui.step, ui.on_review()), (1, false));
    ui.key(AskKey::Space, t); // Lint
    assert_eq!(ui.key(AskKey::Enter, t), Effect::Moved);
    assert!(ui.on_review(), "back to the review, not on to Coverage");
    assert_eq!(
        ui.key(AskKey::Enter, t),
        Effect::Send(vec![one(&["Vitest"]), one(&["Lint"]), one(&["Yes"])]),
        "all answered: Enter sends"
    );
    // Review ↑↓ move the light; ← goes to the last question.
    let mut ui = card(t0);
    ui.go_to(3);
    ui.key(AskKey::Down, t);
    ui.key(AskKey::Down, t);
    ui.key(AskKey::Down, t);
    assert_eq!(ui.cursor, 2, "stops at the last row");
    ui.key(AskKey::Prev, t);
    assert_eq!(ui.step, 2);
    // Sent anyway with two unanswered: they are left out (empty).
    let mut ui = card(t0);
    ui.key(AskKey::Digit(1), t);
    ui.go_to(3);
    ui.key(AskKey::Enter, t);
    assert_eq!(
        ui.key(AskKey::Enter, t),
        Effect::Send(vec![
            one(&["Vitest"]),
            QAnswer::default(),
            QAnswer::default()
        ])
    );
    // A review row clicked: its question, and back to the review after.
    let mut ui = card(t0);
    ui.go_to(3);
    ui.open_from_review(2);
    assert_eq!(ui.step, 2);
    ui.key(AskKey::Digit(2), t);
    assert!(ui.on_review(), "a pick there goes back to the review");
    // One question: no review, Enter sends.
    let mut ui = AskUi::new("q".into(), vec![question("Only", &["A"], false)], t0);
    assert_eq!(ui.steps(), 1);
    assert_eq!(ui.key(AskKey::Next, t), Effect::None);
}

/// The user's UX bar: "(Recommended)" (Claude's convention) shows as a tag and gets the
/// cursor; the label goes back as it was.
#[test]
fn a_recommended_option_gets_the_cursor_and_keeps_its_label() {
    assert_eq!(recommended("Vitest (Recommended)"), Some("Vitest"));
    assert_eq!(recommended("Vitest"), None);
    assert_eq!(shown_label("Jest (Recommended)"), "Jest");
    assert_eq!(shown_label("Jest"), "Jest");
    let t0 = Instant::now();
    let mut ui = AskUi::new(
        "q".into(),
        vec![question("Runner", &["Vitest", "Jest (Recommended)"], false)],
        t0,
    );
    assert_eq!(ui.cursor, 1);
    assert_eq!(
        ui.key(AskKey::Enter, later(t0)),
        Effect::Send(vec![one(&["Jest (Recommended)"])])
    );
}

#[test]
fn a_click_picks_without_the_guard() {
    let t0 = Instant::now();
    let mut ui = card(t0);
    assert_eq!(ui.click(1, t0), Effect::Moved);
    assert_eq!((ui.picks[0].as_slice(), ui.step), (&[1][..], 1));
    assert_eq!(ui.click(5, t0), Effect::None, "no such option");
}

#[test]
fn keys_in_the_first_250ms_are_ignored() {
    let t0 = Instant::now();
    let mut ui = card(t0);
    let soon = t0 + Duration::from_millis(100);
    for key in [
        AskKey::Digit(1),
        AskKey::Enter,
        AskKey::Esc,
        AskKey::Down,
        AskKey::Tab,
    ] {
        assert_eq!(ui.key(key, soon), Effect::None, "{key:?}");
    }
    assert_eq!(ui.box_enter("typed ahead", soon), Effect::None);
    assert_eq!((ui.step, ui.cursor), (0, 0));
    assert!(ui.picks.iter().all(Vec::is_empty));
    assert_eq!(ui.key(AskKey::Down, later(t0)), Effect::Moved);
}

#[test]
fn esc_skips() {
    // The designer: Esc arms Skip, a second within SKIP_ARM skips; another key, or the
    // time passing, disarms.
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    assert_eq!(ui.key(AskKey::Esc, t), Effect::Moved);
    assert!(ui.skip_armed(t));
    assert_eq!(ui.key(AskKey::Esc, t), Effect::Skip);
    let mut ui = card(t0);
    ui.key(AskKey::Esc, t);
    ui.key(AskKey::Down, t);
    assert!(!ui.skip_armed(t), "another key disarms");
    assert_eq!(
        ui.key(AskKey::Esc, t),
        Effect::Moved,
        "armed again, not skipped"
    );
    let late = t + SKIP_ARM + Duration::from_millis(1);
    assert!(!ui.skip_armed(late), "the time passed");
    assert_eq!(ui.key(AskKey::Esc, late), Effect::Moved);
}

#[test]
fn box_text_is_other_for_the_current_question() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = AskUi::new(
        "q".into(),
        vec![question("Test runner", &["Vitest", "Jest"], false)],
        t0,
    );
    ui.key(AskKey::Digit(1), t);
    let other = QAnswer {
        labels: Vec::new(),
        other: Some("Node's own".into()),
    };
    assert_eq!(
        ui.box_enter("Node's own", t),
        Effect::Send(vec![other]),
        "your words win over a single-select's pick"
    );
    // In a multi-select they join the picks; on a card of several it moves on.
    let mut ui = card(t0);
    ui.key(AskKey::Digit(1), t);
    ui.key(AskKey::Digit(1), t);
    assert_eq!(ui.box_enter("a11y", t), Effect::Moved, "on to Coverage");
    assert_eq!(ui.step, 2);
    assert_eq!(
        ui.other[1].as_deref(),
        Some("a11y"),
        "the multi-select's own words"
    );
    assert_eq!(ui.picks[1], [0]);
    // Empty: the card's own Enter (Coverage: Yes, then the review sends).
    assert_eq!(ui.box_enter("  ", t), Effect::Moved);
    assert!(ui.on_review());
    assert_eq!(
        ui.box_enter("", t),
        Effect::Send(vec![
            one(&["Vitest"]),
            QAnswer {
                labels: vec!["Lint".into()],
                other: Some("a11y".into())
            },
            one(&["Yes"]),
        ])
    );
}

#[test]
fn summary_line_truncates() {
    let qs = vec![
        question("Test runner", &["Vitest", "Jest"], false),
        question("CI checks", &["Lint", "Types"], true),
        Question {
            header: String::new(),
            text: "Should I also add a coverage report to the README?".into(),
            options: vec![option("Yes", None)],
            multi: false,
        },
    ];
    let answers = vec![
        one(&["Vitest (Recommended)"]),
        QAnswer {
            labels: vec!["Lint".into(), "Types".into()],
            other: Some("a11y".into()),
        },
        QAnswer::default(),
    ];
    assert_eq!(
        summary_line(&qs, &Reply::Answered(answers)),
        "Answered · Test runner: Vitest · CI checks: Lint, Types, a11y"
    );
    // The designer: skipped and expired list the headers with commas.
    assert_eq!(
        summary_line(&qs, &Reply::Skipped),
        "Skipped · Test runner, CI checks, Should I also add a coverage report to…"
    );
    assert_eq!(
        summary_line(&qs[..1], &Reply::Expired),
        "Not answered · Test runner"
    );
    assert_eq!(
        summary_line(&qs[2..], &Reply::Answered(Vec::new())),
        "Answered · Should I also add a coverage report to…",
        "answered elsewhere: the headers; no header: its words"
    );
    assert_eq!(
        summary_parts(&qs[..1], &Reply::Skipped),
        ("Skipped", "Test runner".to_string())
    );
    let long = vec![one(&[&"word ".repeat(60)])];
    let line = summary_line(&qs[..1], &Reply::Answered(long));
    assert_eq!(line.chars().count(), SUMMARY_CHARS);
    assert!(line.ends_with('…'), "{line}");
}

/// The designer: `question()` and the banner say the first question, and how many more.
#[test]
fn the_question_line_says_how_many_more() {
    let qs = vec![
        question("Test runner", &["Vitest"], false),
        question("CI", &["Lint"], true),
        question("Coverage", &["Yes"], false),
    ];
    assert_eq!(
        asks_line("Claude", &qs),
        "Claude asks: Test runner? (+2 more)"
    );
    assert_eq!(asks_line("Reader", &qs[..1]), "Reader asks: Test runner?");
}

/// The designer's dock rule: the copy shows while the in-chat card's top sits lower than
/// the chat's bottom less the last row's padding and the dock's height (so they swap at the
/// same pixel); a card not laid out shows it when it is under the view.
#[test]
fn the_dock_shows_while_the_card_is_below_its_place() {
    let (bottom, dock) = (600.0, 200.0);
    let line = bottom - crate::ui_tokens::chat::LAST_BOTTOM - dock;
    assert!(
        !dock_shows(Some(line), false, bottom, dock, true),
        "at the pixel: the card"
    );
    assert!(
        dock_shows(Some(line + 1.0), false, bottom, dock, true),
        "lower: the dock"
    );
    assert!(!dock_shows(Some(100.0), false, bottom, dock, true));
    assert!(
        dock_shows(None, true, bottom, dock, true),
        "under the view, not laid out"
    );
    assert!(
        !dock_shows(None, false, bottom, dock, true),
        "above the view: no dock"
    );
    assert!(
        !dock_shows(Some(900.0), true, bottom, dock, false),
        "no layout yet: none"
    );
}

#[test]
fn the_dock_is_full_compact_or_tiny() {
    use crate::ui_tokens::ask::{DOCK_MAX, TINY_DOCK_BELOW};
    assert_eq!(dock_kind(Some(200.0), 600.0), (DockKind::Full, 200.0));
    assert_eq!(
        dock_kind(Some(300.0), 600.0),
        (DockKind::Compact, 270.0),
        "over 45 % of the chat"
    );
    assert_eq!(
        dock_kind(Some(400.0), 1000.0),
        (DockKind::Compact, DOCK_MAX)
    );
    assert_eq!(
        dock_kind(None, 1000.0),
        (DockKind::Compact, DOCK_MAX),
        "not measured"
    );
    assert_eq!(
        dock_kind(Some(100.0), TINY_DOCK_BELOW - 1.0).0,
        DockKind::Tiny
    );
}

#[test]
fn the_oldest_waiting_question_is_answered_first() {
    let t0 = Instant::now();
    let asks = [
        ("b", t0 + Duration::from_secs(2)),
        ("a", t0),
        ("c", t0 + Duration::from_secs(1)),
    ];
    assert_eq!(oldest(&asks), Some("a"));
    assert_eq!(oldest::<&str>(&[]), None);
}

#[test]
fn previews_well_height_is_the_questions_max_capped() {
    let mut q = question("Runner", &["A", "B"], false);
    assert_eq!(preview_lines(&q), 0, "no previews");
    q.options[0].preview = Some("one\ntwo\nthree".into());
    q.options[1].preview = Some("one".into());
    assert_eq!(preview_lines(&q), 3, "the tallest");
    q.options[1].preview = Some("x\n".repeat(40));
    assert_eq!(preview_lines(&q), PREVIEW_MAX_LINES, "capped");
    q.multi = true;
    assert_eq!(preview_lines(&q), 0, "single-select only");
}

/// The design review (fix 1): the latest-prompt strip hides while the open ask's row is in
/// sight and its top is under the strip, so the "waiting" line is never covered.
#[test]
fn the_strip_hides_while_it_would_cover_the_card_s_head() {
    let (view_top, cover) = (100.0, 46.0);
    assert!(
        strip_covers_card(Some((120.0, 400.0)), view_top, cover),
        "its head under the strip"
    );
    assert!(
        strip_covers_card(Some((60.0, 400.0)), view_top, cover),
        "scrolled part way above: still in sight"
    );
    assert!(
        !strip_covers_card(Some((view_top + cover, 400.0)), view_top, cover),
        "just below the strip"
    );
    assert!(
        !strip_covers_card(Some((20.0, 90.0)), view_top, cover),
        "wholly above the view"
    );
    assert!(!strip_covers_card(None, view_top, cover), "not in sight");
}

/// Fix 9: the review's counter says how many are answered, standing out while some aren't.
#[test]
fn the_review_counts_the_answered() {
    let t0 = Instant::now();
    let t = later(t0);
    let mut ui = card(t0);
    assert_eq!(ui.counter(), ("1 of 3".to_string(), false));
    ui.key(AskKey::Digit(1), t);
    ui.go_to(3);
    assert_eq!(ui.counter(), ("1 of 3 answered".to_string(), true));
    ui.picks[1] = vec![0];
    ui.picks[2] = vec![1];
    assert_eq!(ui.counter(), ("3 of 3 answered".to_string(), false));
}

/// Fix 10: the box's placeholder names the question, and on the review says Enter sends
/// (the ⏎ last, where the caret doesn't cover it).
#[test]
fn the_placeholder_names_the_question_and_the_review_s_enter() {
    let t0 = Instant::now();
    let mut ui = card(t0);
    assert_eq!(ui.placeholder(), "Other answer for Test runner\u{2026}");
    ui.questions[0].header = String::new();
    assert_eq!(ui.placeholder(), "Other answer\u{2026}");
    ui.go_to(3);
    assert_eq!(ui.placeholder(), "Send your answers with \u{23ce}");
}

/// Fixes 6 and 11: the card's width from the chat's; side by side from 600 inside; under
/// 440 only the current chip; under 460 no hint.
#[test]
fn the_card_s_width_decides_its_layout() {
    use crate::ui_tokens::ask::{PAD_X, SIDE_GAP, SIDE_MIN};
    assert_eq!(
        card_width(2000.0),
        728.0,
        "the column's most, less the avatar"
    );
    assert_eq!(card_width(600.0), 600.0 - 56.0 - 32.0);
    let inner = |w: f32| w - 2.0 * PAD_X - 2.0;
    let wide = layout_for(728.0);
    assert!(wide.side_by_side && !wide.narrow_steps && wide.hint);
    assert_eq!(wide.options_w, (inner(728.0) * 0.42).max(SIDE_MIN));
    assert!(layout_for(632.0).side_by_side, "{}", inner(632.0));
    assert!(!layout_for(620.0).side_by_side, "{}", inner(620.0));
    let narrow = layout_for(450.0);
    assert!(!narrow.narrow_steps && !narrow.hint && !narrow.side_by_side);
    assert!(layout_for(439.0).narrow_steps);
    assert!(layout_for(460.0).hint);
    assert_eq!(
        layout_for(650.0).options_w,
        SIDE_MIN.max(inner(650.0) * 0.42)
    );
    let _ = SIDE_GAP;
}

/// Fix 14: with no header, a question goes by its words (cut), and a chip by its first
/// three words.
#[test]
fn a_question_with_no_header_goes_by_its_words() {
    let q = Question {
        header: String::new(),
        text: "Should I also add a coverage report to the README?".into(),
        options: vec![option("Yes", None)],
        multi: false,
    };
    assert_eq!(chip_of(&q, 0), "Should I also\u{2026}");
    assert_eq!(
        header_of(&q, 0),
        "Should I also add a coverage report to\u{2026}"
    );
    let short = Question {
        text: "Add CI?".into(),
        ..q.clone()
    };
    assert_eq!(
        (chip_of(&short, 0), header_of(&short, 0)),
        ("Add CI?".into(), "Add CI?".into())
    );
    let named = question("Test runner", &["Vitest"], false);
    assert_eq!(
        (chip_of(&named, 0), header_of(&named, 0)),
        ("Test runner".into(), "Test runner".into())
    );
}

/// Fix 4: a lane's ask goes by the subagent's type, its task after it.
#[test]
fn a_lane_asks_by_its_type_and_its_task_follows() {
    assert_eq!(
        asker("Explore", "Read the test setup"),
        (
            "Explore".to_string(),
            Some("Read the test setup".to_string())
        )
    );
    assert_eq!(asker("", "Reader"), ("Reader".to_string(), None));
    assert_eq!(
        asker("reviewer", "reviewer"),
        ("reviewer".to_string(), None)
    );
}

/// The designer's second look: a label that ends a sentence ("?", "." or "!") is joined to
/// its answer by a space, not ": "; the answers' ranges are what the line draws brighter.
#[test]
fn a_label_ending_a_sentence_joins_its_answer_with_a_space() {
    let qs = vec![
        question("Test runner", &["Vitest"], false),
        Question {
            header: String::new(),
            text: "Should I add a coverage report?".into(),
            options: vec![option("No", None)],
            multi: false,
        },
    ];
    let reply = Reply::Answered(vec![one(&["Vitest"]), one(&["No"])]);
    let (head, rest, answers) = summary_spans(&qs, &reply);
    assert_eq!(head, "Answered");
    assert_eq!(
        rest,
        "Test runner: Vitest · Should I add a coverage report? No"
    );
    let shown: Vec<&str> = answers.iter().map(|r| &rest[r.clone()]).collect();
    assert_eq!(shown, ["Vitest", "No"]);
    assert_eq!(summary_parts(&qs, &reply), (head, rest.clone()));
    // Cut short: no range runs past what is kept.
    let long = Reply::Answered(vec![one(&[&"word ".repeat(60)]), one(&["No"])]);
    let (_, rest, answers) = summary_spans(&qs, &long);
    assert!(
        answers
            .iter()
            .all(|r| r.end <= rest.len() && r.start < r.end)
    );
    assert!(!summary_spans(&qs, &Reply::Skipped).2.iter().any(|_| true));
}

/// The designer's second look: a preview line that runs past the well's text width fades
/// at its right edge (the width from the card's layout, a monospace advance per character).
#[test]
fn a_preview_running_past_the_well_fades_at_its_edge() {
    use crate::ui_tokens::ask::{PAD_X, SIDE_GAP, WELL_PAD_X};
    let wide = layout_for(728.0);
    let inner = 728.0 - 2.0 * PAD_X - 2.0;
    assert_eq!(
        wide.well_text_w,
        inner - wide.options_w - SIDE_GAP - 2.0 * WELL_PAD_X
    );
    let stacked = layout_for(500.0);
    assert_eq!(
        stacked.well_text_w,
        500.0 - 2.0 * PAD_X - 2.0 - 2.0 * WELL_PAD_X
    );
    let fits = (wide.well_text_w / MONO_ADVANCE) as usize;
    assert!(!preview_overflows(&"x".repeat(fits), wide.well_text_w));
    assert!(preview_overflows(
        &format!("short\n{}", "x".repeat(fits + 1)),
        wide.well_text_w
    ));
}

// ---- 2026-11-24: agy's questions, answered by a message ----

fn q(text: &str, labels: &[&str], multi: bool) -> Question {
    Question {
        text: text.into(),
        ..question("", labels, multi)
    }
}

#[test]
fn answer_message_says_each_answer_on_its_line() {
    let runner = q(
        "Which test runner should code/my-app use?",
        &["(Recommended) Vitest", "Jest"],
        false,
    );
    // The exact line agy took in the recording.
    assert_eq!(
        answer_message(
            std::slice::from_ref(&runner),
            &[one(&["(Recommended) Vitest"])]
        )
        .as_deref(),
        Some(
            "My answers to your questions:\n- Which test runner should code/my-app use? \u{2192} Vitest"
        )
    );
    let checks = q(
        "Which checks?",
        &["Lint", "Format (Recommended)", "Test"],
        true,
    );
    let other = QAnswer {
        labels: Vec::new(),
        other: Some("  Mocha  ".into()),
    };
    let both = QAnswer {
        labels: vec!["Lint".into(), "Format (Recommended)".into()],
        other: Some("and docs".into()),
    };
    let qs = [runner.clone(), checks.clone()];
    // Multi: the labels joined; Other: your own words; Recommended left out either way.
    assert_eq!(
        answer_message(&qs, &[other.clone(), both]).as_deref(),
        Some(
            "My answers to your questions:\n\
                 - Which test runner should code/my-app use? \u{2192} Mocha\n\
                 - Which checks? \u{2192} Lint, Format, and docs"
        )
    );
    // An unanswered question is left out; none answered: nothing to send.
    assert_eq!(
        answer_message(&qs, &[QAnswer::default(), one(&["Test"])]).as_deref(),
        Some("My answers to your questions:\n- Which checks? \u{2192} Test")
    );
    assert_eq!(
        answer_message(&qs, &[QAnswer::default(), QAnswer::default()]),
        None
    );
    let blank = QAnswer {
        labels: Vec::new(),
        other: Some("   ".into()),
    };
    assert_eq!(answer_message(&qs[..1], &[blank]), None);
}

#[test]
fn a_leading_recommended_mark_is_a_tag_too() {
    assert_eq!(recommended("(Recommended) Vitest"), Some("Vitest"));
    assert_eq!(recommended("Vitest (Recommended)"), Some("Vitest"));
    assert_eq!(recommended("(Recommended)"), None);
    assert_eq!(shown_label("(Recommended) Vitest"), "Vitest");
    // The cursor starts on it.
    let ui = AskUi::new(
        "q".into(),
        vec![q("Which?", &["Jest", "(Recommended) Vitest"], false)],
        Instant::now(),
    );
    assert_eq!(ui.cursor, 1);
}

#[test]
fn a_question_not_waited_on_says_it_was_asked() {
    let qs = [
        q("Which runner?", &["a"], false),
        q("Which checks?", &["b"], true),
    ];
    assert_eq!(asked_line("agy", &qs[..1]), "agy asked: Which runner?");
    assert_eq!(asked_line("agy", &qs), "agy asked: Which runner? (+1 more)");
}
