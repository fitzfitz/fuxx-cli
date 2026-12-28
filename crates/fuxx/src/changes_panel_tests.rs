#[test]
fn a_bar_tip_splits_into_its_two_lines() {
    assert_eq!(
        super::tip_lines("Pull 2 commits from origin (bring them down here)"),
        (
            "Pull 2 commits from origin",
            Some("Bring them down here".to_string())
        )
    );
    assert_eq!(super::tip_lines("Fetching…"), ("Fetching…", None));
}

use super::*;
use fuxx_git::sync::Upstream;
use fuxx_ui::theme::tokens::contrast;

fn change(path: &str, mark: Mark, counts: Counts) -> Change {
    Change {
        path: PathBuf::from(path),
        mark,
        counts,
        folder: false,
        staged: false,
        untracked: false,
    }
}

#[test]
fn a_folder_row_opens_nothing() {
    let file = change("a.rs", Mark::Modified, Counts::Unknown);
    let folder = Change {
        folder: true,
        ..change("vendor/x/", Mark::Added, Counts::Unknown)
    };
    assert!(opens_diff(&file));
    assert!(!opens_diff(&folder), "no Diff tab on a folder");
}

fn list_of(entries: Vec<Change>, more: usize) -> ChangeList {
    ChangeList {
        entries,
        more,
        counts_failed: false,
    }
}

#[test]
fn the_changes_count_includes_the_rows_past_the_cap() {
    let staged = Change {
        staged: true,
        ..change("s.rs", Mark::Modified, Counts::Unknown)
    };
    let list = list_of(
        vec![staged, change("a.rs", Mark::Modified, Counts::Unknown)],
        2_345,
    );
    assert_eq!(
        group_count(&list, false),
        1 + 2_345,
        "unstaged plus the more row"
    );
    assert_eq!(
        group_count(&list, true),
        1,
        "the staged group has no overflow"
    );
}

#[test]
fn a_list_whose_counts_failed_is_shown_but_backs_off() {
    let root = PathBuf::from("/repo");
    let mut panel = ChangesPanel::new();
    panel.rooted(root.clone(), true);
    let failed = ChangeList {
        counts_failed: true,
        ..list_of(vec![change("a.rs", Mark::Modified, Counts::Unknown)], 0)
    };
    panel.refreshing = true;
    assert!(panel.apply(&root, Some(failed.clone())));
    // The marks are git's answer (shown); its counts aren't: waits longer, as a failed
    // status does (2 → 4 → 8 s).
    assert_eq!(panel.list.as_ref(), Some(&failed));
    assert_eq!(panel.wait, Duration::from_secs(4));
    assert!(panel.apply(&root, Some(failed.clone())));
    assert_eq!(panel.wait, Duration::from_secs(8));
    // Counted again: 2 s.
    assert!(panel.apply(&root, Some(list_of(Vec::new(), 0))));
    assert_eq!(panel.wait, REFRESH);
}

#[test]
fn a_changes_answer_for_another_root_is_dropped_and_a_failure_keeps_the_list() {
    let root = PathBuf::from("/repo");
    let mut panel = ChangesPanel::new();
    panel.rooted(root.clone(), true);
    let first = list_of(
        vec![change(
            "a.rs",
            Mark::Modified,
            Counts::Lines {
                added: 1,
                removed: 0,
            },
        )],
        0,
    );
    panel.refreshing = true;
    assert!(panel.apply(&root, Some(first.clone())));
    assert_eq!(panel.list.as_ref(), Some(&first));
    assert!(!panel.refreshing);
    assert_eq!(panel.wait, REFRESH);
    // Another root's answer (the terminal moved on while git ran): dropped, nothing done.
    panel.refreshing = true;
    let other = list_of(vec![change("b.rs", Mark::Added, Counts::Unknown)], 0);
    assert!(!panel.apply(Path::new("/other"), Some(other)));
    assert_eq!(panel.list.as_ref(), Some(&first), "this root's list kept");
    assert!(panel.refreshing, "not that answer's refresh to end");
    // A failed or slow git: the list stays, the next refresh waits longer (2 → 4 s).
    assert!(panel.apply(&root, None));
    assert_eq!(panel.list.as_ref(), Some(&first), "the list kept");
    assert_eq!(panel.wait, Duration::from_secs(4), "backed off");
    assert!(!panel.refreshing);
    // A good answer again: shown, and the wait is 2 s again.
    let next = list_of(Vec::new(), 0);
    assert!(panel.apply(&root, Some(next.clone())));
    assert_eq!(panel.list.as_ref(), Some(&next));
    assert_eq!(panel.wait, REFRESH);
    // Moved to another root: that one starts empty, and the old root's answer is dropped.
    panel.rooted(PathBuf::from("/other"), true);
    assert_eq!(panel.list, None);
    assert!(!panel.apply(&root, Some(first.clone())));
    assert_eq!(panel.list, None);
    // The same root again keeps its list.
    assert!(panel.apply(Path::new("/other"), Some(first.clone())));
    panel.rooted(PathBuf::from("/other"), true);
    assert_eq!(panel.list.as_ref(), Some(&first));
}

