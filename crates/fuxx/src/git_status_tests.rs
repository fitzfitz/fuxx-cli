use super::*;
use crate::git_branch::find_git;
use std::fs;
use std::process::Command;

fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}

#[test]
fn porcelain_marks() {
    let z =
        b" M src/a.rs\0?? new file.txt\0 D gone.rs\0A  added.rs\0R  new.rs\0old.rs\0MM both.rs\0";
    assert_eq!(
        parse_porcelain(z),
        vec![
            (p("src/a.rs"), Mark::Modified),
            (p("new file.txt"), Mark::Added),
            (p("gone.rs"), Mark::Deleted),
            (p("added.rs"), Mark::Added),
            (p("new.rs"), Mark::Added),
            (p("both.rs"), Mark::Modified),
        ]
    );
}

#[test]
fn hunk_headers() {
    use LineChange::*;
    assert_eq!(
        parse_hunks("@@ -3,0 +4,2 @@\n+a\n+b\n"),
        vec![(4, Added), (5, Added)]
    );
    assert_eq!(
        parse_hunks("@@ -5,2 +4,0 @@\n-a\n-b\n"),
        vec![(4, DeletedAfter)]
    );
    assert_eq!(
        parse_hunks("@@ -7 +7 @@ fn x()\n-a\n+b\n"),
        vec![(7, Changed)]
    );
    assert_eq!(
        parse_hunks("diff --git a/f b/f\n@@ -1,2 +1,3 @@\n@@ -9 +10,0 @@\n"),
        vec![(1, Changed), (2, Changed), (3, Added), (10, DeletedAfter)]
    );
}

#[test]
fn hunk_counts_add_new_and_old_sides() {
    assert_eq!(
        hunk_counts("@@ -3,0 +4,2 @@\n@@ -9 +10,0 @@\n@@ -7 +7 @@ x\n"),
        (3, 2)
    );
    assert_eq!(hunk_counts(""), (0, 0));
}

#[test]
fn list_dir_order_cap_and_git() {
    let dir = temp("list");
    for d in [".git", "zeta", "Alpha"] {
        fs::create_dir(dir.join(d)).unwrap();
    }
    for f in ["b.txt", "A.txt", "c.txt"] {
        fs::write(dir.join(f), "x").unwrap();
    }
    let (entries, more) = list_dir(&dir, 10);
    let names: Vec<_> = entries
        .iter()
        .map(|e| (e.name.as_str(), e.is_dir))
        .collect();
    assert_eq!(
        names,
        [
            ("Alpha", true),
            ("zeta", true),
            ("A.txt", false),
            ("b.txt", false),
            ("c.txt", false)
        ]
    );
    assert_eq!(more, 0);
    let big = temp("cap");
    for i in 0..12 {
        fs::write(big.join(format!("f{i:02}")), "x").unwrap();
    }
    let (entries, more) = list_dir(&big, 10);
    assert_eq!((entries.len(), more), (10, 2));
    assert_eq!(entries[0].name, "f00");
}

#[test]
fn not_a_repo() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let dir = temp("norepo");
    fs::write(dir.join("f.txt"), "x\n").unwrap();
    assert_eq!(repo_root_at(&git, &dir), Some(None));
    assert!(line_changes(&git, &dir, Path::new("f.txt")).is_none());
    // A failed status (exit 128) is no answer, not "nothing changed".
    assert_eq!(status(&git, &dir), None);
    assert_eq!(ignored(&git, &dir, &[p("f.txt")]), None);
}

#[test]
fn check_ignore_exit_1_is_none_ignored_and_a_failure_is_no_answer() {
    assert_eq!(
        ignored_answer(Ran::Exited(Some(1), String::new())),
        Some(HashSet::new())
    );
    assert_eq!(
        ignored_answer(Ran::Exited(Some(0), "target\0a b.log\0".into())),
        Some(HashSet::from([p("target"), p("a b.log")]))
    );
    assert_eq!(ignored_answer(Ran::Exited(Some(128), String::new())), None);
    assert_eq!(ignored_answer(Ran::Exited(None, String::new())), None);
    assert_eq!(ignored_answer(Ran::TimedOut), None);
    assert_eq!(ignored_answer(Ran::Failed), None);
}

