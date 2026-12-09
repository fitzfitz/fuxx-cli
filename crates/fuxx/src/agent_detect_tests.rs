use super::*;
use std::ffi::OsString;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let d = fuxx_base::test_temp::dir(&format!("fuxx-agent-detect-{name}"));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn make(path: &Path, mode: u32) {
    std::fs::write(path, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn s(v: &str) -> String {
    v.to_string()
}

#[test]
fn program_takes_the_first_word() {
    assert_eq!(program("claude"), Some(s("claude")));
    assert_eq!(program("claude --continue \"fix: it\""), Some(s("claude")));
    assert_eq!(program("FOO=1 BAR=x aider --model s"), Some(s("aider")));
    assert_eq!(program("'/opt/my tools/a' --f"), Some(s("/opt/my tools/a")));
    assert_eq!(program("FOO=\"a b\" claude"), Some(s("claude")));
    for none in [
        "",
        "   ",
        "$(which x)",
        "(cd x; y)",
        "`x`",
        "FOO=1",
        "'unclosed x",
    ] {
        assert_eq!(program(none), None, "{none:?}");
    }
}

#[test]
fn on_path_finds_an_executable() {
    let d = scratch("path");
    make(&d.join("claude"), 0o755);
    make(&d.join("codex"), 0o644);
    std::fs::create_dir(d.join("opencode")).unwrap();
    let path = OsString::from(format!("{}:relative::/nope", d.display()));
    assert!(on_path("claude", &path, is_executable_file));
    assert!(!on_path("codex", &path, is_executable_file));
    assert!(!on_path("opencode", &path, is_executable_file));
    assert!(!on_path("missing", &path, is_executable_file));

    let mut entries: Vec<String> = (0..65).map(|i| format!("/nope{i}")).collect();
    entries.push(d.display().to_string()); // the 66th
    entries.extend((0..3).map(|i| format!("/nope-after{i}")));
    let long = OsString::from(entries.join(":"));
    assert!(!on_path("claude", &long, is_executable_file));
    // At the 65th place it is just past the cap.
    let mut entries: Vec<String> = (0..64).map(|i| format!("/nope{i}")).collect();
    entries.push(d.display().to_string());
    assert!(!on_path(
        "claude",
        &OsString::from(entries.join(":")),
        is_executable_file
    ));
    // The same folder at the 64th place is still looked in.
    let mut entries: Vec<String> = (0..63).map(|i| format!("/nope{i}")).collect();
    entries.push(d.display().to_string());
    assert!(on_path(
        "claude",
        &OsString::from(entries.join(":")),
        is_executable_file
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_program_with_a_slash_is_a_path() {
    let d = scratch("slash");
    make(&d.join("claude"), 0o755);
    let empty = OsString::new();
    assert!(on_path(
        &format!("{}/claude", d.display()),
        &empty,
        is_executable_file
    ));
    assert!(!on_path("bin/claude", &empty, |_| true));
    assert!(!on_path("./claude", &empty, |_| true));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn find_marks_each_command() {
    let d = scratch("find");
    make(&d.join("claude"), 0o755);
    let path = OsString::from(d.display().to_string());
    let commands = [s("claude"), s("codex"), s("$(x)")];
    assert_eq!(
        find(&commands, Some(&path), is_executable_file),
        vec![Found::Yes, Found::No, Found::Unknown]
    );
    assert_eq!(
        find(&[s("claude")], None, is_executable_file),
        vec![Found::Unknown]
    );
    // A relative path can't be judged; an absolute one that exists is found.
    let abs = format!("{}/claude --x", d.display());
    assert_eq!(
        find(&[s("bin/claude"), abs], Some(&path), is_executable_file),
        vec![Found::Unknown, Found::Yes]
    );
    let _ = std::fs::remove_dir_all(&d);
}
