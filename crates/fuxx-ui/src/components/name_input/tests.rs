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