fn sync_on(branch: &str) -> Sync {
    Sync {
        head: Head::Branch(branch.into()),
        upstream: Upstream::Track {
            ahead: 0,
            behind: 2,
        },
        has_origin: true,
        fetched: None,
        base: None,
    }
}

#[test]
fn a_sync_answer_for_another_root_is_dropped() {
    let mut panel = ChangesPanel::new();
    panel.rooted(PathBuf::from("/a"), true);
    assert!(!panel.apply_sync(Path::new("/b"), Some(sync_on("main"))));
    assert_eq!(panel.sync, None);
    assert!(panel.apply_sync(Path::new("/a"), Some(sync_on("main"))));
    assert!(
        !panel.apply_sync(Path::new("/a"), Some(sync_on("main"))),
        "the same answer changes nothing (no redraw)"
    );
    assert!(
        !panel.apply_sync(Path::new("/a"), None),
        "no answer keeps the last"
    );
    assert_eq!(panel.sync, Some(sync_on("main")));
}

#[test]
fn an_action_answer_for_another_root_is_dropped() {
    let mut panel = ChangesPanel::new();
    panel.rooted(PathBuf::from("/a"), true);
    panel
        .running
        .insert(PathBuf::from("/a"), Work::Bar(Action::Pull(2)));
    assert!(!panel.action_done(Path::new("/b"), Action::Pull(2), Err("x".into()), false));
    assert_eq!(panel.busy(), Some(Action::Pull(2)));
    assert_eq!(panel.error, None);
}

#[test]
fn a_failed_action_says_why_until_the_branch_changes() {
    let a = Path::new("/a");
    let mut panel = ChangesPanel::new();
    panel.rooted(a.to_path_buf(), true);
    panel.apply_sync(a, Some(sync_on("main")));
    panel
        .running
        .insert(a.to_path_buf(), Work::Bar(Action::Pull(2)));
    assert!(panel.action_done(a, Action::Pull(2), Err("Not possible".into()), false));
    assert_eq!(panel.busy(), None);
    assert_eq!(panel.error.as_deref(), Some("Pull failed: Not possible"));
    panel.apply_sync(a, Some(sync_on("main")));
    assert!(panel.error.is_some(), "kept while on the same branch");
    panel.apply_sync(a, Some(sync_on("feat")));
    assert_eq!(panel.error, None, "another branch: gone");
    panel.error = Some("Pull failed: x".into());
    panel
        .running
        .insert(a.to_path_buf(), Work::Bar(Action::Fetch));
    assert!(panel.action_done(a, Action::Fetch, Ok(()), false));
    assert_eq!(panel.error, None, "a later success clears it");
}

/// Review: a pull still running on A when you come back to A from B keeps A's bar busy
/// (no second git command on A), and its answer frees it.
#[test]
fn returning_to_a_root_whose_action_still_runs_keeps_it_busy() {
    let a = Path::new("/a");
    let mut panel = ChangesPanel::new();
    panel.rooted(a.to_path_buf(), true);
    panel
        .running
        .insert(a.to_path_buf(), Work::Bar(Action::Pull(2)));
    panel.rooted(PathBuf::from("/b"), true);
    assert_eq!(panel.busy(), None, "B has nothing running");
    panel.rooted(a.to_path_buf(), true);
    assert_eq!(panel.busy(), Some(Action::Pull(2)), "A's pull still runs");
    assert!(panel.action_done(a, Action::Pull(2), Ok(()), false));
    assert_eq!(panel.busy(), None);
}

