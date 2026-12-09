use super::*;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn git_in(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Ayu",
            "-c",
            "user.email=a@a",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn repo(name: &str, git: &Path) -> PathBuf {
    let root = fuxx_base::test_temp::dir(&format!("fuxx-git-graph-{name}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    git_in(git, &root, &["init", "-q", "-b", "main"]);
    root
}

fn commit(git: &Path, root: &Path, file: &str, text: &str, msg: &str) {
    fs::write(root.join(file), text).unwrap();
    git_in(git, root, &["add", "-A"]);
    git_in(git, root, &["commit", "-q", "-m", msg]);
}

#[test]
fn refs_read_as_pills() {
    // Full names (`--decorate=full`): a local `feature/x` and a remote `origin/x` can't be
    // told apart by their short names.
    let (refs, head) = parse_refs(
        "HEAD -> refs/heads/feature/x, refs/remotes/origin/feature/x, \
             refs/remotes/origin/HEAD, refs/heads/main, tag: refs/tags/v1.2",
    );
    assert!(head);
    assert_eq!(
        refs,
        vec![
            Ref::Head("feature/x".into()),
            Ref::Remote("origin/feature/x".into()),
            Ref::Local("main".into()),
            Ref::Tag("v1.2".into()),
        ]
    );
    assert_eq!(parse_refs(""), (vec![], false));
    assert_eq!(parse_refs("HEAD"), (vec![], true), "a detached HEAD");
}

#[test]
fn shortstat_reads_its_counts() {
    assert_eq!(
        parse_shortstat(" 9 files changed, 774 insertions(+), 65 deletions(-)"),
        (9, 774, 65)
    );
    assert_eq!(
        parse_shortstat(" 1 file changed, 2 insertions(+)"),
        (1, 2, 0)
    );
    assert_eq!(
        parse_shortstat(" 1 file changed, 3 deletions(-)"),
        (1, 0, 3)
    );
    assert_eq!(parse_shortstat(""), (0, 0, 0));
}

#[test]
fn github_links_from_origin() {
    let want = Some("https://github.com/acme/api/commit/ea3a07a".to_string());
    assert_eq!(
        github_commit_url("git@github.com:acme/api.git", "ea3a07a"),
        want
    );
    assert_eq!(
        github_commit_url("https://github.com/acme/api", "ea3a07a"),
        want
    );
    assert_eq!(
        github_commit_url("https://github.com/acme/api.git", "ea3a07a"),
        want
    );
    assert_eq!(
        github_commit_url("ssh://git@github.com/acme/api.git", "ea3a07a"),
        want
    );
    assert_eq!(
        github_commit_url("git@gitlab.com:acme/api.git", "ea3a07a"),
        None
    );
    assert_eq!(
        github_commit_url("git@gh-work:acme/api.git", "ea3a07a"),
        None,
        "an ssh alias"
    );
}

#[test]
fn revisions_per_scope() {
    assert_eq!(
        revisions(Scope::Current, Some("origin/x"), Some("origin/main")),
        ["HEAD"]
    );
    assert_eq!(
        revisions(Scope::Auto, Some("origin/x"), Some("origin/main")),
        ["HEAD", "origin/x", "origin/main"]
    );
    assert_eq!(revisions(Scope::Auto, None, None), ["HEAD"]);
    assert_eq!(
        revisions(Scope::All, None, None),
        ["--branches", "--remotes"]
    );
}

#[test]
fn read_and_details_from_a_real_repo() {
    let Some(git) = crate::git_branch::find_git() else {
        return;
    };
    let root = repo("read", &git);
    assert_eq!(
        read(&git, &root, Scope::Auto, 50),
        Some(vec![]),
        "no commits yet"
    );
    commit(&git, &root, "a.txt", "1\n", "first");
    git_in(&git, &root, &["switch", "-q", "-c", "side"]);
    commit(
        &git,
        &root,
        "b.txt",
        "1\n2\n",
        "on the side\n\nThe whole message.",
    );
    git_in(&git, &root, &["switch", "-q", "main"]);
    commit(&git, &root, "c.txt", "1\n", "on main");
    git_in(
        &git,
        &root,
        &["merge", "-q", "--no-ff", "-m", "merge side", "side"],
    );
    let all = read(&git, &root, Scope::All, 50).unwrap();
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].subject, "merge side");
    assert_eq!(all[0].parents.len(), 2);
    assert!(all[0].head);
    assert_eq!(all[0].refs, vec![Ref::Head("main".into())]);
    assert_eq!(all[0].author, "Ayu");
    assert!(all[0].time > 0);
    let side = all.iter().find(|c| c.subject == "on the side").unwrap();
    assert_eq!(side.refs, vec![Ref::Local("side".into())]);
    assert_eq!(
        read(&git, &root, Scope::All, 2).unwrap().len(),
        2,
        "the limit"
    );
    let d = details(&git, &root, &side.hash).unwrap();
    assert_eq!(d.body.trim(), "on the side\n\nThe whole message.");
    assert_eq!((d.files, d.insertions, d.deletions), (1, 2, 0));
    assert_eq!(details(&git, &root, "0000000"), None);
}
