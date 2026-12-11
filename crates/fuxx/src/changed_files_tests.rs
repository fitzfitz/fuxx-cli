use super::*;
use std::fs;
use std::process::Command;

const CWD: &str = "/w";

fn p(s: &str) -> PathBuf {
    Path::new(CWD).join(s)
}

fn changed(path: &str, plus: Option<u32>, minus: Option<u32>) -> Changed {
    Changed {
        path: p(path),
        plus,
        minus,
    }
}

fn fact(status: FileStatus, plus: Option<u32>, minus: Option<u32>) -> FileFacts {
    FileFacts {
        status,
        plus,
        minus,
        is_file: status != FileStatus::Deleted,
    }
}

fn changed_groups(c: &[Changed], facts: &HashMap<PathBuf, FileFacts>, cwd: &Path) -> Vec<Group> {
    grouped(changed_rows(c, facts), &[cwd.to_path_buf()])
}

fn plain_groups(paths: &[PathBuf], facts: &HashMap<PathBuf, FileFacts>, cwd: &Path) -> Vec<Group> {
    grouped(plain_rows(paths, facts, How::Read), &[cwd.to_path_buf()])
}

fn names(groups: &[Group]) -> Vec<(String, Vec<String>)> {
    groups
        .iter()
        .map(|g| {
            (
                g.folder.clone(),
                g.rows.iter().map(|r| r.name.clone()).collect(),
            )
        })
        .collect()
}

#[test]
fn groups_sort_by_folder_and_name() {
    let c = [
        changed("src/b.rs", None, None),
        changed("assets/x.svg", None, None),
        changed("src/a.rs", None, None),
        changed("README.md", None, None),
    ];
    let g = changed_groups(&c, &HashMap::new(), Path::new(CWD));
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        names(&g),
        [
            (String::new(), s(&["README.md"])),
            ("assets".into(), s(&["x.svg"])),
            ("src".into(), s(&["a.rs", "b.rs"])),
        ]
    );
}

#[test]
fn ledger_counts_win_and_facts_fill_gaps() {
    let c = [
        changed("src/a.rs", Some(3), Some(1)),
        changed("src/b.rs", None, None),
    ];
    let facts = HashMap::from([
        (p("src/a.rs"), fact(FileStatus::Modified, Some(9), Some(9))),
        (p("src/b.rs"), fact(FileStatus::Modified, Some(4), Some(2))),
    ]);
    let g = changed_groups(&c, &facts, Path::new(CWD));
    let counts: Vec<_> = g[0].rows.iter().map(|r| (r.plus, r.minus)).collect();
    assert_eq!(counts, [(Some(3), Some(1)), (Some(4), Some(2))]);
}

/// Your screenshot (2026-11-25): `icons/shapes/x.svg` and `icons/lucide` beside the real
/// `assets/icons/shapes/x.svg`.
#[test]
fn script_named_folders_and_missing_files_are_dropped() {
    let real = p("assets/icons/shapes/x.svg");
    let folder = p("icons/lucide");
    let missing = p("icons/shapes/x.svg");
    let facts = HashMap::from([
        (real.clone(), fact(FileStatus::Added, Some(4), Some(0))),
        (
            folder.clone(),
            FileFacts {
                status: FileStatus::Modified,
                plus: None,
                minus: None,
                is_file: false,
            },
        ),
    ]);
    assert_eq!(kept_paths(&[missing, folder, real.clone()], &facts), [real]);
}

#[test]
fn a_deleted_file_is_kept() {
    let gone = p("old.rs");
    let facts = HashMap::from([(gone.clone(), fact(FileStatus::Deleted, None, None))]);
    assert_eq!(kept_paths(std::slice::from_ref(&gone), &facts), [gone]);
}

/// The review's Minor 7 (your screenshot's `icons/lucide`): a folder a command wrote into
/// (`cp x dist/`) never shows as a changed file; a path not read yet stays.
#[test]
fn a_changed_folder_is_left_out() {
    let c = [changed("dist", None, None), changed("src/a.rs", None, None)];
    let facts = HashMap::from([(
        p("dist"),
        FileFacts {
            status: FileStatus::Unchanged,
            plus: None,
            minus: None,
            is_file: false,
        },
    )]);
    let g = changed_groups(&c, &facts, Path::new(CWD));
    assert_eq!(names(&g), [("src".into(), vec!["a.rs".to_string()])]);
}

/// The review's Important 4: a file git says nothing about is unchanged (a Read row gets no
/// badge); one the turn changed still reads M.
#[test]
fn a_clean_file_is_unchanged_but_a_changed_one_reads_m() {
    let facts = HashMap::from([(p("src/a.rs"), fact(FileStatus::Unchanged, None, None))]);
    let g = changed_groups(&[changed("src/a.rs", None, None)], &facts, Path::new(CWD));
    assert_eq!(g[0].rows[0].status, FileStatus::Modified);
    let read = plain_groups(&[p("src/a.rs")], &facts, Path::new(CWD));
    assert_eq!(read[0].rows[0].status, FileStatus::Unchanged);
}

