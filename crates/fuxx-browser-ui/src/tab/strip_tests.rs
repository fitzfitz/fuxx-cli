use super::*;

#[test]
fn a_question_says_who_asks_first() {
    let dialog = Dialog::new(
        "localhost:3000",
        "Delete this\naccount?",
        Asks::Confirm,
        false,
    );
    let (words, who) = said(&dialog);
    assert_eq!(words, "localhost:3000 asks: Delete this account?");
    assert_eq!(&words[who], "localhost:3000 asks:");
}
