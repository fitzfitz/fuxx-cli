use super::*;

#[test]
fn home_is_the_home_variable() {
    // The test process's own $HOME (set in every shell and in CI).
    let expected = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    assert_eq!(home(), expected);
}

#[test]
fn under_home_a_folder_starts_with_a_tilde() {
    let home = Some(Path::new("/Users/me"));
    assert_eq!(home_relative(Path::new("/Users/me"), home), "~");
    assert_eq!(
        home_relative(Path::new("/Users/me/code/api"), home),
        "~/code/api"
    );
    // Only whole folder names: /Users/meow isn't under /Users/me.
    assert_eq!(
        home_relative(Path::new("/Users/meow/x"), home),
        "/Users/meow/x"
    );
    assert_eq!(home_relative(Path::new("/tmp"), home), "/tmp");
    assert_eq!(home_relative(Path::new("/Users/me/x"), None), "/Users/me/x");
}
