//! The chore's rows in Settings: their own group, last on General, found by "tmp" in ⌘K.

use crate::preferences::{Control, Section, palette_settings};

#[test]
fn general_has_the_temp_files_group() {
    let general = Section::General.groups();
    let last = general.last().expect("General has groups");
    assert_eq!(last.title, "Temp files");
    assert_eq!(last.rows, [Control::TempFiles, Control::TempKeep]);
}

#[test]
fn the_palette_finds_tmp_on_general() {
    let all = palette_settings();
    let tmp = all.iter().find(|s| s.keywords.contains(&"tmp"));
    assert_eq!(tmp.map(|s| s.section), Some(Section::General));
}