#[test]
fn an_untracked_file_past_the_limit_has_no_bars() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("huge", &git);
    let huge = vec![b'\n'; REFUSE_ABOVE as usize + 1];
    fs::write(root.join("huge.txt"), huge).unwrap();
    assert_eq!(
        line_changes(&git, &root, Path::new("huge.txt")).map(|c| c.lines),
        Some(Vec::new())
    );
    // Not a plain file (a folder here): no bars, nothing read.
    fs::create_dir(root.join("sub")).unwrap();
    fs::write(root.join("sub/x"), "x\n").unwrap();
    assert_eq!(
        line_changes(&git, &root, Path::new("sub")).map(|c| c.lines),
        Some(Vec::new())
    );
}

#[test]
fn temp_repo_end_to_end() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = temp("repo");
    let run = |args: &[&str]| {
        let ok = Command::new(&git)
            .arg("-C")
            .arg(&root)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .status()
            .unwrap()
            .success();
        assert!(ok, "git {args:?}");
    };
    run(&["init", "-q"]);
    fs::write(root.join(".gitignore"), "target/\n").unwrap();
    fs::write(root.join("a.txt"), "one\ntwo\nthree\n").unwrap();

    // No commits yet: every line of a file is Added.
    let none = line_changes(&git, &root, Path::new("a.txt")).unwrap();
    assert_eq!(none.lines.len(), 3);
    assert!(none.lines.iter().all(|(_, c)| *c == LineChange::Added));
    assert_eq!((none.added, none.removed, none.new), (3, 0, true));

    run(&["add", "-A"]);
    run(&["commit", "-q", "-m", "first"]);
    assert_eq!(
        repo_root_at(&git, &root),
        Some(Some(root.canonicalize().unwrap()))
    );

    fs::write(root.join("a.txt"), "one\nTWO\nthree\n").unwrap();
    fs::write(root.join("new.txt"), "x\ny\n").unwrap();
    fs::create_dir(root.join("target")).unwrap();
    fs::write(root.join("target/out"), "x").unwrap();

    let marks = status(&git, &root).unwrap();
    assert_eq!(marks.get(&p("a.txt")), Some(&Mark::Modified));
    assert_eq!(marks.get(&p("new.txt")), Some(&Mark::Added));

    let ign = ignored(&git, &root, &[p("target"), p("a.txt"), p("new.txt")]);
    assert_eq!(ign, Some(HashSet::from([p("target")])));
    // None ignored (git exits 1): an answer, empty.
    assert_eq!(ignored(&git, &root, &[p("a.txt")]), Some(HashSet::new()));

    let changed = line_changes(&git, &root, Path::new("a.txt")).unwrap();
    assert_eq!(changed.lines, vec![(2, LineChange::Changed)]);
    // `git diff --numstat` says 1 added, 1 removed.
    assert_eq!((changed.added, changed.removed, changed.new), (1, 1, false));
    let new = line_changes(&git, &root, Path::new("new.txt")).unwrap();
    assert_eq!(
        new.lines,
        vec![(1, LineChange::Added), (2, LineChange::Added)]
    );
    assert_eq!((new.added, new.removed, new.new), (2, 0, true));
}

#[test]
fn conflicts_are_modified() {
    let z = b"UU c.rs\0AA d.rs\0DD e.rs\0DU f.rs\0UD g.rs\0";
    assert!(parse_porcelain(z).iter().all(|(_, m)| *m == Mark::Modified));
    assert_eq!(parse_porcelain(z).len(), 5);
}

/// A repo in a temp dir with `run` to call git in it.
fn repo(name: &str, git: &Path) -> PathBuf {
    let root = temp(name);
    git_in(git, &root, &["init", "-q"]);
    root
}

