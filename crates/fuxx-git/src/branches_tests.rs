use super::*;
use crate::branch_list::{Track, in_way};
use crate::run::find_git;
use std::fs;
use std::process::Command;

fn temp(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-branch-git-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn git_in(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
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

fn commit_file(git: &Path, root: &Path, file: &str, text: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, text).unwrap();
    git_in(git, root, &["add", "-A"]);
    git_in(git, root, &["commit", "-q", "-m", file]);
}

/// `work` with `trunk` and `feature` (which changes `src/a.rs`), a bare local `origin`
/// holding both, `feature` tracking it, and `only-on-origin` (origin only, not fetched).
fn fixture(name: &str, git: &Path) -> (PathBuf, PathBuf) {
    let base = temp(name);
    let (work, origin) = (base.join("work"), base.join("origin.git"));
    fs::create_dir_all(&work).unwrap();
    git_in(
        git,
        &base,
        &["init", "-q", "--bare", "-b", "trunk", "origin.git"],
    );
    git_in(git, &work, &["init", "-q", "-b", "trunk"]);
    commit_file(git, &work, "src/a.rs", "one\n");
    git_in(git, &work, &["switch", "-q", "-c", "feature"]);
    commit_file(git, &work, "src/a.rs", "two\n");
    git_in(git, &work, &["switch", "-q", "trunk"]);
    git_in(
        git,
        &work,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git_in(git, &work, &["push", "-q", "origin", "trunk"]);
    git_in(git, &work, &["push", "-q", "-u", "origin", "feature"]);
    git_in(git, &work, &["branch", "only-on-origin"]);
    git_in(git, &work, &["push", "-q", "origin", "only-on-origin"]);
    git_in(git, &work, &["branch", "-q", "-D", "only-on-origin"]);
    git_in(
        git,
        &work,
        &["update-ref", "-d", "refs/remotes/origin/only-on-origin"],
    );
    (work, origin)
}

fn head_name(git: &Path, root: &Path) -> String {
    let out = Command::new(git)
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

#[test]
fn read_lists_branches_tracking_and_dirt() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("read", &git);
    git_in(&git, &work, &["switch", "-q", "feature"]);
    commit_file(&git, &work, "src/b.rs", "x\n");
    fs::write(work.join("src/a.rs"), "changed\n").unwrap();
    fs::write(work.join("new.txt"), "n\n").unwrap();
    let snap = read(&git, &work).unwrap();
    assert_eq!(
        snap.root.canonicalize().unwrap(),
        work.canonicalize().unwrap()
    );
    assert_eq!(snap.head, Head::Branch("feature".into()));
    let feature = snap.local.iter().find(|b| b.name == "feature").unwrap();
    assert_eq!(feature.upstream.as_deref(), Some("origin/feature"));
    assert_eq!(
        feature.track,
        Track::Diverged {
            ahead: 1,
            behind: 0
        }
    );
    assert!(snap.has_origin);
    assert_eq!(snap.pushed.get("trunk"), Some(&(0, 0)));
    assert!(snap.dirty.contains_key(Path::new("new.txt")));
    assert!(snap.dirty.contains_key(Path::new("src/a.rs")));
    assert_eq!(snap.orphans, 0);
}

#[test]
fn paths_are_repo_relative_from_a_subfolder() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("subfolder", &git);
    fs::write(work.join("src/a.rs"), "changed\n").unwrap();
    let snap = read(&git, &work.join("src")).unwrap();
    let edited = [(PathBuf::from("src/a.rs"), FileState::Modified)];
    assert_eq!(snap.dirty, HashMap::from(edited));
    let changed = changed(&git, &snap.root, &Target::Local("feature".into())).unwrap();
    assert_eq!(changed, HashSet::from([PathBuf::from("src/a.rs")]));
}

#[test]
fn an_unborn_repo_and_no_origin() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let dir = temp("unborn");
    git_in(&git, &dir, &["init", "-q", "-b", "trunk"]);
    let snap = read(&git, &dir).unwrap();
    assert_eq!(snap.head, Head::Unborn("trunk".into()));
    assert!(snap.local.is_empty() && snap.origin.is_empty());
    assert!(!snap.has_origin);
    assert_eq!(read(&git, &temp("not-a-repo")), None);
}

#[test]
fn a_detached_head_counts_its_orphans() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("detached", &git);
    git_in(&git, &work, &["switch", "-q", "--detach"]);
    commit_file(&git, &work, "d.txt", "d\n");
    let snap = read(&git, &work).unwrap();
    assert!(matches!(snap.head, Head::Detached(_)));
    assert_eq!(snap.orphans, 1);
}

