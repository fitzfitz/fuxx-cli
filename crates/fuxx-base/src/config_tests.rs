use super::*;
use std::collections::HashMap;

fn e(k: &str, v: &str) -> Entry {
    Entry {
        key: k.into(),
        value: v.into(),
    }
}

#[test]
fn parse_handles_comments_quotes_spacing_and_resets() {
    let text = "# comment\n\nfont-family = \"MesloLGS NF\"\nfont-size=14\n  background =  #112233  \nfont-family =\nnot a setting\nforeground = abc # not a comment\n";
    assert_eq!(
        parse(text),
        vec![
            e("font-family", "MesloLGS NF"),
            e("font-size", "14"),
            e("background", "#112233"),
            e("font-family", ""),
            e("foreground", "abc # not a comment"),
        ]
    );
}

#[test]
fn settings_path_is_fuxx_own_file() {
    assert_eq!(
        settings_path(Path::new("/h"), None),
        PathBuf::from("/h/.config/fuxx/config")
    );
    assert_eq!(
        settings_path(Path::new("/h"), Some(Path::new("/x"))),
        PathBuf::from("/x/fuxx/config")
    );
}

#[test]
fn later_files_win_and_includes_follow_their_file() {
    let files: HashMap<&str, &str> = HashMap::from([
        ("/c/a", "font-size = 10\nconfig-file = inc\nfont-size = 11"),
        ("/c/inc", "font-size = 12"),
        ("/c/b", "font-size = 13\nconfig-file = ?missing"),
    ]);
    let read = |p: &Path| files.get(p.to_str().unwrap()).map(|s| s.to_string());
    let got = load(
        &[
            PathBuf::from("/c/a"),
            PathBuf::from("/nope"),
            PathBuf::from("/c/b"),
        ],
        &read,
    );
    let sizes: Vec<&str> = got
        .iter()
        .filter(|x| x.key == "font-size")
        .map(|x| x.value.as_str())
        .collect();
    assert_eq!(sizes, ["10", "11", "12", "13"]); // the include comes after its file's own lines
    assert!(got.iter().all(|x| x.key != "config-file"));
}

#[test]
fn include_cycles_stop() {
    let files: HashMap<&str, &str> = HashMap::from([
        ("/c/a", "x = 1\nconfig-file = b"),
        ("/c/b", "y = 2\nconfig-file = a"),
    ]);
    let read = |p: &Path| files.get(p.to_str().unwrap()).map(|s| s.to_string());
    assert_eq!(
        load(&[PathBuf::from("/c/a")], &read),
        vec![e("x", "1"), e("y", "2")]
    );
}

#[test]
fn self_include_via_dot_paths_stops() {
    let files: HashMap<&str, &str> = HashMap::from([
        ("/c/a", "x = 1\nconfig-file = ./a"),
        ("/c/b", "y = 2\nconfig-file = ../c/b"),
    ]);
    // like a real filesystem, the read resolves `.` and `..` itself
    let read = |p: &Path| {
        files
            .get(normalize(p).to_str().unwrap())
            .map(|s| s.to_string())
    };
    assert_eq!(
        load(&[PathBuf::from("/c/a"), PathBuf::from("/c/b")], &read),
        vec![e("x", "1"), e("y", "2")]
    );
}

#[test]
fn set_key_replaces_in_place_and_keeps_everything_else() {
    let text = "# my comment\nbackground = #000000\ntheme = Nord\nfont-size = 14\n";
    assert_eq!(
        set_key(text, "theme", &["Dracula".into()]),
        "# my comment\nbackground = #000000\ntheme = Dracula\nfont-size = 14\n"
    );
    let multi = "font-feature = -calt\nx = 1\nfont-feature = ss01\n";
    assert_eq!(
        set_key(multi, "font-feature", &["ss01=1".into()]),
        "font-feature = ss01=1\nx = 1\n"
    );
}

#[test]
fn set_key_with_no_values_removes_the_key() {
    assert_eq!(set_key("theme = Nord\n# keep\n", "theme", &[]), "# keep\n");
    assert_eq!(set_key("", "theme", &[]), "");
}

#[test]
fn set_key_appends_when_missing() {
    assert_eq!(
        set_key("x = 1", "theme", &["Nord".into()]),
        "x = 1\ntheme = Nord\n"
    );
    assert_eq!(set_key("", "font-size", &["15".into()]), "font-size = 15\n");
}

#[test]
fn write_atomic_replaces_the_file() {
    let dir = crate::test_temp::dir("fuxx-write-atomic");
    let path = dir.join("sub/config");
    write_atomic(&path, "a = 1\n").unwrap();
    write_atomic(&path, "a = 2\n").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "a = 2\n");
    assert_eq!(
        std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
        1
    ); // no tmp left behind
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn write_atomic_follows_a_symlink() {
    let dir = crate::test_temp::dir("fuxx-write-symlink");
    std::fs::create_dir_all(dir.join("real")).unwrap();
    std::fs::create_dir_all(dir.join("link")).unwrap();
    std::fs::write(dir.join("real/config"), "a = 1\n").unwrap();
    std::os::unix::fs::symlink("../real/config", dir.join("link/config")).unwrap();
    write_atomic(&dir.join("link/config"), "a = 2\n").unwrap();
    let meta = std::fs::symlink_metadata(dir.join("link/config")).unwrap();
    assert!(meta.file_type().is_symlink());
    assert_eq!(
        std::fs::read_to_string(dir.join("real/config")).unwrap(),
        "a = 2\n"
    );
    for sub in ["real", "link"] {
        let names: Vec<_> = std::fs::read_dir(dir.join(sub))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "{sub}: {names:?}"); // no tmp left behind
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A switch (`on` / `off`, any case): the last valid entry wins, an empty value resets to the
/// default, anything else is a warning and the value before it stays (moved here in Arch 3a).
#[test]
fn switch_last_valid_entry_wins() {
    let entries = [e("x", "ON"), e("x", "off"), e("y", "on")];
    assert_eq!(
        switch_from_entries(&entries, "x", true),
        (false, Vec::new())
    );
    assert_eq!(switch_from_entries(&[], "x", true), (true, Vec::new()));
    assert_eq!(
        switch_from_entries(&[e("x", "off"), e("x", " ")], "x", true),
        (true, Vec::new())
    );
}

#[test]
fn switch_warns_and_keeps_the_value_before() {
    let (on, warnings) = switch_from_entries(&[e("x", "off"), e("x", "maybe")], "x", true);
    assert!(!on);
    assert_eq!(warnings, ["x \"maybe\": expected on or off"]);
}

/// Arch 3d: a setting at its default is the absence of its line, and what is written reads back.
#[test]
fn the_default_writes_no_line() {
    for default in [true, false] {
        assert!(switch_values(default, default).is_empty());
        let written = switch_values(!default, default);
        let line = parse(&format!("some-switch = {}", written[0]));
        assert_eq!(
            switch_from_entries(&line, "some-switch", default),
            (!default, vec![])
        );
    }
    let name = |n: u8| if n == 1 { "one" } else { "two" };
    assert!(choice_values(1, 1, name).is_empty());
    assert_eq!(choice_values(2, 1, name), ["two"]);
}
