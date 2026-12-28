use super::*;

#[test]
fn the_subjects_are_the_rows_terminals_then_the_followed_one_each_once() {
    // Three rows (the second has no terminal, the third repeats the first's), then the
    // terminal the status bar follows.
    assert_eq!(
        subjects([Some(1), None, Some(2), Some(1)], Some(3)),
        [1, 2, 3]
    );
    // The followed one is a row's: once.
    assert_eq!(subjects([Some(1), Some(2)], Some(2)), [1, 2]);
    // No rows (the sidebar hidden): only the followed one.
    assert_eq!(subjects([], Some(4)), [4]);
    assert!(subjects([None], None).is_empty());
}

#[test]
fn a_row_is_looked_up_again_only_when_on_screen_and_5_s_on() {
    let now = Instant::now();
    let ago = |ms: u64| Some(now - Duration::from_millis(ms));
    // Never looked up: now, if it shows.
    assert!(due(None, now, true));
    assert!(!due(None, now, false));
    // Not before 5 s.
    assert!(!due(ago(0), now, true));
    assert!(!due(ago(4_999), now, true));
    assert!(due(ago(5_000), now, true));
    assert!(due(ago(60_000), now, true));
    // Off screen (sidebar hidden, window covered, scrolled away): never.
    assert!(!due(ago(60_000), now, false));
}

#[test]
fn places_ask_git_once_per_folder_every_5_s_and_keep_the_last_answer() {
    let mut p = Places {
        git: Some(Some(PathBuf::from("/usr/bin/git"))),
        ..Places::default()
    };
    let api = Path::new("/w/api");
    let t0 = Instant::now();
    assert!(p.ask_branch(api, t0).is_some());
    // Asked: not again until 5 s on, even before the answer comes.
    assert!(p.ask_branch(api, t0 + Duration::from_secs(1)).is_none());
    assert!(p.set_branch(api, Some("main".into())));
    assert!(!p.set_branch(api, Some("main".into())), "same answer");
    assert_eq!(p.branch(api), Some("main"));
    let later = t0 + REFRESH;
    assert!(p.ask_branch(api, later).is_some());
    // The old answer shows while the new one is on its way.
    assert_eq!(p.branch(api), Some("main"));
    // Another folder is its own.
    assert!(p.ask_branch(Path::new("/w/web"), t0).is_some());
    // No git on this Mac: never asked.
    let mut none = Places {
        git: Some(None),
        ..Places::default()
    };
    assert!(none.ask_branch(api, t0).is_none());
    // Frozen (screenshots): nothing is looked up.
    p.frozen = true;
    assert!(p.ask_branch(api, later + REFRESH).is_none());
    assert!(!p.folder_due(1, later + REFRESH));
}

#[test]
fn a_folder_report_counts_only_from_this_mac() {
    let me = Some("Fitz-MacBook.local");
    // No host, or localhost.
    assert!(is_this_mac("", me));
    assert!(is_this_mac("localhost", me));
    assert!(is_this_mac("LocalHost", None));
    // This Mac's name, whatever the case, with or without `.local` (either side).
    assert!(is_this_mac("Fitz-MacBook.local", me));
    assert!(is_this_mac("fitz-macbook", me));
    assert!(is_this_mac("FITZ-MACBOOK.LOCAL", Some("Fitz-MacBook")));
    assert!(is_this_mac("fitz-macbook.local.", me));
    // Another machine (an ssh from a local terminal), or a name we can't check.
    assert!(!is_this_mac("devbox", me));
    assert!(!is_this_mac("fitz-macbook.example.com", me));
    assert!(!is_this_mac("devbox", None));
    // The real name matches itself.
    let here = this_hostname().expect("this Mac has a name");
    assert!(is_this_mac(&here, Some(&here)));
}

#[test]
fn frames_check_the_rows_at_most_once_a_second() {
    let mut p = Places::default();
    let t0 = Instant::now();
    assert!(p.check_due(t0));
    assert!(!p.check_due(t0));
    assert!(!p.check_due(t0 + CHECK - Duration::from_millis(1)));
    assert!(p.check_due(t0 + CHECK));
}

#[test]
fn branches_of_folders_no_terminal_is_in_are_forgotten() {
    let mut p = Places::default();
    let t0 = Instant::now();
    p.set_folder(1, Some("/w/api".into()), t0);
    p.set_folder(2, Some("/w/web".into()), t0);
    p.set_branch(Path::new("/w/api"), Some("main".into()));
    p.set_branch(Path::new("/w/web"), Some("dev".into()));
    p.retain(|id| id == 1, &[]);
    assert_eq!(p.branch(Path::new("/w/api")), Some("main"));
    assert_eq!(p.branch(Path::new("/w/web")), None);
    assert_eq!(p.folder(2), None);
}

/// The composer's context row (M11ab chores): a terminal gets the folder the workspace
/// found (a shell's report, else the process's own folder) with its branch, so the folder
/// shows beside the branch even when the shell never reports one (your words: "why there's
/// no folder information beside git branch?").
#[test]
fn a_terminal_gets_its_folder_with_its_branch() {
    let mut p = Places::default();
    p.set_folder(1, Some("/w/api".into()), Instant::now());
    p.set_branch(Path::new("/w/api"), Some("main".into()));
    assert_eq!(
        p.place(1),
        (Some(PathBuf::from("/w/api")), Some("main".to_string()))
    );
    assert_eq!(p.place(2), (None, None), "a terminal with no folder yet");
}

#[test]
fn a_worktree_s_folder_is_looked_up_once_and_shown_as_its_project_s() {
    let (main, at) = (PathBuf::from("/w/app"), PathBuf::from("/wt/fix"));
    let key = |p: &Path| GroupKey::Folder(p.to_path_buf());
    let mut p = Places::default();
    let both = vec![at.clone(), main.clone(), at.clone()];
    assert_eq!(p.unknown_homes(both.clone()), [at.clone(), main.clone()]);
    assert!(p.unknown_homes(both.clone()).is_empty(), "asked");
    assert_eq!(p.project_key(key(&at)), key(&at), "not known yet");
    let home = Home {
        main: main.clone(),
        worktree: at.clone(),
    };
    p.learn_homes(vec![(at.clone(), home.clone())]);
    assert_eq!(p.home_in(&at), Some(&home));
    assert_eq!(p.project_key(key(&at)), key(&main));
    assert_eq!(p.project_key(key(&main)), key(&main));
    let host = GroupKey::Host("box".into());
    assert_eq!(p.project_key(host.clone()), host);

    // Kept while a tab is there, its branch too (an agent's tab is no terminal's folder).
    p.set_branch(&at, Some("fix".into()));
    p.retain(|_| false, std::slice::from_ref(&at));
    assert_eq!((p.branch(&at), p.home_in(&at)), (Some("fix"), Some(&home)));
    p.retain(|_| false, &[]);
    assert_eq!((p.branch(&at), p.home_in(&at)), (None, None));
    // Frozen (screenshots): nothing is looked up.
    p.frozen = true;
    assert!(p.unknown_homes(both).is_empty());
}