fn git_in(git: &Path, root: &Path, args: &[&str]) {
    let ok = Command::new(git)
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

#[test]
fn spaces_unicode_and_a_real_rename() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("names", &git);
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    fs::write(root.join("old name.txt"), "a\nb\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    git_in(&git, &root, &["mv", "old name.txt", "new n\u{e4}me.txt"]);
    fs::write(root.join("caf\u{e9} x.txt"), "x").unwrap();
    fs::write(root.join("caf\u{e9} x.log"), "x").unwrap();
    fs::write(root.join("sp ace.log"), "x").unwrap();
    let marks = status(&git, &root).unwrap();
    assert_eq!(marks.get(&p("new n\u{e4}me.txt")), Some(&Mark::Added));
    assert_eq!(marks.get(&p("caf\u{e9} x.txt")), Some(&Mark::Added));
    assert!(!marks.contains_key(&p("old name.txt")));
    let names = [p("caf\u{e9} x.log"), p("sp ace.log"), p("caf\u{e9} x.txt")];
    assert_eq!(
        ignored(&git, &root, &names),
        Some(HashSet::from([p("caf\u{e9} x.log"), p("sp ace.log")]))
    );
    // Glob characters in a name are literal.
    fs::write(root.join("a[1].txt"), "q\n").unwrap();
    assert_eq!(
        line_changes(&git, &root, Path::new("a[1].txt")).map(|c| c.lines),
        Some(vec![(1, LineChange::Added)])
    );
    // A tracked one: a glob would also match a1.txt.
    fs::write(root.join("a1.txt"), "p\nq\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "second"]);
    fs::write(root.join("a[1].txt"), "Q\n").unwrap();
    fs::write(root.join("a1.txt"), "p\nq\nr\ns\n").unwrap();
    assert_eq!(
        line_changes(&git, &root, Path::new("a[1].txt")).map(|c| c.lines),
        Some(vec![(1, LineChange::Changed)])
    );
}

#[test]
fn ignored_in_one_batch_at_any_size() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("many", &git);
    fs::write(root.join(".gitignore"), "*.log\n").unwrap();
    let names: Vec<PathBuf> = (0..3000)
        .map(|i| {
            let ext = if i % 3 == 0 { "log" } else { "txt" };
            p(&format!(
                "a-rather-long-file-name-to-fill-the-pipe-{i:05}.{ext}"
            ))
        })
        .collect();
    for n in &names {
        fs::write(root.join(n), "x").unwrap();
    }
    let want: HashSet<PathBuf> = names
        .iter()
        .filter(|n| n.extension().unwrap() == "log")
        .cloned()
        .collect();
    assert!(names.len() * 60 > 100_000);
    assert_eq!(ignored(&git, &root, &names), Some(want));
}

#[test]
fn numstat_counts_lines_and_binaries() {
    let lines = |added, removed| Counts::Lines { added, removed };
    assert_eq!(
        parse_numstat(b"3\t1\tsrc/a.rs\0-\t-\tlogo.png\0"),
        HashMap::from([
            (p("src/a.rs"), lines(3, 1)),
            (p("logo.png"), Counts::Binary)
        ])
    );
    assert_eq!(
        parse_numstat(b"0\t0\tmode.sh\0"),
        HashMap::from([(p("mode.sh"), lines(0, 0))])
    );
    assert!(parse_numstat(b"x\ty\0").is_empty());
    assert!(parse_numstat(b"").is_empty());
    assert_eq!(
        parse_numstat(b"1\t0\ta\tb.txt\0"),
        HashMap::from([(p("a\tb.txt"), lines(1, 0))])
    );
}

#[test]
fn count_lines_reads_only_small_text_files() {
    let dir = temp("count");
    let lines = |n| Counts::Lines {
        added: n,
        removed: 0,
    };
    fs::write(dir.join("nl"), "a\nb\n").unwrap();
    fs::write(dir.join("no-nl"), "a\nb").unwrap();
    fs::write(dir.join("empty"), "").unwrap();
    fs::write(dir.join("nul"), b"ab\0cd\n").unwrap();
    fs::write(dir.join("big"), vec![b'a'; PLAIN_ABOVE as usize + 1]).unwrap();
    fs::write(dir.join("edge"), vec![b'\n'; PLAIN_ABOVE as usize]).unwrap();
    fs::create_dir(dir.join("folder")).unwrap();
    assert_eq!(count_lines(&dir.join("nl")), lines(2));
    assert_eq!(count_lines(&dir.join("no-nl")), lines(2));
    assert_eq!(count_lines(&dir.join("empty")), lines(0));
    assert_eq!(count_lines(&dir.join("nul")), Counts::Binary);
    assert_eq!(count_lines(&dir.join("big")), Counts::Unknown);
    assert_eq!(count_lines(&dir.join("edge")), lines(PLAIN_ABOVE as u32));
    assert_eq!(count_lines(&dir.join("folder")), Counts::Unknown);
    assert_eq!(count_lines(&dir.join("missing")), Counts::Unknown);
}

#[test]
fn changes_end_to_end() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("changes", &git);
    fs::write(root.join("a.rs"), "one\ntwo\nthree\n").unwrap();
    fs::write(root.join("b.rs"), "x\ny\n").unwrap();
    fs::write(root.join("c.rs"), "q\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    fs::write(root.join("a.rs"), "one\nTWO\nthree\n").unwrap();
    fs::remove_file(root.join("b.rs")).unwrap();
    git_in(&git, &root, &["mv", "c.rs", "d.rs"]);
    fs::create_dir(root.join("new dir")).unwrap();
    fs::write(root.join("new dir/\u{fc}.txt"), "1\n2\n").unwrap();
    fs::write(root.join("bin.dat"), b"a\0b").unwrap();
    let lines = |added, removed| Counts::Lines { added, removed };
    let change = |path: &str, mark, counts, staged| Change {
        path: p(path),
        mark,
        counts,
        folder: false,
        staged,
        untracked: mark == Mark::Added && !staged,
    };
    // M11v: staged first (`git mv` stages the move), then the rest, each by path.
    let want = vec![
        change("c.rs", Mark::Deleted, lines(0, 1), true),
        change("d.rs", Mark::Added, lines(1, 0), true),
        change("a.rs", Mark::Modified, lines(1, 1), false),
        change("b.rs", Mark::Deleted, lines(0, 2), false),
        change("bin.dat", Mark::Added, Counts::Binary, false),
        change("new dir/\u{fc}.txt", Mark::Added, lines(2, 0), false),
    ];
    let got = changes(&git, &root).unwrap();
    assert_eq!(got.entries, want);
    assert_eq!(got.more, 0);
    // Staged, the edit moves up with the same counts.
    git_in(&git, &root, &["add", "a.rs"]);
    let got = changes(&git, &root).unwrap().entries;
    assert_eq!(got[0], change("a.rs", Mark::Modified, lines(1, 1), true));
    assert_eq!(got.len(), want.len());
}

/// M11v: `git status`'s two columns, the index's (X) and the work tree's (Y), as entries:
/// a staged one for X, an unstaged one for Y.
#[test]
fn parse_sides_splits_index_and_worktree() {
    // ` A k`: added with `git add -N` (intent to add): in the index, so not untracked.
    let z = b"M  a\0 M b\0MM c\0A  d\0AM e\0D  f\0 D g\0?? h\0UU i\0!! j\0 A k\0";
    let got = parse_sides(z);
    let want = vec![
        (p("a"), Mark::Modified, true, false),
        (p("b"), Mark::Modified, false, false),
        (p("c"), Mark::Modified, true, false),
        (p("c"), Mark::Modified, false, false),
        (p("d"), Mark::Added, true, false),
        (p("e"), Mark::Added, true, false),
        (p("e"), Mark::Modified, false, false),
        (p("f"), Mark::Deleted, true, false),
        (p("g"), Mark::Deleted, false, false),
        (p("h"), Mark::Added, false, true),
        (p("i"), Mark::Modified, false, false),
        (p("k"), Mark::Added, false, false),
    ];
    assert_eq!(got, want);
}

/// M11v: a file staged, then edited again, is two rows, each with its own part's counts.
#[test]
fn changes_reads_both_parts_of_a_file_staged_then_edited() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("both-parts", &git);
    fs::write(root.join("a.txt"), "1\n2\n3\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    fs::write(root.join("a.txt"), "1\nTWO\n3\n").unwrap();
    git_in(&git, &root, &["add", "a.txt"]);
    fs::write(root.join("a.txt"), "1\nTWO\n3\n4\n5\n").unwrap();
    let got = changes(&git, &root).unwrap().entries;
    let lines = |added, removed| Counts::Lines { added, removed };
    assert_eq!(got.len(), 2, "{got:?}");
    assert_eq!((got[0].staged, got[0].counts), (true, lines(1, 1)));
    assert_eq!((got[1].staged, got[1].counts), (false, lines(2, 0)));
}

#[test]
fn folder_entries_are_flagged() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("folder-entries", &git);
    // An embedded repo committed as a gitlink (as a submodule is), then moved on: ` M sub`.
    fs::create_dir(root.join("sub")).unwrap();
    git_in(&git, &root.join("sub"), &["init", "-q"]);
    git_in(
        &git,
        &root.join("sub"),
        &["commit", "-q", "--allow-empty", "-m", "s1"],
    );
    git_in(
        &git,
        &root,
        &["-c", "advice.addEmbeddedRepo=false", "add", "sub"],
    );
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    git_in(
        &git,
        &root.join("sub"),
        &["commit", "-q", "--allow-empty", "-m", "s2"],
    );
    // A nested repo, untracked: `?? vendor/x/`.
    fs::create_dir_all(root.join("vendor/x")).unwrap();
    git_in(&git, &root.join("vendor/x"), &["init", "-q"]);
    fs::write(root.join("vendor/x/f.txt"), "x\n").unwrap();
    fs::write(root.join("new.txt"), "x\n").unwrap();
    std::os::unix::fs::symlink("vendor", root.join("link")).unwrap();
    let got = changes(&git, &root).unwrap();
    let folder = |path: &str| {
        got.entries
            .iter()
            .find(|c| c.path.as_os_str() == path)
            .unwrap_or_else(|| panic!("{path} in {:?}", got.entries))
            .folder
    };
    assert!(folder("vendor/x/"), "a nested repo");
    assert!(folder("sub"), "a gitlink");
    assert!(!folder("new.txt"));
    assert!(!folder("link"), "a link to a folder is a file to git");
}

