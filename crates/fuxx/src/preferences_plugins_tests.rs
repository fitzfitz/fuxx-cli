use super::*;

#[test]
fn version_shows_the_release_only_when_it_says_more() {
    let tag = |t: &str| Installed::Tag(t.into());
    assert_eq!(version_text("1.0.0", &tag("1.0.0")), "1.0.0");
    assert_eq!(version_text("1.0.0", &tag("v1.0.0")), "1.0.0");
    assert_eq!(version_text("1.0.0", &tag("v1.0.2")), "1.0.0 (v1.0.2)");
    assert_eq!(
        version_text("1.0.0", &Installed::Commit("abcdef0123".into())),
        "1.0.0 (abcdef0)"
    );
}

#[test]
fn a_number_field_saves_numbers_and_puts_back_the_rest() {
    assert_eq!(number_edit("1.5", "3"), NumberEdit::Save("1.5".into()));
    assert_eq!(number_edit(" 2 ", "3"), NumberEdit::Save("2".into()));
    assert_eq!(number_edit("3", "3"), NumberEdit::Keep);
    // The same number written another way changes nothing either.
    assert_eq!(number_edit("3.0", "3"), NumberEdit::Keep);
    assert_eq!(number_edit("abc", "3"), NumberEdit::Revert);
    assert_eq!(number_edit("", "3"), NumberEdit::Revert);
    assert_eq!(number_edit("1e3", "3"), NumberEdit::Revert);
}

#[test]
fn leaving_an_untouched_field_saves_nothing() {
    // The page put `3` in the field; a plugin update made the default 4 meanwhile.
    assert_eq!(number_left("3", "3", "4"), NumberEdit::Keep);
    assert_eq!(number_left(" 3 ", "3", "4"), NumberEdit::Keep);
    // Typed something: as Enter.
    assert_eq!(number_left("2", "3", "4"), NumberEdit::Save("2".into()));
    assert_eq!(number_left("4", "3", "4"), NumberEdit::Keep);
    assert_eq!(number_left("x", "3", "4"), NumberEdit::Revert);
}

#[test]
fn a_field_takes_a_changed_value_unless_it_has_focus() {
    assert_eq!(field_refresh("3", "4", false), Some("4".to_string()));
    assert_eq!(field_refresh("3", "4", true), None);
    assert_eq!(field_refresh("3", "3", false), None);
}

#[test]
fn a_switch_flips_on_and_off() {
    assert_eq!(flipped("on"), "off");
    assert_eq!(flipped("off"), "on");
}

#[test]
fn themes_are_counted() {
    assert_eq!(themes_text(1), "1 theme");
    assert_eq!(themes_text(2), "2 themes");
}
