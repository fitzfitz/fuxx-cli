use super::*;

#[test]
fn names_parse_back_and_unknown_ones_do_not() {
    for c in TabColor::ALL {
        assert_eq!(TabColor::parse(c.name()), Some(c));
    }
    assert_eq!(TabColor::parse("brown"), None);
    assert_eq!(TabColor::parse("Blue"), None);
    // Eleven distinct colours.
    let bases: std::collections::HashSet<_> = TabColor::ALL
        .map(|c| (c.base().r, c.base().g, c.base().b))
        .into();
    assert_eq!(bases.len(), 11);
}

#[test]
fn all_is_in_declaration_order() {
    // `UiColors::tab` indexes its table by `c as usize`.
    assert!(
        TabColor::ALL
            .iter()
            .enumerate()
            .all(|(i, &c)| c as usize == i)
    );
}
