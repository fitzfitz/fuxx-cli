use super::text::through;
use super::{erase, next_char, prev_char, word_end, word_start};

#[test]
fn backspace_erases_the_selection_or_the_character_before_the_caret() {
    let text = "localhost:3000";
    assert_eq!(erase(text, &(14..14), prev_char), 13..14, "at the end");
    assert_eq!(
        erase(text, &(5..5), prev_char),
        4..5,
        "mid-name: the one before it"
    );
    assert_eq!(erase(text, &(0..13), prev_char), 0..13, "the selection");
    assert_eq!(
        erase(text, &(0..0), prev_char),
        0..0,
        "nothing before the caret"
    );
    assert_eq!(erase("héé", &(5..5), prev_char), 3..5, "a whole character");
}

#[test]
fn delete_erases_after_the_caret_and_cmd_backspace_everything_before_it() {
    let text = "api server";
    assert_eq!(erase(text, &(3..3), next_char), 3..4);
    assert_eq!(
        erase(text, &(10..10), next_char),
        10..10,
        "nothing after the end"
    );
    assert_eq!(erase(text, &(4..4), |_, _| 0), 0..4);
    assert_eq!(erase(text, &(1..6), |_, _| 0), 1..6, "the selection");
}

#[test]
fn the_caret_moves_by_whole_characters() {
    let text = "héé";
    assert_eq!(next_char(text, 0), 1);
    assert_eq!(next_char(text, 1), 3);
    assert_eq!(next_char(text, 5), 5, "the end stays");
    assert_eq!(prev_char(text, 5), 3);
    assert_eq!(prev_char(text, 0), 0, "the start stays");
}

#[test]
fn option_arrows_move_by_words() {
    let text = "my-api  server_2";
    assert_eq!(word_start(text, text.len()), 8, "back to server_2");
    assert_eq!(word_start(text, 8), 3, "over the spaces to api");
    assert_eq!(word_start(text, 3), 0);
    assert_eq!(word_end(text, 0), 2, "my");
    assert_eq!(word_end(text, 2), 6, "over - to the end of api");
    assert_eq!(word_end(text, 6), text.len());
}

/// A box with a filter shows what the filter makes of the text, the caret still after what it was after.
#[test]
fn a_filtered_box_keeps_the_caret_where_you_typed() {
    let dashed: fn(&str) -> String = |s| s.trim_start().to_lowercase().replace(' ', "-");
    assert_eq!(through(dashed, "My Tab", 6), ("my-tab".into(), 6));
    assert_eq!(through(dashed, "My Tab", 2), ("my-tab".into(), 2));
    assert_eq!(through(dashed, "  a b", 3), ("a-b".into(), 1));
    let short: fn(&str) -> String = |s| s.chars().take(3).collect();
    assert_eq!(through(short, "abXc", 3), ("abX".into(), 3));
    assert_eq!(through(short, "abcd", 4), ("abc".into(), 3));
}

/// How often a box with the keyboard says `Cancel`: after Escape, then after its window goes to the back.
fn cancels(stays: bool, cx: &mut gpui::TestAppContext) -> [usize; 2] {
    use gpui::Focusable;
    let (input, cx) = cx.add_window_view(|window, cx| {
        let mut input = super::NameInput::new("typed".into(), window, cx);
        if stays {
            input.stays();
        }
        input
    });
    let said = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = said.clone();
    cx.update(|window, cx| {
        let cancel = |e: &super::NameInputEvent| matches!(e, super::NameInputEvent::Cancel);
        cx.subscribe(&input, move |_, e, _| {
            count.set(count.get() + usize::from(cancel(e)))
        })
        .detach();
        window.activate_window();
        input.focus_handle(cx).focus(window, cx);
    });
    cx.run_until_parked();
    cx.dispatch_action(super::Cancel);
    let escape = said.get();
    cx.deactivate_window();
    [escape, said.get()]
}

#[gpui::test]
fn a_box_that_stays_says_cancel_only_on_escape(cx: &mut gpui::TestAppContext) {
    assert_eq!(cancels(true, cx), [1, 1], "another app in front");
}

#[gpui::test]
fn any_other_box_says_cancel_when_it_loses_the_keyboard(cx: &mut gpui::TestAppContext) {
    assert_eq!(cancels(false, cx), [1, 2]);
}

#[gpui::test]
fn it_tells_whether_the_caret_is_at_the_end(cx: &mut gpui::TestAppContext) {
    let (input, cx) =
        cx.add_window_view(|window, cx| super::NameInput::new("typed".into(), window, cx));
    let mut at_end = |range: Option<std::ops::Range<usize>>| {
        input.update(cx, |input, _| {
            match range {
                Some(range) => input.select_range(range),
                None => input.set_text(String::new()),
            }
            input.at_end()
        })
    };
    assert!(at_end(Some(5..5)));
    assert!(!at_end(Some(2..2)), "in the middle");
    assert!(!at_end(Some(0..5)), "all of it is selected");
    assert!(at_end(None), "an empty box");
}
