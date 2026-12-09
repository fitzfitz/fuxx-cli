use super::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// Removes a test's repo when the test ends (pass or fail), so runs leave nothing behind.
struct Gone(PathBuf);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-git-commit-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git_in(git: &Path, dir: &Path, args: &[&str]) -> String {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// A repo with `a.txt` committed, its own identity and no signing (as yours might sign),
/// and the guard that removes it.
fn repo(name: &str, git: &Path) -> (PathBuf, Gone) {
    let root = temp(name);
    git_in(git, &root, &["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@t"),
        ("commit.gpgsign", "false"),
        ("core.hooksPath", ".git/hooks"),
    ] {
        git_in(git, &root, &["config", k, v]);
    }
    fs::write(root.join("a.txt"), "1\n").unwrap();
    git_in(git, &root, &["add", "-A"]);
    git_in(git, &root, &["commit", "-q", "-m", "first"]);
    let gone = Gone(root.clone());
    (root, gone)
}

fn last_message(git: &Path, root: &Path) -> String {
    git_in(git, root, &["log", "-1", "--format=%B"])
        .trim_end()
        .to_string()
}

#[test]
fn commit_takes_the_staged_files_only() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("staged", &git);
    fs::write(root.join("a.txt"), "1\n2\n").unwrap();
    fs::write(root.join("b.txt"), "b\n").unwrap();
    git_in(&git, &root, &["add", "--", "b.txt"]);
    commit(&git, &root, "add b").expect("commits");
    assert_eq!(last_message(&git, &root), "add b");
    let shown = git_in(&git, &root, &["show", "--name-only", "--format=", "HEAD"]);
    assert_eq!(shown.trim(), "b.txt", "only what was staged");
    let left = git_in(&git, &root, &["status", "--porcelain"]);
    assert_eq!(left.trim(), "M a.txt", "the rest still changed");
}

#[test]
fn a_message_with_quotes_and_a_dash_is_kept() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("quotes", &git);
    fs::write(root.join("a.txt"), "2\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    let message = "-x \"quoted\" 'and' $HOME\nsecond line";
    commit(&git, &root, message).expect("commits");
    assert_eq!(last_message(&git, &root), message);
}

#[test]
fn a_failing_hook_returns_its_output() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("hook", &git);
    let hook = root.join(".git/hooks/pre-commit");
    fs::write(&hook, "#!/bin/sh\necho nope-from-the-hook\nexit 1\n").unwrap();
    Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
    fs::write(root.join("a.txt"), "2\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    let err = commit(&git, &root, "refused").expect_err("the hook refuses");
    assert!(err.contains("nope-from-the-hook"), "its output: {err}");
    assert_eq!(last_message(&git, &root), "first", "nothing committed");
}

#[test]
fn nothing_staged_is_refused_with_why() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("empty", &git);
    let err = commit(&git, &root, "nothing").expect_err("nothing to commit");
    assert!(!err.trim().is_empty(), "says why");
}

#[test]
fn a_merge_in_progress_is_named() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("merge", &git);
    assert_eq!(in_progress(&git, &root), None, "a clean repo");
    git_in(&git, &root, &["checkout", "-q", "-b", "side"]);
    fs::write(root.join("a.txt"), "side\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "side"]);
    git_in(&git, &root, &["checkout", "-q", "main"]);
    fs::write(root.join("a.txt"), "main\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "main"]);
    // The conflicting merge stops half way (its failure is the point).
    let _ = Command::new(&git)
        .arg("-C")
        .arg(&root)
        .args(["merge", "side"])
        .output();
    assert_eq!(in_progress(&git, &root), Some("a merge"));
}

/// The review's Important 2: a merge started elsewhere after the panel last looked is
/// caught at the commit itself: refused, nothing committed.
#[test]
fn a_commit_during_a_merge_is_refused() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("merge-commit", &git);
    git_in(&git, &root, &["checkout", "-q", "-b", "side"]);
    fs::write(root.join("a.txt"), "side\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "side"]);
    git_in(&git, &root, &["checkout", "-q", "main"]);
    fs::write(root.join("a.txt"), "main\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "main"]);
    let _ = Command::new(&git)
        .arg("-C")
        .arg(&root)
        .args(["merge", "side"])
        .output();
    // Resolved and staged, as a merge waits to be concluded.
    fs::write(root.join("a.txt"), "both\n").unwrap();
    git_in(&git, &root, &["add", "a.txt"]);
    let err = commit_checked(&git, &root, "concluded by the tab").expect_err("refused");
    assert_eq!(err, "Finish a merge first");
    assert_eq!(last_message(&git, &root), "main", "nothing committed");
}

#[test]
fn the_staged_diff_leaves_secrets_out_and_is_capped() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let (root, _gone) = repo("diff", &git);
    fs::write(root.join("a.txt"), "1\nchanged\n").unwrap();
    fs::write(root.join(".env"), "TOKEN=abc\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    let diff = staged_diff(&git, &root, DIFF_CAP).expect("reads");
    assert!(diff.text.contains("+changed"), "{}", diff.text);
    assert!(!diff.text.contains("TOKEN"), "no secret sent");
    assert_eq!(diff.skipped, [".env"]);
    assert!(!diff.cut);
    let small = staged_diff(&git, &root, 40).expect("reads");
    assert!(small.cut && small.text.len() <= 40, "{small:?}");
    assert!(
        small.text.is_empty() || small.text.ends_with('\n'),
        "on a line end"
    );
}

/// The review's Critical: a cap inside a multibyte character (this repo's diffs are full of
/// `✦ ↑ ·`) cut a `String` mid-character and panicked — in a background task, which aborts
/// the app. The cut is found on bytes, at a line end.
#[test]
fn a_cap_inside_a_multibyte_character_cuts_at_the_line_before() {
    let text = "ab\n✦✦✦\nc\n";
    // Byte 5 is inside the second ✦ (bytes 3–5 are the first).
    let (cut, was_cut) = cut_at_line(text, 5);
    assert_eq!((cut, was_cut), ("ab\n", true));
    assert_eq!(
        cut_at_line(text, 100),
        (text, false),
        "under the cap: whole"
    );
    assert_eq!(
        cut_at_line("✦✦", 2),
        ("", true),
        "no line end before the cap: nothing"
    );
}

#[test]
fn secrets_are_recognised_by_name() {
    for yes in [
        ".env",
        "config/.env.local",
        "id_rsa",
        "keys/id_ed25519.pub",
        "a.pem",
        "server.key",
        "aws_credentials.json",
        "my-secret.txt",
    ] {
        assert!(is_secret(yes), "{yes}");
    }
    for no in ["src/env.rs", "README.md", "keyboard.rs"] {
        assert!(!is_secret(no), "{no}");
    }
}
