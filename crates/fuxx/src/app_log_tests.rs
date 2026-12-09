use super::{LOG_CAP, OpenMode, open_log, open_mode, should_redirect};
use std::fs;

fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-app-log-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn first_line() -> String {
    format!(
        "fuxx {} started (pid {})\n",
        env!("CARGO_PKG_VERSION"),
        std::process::id()
    )
}

#[test]
fn only_a_bundle_without_a_terminal_redirects() {
    assert!(should_redirect(true, false));
    assert!(!should_redirect(true, true));
    assert!(!should_redirect(false, false));
    assert!(!should_redirect(false, true));
}

#[test]
fn a_log_over_the_cap_starts_fresh() {
    assert_eq!(open_mode(None), OpenMode::Append);
    assert_eq!(open_mode(Some(0)), OpenMode::Append);
    assert_eq!(open_mode(Some(LOG_CAP)), OpenMode::Append);
    assert_eq!(open_mode(Some(LOG_CAP + 1)), OpenMode::Fresh);
}

#[test]
fn a_new_log_holds_just_the_first_line() {
    let dir = temp_dir("new");
    let path = dir.join("fuxx.log");
    drop(open_log(&path).unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), first_line());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_small_log_keeps_its_contents() {
    let dir = temp_dir("small");
    let path = dir.join("fuxx.log");
    fs::write(&path, "earlier\n").unwrap();
    drop(open_log(&path).unwrap());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("earlier\n{}", first_line())
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_log_over_the_cap_is_started_over() {
    let dir = temp_dir("big");
    let path = dir.join("fuxx.log");
    fs::write(&path, vec![b'x'; LOG_CAP as usize + 1]).unwrap();
    drop(open_log(&path).unwrap());
    assert_eq!(fs::read_to_string(&path).unwrap(), first_line());
    let _ = fs::remove_dir_all(&dir);
}
