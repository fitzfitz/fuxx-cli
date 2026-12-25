use super::*;

/// A file tab takes the palette's file rows, leaves the right sidebar on what it followed, and has no pop out, classic
/// view or mark; its tooltip is its path.
#[test]
fn a_file_tab_answers_the_file_rows_only() {
    let f = file_facts(&FileData::new(
        "/w/a.rs".into(),
        crate::layout_model::FileMode::Plain,
    ));
    assert_eq!(f.scope, crate::palette_items::Focused::File);
    assert_eq!(f.follow, crate::right_sidebar::Follow::Keep);
    assert!(!f.pops_out && !f.attachable);
    assert_eq!(f.classic, None);
    assert_eq!(f.mark, None);
    assert_eq!(f.tip.as_deref(), Some("/w/a.rs"));
}
