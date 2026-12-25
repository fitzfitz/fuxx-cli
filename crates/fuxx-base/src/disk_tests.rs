use std::fs;
use std::path::PathBuf;

use super::*;

/// A fresh folder for one test, removed first.
fn fresh(name: &str) -> PathBuf {
    let dir = crate::test_temp::dir(&format!("disk-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("make the test folder");
    dir
}

fn write(path: &Path, bytes: usize) {
    fs::write(path, vec![7u8; bytes]).expect("write");
}

#[test]
fn disk_usage_counts_blocks() {
    let dir = fresh("blocks");
    let file = dir.join("f");
    write(&file, 10_000);
    let used = disk_usage(&file);
    assert!(used >= 10_000, "{used}");
    assert_eq!(used % 512, 0, "{used}");
}

#[test]
fn disk_usage_sums_nested() {
    let dir = fresh("nested");
    fs::create_dir_all(dir.join("a/b")).expect("mkdir");
    write(&dir.join("a/x"), 8_192);
    write(&dir.join("a/b/y"), 8_192);
    assert!(disk_usage(&dir) >= 16_384);
}

/// A link to a large folder counts as the link, not what it points at (a link to `/` would
/// count the whole disk).
#[test]
fn disk_usage_does_not_follow_links() {
    let dir = fresh("links");
    let big = dir.join("big");
    fs::create_dir_all(&big).expect("mkdir");
    write(&big.join("f"), 1 << 20);
    let holder = dir.join("holder");
    fs::create_dir_all(&holder).expect("mkdir");
    std::os::unix::fs::symlink(&big, holder.join("to-big")).expect("link");
    std::os::unix::fs::symlink("/", holder.join("to-root")).expect("link");
    assert!(disk_usage(&holder) < 64 * 1024, "{}", disk_usage(&holder));
}

/// A folder it can't read is skipped; the rest is counted.
#[test]
fn disk_usage_skips_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let dir = fresh("unreadable");
    write(&dir.join("seen"), 8_192);
    let shut = dir.join("shut");
    fs::create_dir_all(&shut).expect("mkdir");
    write(&shut.join("hidden"), 8_192);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o000)).expect("chmod");
    let used = disk_usage(&dir);
    fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(used >= 8_192, "{used}");
    assert!(
        used < 8_192 + disk_usage(&shut.join("hidden")),
        "the hidden file isn't counted: {used}"
    );
}

#[test]
fn disk_usage_of_missing_is_zero() {
    assert_eq!(disk_usage(&fresh("missing").join("nothing")), 0);
}

#[test]
fn parts_largest_first_and_rest() {
    let dir = fresh("parts");
    for (name, kb) in [("b", 3), ("a", 5), ("d", 1), ("c", 2)] {
        write(&dir.join(name), kb * 4096);
    }
    let parts = parts(&dir, 2);
    let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a", "b", EVERYTHING_ELSE]);
    let rest = &parts[2];
    assert_eq!(rest.path, None);
    assert_eq!(
        rest.bytes,
        disk_usage(&dir.join("c")) + disk_usage(&dir.join("d"))
    );
    assert_eq!(parts[0].path.as_deref(), Some(dir.join("a").as_path()));
}

#[test]
fn parts_no_rest_when_all_fit() {
    let dir = fresh("parts-fit");
    write(&dir.join("a"), 4096);
    write(&dir.join("b"), 8192);
    let names: Vec<String> = parts(&dir, 6).into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["b", "a"]);
}

/// One walk gives the folder's size and its parts, and the size is `disk_usage`'s.
#[test]
fn usage_and_parts_agree_with_disk_usage() {
    let dir = fresh("usage-and-parts");
    for (name, kb) in [("a", 5), ("b", 3), ("c", 1)] {
        write(&dir.join(name), kb * 4096);
    }
    let (bytes, parts) = usage_and_parts(&dir, 2);
    assert_eq!(bytes, disk_usage(&dir));
    let names: Vec<&str> = parts.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["a", "b", EVERYTHING_ELSE]);
}