/// Review: an automatic fetch that fails (offline, a login it may not ask for) says
/// nothing in red; you didn't ask for it.
#[test]
fn an_automatic_fetch_that_fails_says_nothing() {
    let a = Path::new("/a");
    let mut panel = ChangesPanel::new();
    panel.rooted(a.to_path_buf(), true);
    panel
        .running
        .insert(a.to_path_buf(), Work::Bar(Action::Fetch));
    assert!(panel.action_done(a, Action::Fetch, Err("offline".into()), true));
    assert_eq!(panel.error, None);
    assert_eq!(panel.busy(), None);
}

#[test]
fn rerooting_forgets_the_bar() {
    let a = Path::new("/a");
    let mut panel = ChangesPanel::new();
    panel.rooted(a.to_path_buf(), true);
    panel.apply_sync(a, Some(sync_on("main")));
    panel
        .running
        .insert(a.to_path_buf(), Work::Bar(Action::Fetch));
    panel.error = Some("x".into());
    panel.rooted(PathBuf::from("/b"), true);
    assert_eq!(panel.sync, None);
    assert_eq!(panel.busy(), None);
    assert_eq!(panel.error, None);
}

fn staged_list() -> ChangeList {
    let entry = |path: &str, mark, staged| Change {
        path: PathBuf::from(path),
        mark,
        counts: Counts::Unknown,
        folder: false,
        staged,
        untracked: mark == Mark::Added && !staged,
    };
    list_of(
        vec![
            entry("a.txt", Mark::Modified, true),
            entry("a.txt", Mark::Modified, false),
            entry("new.txt", Mark::Added, false),
            entry("old.txt", Mark::Deleted, false),
        ],
        2,
    )
}

/// Part 2: the rows are STAGED's divider and its entries, then CHANGES' and its, then
/// `… N more`; a group with nothing in it has no divider.
#[test]
fn the_rows_are_staged_then_changes_under_dividers() {
    assert_eq!(
        rows_of(&staged_list()),
        vec![
            RowItem::Divider(true),
            RowItem::Entry(0),
            RowItem::Divider(false),
            RowItem::Entry(1),
            RowItem::Entry(2),
            RowItem::Entry(3),
            RowItem::More,
        ]
    );
    let nothing_staged = list_of(staged_list().entries[1..].to_vec(), 0);
    assert_eq!(rows_of(&nothing_staged)[0], RowItem::Divider(false));
    assert_eq!(rows_of(&list_of(vec![], 0)), vec![]);
}

/// Part 6: STAGED and CHANGES are accordions: a closed one keeps its header, its entries
/// go; `… N more` follows CHANGES, so it goes with it.
#[test]
fn a_closed_group_keeps_its_header_only() {
    let open = Groups::default();
    assert_eq!(rows_of_in(&staged_list(), open), rows_of(&staged_list()));
    let staged_closed = Groups {
        staged: false,
        ..open
    };
    assert_eq!(
        rows_of_in(&staged_list(), staged_closed),
        vec![
            RowItem::Divider(true),
            RowItem::Divider(false),
            RowItem::Entry(1),
            RowItem::Entry(2),
            RowItem::Entry(3),
            RowItem::More,
        ]
    );
    let changes_closed = Groups {
        changes: false,
        ..open
    };
    assert_eq!(
        rows_of_in(&staged_list(), changes_closed),
        vec![
            RowItem::Divider(true),
            RowItem::Entry(0),
            RowItem::Divider(false)
        ]
    );
    let mut panel = ChangesPanel::new();
    panel.toggle_group(true);
    assert!(!panel.groups.staged && panel.groups.changes);
    panel.toggle_group(true);
    assert!(panel.groups.staged);
}

/// Chore 2026-11-20 (your ask: "make the size of icon, text smaller, and make it indented"):
/// the Git tab's rows, smaller than the Files tab's and indented under their header's label.
#[test]
fn git_rows_are_smaller_and_indented() {
    assert_eq!(
        (GIT_ROW, GIT_NAME, GIT_SMALL, ROW_CIRCLE, GIT_INDENT),
        (24.0, 12.0, 11.0, 12.0, 16.0)
    );
    // The Files tab's too, since 2026-11-22 (your words: "match what we have done on git
    // tab").
}

