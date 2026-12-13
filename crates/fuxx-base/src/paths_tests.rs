use super::*;

#[test]
fn home_is_the_home_variable() {
    // The test process's own $HOME (set in every shell and in CI).
    assert_eq!(home(), home_from(std::env::var_os("HOME")));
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

/// An empty or relative `$HOME` is never a home folder (a cache or a config written there would land
/// in whatever folder fuxx was started from): it counts as unset.
#[test]
fn a_relative_or_empty_home_counts_as_unset() {
    use std::ffi::OsString;
    assert_eq!(home_from(None), None);
    assert_eq!(home_from(Some(OsString::from(""))), None);
    assert_eq!(home_from(Some(OsString::from("me/home"))), None);
    assert_eq!(
        home_from(Some(OsString::from("/Users/me"))),
        Some(PathBuf::from("/Users/me"))
    );
}

/// `cli`'s old `tildify` cases (Arch 2c: `ls` shows folders with `home_relative` now).
#[test]
fn a_folder_beside_home_keeps_its_path() {
    let me = Some(Path::new("/Users/me"));
    assert_eq!(home_relative(Path::new("/Users/me/w/api"), me), "~/w/api");
    assert_eq!(home_relative(Path::new("/Users/me"), me), "~");
    assert_eq!(home_relative(Path::new("/Users/mex/w"), me), "/Users/mex/w");
    assert_eq!(home_relative(Path::new("/x/api"), None), "/x/api");
}
