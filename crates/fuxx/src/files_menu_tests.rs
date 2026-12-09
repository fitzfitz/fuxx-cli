use super::*;

#[test]
fn the_trash_sheet_names_the_item_and_how_to_put_it_back() {
    assert_eq!(
        trash_sheet_text("main.rs"),
        (
            "Move \u{201c}main.rs\u{201d} to the Trash?".to_string(),
            "You can put it back with \u{2318}Z or from the Trash in Finder."
        )
    );
}

#[test]
fn rename_selects_the_name_before_its_extension() {
    assert_eq!(stem_end("main.rs", false), 4);
    assert_eq!(stem_end("archive.tar.gz", false), 11);
    assert_eq!(stem_end(".gitignore", false), 10);
    assert_eq!(stem_end("Makefile", false), 8);
    assert_eq!(stem_end("my.folder", true), 9);
    assert_eq!(stem_end("é.rs", false), "é".len());
}

#[test]
fn a_name_must_be_new_whole_and_without_a_slash() {
    assert_eq!(name_problem("notes.md", false), None);
    assert_eq!(
        name_problem("notes.md", true).as_deref(),
        Some("\u{201c}notes.md\u{201d} is already here.")
    );
    assert_eq!(name_problem("  ", false).as_deref(), Some("Type a name."));
    assert_eq!(
        name_problem("a/b", false).as_deref(),
        Some("A name can\u{2019}t have \u{201c}/\u{201d} in it.")
    );
    for dots in [".", ".."] {
        assert_eq!(
            name_problem(dots, false).as_deref(),
            Some("That name is taken by the system."),
            "{dots}"
        );
    }
}

#[test]
fn a_trashed_item_goes_and_comes_back_but_never_over_a_new_one() {
    let dir = fuxx_base::test_temp::dir("files-menu-trash");
    let (folder, trash) = (dir.join("w"), dir.join("trash"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(&trash).unwrap();
    let file = folder.join("main.rs");
    std::fs::write(&file, "fn main() {}").unwrap();
    let went = trash_item(&file, Some(&trash)).unwrap();
    assert!(!file.exists() && went.starts_with(&trash) && went.exists());
    // Another of the same name trashed: kept apart.
    std::fs::write(&file, "again").unwrap();
    let second = trash_item(&file, Some(&trash)).unwrap();
    assert_ne!(second, went);
    // Back: not over the one now there.
    std::fs::write(&file, "new").unwrap();
    assert!(put_back(&went, &file).is_err());
    std::fs::remove_file(&file).unwrap();
    put_back(&went, &file).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "fn main() {}");
    assert!(!went.exists());
}

fn row(rel: &str, depth: usize, is_dir: bool) -> Row {
    Row {
        rel: PathBuf::from(rel),
        depth,
        is_dir,
        expanded: is_dir,
        mark: None,
        more: None,
    }
}

#[test]
fn the_new_box_sits_under_its_folder() {
    let rows = [
        row("src", 0, true),
        row("src/main.rs", 1, false),
        row("README.md", 0, false),
    ];
    assert_eq!(new_row_at(&rows, Path::new("")), 0);
    assert_eq!(new_row_at(&rows, Path::new("src")), 1);
    // A folder not shown (filtered away): the top.
    assert_eq!(new_row_at(&rows, Path::new("docs")), 0);
}
