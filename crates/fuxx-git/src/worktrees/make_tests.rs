use std::os::unix::fs::PermissionsExt;

use super::super::repo_tests::Repo;
use super::*;

const MAIN: &str = "refs/heads/main";
const NEW: On = On::New {
    name: "new",
    from: MAIN,
};

fn go(repo: &Repo, name: &str) -> Result<Made, NotMade> {
    make(&repo.git, &repo.root, name, MAIN)
}

pub(super) fn at(repo: &Repo, name: &str) -> PathBuf {
    repo.root.join(FOLDER).join(name)
}

fn bad(repo: &Repo, name: &str) -> BadName {
    match go(repo, name) {
        Err(NotMade::Name(bad)) => bad,
        r => panic!("{name}: {r:?}"),
    }
}

fn exclude(repo: &Repo) -> String {
    fs::read_to_string(repo.root.join(".git/info/exclude")).unwrap_or_default()
}

/// All a failed attempt must leave as it was.
pub(super) fn state(repo: &Repo) -> (String, String) {
    let worktrees = repo.run(&repo.root, &["worktree", "list", "--porcelain"]);
    (worktrees, repo.run(&repo.root, &["for-each-ref"]))
}

/// A `post-checkout` hook that runs `lines`.
pub(super) fn hook(repo: &Repo, lines: &str) {
    let folder = repo.root.join(".git/hooks");
    fs::create_dir_all(&folder).unwrap();
    let hook = folder.join("post-checkout");
    fs::write(&hook, format!("#!/bin/sh\n{lines}\n")).unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
}