#[test]
fn changes_cap_and_more() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("cap-changes", &git);
    git_in(
        &git,
        &root,
        &["commit", "-q", "--allow-empty", "-m", "first"],
    );
    for i in 0..CHANGES_CAP + 5 {
        fs::write(root.join(format!("f{i:04}.txt")), "x\n").unwrap();
    }
    let got = changes(&git, &root).unwrap();
    assert_eq!(got.entries.len(), CHANGES_CAP);
    assert_eq!(got.more, 5);
    assert_eq!(got.entries[0].path, p("f0000.txt"));
    let one = Counts::Lines {
        added: 1,
        removed: 0,
    };
    let (counted, rest) = got.entries.split_at(COUNT_FILES_MAX);
    assert!(counted.iter().all(|c| c.counts == one));
    assert!(rest.iter().all(|c| c.counts == Counts::Unknown));
}

#[test]
fn changes_without_commits() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("changes-fresh", &git);
    fs::write(root.join("x.txt"), "1\n2\n").unwrap();
    git_in(&git, &root, &["add", "x.txt"]);
    fs::write(root.join("y.txt"), "q\n").unwrap();
    let lines = |added| Counts::Lines { added, removed: 0 };
    let got = changes(&git, &root).unwrap();
    assert_eq!(
        got.entries,
        vec![
            Change {
                path: p("x.txt"),
                mark: Mark::Added,
                counts: lines(2),
                folder: false,
                staged: true,
                untracked: false,
            },
            Change {
                path: p("y.txt"),
                mark: Mark::Added,
                counts: lines(1),
                folder: false,
                staged: false,
                untracked: true,
            },
        ]
    );
}

