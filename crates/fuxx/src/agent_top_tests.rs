use super::*;
use crate::agent_tab::Colors;
use fuxx_ui::theme::tokens::{MARK_MIN, contrast};
use std::time::Duration;

#[test]
fn context_warning_past_80_percent() {
    assert!(!context_warning(None));
    assert!(!context_warning(Some(80)));
    assert!(context_warning(Some(81)));
}

#[test]
fn a_turn_records_how_long_it_worked() {
    let t0 = Instant::now();
    let mut top = TopState::default();
    top.observe_at(Status::Working, false, None, None, t0);
    assert_eq!(top.took, None);
    top.observe_at(
        Status::Working,
        false,
        None,
        None,
        t0 + Duration::from_secs(10),
    );
    top.observe_at(
        Status::Done,
        false,
        None,
        None,
        t0 + Duration::from_secs(42),
    );
    assert_eq!(top.took, Some(Duration::from_secs(42)));
    top.observe_at(
        Status::Working,
        false,
        None,
        None,
        t0 + Duration::from_secs(50),
    );
    assert_eq!(top.took, None, "a new turn clears it");
}

#[test]
fn the_meter_bands_at_70_and_90() {
    assert_eq!(band(0), Band::Ok);
    assert_eq!(band(69), Band::Ok);
    assert_eq!(band(70), Band::Caution);
    assert_eq!(band(89), Band::Caution);
    assert_eq!(band(90), Band::Critical);
    assert_eq!(band(100), Band::Critical);
}

#[test]
fn the_meter_fills_its_share_and_shows_any_use() {
    assert_eq!(meter_fill(0, 56.0), 0.0);
    assert_eq!(meter_fill(1, 56.0), 2.0);
    assert_eq!(meter_fill(50, 56.0), 28.0);
    assert_eq!(meter_fill(100, 56.0), 56.0);
}

#[test]
fn the_delta_shows_only_a_rise_from_a_known_cost() {
    assert_eq!(cost_delta(None, Some(1.0)), None);
    assert_eq!(
        cost_delta(Some(3.57), Some(3.99)).as_deref(),
        Some("+$0.42")
    );
    assert_eq!(cost_delta(Some(1.0), Some(1.0)), None);
    assert_eq!(cost_delta(Some(2.0), Some(1.0)), None);
    assert_eq!(cost_delta(Some(1.0), None), None);
}

#[test]
fn narrow_bars_drop_the_delta_then_the_label_then_the_meter() {
    let all = Trim {
        delta: true,
        label: true,
        meter: true,
    };
    assert_eq!(trim(500.0), all);
    assert_eq!(trim(480.0), all);
    assert_eq!(
        trim(450.0),
        Trim {
            delta: false,
            ..all
        }
    );
    assert_eq!(
        trim(400.0),
        Trim {
            delta: false,
            label: false,
            meter: true
        }
    );
    assert_eq!(
        trim(300.0),
        Trim {
            delta: false,
            label: false,
            meter: false
        }
    );
}

#[test]
fn the_pill_says_the_state_in_the_bar_s_words() {
    let theme = fuxx_ui::theme::Theme::default();
    // Your word (2026-11-21): "working change to cultivating…".
    assert_eq!(pill(Status::Working, false, &theme).word, "Cultivating…");
    assert_eq!(pill(Status::Waiting, false, &theme).word, "Needs input");
    assert_eq!(pill(Status::Done, false, &theme).word, "Done");
    assert_eq!(pill(Status::Idle, false, &theme).word, "Idle");
    let stopping = pill(Status::Working, true, &theme);
    assert_eq!(stopping.word, "Stopping…");
    assert_eq!(stopping.mark, PillMark::Status(Status::Working));
    assert_eq!(pill(Status::Done, false, &theme).mark, PillMark::DoneCheck);
    assert_eq!(pill(Status::Idle, false, &theme).fill, None);
    assert!(pill(Status::Working, false, &theme).fill.is_some());
}

