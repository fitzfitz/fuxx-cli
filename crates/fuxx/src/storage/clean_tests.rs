use std::fs;

use super::*;

fn update_dir(name: &str) -> std::path::PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("storage-clean-{name}")).join("update");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("unpacked/fuxx.app")).unwrap();
    fs::write(dir.join("fuxx-0.0.1.zip"), vec![1u8; 9000]).unwrap();
    fs::write(dir.join("unpacked/fuxx.app/x"), vec![1u8; 9000]).unwrap();
    dir
}

#[test]
fn clean_updates_empties_the_folder() {
    let dir = update_dir("empties");
    let before = fuxx_base::disk::disk_usage(&dir);
    let freed = clean_updates(&dir, false).expect("cleaned");
    assert!(dir.is_dir(), "the folder itself stays");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
    assert!(freed > 0 && freed <= before, "{freed} of {before}");
}

#[test]
fn clean_updates_refuses_while_downloading() {
    let dir = update_dir("downloading");
    assert!(clean_updates(&dir, true).is_err());
    assert!(dir.join("fuxx-0.0.1.zip").exists(), "nothing deleted");
}

/// A link inside goes as a link: what it points at stays.
#[test]
fn clean_updates_does_not_follow_links() {
    let dir = update_dir("links");
    let outside = dir.parent().unwrap().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("keep"), "k").unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("link")).unwrap();
    clean_updates(&dir, false).expect("cleaned");
    assert!(outside.join("keep").exists());
}
