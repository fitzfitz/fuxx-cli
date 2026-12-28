use std::os::unix::fs::{PermissionsExt, symlink};

use super::super::repo_tests::Repo;
use super::*;

/// Writes `rel` in `dir`, its folders made.
fn write(dir: &Path, rel: &str, text: &str) {
    let at = dir.join(rel);
    fs::create_dir_all(at.parent().unwrap()).unwrap();
    fs::write(at, text).unwrap();
}

/// A repository that ignores `ignore`, with `files` in it, and `include` as its list.
fn repo(name: &str, ignore: &str, files: &[&str], include: Option<&str>) -> Option<Repo> {
    let repo = Repo::new(name)?;
    write(&repo.root, ".gitignore", ignore);
    for file in files {
        write(&repo.root, file, file);
    }
    if let Some(lines) = include {
        write(&repo.root, FILE, lines);
    }
    Some(repo)
}

fn found(repo: &Repo) -> Vec<String> {
    let files = included(&repo.git, &repo.root).unwrap();
    let names = files.iter().map(|f| f.to_string_lossy().into_owned());
    names.collect()
}

#[test]
fn no_file_copies_nothing() {
    let Some(repo) = repo("include-none", ".env\n", &[".env"], None) else {
        return;
    };
    assert!(found(&repo).is_empty());
}

#[test]
fn only_what_git_ignores_too() {
    let files = [".env", "notes.txt"];
    let Some(repo) = repo("include-both", ".env\n", &files, Some(".env\nnotes.txt\n")) else {
        return;
    };
    assert_eq!(found(&repo), [".env"]);
}

#[test]
fn a_tracked_file_is_not_listed() {
    let Some(repo) = repo("include-tracked", "*.env\n", &["b.env"], Some("*.env\n")) else {
        return;
    };
    write(&repo.root, "a.env", "a");
    repo.run(&repo.root, &["add", "-f", "a.env"]);
    assert_eq!(found(&repo), ["b.env"]);
}

#[test]
fn an_exclamation_takes_one_out() {
    let files = [".env", ".env.prod"];
    let lines = "# mine\n.env*\n!.env.prod\n";
    let Some(repo) = repo("include-not", ".env*\n", &files, Some(lines)) else {
        return;
    };
    assert_eq!(found(&repo), [".env"]);
}

/// `sub` holds nothing but an ignored file; the folder itself isn't ignored.
#[test]
fn a_wholly_ignored_folder_is_not_reached_into() {
    let files = [".env", "sub/.env", "node_modules/x/.env"];
    let ignore = ".env\nnode_modules/\n";
    let Some(repo) = repo("include-reach", ignore, &files, Some(".env\n")) else {
        return;
    };
    assert_eq!(found(&repo), [".env", "sub/.env"]);
}

#[test]
fn a_named_folder_is() {
    let files = ["config/s.json", "config/deep/t.json"];
    let Some(repo) = repo("include-named", "/config/\n", &files, None) else {
        return;
    };
    let all = ["config/deep/t.json", "config/s.json"];
    let cases: [(&str, &[&str]); 5] = [
        ("config/s.json", &["config/s.json"]),
        ("config/", &all),
        // It matches the folder itself, without its name.
        ("conf*/", &all),
        ("**/deep/", &["config/deep/t.json"]),
        ("*.json", &[]),
    ];
    for (line, want) in cases {
        write(&repo.root, FILE, line);
        assert_eq!(found(&repo), want, "{line}");
    }
}

#[test]
fn another_worktree_is_never_copied() {
    let lines = Some(".fuxx/\n.env\n");
    let Some(repo) = repo("include-worktree", ".fuxx/\n.env\n", &[".env"], lines) else {
        return;
    };
    let at = repo.root.join(".fuxx/worktrees/a");
    let to = at.to_str().unwrap();
    repo.run(&repo.root, &["worktree", "add", "-q", "-b", "a", to]);
    write(&at, ".env", "a's");
    assert_eq!(found(&repo), [".env"]);
}