#[test]
fn a_failed_numstat_counts_added_files_from_disk_and_leaves_the_rest_unknown() {
    let marks = vec![
        (p("a.txt"), Mark::Added),
        (p("m.txt"), Mark::Modified),
        (p("d.txt"), Mark::Deleted),
    ];
    let marks = marks
        .into_iter()
        .map(|(p, m)| (p, m, false, m == Mark::Added))
        .collect();
    let got = assemble(marks, None, None, false, |_| Counts::Lines {
        added: 7,
        removed: 0,
    });
    let counts: Vec<_> = got.iter().map(|c| c.counts).collect();
    assert_eq!(
        counts,
        vec![
            Counts::Lines {
                added: 7,
                removed: 0
            },
            Counts::Unknown,
            Counts::Unknown
        ]
    );
}

#[test]
fn a_failed_numstat_is_flagged_on_the_list() {
    let marks = || vec![(p("m.txt"), Mark::Modified, false, false)];
    let count = |_: &Path| Counts::Unknown;
    let none = || Some(HashMap::new());
    // A numstat failed or was slow: the list says so (the panel backs off).
    let failed = change_list(marks(), 0, none(), None, false, count);
    assert!(failed.counts_failed);
    assert_eq!(failed.entries[0].counts, Counts::Unknown);
    assert!(change_list(marks(), 0, None, none(), false, count).counts_failed);
    // Answered: not failed.
    assert!(!change_list(marks(), 0, none(), none(), false, count).counts_failed);
    assert_eq!(change_list(marks(), 3, None, None, false, count).more, 3);
}

