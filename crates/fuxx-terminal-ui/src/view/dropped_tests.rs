use std::path::PathBuf;

use super::{shell_escaped, typed_paths};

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
