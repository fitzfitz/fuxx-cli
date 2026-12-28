use super::*;

/// Chore 30: the fold row's words carry no arrow glyph; its chevron is an icon (up to fold
/// back, right to open the earlier lines).
#[test]
fn the_fold_row_is_words_and_a_chevron() {
    use fuxx_ui::icons::Icon;
    assert_eq!(
        fold_of(0),
        Fold {
            words: "Show less".into(),
            chevron: Icon::ChevronUp
        }
    );
    assert_eq!(
        fold_of(12),
        Fold {
            words: "12 earlier lines".into(),
            chevron: Icon::ChevronRight
        }
    );
}
