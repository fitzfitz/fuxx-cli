use super::*;

#[test]
fn home_is_the_home_variable() {
    // The test process's own $HOME (set in every shell and in CI).
    let expected = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    assert_eq!(home(), expected);
}