#[test]
fn fetch_prunes_and_fetch_branch_finds_or_not() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, origin) = fixture("fetch", &git);
    git_in(&git, &work, &["branch", "doomed"]);
    git_in(&git, &work, &["push", "-q", "origin", "doomed"]);
    git_in(&git, &origin, &["branch", "-q", "-D", "doomed"]);
    let has = |name: &str| {
        read(&git, &work)
            .unwrap()
            .origin
            .iter()
            .any(|o| o.name == name)
    };
    assert!(has("doomed"));
    assert_eq!(fetch(&git, &work, FetchMode::Auto), Ok(()));
    assert!(!has("doomed"));
    // The fetch brought every origin branch; drop this one's ref to fetch it alone.
    git_in(
        &git,
        &work,
        &["update-ref", "-d", "refs/remotes/origin/only-on-origin"],
    );
    assert!(!has("only-on-origin"));
    assert_eq!(
        fetch_branch(&git, &work, "only-on-origin", FetchMode::Auto),
        Ok(true)
    );
    assert!(has("only-on-origin"));
    assert_eq!(
        fetch_branch(&git, &work, "nope", FetchMode::Auto),
        Ok(false)
    );
    assert_eq!(fetch_branch(&git, &work, "-f", FetchMode::Auto), Ok(false));
    assert_eq!(
        fetch_branch(&git, &work, "a..b", FetchMode::Auto),
        Ok(false)
    );
    assert_eq!(fetch_branch(&git, &work, "", FetchMode::Button), Ok(false));
    for bad in ["@{-1}", "foo bar"] {
        assert!(!valid_branch(&git, &work, bad), "{bad}");
        assert_eq!(fetch_branch(&git, &work, bad, FetchMode::Auto), Ok(false));
    }
}

#[test]
fn switch_moves_and_refuses_with_gits_message() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("switch", &git);
    assert_eq!(
        switch(&git, &work, &Target::Local("feature".into())),
        Ok(())
    );
    assert_eq!(head_name(&git, &work), "feature");
    assert_eq!(
        fetch_branch(&git, &work, "only-on-origin", FetchMode::Auto),
        Ok(true)
    );
    assert_eq!(
        switch(&git, &work, &Target::Origin("only-on-origin".into())),
        Ok(())
    );
    assert_eq!(head_name(&git, &work), "only-on-origin");
    let snap = read(&git, &work).unwrap();
    let made = snap
        .local
        .iter()
        .find(|b| b.name == "only-on-origin")
        .unwrap();
    assert_eq!(made.upstream.as_deref(), Some("origin/only-on-origin"));
    assert_eq!(switch(&git, &work, &Target::Local("trunk".into())), Ok(()));
    fs::write(work.join("src/a.rs"), "mine\n").unwrap();
    let err = switch(&git, &work, &Target::Local("feature".into())).unwrap_err();
    assert!(err.contains("would be overwritten"), "{err}");
    assert_eq!(head_name(&git, &work), "trunk");
    assert_eq!(fs::read_to_string(work.join("src/a.rs")).unwrap(), "mine\n");
    assert!(switch(&git, &work, &Target::Local("-f".into())).is_err());
}

/// git's stdout in `dir`, trimmed (empty if it failed).
fn out(git: &Path, dir: &Path, args: &[&str]) -> String {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// What a refused switch must leave as it was: HEAD, the index and work tree (status),
/// the local branches, and the `branch.*` config.
fn repo_state(git: &Path, dir: &Path) -> [String; 4] {
    [
        out(git, dir, &["rev-parse", "--symbolic-full-name", "HEAD"]),
        out(git, dir, &["status", "--porcelain=v1", "-uall"]),
        out(
            git,
            dir,
            &["for-each-ref", "--format=%(refname)", "refs/heads"],
        ),
        out(git, dir, &["config", "--get-regexp", "^branch\\."]),
    ]
}

#[test]
fn an_origin_switch_that_clashes_with_a_local_branch_name_changes_nothing() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("clash", &git);
    // Origin has `feature`; locally there is `feature/x` (and no `feature`).
    git_in(&git, &work, &["branch", "-q", "-D", "feature"]);
    git_in(&git, &work, &["branch", "feature/x"]);
    // Origin has `release/2.0`; locally there is `release`.
    git_in(
        &git,
        &work,
        &["branch", "release/2.0", "refs/heads/feature/x"],
    );
    git_in(&git, &work, &["push", "-q", "origin", "release/2.0"]);
    git_in(&git, &work, &["branch", "-q", "-D", "release/2.0"]);
    git_in(&git, &work, &["branch", "release"]);
    // The user's own changes (none the targets touch), which must stay exactly as they are.
    fs::write(work.join("notes.txt"), "mine\n").unwrap();
    git_in(&git, &work, &["add", "notes.txt"]);
    fs::write(work.join("todo.txt"), "mine\n").unwrap();
    let before = repo_state(&git, &work);
    for name in ["feature", "release/2.0"] {
        let err = switch(&git, &work, &Target::Origin(name.into())).unwrap_err();
        assert!(err.contains("cannot lock ref"), "{name}: {err}");
        assert_eq!(repo_state(&git, &work), before, "{name}: nothing changed");
        assert_eq!(fs::read_to_string(work.join("src/a.rs")).unwrap(), "one\n");
    }
}