/// Spec A §D: every word on its pill, the meter on the page and its track, the tool name and
/// the hovered chevron on a hovered row, in every theme.
#[test]
fn the_bar_and_rows_meet_the_floors_in_every_theme() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colors::of(&theme);
        for (status, stopping) in [
            (Status::Working, false),
            (Status::Waiting, false),
            (Status::Done, false),
            (Status::Idle, false),
            (Status::Working, true),
        ] {
            let p = pill(status, stopping, &theme);
            let on = p.fill.unwrap_or(c.page);
            let got = contrast(p.word_ink, on);
            assert!(got >= TEXT_MIN - 0.01, "{name}: {} {got:.2}", p.word);
        }
        for (what, fill) in [
            ("ok", c.meter_ok),
            ("caution", c.meter_caution),
            ("critical", c.meter_critical),
        ] {
            for (on, bg) in [("page", c.page), ("track", c.meter_track)] {
                let got = contrast(fill, bg);
                assert!(
                    got >= MARK_MIN - 0.01,
                    "{name}: meter {what} on {on} {got:.2}"
                );
            }
        }
        for (what, fg, on) in [
            ("tool name on a hovered row", c.tool_name, c.row_hover),
            ("tool name on a row", c.tool_name, c.panel),
            ("hovered chevron", c.panel_text, c.row_hover),
            ("caution percent", c.pct_caution, c.page),
            ("critical percent", c.pct_critical, c.page),
        ] {
            let got = contrast(fg, on);
            assert!(got >= TEXT_MIN - 0.01, "{name}: {what} {got:.2}");
        }
    }
}

#[test]
fn a_turn_that_raises_the_cost_shows_what_it_added_until_the_next_starts() {
    let mut top = TopState::default();
    top.observe(Status::Working, false, None, None);
    top.observe(Status::Done, false, Some(3.57), None);
    assert_eq!(top.delta, None, "the first cost has nothing to add to");
    top.observe(Status::Working, false, Some(3.57), None);
    top.observe(Status::Done, false, Some(3.99), None);
    assert_eq!(top.delta.as_deref(), Some("+$0.42"));
    let shown = top.delta_key;
    top.observe(Status::Done, false, Some(3.99), None);
    assert_eq!(
        top.delta_key, shown,
        "nothing new: its fade isn't started again"
    );
    top.observe(Status::Working, false, Some(3.99), None);
    assert_eq!(top.delta, None, "the next turn's start clears it");
}

#[test]
fn each_new_context_value_moves_the_meter_from_the_last() {
    let mut top = TopState::default();
    top.observe(Status::Working, false, None, Some(20));
    let first = top.context_key;
    assert_eq!(top.context_from, None, "the first value appears, no glide");
    top.observe(Status::Working, false, None, Some(20));
    assert_eq!(top.context_key, first, "the same value: no glide");
    top.observe(Status::Working, false, None, Some(30));
    assert_eq!(top.context_key, first + 1);
    assert_eq!(top.context_from, Some(20));
}

#[test]
fn a_change_of_state_keys_the_pill_s_blend() {
    let mut top = TopState::default();
    top.observe(Status::Idle, false, None, None);
    let k = top.pill_key;
    top.observe(Status::Idle, false, None, None);
    assert_eq!(top.pill_key, k);
    top.observe(Status::Working, false, None, None);
    assert_eq!(top.pill_key, k + 1);
    assert_eq!(top.pill_from, Some((Status::Idle, false)));
    top.observe(Status::Working, true, None, None);
    assert_eq!(top.pill_key, k + 2, "a stop asked is a new state too");
}

/// `/clear`: the cost goes, and what the last turn added with it.
#[test]
fn a_cleared_cost_takes_its_delta_with_it() {
    let mut top = TopState::default();
    top.observe(Status::Done, false, Some(1.0), None);
    top.observe(Status::Done, false, Some(1.5), None);
    assert!(top.delta.is_some());
    top.observe(Status::Done, false, None, None);
    assert_eq!(top.delta, None);
}

/// The review's finding 4: a change's animation plays once, when it happens; drawn again
/// later (the tab shown again) it is drawn at its end.
#[test]
fn a_change_animates_only_while_it_is_new() {
    use std::time::{Duration, Instant};
    let t0 = Instant::now();
    let mut top = TopState::default();
    top.observe_at(Status::Idle, false, None, None, t0);
    top.observe_at(Status::Working, false, None, Some(20), t0);
    let ms = Duration::from_millis;
    assert!(animating(top.pill_at, t0 + ms(100), ms(200)), "mid-blend");
    assert!(
        !animating(top.pill_at, t0 + ms(250), ms(200)),
        "over: its end"
    );
    assert!(!animating(None, t0, ms(200)), "no change: nothing to play");
    assert_eq!(top.context_at, Some(t0));
    top.observe_at(Status::Working, false, None, Some(20), t0 + ms(900));
    assert_eq!(top.context_at, Some(t0), "the same value: no new glide");
}