/// Your ask (2026-11-20, the repo card: "this also text and icon too big, make same as the
/// changes accordion"): its circle and words at the Git rows' sizes.
#[test]
fn the_repo_header_matches_the_git_rows() {
    assert_eq!(REPO_CIRCLE, ROW_CIRCLE);
    assert_eq!(REPO_NAME, GIT_NAME);
    assert_eq!(REPO_META, GIT_SMALL);
}

fn commit_at(i: usize, head: bool) -> fuxx_git::graph::Commit {
    fuxx_git::graph::Commit {
        hash: format!("{i:040}"),
        parents: Vec::new(),
        author: "a".into(),
        time: 0,
        refs: Vec::new(),
        subject: format!("c{i}"),
        head,
    }
}

/// Chore 2026-11-20: the GRAPH has its own list, docked at the bottom; the changes list holds
/// STAGED and CHANGES only.
#[test]
fn the_changes_list_holds_no_graph_rows() {
    let mut panel = ChangesPanel::new();
    panel.root = Some(PathBuf::from("/r"));
    panel.in_repo = true;
    panel.list = Some(list_of(
        vec![
            change("a.rs", Mark::Modified, Counts::Unknown),
            change("b.rs", Mark::Modified, Counts::Unknown),
        ],
        0,
    ));
    panel.graph.open = true;
    panel.graph.commits = vec![commit_at(0, true), commit_at(1, false)];
    assert_eq!(
        panel.change_rows(),
        vec![
            RowItem::Divider(false),
            RowItem::Entry(0),
            RowItem::Entry(1)
        ]
    );
}

#[test]
fn a_clean_repo_keeps_its_note_on_top() {
    let mut panel = ChangesPanel::new();
    panel.root = Some(PathBuf::from("/r"));
    panel.in_repo = true;
    panel.list = Some(list_of(vec![], 0));
    panel.graph.open = true;
    assert_eq!(panel.change_rows(), vec![RowItem::Clean]);
}

/// Part 2: the header's circle stages everything, or unstages everything once all of it
/// is staged; revert all reverts the changed files and deletes the new ones.
#[test]
fn the_header_circle_and_revert_all_do_what_they_say() {
    let dot = || vec![PathBuf::from(".")];
    let stage = Some((Circle::Half, FileWork::Stage(dot())));
    assert_eq!(header_state(&staged_list()), stage);
    let all_staged = list_of(staged_list().entries[..1].to_vec(), 0);
    assert_eq!(
        header_state(&all_staged),
        Some((Circle::On, FileWork::Unstage(dot())))
    );
    let none_staged = list_of(staged_list().entries[1..].to_vec(), 0);
    assert_eq!(
        header_state(&none_staged),
        Some((Circle::Off, FileWork::Stage(dot())))
    );
    assert_eq!(header_state(&list_of(vec![], 0)), None);
    // Review: one rule for the look and the click. A file staged and edited again still
    // has an unstaged part: a dash, and a click stages.
    let partial = list_of(staged_list().entries[..2].to_vec(), 0);
    assert_eq!(header_state(&partial), stage);
    // Past the cap the rest counts as unstaged: never "unstage all" when it isn't all.
    let capped = list_of(staged_list().entries[..1].to_vec(), 5);
    assert_eq!(header_state(&capped), stage);
    assert_eq!(
        revert_all_work(&staged_list()),
        Some((
            FileWork::Revert {
                tracked: vec![PathBuf::from("a.txt"), PathBuf::from("old.txt")],
                untracked: vec![PathBuf::from("new.txt")],
            },
            2,
            1
        ))
    );
    assert_eq!(revert_all_work(&all_staged), None, "nothing unstaged");
    // Review: a `git add -N` file (Added, in the index, not untracked) is neither deleted
    // (clean would skip it) nor restored (it would come back empty): left out.
    let mut ita = staged_list();
    ita.entries[2].untracked = false;
    assert_eq!(
        revert_all_work(&ita),
        Some((
            FileWork::Revert {
                tracked: vec![PathBuf::from("a.txt"), PathBuf::from("old.txt")],
                untracked: vec![],
            },
            2,
            0
        ))
    );
}