#[test]
fn an_origin_switch_refused_for_overlap_leaves_no_branch_behind() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("overlap", &git);
    git_in(&git, &work, &["branch", "-q", "-D", "feature"]);
    fs::write(work.join("src/a.rs"), "mine\n").unwrap();
    let before = repo_state(&git, &work);
    let err = switch(&git, &work, &Target::Origin("feature".into())).unwrap_err();
    assert!(err.contains("would be overwritten"), "{err}");
    assert_eq!(
        repo_state(&git, &work),
        before,
        "no feature, no config left"
    );
    assert_eq!(fs::read_to_string(work.join("src/a.rs")).unwrap(), "mine\n");
}

#[test]
fn an_origin_switch_whose_upstream_cant_be_written_takes_its_branch_back() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("config-fails", &git);
    git_in(&git, &work, &["branch", "-q", "-D", "feature"]);
    // Two values: git won't overwrite them with one (after `remote` was written).
    for value in ["refs/heads/a", "refs/heads/b"] {
        git_in(
            &git,
            &work,
            &["config", "--add", "branch.feature.merge", value],
        );
    }
    let before = repo_state(&git, &work);
    let err = switch(&git, &work, &Target::Origin("feature".into())).unwrap_err();
    assert!(err.contains("multiple values"), "{err}");
    assert_eq!(
        repo_state(&git, &work),
        before,
        "no feature; remote unset again, merge's values kept"
    );
}

#[test]
fn an_origin_switch_works_whatever_origins_fetch_refspec() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, origin) = fixture("refspecs", &git);
    let base = work.parent().unwrap().to_path_buf();
    // No `:` (fetches without storing; git takes no glob without one), and one storing
    // under another remote's folder.
    for (clone, spec) in [
        ("no-colon", "+refs/heads/feature"),
        ("elsewhere", "+refs/heads/*:refs/remotes/upstream/*"),
    ] {
        git_in(
            &git,
            &base,
            &[
                "clone",
                "-q",
                "-b",
                "trunk",
                origin.to_str().unwrap(),
                clone,
            ],
        );
        let dir = base.join(clone);
        git_in(&git, &dir, &["config", "remote.origin.fetch", spec]);
        git_in(
            &git,
            &dir,
            &["update-ref", "-d", "refs/remotes/origin/feature"],
        );
        fs::write(dir.join("notes.txt"), "mine\n").unwrap();
        assert_eq!(
            fetch_branch(&git, &dir, "feature", FetchMode::Auto),
            Ok(true),
            "{clone}"
        );
        let before = repo_state(&git, &dir);
        match switch(&git, &dir, &Target::Origin("feature".into())) {
            Ok(()) => {
                assert_eq!(head_name(&git, &dir), "feature", "{clone}");
                assert_eq!(
                    out(&git, &dir, &["status", "--porcelain"]),
                    "?? notes.txt",
                    "{clone}: a clean switch"
                );
                assert_eq!(
                    out(&git, &dir, &["config", "branch.feature.merge"]),
                    "refs/heads/feature",
                    "{clone}"
                );
            }
            Err(e) => assert_eq!(repo_state(&git, &dir), before, "{clone}: {e}"),
        }
    }
}

