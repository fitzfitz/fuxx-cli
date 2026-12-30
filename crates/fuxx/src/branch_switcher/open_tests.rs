use std::path::Path;

use super::*;

#[test]
fn a_folder_is_in_the_repo_by_its_path_or_its_real_path() {
    let base = fuxx_base::test_temp::dir("fuxx-in-repo");
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("repo");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let link = base.join("link");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    let real = std::fs::canonicalize(&root).unwrap();
    // git gives the real path; the folder may be the same one by another way in.
    assert!(in_repo(&real.join("src"), &real));
    assert!(in_repo(&real, &real));
    assert!(in_repo(&link.join("src"), &real), "through a symlink");
    assert!(!in_repo(&base, &real), "above it");
    assert!(
        !in_repo(&base.join("repo-2"), &real),
        "a sibling with a longer name"
    );
    assert!(!in_repo(Path::new("/nonexistent/x"), &real));
    let _ = std::fs::remove_dir_all(&base);
}
