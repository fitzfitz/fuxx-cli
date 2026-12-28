use super::*;

#[test]
fn running_words_say_how_many() {
    assert_eq!(running_words(1), "1 running");
    assert_eq!(running_words(2), "2 running");
}
