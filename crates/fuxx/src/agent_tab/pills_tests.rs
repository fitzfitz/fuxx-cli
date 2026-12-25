use super::*;

fn pp(path: &str, is_dir: bool) -> DraggedPath {
    DraggedPath {
        path: PathBuf::from(path),
        is_dir,
    }
}

#[test]
fn a_pill_says_the_path_as_the_at_list_would() {
    let cwd = Path::new("/home/me/code/my-app");
    assert_eq!(
        pill_text(cwd, Path::new("/home/me/code/my-app/src/main.rs"), false),
        "src/main.rs"
    );
    // A folder ends in "/"; one outside the agent's folder is whole.
    assert_eq!(
        pill_text(cwd, Path::new("/home/me/code/my-app/src"), true),
        "src/"
    );
    assert_eq!(
        pill_text(cwd, Path::new("/home/me/code/fuxx-cli/src/lib.rs"), false),
        "/home/me/code/fuxx-cli/src/lib.rs"
    );
}

#[test]
fn chips_say_the_name_and_a_parent_where_two_names_clash() {
    let paths = [
        pp("/a/code/my-app/src/main.rs", false),
        pp("/a/code/my-app/cli/main.rs", false),
        pp("/a/code/my-app/docs", true),
        pp("/a/code/my-app/README.md", false),
    ];
    assert_eq!(
        pill_labels(&paths),
        ["src/main.rs", "cli/main.rs", "docs/", "README.md"]
    );
}

#[test]
fn pills_go_in_with_spaces_around_them() {
    let pills = ["src/main.rs".to_string(), "docs/".to_string()];
    assert_eq!(spaced(&pills, None), "src/main.rs docs/ ");
    assert_eq!(spaced(&pills, Some(' ')), "src/main.rs docs/ ");
    assert_eq!(spaced(&pills, Some('\n')), "src/main.rs docs/ ");
    assert_eq!(spaced(&pills[..1], Some('k')), " src/main.rs ");
    assert_eq!(spaced(&[], Some('k')), "");
}

#[test]
fn the_pills_in_a_text_are_found_on_word_edges_once_each() {
    let pills = ["src/main.rs".to_string(), "docs/".to_string()];
    assert_eq!(
        pills_in("see docs/ and src/main.rs, again src/main.rs", &pills),
        ["docs/", "src/main.rs"]
    );
    assert_eq!(
        pills_in("code/src/main.rs is another", &pills),
        Vec::<String>::new()
    );
}

#[test]
fn a_dropped_path_is_typed_shell_escaped() {
    assert_eq!(shell_escaped("/tmp/notes.md"), "/tmp/notes.md");
    assert_eq!(
        shell_escaped("/tmp/My File (1).txt"),
        "/tmp/My\\ File\\ \\(1\\).txt"
    );
    assert_eq!(shell_escaped("/tmp/it's $HOME"), "/tmp/it\\'s\\ \\$HOME");
    assert_eq!(shell_escaped("/tmp/café"), "/tmp/café");
    assert_eq!(shell_escaped("/tmp/a\nb"), "'/tmp/a\nb'");
    assert_eq!(
        typed_paths(&[PathBuf::from("/tmp/a b"), PathBuf::from("/tmp/c")]),
        "/tmp/a\\ b /tmp/c "
    );
    assert_eq!(typed_paths(&[]), "");
}
