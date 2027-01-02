use super::*;

#[test]
fn the_strip_says_who_has_the_page() {
    let who = Who {
        id: 1,
        name: "Claude".into(),
        turns: true,
        thinks: true,
    };
    let read = |shows| {
        let says = Says::new(shows);
        let part = |r: &Range<usize>| says.words[r.clone()].to_string();
        (part(&says.bold), part(&says.dim), says.gives, says.words)
    };
    let line = |bold: &str, dim: &str, gives, words: &str| {
        (bold.to_string(), dim.to_string(), gives, words.to_string())
    };
    assert_eq!(
        read(Shows::Using(&who)),
        line("Claude", "", false, "Claude is using this page")
    );
    assert_eq!(
        read(Shows::Thinking(&who)),
        line("Claude", "", false, "Claude is thinking about this page")
    );
    assert_eq!(
        read(Shows::Typing(&who)),
        line(
            "Claude",
            " waits while you type",
            false,
            "Claude waits while you type"
        )
    );
    let yours = |waits| read(Shows::Yours { who: &who, waits });
    let have = "You have the page.";
    assert_eq!(yours(false), line(have, "", true, have));
    assert_eq!(
        yours(true),
        line(
            have,
            " Claude is waiting",
            true,
            "You have the page. Claude is waiting"
        )
    );
}