#[test]
fn a_staged_new_file_counts_the_same_from_disk_as_git_does() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("staged-new", &git);
    git_in(
        &git,
        &root,
        &["commit", "-q", "--allow-empty", "-m", "first"],
    );
    fs::write(root.join("n.txt"), "1\n2\n3\n").unwrap();
    git_in(&git, &root, &["add", "n.txt"]);
    let numstat = run_git(
        &git,
        &root,
        &["diff", "HEAD", "--numstat", "-z", "--no-renames"],
    )
    .unwrap();
    assert_eq!(
        parse_numstat(numstat.as_bytes()).get(&p("n.txt")),
        Some(&count_lines(&root.join("n.txt")))
    );
}

#[test]
fn a_merge_conflict_is_one_modified_row() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("conflict", &git);
    fs::write(root.join("c.txt"), "base\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "base"]);
    git_in(&git, &root, &["checkout", "-q", "-b", "other"]);
    fs::write(root.join("c.txt"), "theirs\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "theirs"]);
    git_in(&git, &root, &["checkout", "-q", "-"]);
    fs::write(root.join("c.txt"), "ours\n").unwrap();
    git_in(&git, &root, &["commit", "-q", "-am", "ours"]);
    // The merge itself fails (a conflict): that is the point.
    let merged = Command::new(&git)
        .arg("-C")
        .arg(&root)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["merge", "other"])
        .output()
        .unwrap();
    assert!(!merged.status.success());
    let status = run_git(&git, &root, &["status", "--porcelain=v1"]).unwrap();
    assert!(status.starts_with("UU c.txt"), "{status}");
    let got = changes(&git, &root).unwrap();
    assert_eq!(got.entries.len(), 1);
    assert_eq!(got.entries[0].path, p("c.txt"));
    assert_eq!(got.entries[0].mark, Mark::Modified);
}

