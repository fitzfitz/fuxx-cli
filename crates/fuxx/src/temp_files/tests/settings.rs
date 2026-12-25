//! The chore's rows in Settings: their own group, first on Storage since M11be (it was last on
//! General), found by "tmp" in ⌘K.

use crate::preferences::{Control, Section, palette_settings};

#[test]
fn storage_has_the_temp_files_group() {
    let storage = Section::Storage.groups();
    let first = storage.first().expect("Storage has groups");
    assert_eq!(first.title, "Temp files");
    assert_eq!(first.rows, [Control::TempFiles, Control::TempKeep]);
}

#[test]
fn the_palette_finds_tmp_on_storage() {
    let all = palette_settings();
    let tmp = all.iter().find(|s| s.keywords.contains(&"tmp"));
    assert_eq!(tmp.map(|s| s.section), Some(Section::Storage));
}
