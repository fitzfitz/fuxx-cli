use super::*;

#[test]
fn web_and_mail_links_drag_as_addresses() {
    let cwd = Path::new("/w/my-app");
    assert_eq!(
        drag_out_of(cwd, "https://x.dev/a"),
        Some(DragOut::Url("https://x.dev/a".into()))
    );
    assert_eq!(
        drag_out_of(cwd, "mailto:a@b.c"),
        Some(DragOut::Url("mailto:a@b.c".into()))
    );
}

#[test]
fn only_a_file_on_disk_drags_as_a_file() {
    let dir = fuxx_base::test_temp::dir("drag-out");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let file = dir.join("src/api.rs");
    std::fs::write(&file, "fn main() {}\n").unwrap();
    assert_eq!(drag_out_of(&dir, "src/api.rs"), Some(DragOut::File(file)));
    assert_eq!(drag_out_of(&dir, "src/gone.rs"), None, "not on disk");
    assert_eq!(drag_out_of(&dir, "src"), None, "a folder");
    assert_eq!(drag_out_of(&dir, "#setup"), None, "a heading");
    assert_eq!(drag_out_of(&dir, "ftp://x.dev"), None, "another scheme");
}