#[test]
fn changes_outside_a_repo_is_no_answer() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    assert_eq!(changes(&git, &temp("changes-norepo")), None);
}

fn temp(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-git-status-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_staged_deletion_still_diffs_its_old_lines() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("staged-deletion", &git);
    fs::write(root.join("a.rs"), "one\ntwo\n").unwrap();
    fs::write(root.join("b.rs"), "x\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    // `git rm`: gone from the disk and the index, still in HEAD.
    git_in(&git, &root, &["rm", "-q", "a.rs"]);
    // `git mv`: the old path is gone from the index too.
    git_in(&git, &root, &["mv", "b.rs", "c.rs"]);
    for (rel, lines) in [("a.rs", 2), ("b.rs", 1)] {
        let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new(rel), 1) else {
            panic!("{rel}: a unified diff");
        };
        let removed = u
            .lines()
            .filter(|l| l.starts_with('-') && !l.starts_with("---"));
        assert_eq!(removed.count(), lines, "{rel}: {u}");
        assert!(
            !u.lines()
                .any(|l| l.starts_with('+') && !l.starts_with("+++")),
            "{rel}"
        );
    }
    // The new path of the move (staged, so in the index) is all new lines.
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("c.rs"), 2) else {
        panic!("c.rs: a unified diff");
    };
    assert!(u.contains("\n@@ -0,0 +1 @@\n+x\n"), "{u}");
}

/// `git rm --cached` with the file still on disk: out of the index, still in HEAD, but the
/// disk has it, so it is untracked (all Added), not a staged deletion (all Removed).
#[test]
fn an_unstaged_file_still_on_disk_is_all_added() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("rm-cached", &git);
    fs::write(root.join("a.rs"), "one\ntwo\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    git_in(&git, &root, &["rm", "-q", "--cached", "a.rs"]);
    assert_eq!(
        line_changes(&git, &root, Path::new("a.rs")).map(|c| c.lines),
        Some(vec![(1, LineChange::Added), (2, LineChange::Added)])
    );
    assert_eq!(
        file_diff(&git, &root, Path::new("a.rs"), 3),
        Some(FileDiff::AllAdded)
    );
}

#[test]
fn head_size_and_repo_root_tell_no_from_no_answer() {
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = repo("head-size", &git);
    // No commits yet: nothing in HEAD.
    fs::write(root.join("a.rs"), "12345\n").unwrap();
    assert_eq!(head_size(&git, &root, Path::new("a.rs")), Some(None));
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    assert_eq!(head_size(&git, &root, Path::new("a.rs")), Some(Some(6)));
    fs::write(root.join("new.rs"), "x\n").unwrap();
    assert_eq!(head_size(&git, &root, Path::new("new.rs")), Some(None));
    // A repo's top, or (git says so) not a repo; no git to run: no answer.
    let top = repo_root_at(&git, &root)
        .expect("an answer")
        .expect("a repo");
    assert_eq!(
        fs::canonicalize(top).unwrap(),
        fs::canonicalize(&root).unwrap()
    );
    assert_eq!(repo_root_at(&git, &temp("head-size-plain")), Some(None));
    assert_eq!(repo_root_at(Path::new("/no/such/git"), &root), None);
}