#[test]
fn an_origin_switch_names_origins_ref_not_a_local_branch_called_origin_slash() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("ambiguous", &git);
    git_in(&git, &work, &["branch", "-q", "-D", "feature"]);
    // A local branch literally named `origin/feature`, on trunk.
    git_in(&git, &work, &["branch", "origin/feature", "trunk"]);
    assert_eq!(
        switch(&git, &work, &Target::Origin("feature".into())),
        Ok(())
    );
    assert_eq!(head_name(&git, &work), "feature");
    assert_eq!(
        out(&git, &work, &["rev-parse", "refs/heads/feature"]),
        out(&git, &work, &["rev-parse", "refs/remotes/origin/feature"]),
        "made from origin's feature"
    );
}

#[test]
fn a_local_switch_never_guesses_a_vanished_branch_from_origin() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("no-guess", &git);
    // Listed as local, gone by the time the user confirms; origin still has it.
    git_in(&git, &work, &["branch", "-q", "-D", "feature"]);
    let before = repo_state(&git, &work);
    assert!(switch(&git, &work, &Target::Local("feature".into())).is_err());
    assert_eq!(
        repo_state(&git, &work),
        before,
        "no branch made by guessing"
    );
}

#[test]
fn at_is_no_branch_name() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("at", &git);
    assert!(!valid_branch(&git, &work, "@"));
    assert_eq!(fetch_branch(&git, &work, "@", FetchMode::Auto), Ok(false));
}

#[test]
fn switch_tracks_an_origin_branch_a_narrow_clone_fetched_alone() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, origin) = fixture("narrow", &git);
    let base = work.parent().unwrap().to_path_buf();
    git_in(
        &git,
        &base,
        &[
            "clone",
            "-q",
            "--single-branch",
            "-b",
            "trunk",
            origin.to_str().unwrap(),
            "narrow",
        ],
    );
    let narrow = base.join("narrow");
    assert_eq!(
        fetch_branch(&git, &narrow, "feature", FetchMode::Auto),
        Ok(true)
    );
    assert_eq!(
        switch(&git, &narrow, &Target::Origin("feature".into())),
        Ok(())
    );
    assert_eq!(head_name(&git, &narrow), "feature");
    let run = |args: &[&str]| {
        let out = Command::new(&git)
            .arg("-C")
            .arg(&narrow)
            .args(args)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    assert_eq!(run(&["status", "--porcelain"]), "", "a clean switch");
    assert_eq!(
        run(&["config", "branch.feature.merge"]),
        "refs/heads/feature"
    );
    assert_eq!(run(&["config", "branch.feature.remote"]), "origin");
    // git maps an upstream through the fetch refspec, which a narrow clone's doesn't
    // cover: the branch counts as on origin by name instead (even with it).
    let snap = read(&git, &narrow).unwrap();
    assert!(snap.local.iter().any(|b| b.name == "feature"));
    assert_eq!(snap.pushed.get("feature"), Some(&(0, 0)));
}

#[test]
fn an_untracked_file_in_a_new_folder_is_dirty_and_collides() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("newdir", &git);
    git_in(&git, &work, &["switch", "-q", "-c", "adds"]);
    commit_file(&git, &work, "newdir/x.rs", "theirs\n");
    git_in(&git, &work, &["switch", "-q", "trunk"]);
    fs::create_dir_all(work.join("newdir")).unwrap();
    fs::write(work.join("newdir/x.rs"), "mine\n").unwrap();
    let snap = read(&git, &work).unwrap();
    let new = [(PathBuf::from("newdir/x.rs"), FileState::New)];
    assert_eq!(snap.dirty, HashMap::from(new));
    let changed = changed(&git, &snap.root, &Target::Local("adds".into())).unwrap();
    assert!(changed.contains(Path::new("newdir/x.rs")));
    assert_eq!(in_way(&snap.dirty, &changed).len(), 1);
}

#[test]
fn a_staged_rename_counts_both_paths_as_dirty() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("rename", &git);
    git_in(&git, &work, &["mv", "src/a.rs", "src/b.rs"]);
    let snap = read(&git, &work).unwrap();
    assert!(snap.dirty.contains_key(Path::new("src/a.rs")));
    assert!(snap.dirty.contains_key(Path::new("src/b.rs")));
    let changed = changed(&git, &snap.root, &Target::Local("feature".into())).unwrap();
    assert!(changed.contains(Path::new("src/a.rs")));
    assert_eq!(in_way(&snap.dirty, &changed)[0].1, FileState::Deleted);
}

#[test]
fn no_origin_fetch_fails_cleanly() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let dir = temp("no-origin");
    git_in(&git, &dir, &["init", "-q", "-b", "trunk"]);
    assert!(fetch(&git, &dir, FetchMode::Auto).is_err());
}