/// Untracked files by the hundred thousand: it is asked off the UI thread, so there is time.
#[test]
fn a_slow_listing_is_waited_for() {
    let lines = Some(".env\n");
    let Some(repo) = repo("include-slow", ".env\n", &[".env"], lines) else {
        return;
    };
    let slow = repo.base.join("git");
    // Written by another process: a script this one has just written may not start yet.
    let script = format!(
        "printf '%s\\n' '#!/bin/sh' 'case \"$*\" in *ls-files*) sleep 3;; esac' 'exec {} \"$@\"' > '{}'; chmod +x '{1}'",
        repo.git.display(),
        slow.display()
    );
    let wrote = std::process::Command::new("sh")
        .args(["-c", &script])
        .status();
    assert!(wrote.unwrap().success());
    assert_eq!(included(&slow, &repo.root), Some(vec![".env".into()]));
}

/// A folder to copy from and one to copy into.
struct Two {
    base: PathBuf,
    main: PathBuf,
    to: PathBuf,
}

impl Two {
    fn new(name: &str) -> Two {
        let base = fuxx_base::test_temp::dir(&format!("fuxx-git-include-{name}"));
        let _ = fs::remove_dir_all(&base);
        let (main, to) = (base.join("main"), base.join("new"));
        fs::create_dir_all(&main).unwrap();
        fs::create_dir_all(&to).unwrap();
        Two { base, main, to }
    }

    /// The names left out.
    fn copy(&self, files: &[&str]) -> Result<Vec<PathBuf>, NotCopied> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        let all = |files: &[PathBuf]| Some(files.iter().cloned().collect());
        copy_in(&self.main, &self.to, &files, &all)
    }

    fn got(&self, rel: &str) -> Option<String> {
        fs::read_to_string(self.to.join(rel)).ok()
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn folders_are_made_and_the_mode_is_kept() {
    let two = Two::new("mode");
    write(&two.main, "a/b/.env", "secret");
    let mode = fs::Permissions::from_mode(0o600);
    fs::set_permissions(two.main.join("a/b/.env"), mode).unwrap();
    assert_eq!(two.copy(&["a/b/.env"]), Ok(vec![]));
    assert_eq!(two.got("a/b/.env").as_deref(), Some("secret"));
    let copied = fs::metadata(two.to.join("a/b/.env")).unwrap();
    assert_eq!(copied.permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_link_gives_its_content() {
    let two = Two::new("link");
    write(&two.base, "shared.env", "shared");
    symlink("../shared.env", two.main.join(".env")).unwrap();
    assert_eq!(two.copy(&[".env"]), Ok(vec![]));
    assert_eq!(two.got(".env").as_deref(), Some("shared"));
    let copied = fs::symlink_metadata(two.to.join(".env")).unwrap();
    assert!(copied.is_file());
}

#[test]
fn a_dead_link_or_a_link_to_a_folder_is_left_out() {
    let two = Two::new("dead");
    symlink("nowhere", two.main.join("dead")).unwrap();
    symlink("..", two.main.join("folder")).unwrap();
    write(&two.main, ".env", "e");
    let left = two.copy(&["dead", "folder", ".env"]);
    assert_eq!(left, Ok(vec!["dead".into(), "folder".into()]));
    assert_eq!(two.got(".env").as_deref(), Some("e"));
}

#[test]
fn what_the_branch_has_stays() {
    let two = Two::new("stays");
    write(&two.main, ".env", "main's");
    write(&two.to, ".env", "the branch's");
    assert_eq!(two.copy(&[".env"]), Ok(vec![]));
    assert_eq!(two.got(".env").as_deref(), Some("the branch's"));
}

#[test]
fn nothing_goes_through_a_link() {
    let two = Two::new("through");
    write(&two.main, "config/s.json", "s");
    let outside = two.base.join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, two.to.join("config")).unwrap();
    let left = two.copy(&["config/s.json"]);
    assert_eq!(left, Ok(vec!["config/s.json".into()]));
    assert_eq!(fs::read_dir(&outside).unwrap().count(), 0);
}

#[test]
fn a_file_that_cant_be_read_is_named() {
    let two = Two::new("unread");
    write(&two.main, ".env", "e");
    let none = fs::Permissions::from_mode(0o000);
    fs::set_permissions(two.main.join(".env"), none).unwrap();
    let failed = two.copy(&[".env"]).unwrap_err();
    assert_eq!(failed.file, PathBuf::from(".env"));
    assert_eq!(failed.why, "permission denied");
}