#[test]
fn total_sums_rows() {
    let row = |plus, minus| FileRow {
        path: p("a"),
        name: "a".into(),
        how: How::Changed,
        status: FileStatus::Modified,
        plus,
        minus,
    };
    let g = [Group {
        folder: String::new(),
        rows: vec![row(Some(3), Some(1)), row(Some(4), None)],
    }];
    assert_eq!(total(&g), (2, 7, 1));
}

fn git_in(git: &Path, dir: &Path, args: &[&str]) {
    let out = Command::new(git)
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
}

fn fresh(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn facts_in_a_repo() {
    let Some(git) = fuxx_git::run::find_git() else {
        return;
    };
    let root = fresh("fuxx-test-changed-facts");
    git_in(&git, &root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("a.txt"), "1\n2\n3\n").unwrap();
    fs::write(root.join("gone.txt"), "x\n").unwrap();
    git_in(&git, &root, &["add", "-A"]);
    git_in(&git, &root, &["commit", "-q", "-m", "first"]);
    fs::write(root.join("a.txt"), "1\nTWO\n3\n4\n").unwrap();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(root.join("src/new.txt"), "a\nb\nc\n").unwrap();
    fs::remove_file(root.join("gone.txt")).unwrap();
    fs::write(root.join("clean.txt"), "c\n").unwrap();
    git_in(&git, &root, &["add", "clean.txt"]);
    git_in(&git, &root, &["commit", "-q", "-m", "clean"]);
    let paths = [
        root.join("a.txt"),
        root.join("src/new.txt"),
        root.join("gone.txt"),
        root.join("clean.txt"),
    ];
    let f = read_facts(&root, &paths);
    assert_eq!(
        f[&paths[3]],
        fact(FileStatus::Unchanged, None, None),
        "git says nothing"
    );
    assert_eq!(f[&paths[0]], fact(FileStatus::Modified, Some(2), Some(1)));
    assert_eq!(f[&paths[1]], fact(FileStatus::Added, Some(3), Some(0)));
    assert_eq!(f[&paths[2]].status, FileStatus::Deleted);
    assert!(!f[&paths[2]].is_file);
}

#[test]
fn facts_without_git() {
    let root = fresh("fuxx-test-changed-nogit");
    fs::write(root.join("a.txt"), "1\n").unwrap();
    fs::create_dir_all(root.join("dir")).unwrap();
    let paths = [
        root.join("a.txt"),
        root.join("dir"),
        root.join("missing.txt"),
    ];
    let f = read_facts(&root, &paths);
    assert_eq!(
        f[&paths[0]],
        fact(FileStatus::Unchanged, None, None),
        "nothing to tell"
    );
    assert!(!f[&paths[1]].is_file, "a folder is no file");
    assert!(!f.contains_key(&paths[2]), "nothing there, nothing known");
}

#[test]
fn facts_without_head() {
    let Some(git) = fuxx_git::run::find_git() else {
        return;
    };
    let root = fresh("fuxx-test-changed-nohead");
    git_in(&git, &root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("a.txt"), "1\n2\n").unwrap();
    let paths = [root.join("a.txt")];
    let f = read_facts(&root, &paths);
    assert_eq!(f[&paths[0]], fact(FileStatus::Added, Some(2), Some(0)));
}

fn ledger(changed: &[&str], scripted: &[&str], read: &[&str]) -> Ledger {
    Ledger {
        running: None,
        changed: changed
            .iter()
            .map(|c| self::changed(c, None, None))
            .collect(),
        scripted: scripted.iter().map(|s| p(s)).collect(),
        read: read.iter().map(|r| p(r)).collect(),
        checks: Vec::new(),
        scopes: Vec::new(),
        passed: 0,
        total: 0,
        failing: None,
        checking: false,
    }
}

fn facts_of(paths: &[&str]) -> HashMap<PathBuf, FileFacts> {
    paths
        .iter()
        .map(|s| (p(s), fact(FileStatus::Modified, None, None)))
        .collect()
}

/// Chore 36, your picture: `src` (agent_tab.rs), `src/browser` (probe.rs), then `src`
/// again (agent_box.rs, which a script edited): each kind of touch was grouped on its own.
#[test]
fn the_picture_groups_src_once() {
    let l = ledger(
        &["src/agent_tab.rs", "src/browser/probe.rs"],
        &["src/agent_box.rs"],
        &["src/agent_lanes.rs"],
    );
    let facts = facts_of(&["src/agent_box.rs", "src/agent_lanes.rs"]);
    let list = files_list(&l, &facts, &[PathBuf::from(CWD)]);
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(
        names(&list.inside),
        [
            (
                "src".into(),
                s(&["agent_box.rs", "agent_lanes.rs", "agent_tab.rs"])
            ),
            ("src/browser".into(), s(&["probe.rs"])),
        ]
    );
    let how: Vec<How> = list.inside[0].rows.iter().map(|r| r.how).collect();
    assert_eq!(how, [How::Script, How::Read, How::Changed]);
    // The changed ones count, and the one a script changed (git says M): not the one read.
    assert_eq!(total(&list.inside).0, 3);
}

/// Folders sort case-blind (`assets` before `Docs`), the top's first.
#[test]
fn folders_sort_case_blind() {
    let l = ledger(&["Docs/a.md", "assets/x.svg", "README.md"], &[], &[]);
    let list = files_list(&l, &HashMap::new(), &[PathBuf::from(CWD)]);
    let folders: Vec<&str> = list.inside.iter().map(|g| g.folder.as_str()).collect();
    assert_eq!(folders, ["", "assets", "Docs"]);
}

/// Chore 36: files outside the tab's folder (an agent's log in /tmp, a sibling folder whose
/// name starts the same) go apart, by their full folder, and aren't counted as changed.
#[test]
fn files_outside_the_project_go_apart() {
    let mut l = ledger(&["src/api.rs"], &[], &[]);
    for path in ["/tmp/fx/logs/run.log", "/w-old/x.rs"] {
        l.changed.push(Changed {
            path: path.into(),
            plus: Some(3),
            minus: None,
        });
    }
    let list = files_list(&l, &HashMap::new(), &[PathBuf::from(CWD)]);
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    assert_eq!(names(&list.inside), [("src".into(), s(&["api.rs"]))]);
    assert_eq!(
        names(&list.outside),
        [
            ("/tmp/fx/logs".into(), s(&["run.log"])),
            ("/w-old".into(), s(&["x.rs"])),
        ]
    );
    assert_eq!(total(&list.inside).0, 1);
}

/// The review of chore 36: a tab whose folder is a symlink (`/tmp` is `/private/tmp`), or
/// written with a `..`, while the agent writes the real path: its files are the project's,
/// shown from the folder, and counted.
#[test]
fn a_symlinked_project_folder_still_holds_its_files() {
    let base = fresh("fuxx-test-changed-symlink");
    let real = base.join("real-app");
    fs::create_dir_all(real.join("src")).unwrap();
    let link = base.join("my-app");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let real = real.canonicalize().unwrap();
    let roots = project_roots(&link, Some(&real));
    let mut l = ledger(&[], &[], &[]);
    l.changed.push(Changed {
        path: real.join("src/api.rs"),
        plus: Some(1),
        minus: None,
    });
    let list = files_list(&l, &HashMap::new(), &roots);
    assert_eq!(
        names(&list.inside),
        [("src".into(), vec!["api.rs".to_string()])]
    );
    assert!(list.outside.is_empty());
    assert_eq!(l.changed_in(&roots), 1);
    // A `..` in the tab's folder.
    let dotted = project_roots(Path::new("/w/x/../my-app"), None);
    assert_eq!(dotted, [PathBuf::from("/w/my-app")]);
}

/// A script's edits count in the card's "N files changed +N −N" (your report: a round that changed 11 files said 3,
/// most edited by `python3 - <<EOF` scripts): a file a script touched counts when git says it changed, with git's
/// +/−; one it only named (git: unchanged) is listed but not counted.
#[test]
fn files_a_script_changed_count_with_gits_counts() {
    let mut l = ledger(&[], &["b.rs", "c.rs"], &[]);
    l.changed = vec![changed("a.rs", Some(3), None)];
    let facts: HashMap<PathBuf, FileFacts> = [
        (p("a.rs"), fact(FileStatus::Modified, Some(9), Some(9))),
        (p("b.rs"), fact(FileStatus::Modified, Some(5), Some(2))),
        (p("c.rs"), fact(FileStatus::Unchanged, None, None)),
    ]
    .into();
    let list = files_list(&l, &facts, &[PathBuf::from(CWD)]);
    assert_eq!(total(&list.inside), (2, 8, 2));
    let b = list.inside[0]
        .rows
        .iter()
        .find(|r| r.name == "b.rs")
        .unwrap();
    assert_eq!((b.how, b.plus, b.minus), (How::Script, Some(5), Some(2)));
}

/// The card's rows and its header share one rule: changed by the turn, or by a script when git says so.
#[test]
fn a_row_counts_as_changed_by_the_turn_or_a_script_git_saw_change() {
    let row = |how, status| FileRow {
        path: p("a"),
        name: "a".into(),
        how,
        status,
        plus: None,
        minus: None,
    };
    assert!(row(How::Changed, FileStatus::Unchanged).counts_as_changed());
    assert!(row(How::Script, FileStatus::Modified).counts_as_changed());
    assert!(row(How::Script, FileStatus::Added).counts_as_changed());
    assert!(row(How::Script, FileStatus::Deleted).counts_as_changed());
    assert!(!row(How::Script, FileStatus::Unchanged).counts_as_changed());
    assert!(!row(How::Read, FileStatus::Modified).counts_as_changed());
}