/// `.env`, ignored and listed, both in a commit; `mode` its rights.
pub(super) fn env_file(repo: &Repo, mode: u32) {
    for list in [".gitignore", ".worktreeinclude"] {
        repo.commit(&repo.root, list, ".env");
    }
    let env = repo.root.join(".env");
    fs::write(&env, "A=1\n").unwrap();
    fs::set_permissions(&env, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn a_name_git_refuses_makes_nothing() {
    let Some(repo) = Repo::new("make-names") else {
        return;
    };
    let (before, excluded) = (state(&repo), exclude(&repo));
    assert_eq!(bad(&repo, ""), BadName::Empty);
    for name in [
        "fix login",
        "-x",
        "HEAD",
        "a..b",
        "x.lock",
        ".hid",
        "@",
        "../out",
        "a/",
        "/a",
    ] {
        assert_eq!(bad(&repo, name), BadName::Refused, "{name}");
    }
    assert_eq!((state(&repo), exclude(&repo)), (before, excluded));
    assert!(!repo.root.join(".fuxx").exists());
}

#[test]
fn a_taken_name_is_said() {
    let Some(repo) = Repo::new("make-taken") else {
        return;
    };
    for branch in ["a", "feat/x", "one"] {
        repo.run(&repo.root, &["branch", branch]);
    }
    fs::create_dir_all(at(&repo, "full")).unwrap();
    fs::write(at(&repo, "full").join("mine"), "x").unwrap();
    fs::create_dir_all(at(&repo, "empty")).unwrap();
    let before = state(&repo);
    assert_eq!(bad(&repo, "a"), BadName::Branch);
    // The disk takes them for one.
    assert_eq!(bad(&repo, "A"), BadName::Branch);
    assert_eq!(bad(&repo, "feat"), BadName::Beside("feat/x".into()));
    assert_eq!(bad(&repo, "one/two"), BadName::Beside("one".into()));
    assert_eq!(bad(&repo, "full"), BadName::Folder);
    assert_eq!(state(&repo), before);
    assert!(go(&repo, "empty").is_ok());
}

/// The worktree `feat` stands there with its branch gone: `feat/x` is a fine branch, in a wrong place.
#[test]
fn a_name_inside_another_worktree() {
    let Some(repo) = Repo::new("make-inside") else {
        return;
    };
    let feat = go(&repo, "feat").unwrap().at.path;
    repo.run(&feat, &["checkout", "-q", "--detach"]);
    repo.run(&repo.root, &["branch", "-d", "feat"]);
    assert_eq!(bad(&repo, "feat/x"), BadName::Inside("feat".into()));
}

#[test]
fn a_new_worktree_on_a_new_branch() {
    let Some(repo) = Repo::new("make-new") else {
        return;
    };
    env_file(&repo, 0o600);
    let status = repo.run(&repo.root, &["status", "--porcelain"]);
    let made = go(&repo, "feat/x").unwrap();
    assert_eq!(made.at, repo.listed(&at(&repo, "feat/x")));
    assert_eq!(made.at.branch.as_deref(), Some("feat/x"));
    assert_eq!(made.at.head, repo.run(&repo.root, &["rev-parse", "main"]));
    assert_eq!((made.left_out, made.said), (vec![], None));
    let env = fs::read_to_string(made.at.path.join(".env")).unwrap();
    assert_eq!(env, "A=1\n");
    assert_eq!(repo.run(&made.at.path, &["status", "--porcelain"]), "");
    assert_eq!(repo.run(&repo.root, &["status", "--porcelain"]), status);
}

/// From origin's branch, and beside a tag of the same name on another commit.
#[test]
fn it_starts_where_it_is_told() {
    let Some(repo) = Repo::new("make-from") else {
        return;
    };
    repo.run(&repo.root, &["tag", "v1"]);
    let first = repo.run(&repo.root, &["rev-parse", "main"]);
    repo.commit(&repo.root, "b.txt", "second");
    let second = repo.run(&repo.root, &["rev-parse", "main"]);
    let theirs = "refs/remotes/origin/theirs";
    repo.run(&repo.root, &["update-ref", theirs, &first]);
    let auto = ["config", "branch.autoSetupMerge", "always"];
    repo.run(&repo.root, &auto);

    let made = make(&repo.git, &repo.root, "mine", theirs).unwrap();
    assert_eq!(made.at.head, first);
    let config = fs::read_to_string(repo.root.join(".git/config")).unwrap();
    assert!(!config.contains("mine"), "no upstream: {config}");
    let tagged = go(&repo, "v1").unwrap();
    assert_eq!(tagged.at.head, second);
    let there = repo.run(&tagged.at.path, &["rev-parse", "HEAD"]);
    assert_eq!(there, second);
    assert_eq!(tagged.at.branch.as_deref(), Some("v1"));
}

#[test]
fn from_a_linked_worktree_it_goes_in_the_main_folder() {
    let Some(repo) = Repo::new("make-linked") else {
        return;
    };
    let wt = repo.worktree("wt", "wt");
    let made = make(&repo.git, &wt, "new", MAIN).unwrap();
    assert_eq!(made.at.path, at(&repo, "new"));
}

#[test]
fn a_submodule_gets_its_own() {
    let Some(repo) = Repo::new("make-submodule") else {
        return;
    };
    let lib = repo.other("lib");
    let add = ["submodule", "add", "-q", lib.to_str().unwrap(), "lib"];
    repo.run(&repo.root, &add);
    let sub = repo.root.join("lib");
    let made = make(&repo.git, &sub, "new", MAIN).unwrap();
    assert_eq!(made.at.path, sub.join(FOLDER).join("new"));
    let excluded = fs::read_to_string(repo.root.join(".git/modules/lib/info/exclude")).unwrap();
    assert!(excluded.ends_with("\n.fuxx/worktrees/\n"), "{excluded}");
    assert_eq!(repo.run(&sub, &["status", "--porcelain"]), "");
}

#[test]
fn the_line_is_written_once() {
    let Some(repo) = Repo::new("make-exclude") else {
        return;
    };
    let file = repo.root.join(".git/info/exclude");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "mine").unwrap();
    go(&repo, "a").unwrap();
    go(&repo, "b").unwrap();
    assert_eq!(exclude(&repo), "mine\n.fuxx/worktrees/\n");
    // git ignores it already: nothing to say.
    fs::write(&file, "").unwrap();
    fs::write(repo.root.join(".gitignore"), ".fuxx/\n").unwrap();
    go(&repo, "c").unwrap();
    assert_eq!(exclude(&repo), "");
    // No such folder yet.
    fs::remove_file(repo.root.join(".gitignore")).unwrap();
    fs::remove_dir_all(file.parent().unwrap()).unwrap();
    go(&repo, "d").unwrap();
    assert_eq!(exclude(&repo), ".fuxx/worktrees/\n");
}

#[test]
fn a_failed_checkout_leaves_nothing() {
    let Some(repo) = Repo::new("make-checkout") else {
        return;
    };
    repo.commit(&repo.root, "q.txt", "q");
    fs::write(repo.root.join(".git/info/attributes"), "q.txt filter=no\n").unwrap();
    repo.run(&repo.root, &["config", "filter.no.smudge", "false"]);
    repo.run(&repo.root, &["config", "filter.no.required", "true"]);
    let before = state(&repo);
    let NotMade::Git(words) = go(&repo, "new").unwrap_err() else {
        panic!("git's own words");
    };
    assert!(words.contains("filter 'false' failed"), "{words}");
    assert_eq!(state(&repo), before);
    assert!(!at(&repo, "new").exists());
}

#[test]
fn a_failed_copy_leaves_nothing() {
    let Some(repo) = Repo::new("make-copy") else {
        return;
    };
    env_file(&repo, 0o000);
    let before = state(&repo);
    let no = NotMade::Copy {
        file: ".env".into(),
        why: "permission denied".into(),
    };
    assert_eq!(go(&repo, "new"), Err(no));
    assert_eq!(state(&repo), before);
    assert!(!at(&repo, "new").exists());
}

/// At the very commit this one would have: only who made it tells them apart.
#[test]
fn a_branch_made_meanwhile_stays() {
    let Some(repo) = Repo::new("make-meanwhile") else {
        return;
    };
    let theirs = || {
        repo.run(&repo.root, &["branch", "new"]);
    };
    let no = make_checked(&repo.git, &repo.root, &NEW, None, &theirs);
    assert_eq!(no, Err(NotMade::Name(BadName::Branch)));
    assert!(repo.has_ref("refs/heads/new"));
    assert!(!at(&repo, "new").exists());
}

#[test]
fn a_failing_hook_keeps_it() {
    let Some(repo) = Repo::new("make-hook") else {
        return;
    };
    env_file(&repo, 0o600);
    hook(&repo, "echo husky is not here >&2; exit 1");
    let made = go(&repo, "new").unwrap();
    assert_eq!(made.said.as_deref(), Some("husky is not here"));
    assert_eq!(made.at, repo.listed(&at(&repo, "new")));
    assert!(made.at.path.join(".env").exists());
}

#[test]
fn what_cant_go_is_named() {
    let Some(repo) = Repo::new("make-left") else {
        return;
    };
    env_file(&repo, 0o000);
    hook(&repo, "echo work > made-by-hook");
    let no = go(&repo, "new").unwrap_err();
    let left = NotMade::Left {
        path: Some(at(&repo, "new")),
        why: ".env couldn't be copied: permission denied".into(),
    };
    assert_eq!(no, left);
    assert!(at(&repo, "new").join("made-by-hook").exists());
    assert!(repo.has_ref("refs/heads/new"));
}

/// A secret there would go in with the next `git add`.
#[test]
fn what_its_branch_doesnt_ignore_isnt_copied() {
    let Some(repo) = Repo::new("make-unignored") else {
        return;
    };
    repo.run(&repo.root, &["branch", "old"]);
    let theirs = repo.worktree("theirs", "theirs");
    repo.commit(&theirs, ".env", "theirs");
    env_file(&repo, 0o600);
    let made = make(&repo.git, &repo.root, "new", "refs/heads/old").unwrap();
    assert_eq!(made.left_out, [PathBuf::from(".env")]);
    assert_eq!(repo.run(&made.at.path, &["status", "--porcelain"]), "");
    // One the branch has itself is no loss.
    let made = make(&repo.git, &repo.root, "mine", "refs/heads/theirs").unwrap();
    assert!(made.left_out.is_empty());
    let env = fs::read_to_string(made.at.path.join(".env")).unwrap();
    assert_eq!(env, "theirs\n");
}

/// A watcher, a daemon: it holds what git prints to.
#[test]
fn a_hook_leaving_something_running_holds_nothing_up() {
    let Some(repo) = Repo::new("make-running") else {
        return;
    };
    hook(&repo, "echo husky is not here >&2; sleep 8 & exit 1");
    let started = std::time::Instant::now();
    let made = go(&repo, "new").unwrap();
    let took = started.elapsed();
    assert!(took < Duration::from_secs(6), "{took:?}");
    assert_eq!(made.said.as_deref(), Some("husky is not here"));
}

#[test]
fn a_worktree_made_there_meanwhile_stays() {
    let Some(repo) = Repo::new("make-theirs") else {
        return;
    };
    let path = at(&repo, "new");
    let theirs = || {
        let add = ["worktree", "add", "-q", "-b", "theirs"];
        repo.run(&repo.root, &[&add[..], &[path.to_str().unwrap()]].concat());
    };
    let no = make_checked(&repo.git, &repo.root, &NEW, None, &theirs).unwrap_err();
    assert!(matches!(&no, NotMade::Left { why, .. } if why.contains("already exists")));
    assert_eq!(repo.listed(&path).branch.as_deref(), Some("theirs"));
    assert!(!repo.has_ref("refs/heads/new"));
}

/// A hook committed: the branch isn't where this attempt put it, so it stays, though the folder goes.
#[test]
fn a_branch_left_alone_is_no_folder() {
    let Some(repo) = Repo::new("make-moved") else {
        return;
    };
    env_file(&repo, 0o000);
    let me = "-c user.name=t -c user.email=t@t -c commit.gpgsign=false";
    hook(&repo, &format!("git {me} commit -q --allow-empty -m work"));
    let left = NotMade::Left {
        path: None,
        why: ".env couldn't be copied: permission denied".into(),
    };
    assert_eq!(go(&repo, "new"), Err(left));
    assert!(!at(&repo, "new").exists());
    assert!(repo.has_ref("refs/heads/new"));
}

/// Git's own folder elsewhere: asked in the main folder, as the panel does.
#[test]
fn its_git_folder_may_be_elsewhere() {
    let Some(repo) = Repo::new("make-apart") else {
        return;
    };
    let root = repo.base.join("apart");
    let apart = repo.base.join("apart.git");
    let (root_arg, apart_arg) = (root.to_str().unwrap(), apart.to_str().unwrap());
    let clone = [
        "clone",
        "-q",
        "--separate-git-dir",
        apart_arg,
        ".",
        root_arg,
    ];
    repo.run(&repo.root, &clone);
    assert_eq!(offer(&repo.git, &root).unwrap().main, root);
    let made = make(&repo.git, &root, "new", MAIN).unwrap();
    assert_eq!(made.at.path, root.join(FOLDER).join("new"));
}

#[test]
fn no_commit_to_start_from() {
    let Some(repo) = Repo::new("make-unborn") else {
        return;
    };
    let root = repo.base.join("unborn");
    fs::create_dir(&root).unwrap();
    repo.run(&root, &["init", "-q", "-b", "main"]);
    assert_eq!(make(&repo.git, &root, "new", ""), Err(NotMade::NoCommit));
    assert_eq!(offer(&repo.git, &root).unwrap().starts, []);
}

#[test]
fn a_start_that_is_gone_is_said() {
    let Some(repo) = Repo::new("make-gone") else {
        return;
    };
    let no = make(&repo.git, &repo.root, "new", "refs/heads/gone");
    let words = "refs/heads/gone is there no more".to_string();
    assert_eq!(no, Err(NotMade::Git(words)));
}

#[test]
fn the_default_branch_is_offered_first() {
    let refs = "refs/heads/new\nrefs/heads/main\nrefs/remotes/origin/HEAD\n\
                refs/remotes/origin/main\nrefs/remotes/origin/theirs\n";
    let names = |first| -> Vec<String> {
        let all = starts(refs, first).into_iter();
        all.map(|s| s.name).collect()
    };
    assert_eq!(names(Some("main")), ["main", "new", "origin/theirs"]);
    assert_eq!(names(Some("theirs")), ["origin/theirs", "new", "main"]);
    assert_eq!(names(None), ["new", "main", "origin/theirs"]);
}

#[test]
fn an_offer_names_the_copies_and_a_bare_one_makes_none() {
    let Some(repo) = Repo::new("make-offer") else {
        return;
    };
    env_file(&repo, 0o600);
    let wt = repo.worktree("wt", "wt");
    let offer = self::offer(&repo.git, &wt).unwrap();
    assert_eq!(offer.main, repo.root);
    assert_eq!(offer.starts[0].full, MAIN);
    assert_eq!(offer.copies, [PathBuf::from(".env")]);
    let bare = repo.base.join("bare.git");
    let clone = ["clone", "-q", "--bare", ".", bare.to_str().unwrap()];
    repo.run(&repo.root, &clone);
    assert_eq!(self::offer(&repo.git, &bare), None);
}