/// Part 2: one git write per repo: while files are staged the bar's buttons wait, and
/// while the bar pulls the circles wait.
#[test]
fn file_work_and_bar_actions_never_overlap() {
    let a = Path::new("/a");
    let mut panel = ChangesPanel::new();
    panel.rooted(a.to_path_buf(), true);
    panel
        .running
        .insert(a.to_path_buf(), Work::Files(FileWork::Stage(vec![])));
    assert!(panel.work().is_some());
    assert_eq!(panel.busy(), None, "not a bar action");
    assert!(panel.work_done(a, Err("x".into()), "Stage"));
    assert_eq!(panel.error.as_deref(), Some("Stage failed: x"));
    assert!(panel.work().is_none());
}

/// Review: ↺ asks about the file by its path (never by its place in a list a refresh may
/// have changed): the unstaged part of that file, Delete for an untracked one.
#[test]
fn the_revert_dialog_is_for_the_file_clicked() {
    let list = staged_list();
    let a = revert_confirm(&list, Path::new("a.txt")).expect("a.txt's unstaged part");
    assert_eq!(a.title, "Revert a.txt?");
    assert_eq!(
        a.work,
        FileWork::Revert {
            tracked: vec![PathBuf::from("a.txt")],
            untracked: vec![],
        }
    );
    let new = revert_confirm(&list, Path::new("new.txt")).expect("new.txt");
    assert_eq!(
        (new.title.as_str(), new.button),
        ("Delete new.txt?", "Delete")
    );
    assert_eq!(
        new.work,
        FileWork::Revert {
            tracked: vec![],
            untracked: vec![PathBuf::from("new.txt")],
        }
    );
    assert_eq!(
        revert_confirm(&list, Path::new("gone.txt")),
        None,
        "not listed any more"
    );
}

#[test]
fn rerooting_closes_the_dialog() {
    let mut panel = ChangesPanel::new();
    panel.rooted(PathBuf::from("/a"), true);
    panel.confirm = Some(Confirm {
        title: "Revert a?".into(),
        body: "x".into(),
        button: "Revert",
        work: FileWork::Revert {
            tracked: vec![PathBuf::from("a")],
            untracked: vec![],
        },
    });
    panel.rooted(PathBuf::from("/b"), true);
    assert!(panel.confirm.is_none());
}

/// A root lookup with no answer (git failed or was slow) doesn't say "Not a git
/// repository.": the folder stays un-rooted and is asked again, backing off.
#[test]
fn changes_asks_for_an_unanswered_root_again_backing_off() {
    let folder = Path::new("/w/app/src");
    let s = Duration::from_secs;
    let now = Instant::now();
    let mut panel = ChangesPanel::new();
    assert!(panel.needs_root(folder, now), "a new folder at once");
    panel.folder = Some(folder.to_path_buf());
    panel.rooting = true;
    assert!(!panel.needs_root(folder, now), "under way");
    panel.unanswered(now);
    assert!(!panel.rooting);
    assert_eq!(panel.root, None, "un-rooted");
    assert!(!panel.in_repo);
    assert!(!panel.needs_root(folder, now + s(3)));
    assert!(
        panel.needs_root(folder, now + s(4)),
        "asked again after 4 s"
    );
    panel.rooting = true;
    panel.unanswered(now + s(4));
    assert!(!panel.needs_root(folder, now + s(11)));
    assert!(panel.needs_root(folder, now + s(12)), "then after 8 s");
    assert!(panel.needs_root(Path::new("/w/other"), now + s(2)));
    // Answered: rooted, not asked again for this folder.
    panel.rooted(PathBuf::from("/w/app"), true);
    assert!(!panel.needs_root(folder, now + s(60)));
}