#[test]
fn what_each_file_not_committed_is() {
    let z = b"?? new\0A  added\0M  staged\0 M edited\0MM both\0 D gone\0D  dropped\0AM more\0UU clash\0";
    let found = states(z);
    let is = |path: &str| found[Path::new(path)];
    assert_eq!(is("new"), FileState::New);
    assert_eq!(is("added"), FileState::New);
    assert_eq!(is("more"), FileState::New);
    assert_eq!(is("staged"), FileState::Staged);
    assert_eq!(is("edited"), FileState::Modified);
    assert_eq!(is("both"), FileState::Modified);
    assert_eq!(is("clash"), FileState::Modified);
    assert_eq!(is("gone"), FileState::Deleted);
    assert_eq!(is("dropped"), FileState::Deleted);
}

/// A commit's first line in another encoding must not keep the popup from opening.
#[test]
fn a_subject_in_any_encoding_is_read() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("latin1", &git);
    git_in(&git, &work, &["config", "i18n.commitEncoding", "latin1"]);
    git_in(&git, &work, &["config", "i18n.logOutputEncoding", "latin1"]);
    fs::write(work.join("msg"), b"caf\xe9\n").unwrap();
    let msg = [
        "commit",
        "-q",
        "--allow-empty",
        "--cleanup=verbatim",
        "-F",
        "msg",
    ];
    git_in(&git, &work, &msg);
    let snap = read(&git, &work).unwrap();
    let trunk = snap.local.iter().find(|b| b.name == "trunk").unwrap();
    assert_eq!(trunk.subject, "caf\u{fffd}");
    assert_eq!(
        trunk.commit,
        out(&git, &work, &["rev-parse", "trunk"]).trim()
    );
}

#[test]
fn a_branch_names_its_worktree_even_with_its_folder_gone() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("where", &git);
    let at = work.parent().unwrap().join("wt");
    git_in(
        &git,
        &work,
        &["worktree", "add", "-q", at.to_str().unwrap(), "feature"],
    );
    let real = at.canonicalize().unwrap();
    let find = || {
        let snap = read(&git, &work).unwrap();
        let b = snap.local.into_iter().find(|b| b.name == "feature");
        b.unwrap().worktree
    };
    assert_eq!(find(), Some(real.clone()));
    fs::remove_dir_all(&at).unwrap();
    assert_eq!(find(), Some(real));
}

#[test]
fn merged_is_by_either_default_branch_and_not_by_a_squash() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let (work, _) = fixture("merged", &git);
    let base = |refs: &[&str]| Base {
        name: "trunk".into(),
        refs: refs.iter().map(|r| r.to_string()).collect(),
    };
    let both = base(&["refs/remotes/origin/trunk", "refs/heads/trunk"]);
    let has = |base: &Base, name: &str| merged(&git, &work, base).unwrap().contains(name);
    assert!(has(&both, "trunk") && !has(&both, "feature"));
    // Squashed: every line of it is there, none of its commits.
    git_in(&git, &work, &["merge", "-q", "--squash", "feature"]);
    git_in(&git, &work, &["commit", "-q", "-m", "squashed"]);
    assert!(!has(&both, "feature"));
    // Merged on origin; the local trunk hasn't come there yet.
    let on_origin = ["update-ref", "refs/remotes/origin/trunk", "feature"];
    git_in(&git, &work, &on_origin);
    assert!(has(&both, "feature"));
    assert!(!has(&base(&["refs/heads/trunk"]), "feature"));
    assert_eq!(merged(&git, &work, &base(&["refs/heads/none"])), None);
}

/// git names a submodule's own folder for the branch in its main one; the read gives the folder you work in.
#[test]
fn a_submodules_branch_is_where_you_work() {
    let Some(repo) = crate::worktrees::repo_tests::Repo::new("read-submodule") else {
        return println!("skipped: no git");
    };
    let lib = repo.other("lib");
    let add = ["submodule", "--quiet", "add", lib.to_str().unwrap(), "lib"];
    repo.run(&repo.root, &add);
    let sub = repo.root.join("lib");
    let linked = repo.base.join("sub-wt");
    let add = ["worktree", "add", "-q", "-b", "x", linked.to_str().unwrap()];
    repo.run(&sub, &add);
    let read = read(&repo.git, &linked).unwrap();
    let at = |name: &str| {
        let b = read.local.iter().find(|b| b.name == name);
        b.and_then(|b| b.worktree.clone())
    };
    assert_eq!((at("main"), at("x")), (Some(sub), Some(linked)));
}