#[test]
fn file_diff_end_to_end() {
    use fuxx_text::diff::rows::{RowKind::*, context_for, parse_diff, sides};
    let Some(git) = find_git() else {
        return println!("skipped: no git");
    };
    let root = temp("e2e");
    // No commits yet: all added.
    git_in(&git, &root, &["init", "-q"]);
    fs::write(root.join("early.txt"), "x\n").unwrap();
    assert_eq!(
        file_diff(&git, &root, Path::new("early.txt"), 3),
        Some(FileDiff::AllAdded)
    );
    let old: String = (1..=20).map(|n| format!("line {n}\n")).collect();
    fs::write(root.join("a.txt"), &old).unwrap();
    fs::write(root.join("gone.txt"), "p\nq\n").unwrap();
    fs::write(root.join("same.txt"), "s\n").unwrap();
    fs::write(root.join("bin.dat"), b"a\0b\0").unwrap();
    fs::write(root.join("sp ace*.txt"), "1\n2\n").unwrap();
    fs::write(root.join("sp ace1.txt"), "other\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);

    let new: String = old
        .replace("line 2\n", "LINE 2\n")
        .replace("line 15\n", "line 15\nextra\n");
    fs::write(root.join("a.txt"), &new).unwrap();
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("a.txt"), context_for(20))
    else {
        panic!("unified");
    };
    let parsed = parse_diff(&u);
    assert!(!parsed.rows.iter().any(|r| r.kind == Gap));
    let olds: Vec<_> = parsed.rows.iter().filter_map(|r| r.old).collect();
    let news: Vec<_> = parsed.rows.iter().filter_map(|r| r.new).collect();
    assert_eq!(olds, (1..=20).collect::<Vec<_>>());
    assert_eq!(news, (1..=21).collect::<Vec<_>>());
    assert_eq!(sides(&parsed), (old.clone(), new.clone()));
    // The same change with a small context: two hunks and a gap.
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("a.txt"), 1) else {
        panic!("unified");
    };
    assert_eq!(
        parse_diff(&u).rows.iter().filter(|r| r.kind == Gap).count(),
        1
    );

    fs::write(root.join("untracked.txt"), "u\n").unwrap();
    assert_eq!(
        file_diff(&git, &root, Path::new("untracked.txt"), 3),
        Some(FileDiff::AllAdded)
    );
    fs::write(root.join("bin.dat"), b"a\0c\0d").unwrap();
    assert_eq!(
        file_diff(&git, &root, Path::new("bin.dat"), 3),
        Some(FileDiff::Binary)
    );
    assert_eq!(
        file_diff(&git, &root, Path::new("same.txt"), 3),
        Some(FileDiff::Unified(String::new()))
    );
    fs::remove_file(root.join("gone.txt")).unwrap();
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("gone.txt"), 2) else {
        panic!("unified");
    };
    let rows = parse_diff(&u).rows;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.kind == Removed));
    // A glob character in a name is literal: only that file's lines.
    fs::write(root.join("sp ace*.txt"), "1\nTWO\n").unwrap();
    fs::write(root.join("sp ace1.txt"), "changed\n").unwrap();
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("sp ace*.txt"), 2) else {
        panic!("unified");
    };
    assert_eq!(parse_diff(&u).text, "1\n2\nTWO");
    // Non-UTF-8 text (Latin-1 \xe9) still gives a diff, with the byte replaced.
    fs::write(root.join("latin.txt"), b"caf\xe9\nkeep\n").unwrap();
    git_in(&git, &root, &["add", "latin.txt"]);
    git_in(&git, &root, &["commit", "-q", "-m", "latin"]);
    fs::write(root.join("latin.txt"), b"caf\xe9 au lait\nkeep\n").unwrap();
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("latin.txt"), 2) else {
        panic!("unified");
    };
    assert_eq!(parse_diff(&u).rows.len(), 3);
    // A textconv driver does not change the rows.
    fs::write(root.join(".gitattributes"), "conv.txt diff=up\n").unwrap();
    fs::write(root.join("conv.txt"), "abc\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "conv"]);
    git_in(&git, &root, &["config", "diff.up.textconv", "tr a-z A-Z <"]);
    fs::write(root.join("conv.txt"), "abd\n").unwrap();
    let Some(FileDiff::Unified(u)) = file_diff(&git, &root, Path::new("conv.txt"), 2) else {
        panic!("unified");
    };
    assert_eq!(parse_diff(&u).text, "abc\nabd");
    // A plain folder.
    assert_eq!(file_diff(&git, &temp("plain"), Path::new("x"), 3), None);
}