#[test]
fn counts_files_and_paths_read_as_the_rows_show_them() {
    let lines = |added, removed| counts_label(Counts::Lines { added, removed });
    assert_eq!(
        lines(12, 3),
        CountsLabel::Lines {
            added: Some("+12".into()),
            removed: Some("\u{2212}3".into())
        }
    );
    assert_eq!(
        lines(4, 0),
        CountsLabel::Lines {
            added: Some("+4".into()),
            removed: None
        }
    );
    assert_eq!(
        lines(0, 7),
        CountsLabel::Lines {
            added: None,
            removed: Some("\u{2212}7".into())
        }
    );
    assert_eq!(lines(0, 0), CountsLabel::Nothing);
    assert_eq!(counts_label(Counts::Binary), CountsLabel::Binary);
    assert_eq!(counts_label(Counts::Unknown), CountsLabel::Nothing);
    assert_eq!(file_count_label(1), "1 file");
    assert_eq!(file_count_label(12), "12 files");
    assert_eq!(file_count_label(0), "0 files");
    assert_eq!(
        split_path(Path::new("src/ui/a.rs")),
        ("a.rs".to_string(), "src/ui".to_string())
    );
    assert_eq!(
        split_path(Path::new("a.rs")),
        ("a.rs".to_string(), String::new())
    );
    // Only line counts add up: binaries and the uncounted add nothing.
    let list = list_of(
        vec![
            change(
                "a.rs",
                Mark::Modified,
                Counts::Lines {
                    added: 12,
                    removed: 3,
                },
            ),
            change("b.png", Mark::Added, Counts::Binary),
            change(
                "c.rs",
                Mark::Added,
                Counts::Lines {
                    added: 4,
                    removed: 0,
                },
            ),
            change("d.bin", Mark::Added, Counts::Unknown),
            change(
                "e.rs",
                Mark::Deleted,
                Counts::Lines {
                    added: 0,
                    removed: u32::MAX,
                },
            ),
        ],
        5,
    );
    assert_eq!(totals(&list), (16, 3 + u64::from(u32::MAX)));
    assert_eq!(totals(&ChangeList::default()), (0, 0));
}

/// The counts are text: both inks reach 4.5:1 on each fill a Changes row has (`side`,
/// hovered, selected), in every built-in theme, keeping the ANSI green and red's hue.
#[test]
fn count_inks_read_on_every_files_row_fill() {
    let mut failures = vec![];
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let (added, removed) = count_inks(&theme);
        for (what, ink) in [("added", added), ("removed", removed)] {
            for (fill_name, fill) in [
                ("side", ui.side),
                ("side_hover", ui.side_hover),
                ("side_selected", ui.side_selected),
            ] {
                let ratio = contrast(ink, fill);
                if ratio < TEXT_MIN {
                    failures.push(format!("{name}: {what} on {fill_name} is {ratio:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The branch bar's line (M11v): green, yellow and red from the theme's ANSI colours, each
/// readable on the bar's fill, in every theme; the warning is a yellow (red and green over
/// blue), not the waiting colour (pink in Mocha).
#[test]
fn bar_inks_read_on_the_bar_and_warn_in_yellow() {
    let mut failures = vec![];
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let ui = theme.ui();
        let (good, warn, bad) = bar_inks(&theme);
        for (what, ink) in [("good", good), ("warn", warn), ("bad", bad)] {
            let ratio = contrast(ink, ui.side);
            if ratio < TEXT_MIN {
                failures.push(format!("{name}: {what} on the bar is {ratio:.2}"));
            }
        }
        if !(warn.r > warn.b && warn.g > warn.b) {
            failures.push(format!("{name}: warn {warn:?} isn't a yellow"));
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// The Worktrees tab's rule (M11bm): there only in a repository on this Mac, and not gone for a moment while another
/// folder of the window is looked up.
#[test]
fn the_worktrees_tab_needs_a_repository() {
    let mut panel = ChangesPanel::new();
    assert!(!panel.in_git(), "not known yet");
    panel.rooted(PathBuf::from("/r/app"), true);
    assert!(panel.in_git());
    panel.folder = Some(PathBuf::from("/r/other"));
    panel.rooting = true;
    assert!(panel.in_git(), "as before while the next is looked up");
    panel.rooted(PathBuf::from("/notes"), false);
    assert!(!panel.in_git());
    panel.rooted(PathBuf::from("/r/app"), true);
    // An SSH terminal, or no folder.
    panel.forget();
    assert!(!panel.in_git());
}
