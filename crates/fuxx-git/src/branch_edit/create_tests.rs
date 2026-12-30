use std::fs;

use super::*;
use crate::branch_edit::NotDone;
use crate::branch_name::BadName;
use crate::worktrees::repo_tests::Repo;

/// On `work`, a commit past main that changed `a.txt`.
fn repo(name: &str) -> Option<Repo> {
    let repo = Repo::new(&format!("create-{name}"))?;
    repo.run(&repo.root, &["switch", "-q", "-c", "work"]);
    repo.commit(&repo.root, "a.txt", "second");
    Some(repo)
}

impl Repo {
    fn on(&self) -> String {
        self.run(&self.root, &["branch", "--show-current"])
    }

    fn at(&self, name: &str) -> String {
        self.run(&self.root, &["rev-parse", name])
    }
}

#[test]
fn it_starts_where_asked_and_changes_come_along() {
    let Some(repo) = repo("at") else {
        return println!("skipped: no git");
    };
    fs::write(repo.root.join("new.txt"), "n").unwrap();
    create(&repo.git, &repo.root, "fresh", "refs/heads/main").unwrap();
    assert_eq!(repo.on(), "fresh");
    assert_eq!(repo.at("fresh"), repo.at("main"));
    assert!(repo.root.join("new.txt").exists());
    // From where you are, no branch under you.
    repo.run(&repo.root, &["switch", "-q", "--detach", "work"]);
    create(&repo.git, &repo.root, "from-here", "HEAD").unwrap();
    assert_eq!(repo.at("from-here"), repo.at("work"));
}

#[test]
fn it_tracks_nothing_whatever_the_settings_say() {
    let Some(repo) = repo("tracks") else {
        return println!("skipped: no git");
    };
    repo.run(&repo.root, &["config", "branch.autoSetupMerge", "always"]);
    create(&repo.git, &repo.root, "fresh", "refs/heads/main").unwrap();
    let up = "--format=%(upstream)";
    let up = repo.run(&repo.root, &["for-each-ref", up, "refs/heads/fresh"]);
    assert_eq!(up, "");
}

#[test]
fn a_refused_create_leaves_no_branch() {
    let Some(repo) = repo("refused") else {
        return println!("skipped: no git");
    };
    fs::write(repo.root.join("a.txt"), "mine").unwrap();
    let no = create(&repo.git, &repo.root, "fresh", "refs/heads/main").unwrap_err();
    assert!(
        matches!(&no, NotDone::Git(w) if w.contains("local changes")),
        "{no:?}"
    );
    assert!(!repo.has_ref("refs/heads/fresh"));
    assert_eq!(repo.on(), "work");
    assert_eq!(fs::read_to_string(repo.root.join("a.txt")).unwrap(), "mine");
}

#[test]
fn a_tag_of_that_name_changes_nothing() {
    let Some(repo) = repo("tag") else {
        return println!("skipped: no git");
    };
    // `main` is a tag too, elsewhere; and so is the new name.
    repo.run(&repo.root, &["tag", "main", "work"]);
    repo.run(&repo.root, &["tag", "fresh", "work"]);
    create(&repo.git, &repo.root, "fresh", "refs/heads/main").unwrap();
    assert_eq!(repo.on(), "fresh");
    assert_eq!(repo.at("refs/heads/fresh"), repo.at("refs/heads/main"));
}

#[cfg(unix)]
#[test]
fn a_failing_hook_still_created_it() {
    use std::os::unix::fs::PermissionsExt;
    let Some(repo) = repo("hook") else {
        return println!("skipped: no git");
    };
    let hooks = repo.root.join(".git/hooks");
    fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    fs::write(&hook, "#!/bin/sh\necho no >&2\nexit 3\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(create(&repo.git, &repo.root, "fresh", "HEAD"), Ok(()));
    assert_eq!(repo.on(), "fresh");
}

#[test]
fn a_name_that_is_there_is_left_alone() {
    let Some(repo) = repo("there") else {
        return println!("skipped: no git");
    };
    let before = repo.at("main");
    let no = create(&repo.git, &repo.root, "main", "HEAD");
    assert_eq!(no, Err(NotDone::Name(BadName::Branch)));
    assert_eq!(repo.at("main"), before);
}
