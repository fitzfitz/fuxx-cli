use super::*;
use fuxx_base::proc::run_capped;

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
}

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
fn head_reads_as_a_branch_or_detached() {
    assert_eq!(parse_head("main\n"), Some(Head::Branch("main".into())));
    assert_eq!(
        parse_head("feature/rows\n"),
        Some(Head::Branch("feature/rows".into()))
    );
    assert_eq!(parse_head("HEAD\n"), Some(Head::Detached));
    assert_eq!(parse_head(""), None);
    assert_eq!(parse_head("  \n"), None);
    assert_eq!(short_sha("1a2b3c4\n"), Some("1a2b3c4".into()));
    assert_eq!(short_sha("\n"), None);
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
fn git_is_the_first_on_the_path_and_the_stub_only_with_the_tools() {
    let dev = Path::new("/Library/Developer/CommandLineTools/usr/bin/git");
    let has =
        |files: &'static [&'static str]| move |p: &Path| files.iter().any(|f| p == Path::new(f));
    let path = OsStr::new("/usr/bin:/bin:/usr/sbin:/sbin");
    // The stub alone, no developer tools: no git (it would offer to install them).
    assert_eq!(git_program(Some(path), dev, has(&["/usr/bin/git"])), None);
    // With them, the stub runs their git.
    let with_tools = has(&[
        "/usr/bin/git",
        "/Library/Developer/CommandLineTools/usr/bin/git",
    ]);
    assert_eq!(
        git_program(Some(path), dev, with_tools),
        Some(PathBuf::from("/usr/bin/git"))
    );
    // Homebrew's, even off fuxx's PATH (an app opened from the Finder has a short one).
    let brew = has(&["/usr/bin/git", "/opt/homebrew/bin/git"]);
    assert_eq!(
        git_program(Some(path), dev, brew),
        Some(PathBuf::from("/opt/homebrew/bin/git"))
    );
    // The PATH's own order first.
    let path = OsStr::new("/Users/me/bin:/opt/homebrew/bin:/usr/bin");
    let both = has(&["/Users/me/bin/git", "/opt/homebrew/bin/git"]);
    assert_eq!(
        git_program(Some(path), dev, both),
        Some(PathBuf::from("/Users/me/bin/git"))
    );
    // No PATH at all, nothing installed.
    assert_eq!(git_program(None, dev, has(&[])), None);
}

#[test]
fn the_layouts_match_the_sdk() {
    // Sizes from <sys/proc_info.h>, checked with the SDK's compiler.
    assert_eq!(std::mem::size_of::<VinfoStat>(), 136);
    assert_eq!(std::mem::size_of::<VnodeInfo>(), 152);
    assert_eq!(std::mem::size_of::<VnodeInfoPath>(), 1176);
    assert_eq!(std::mem::offset_of!(VnodeInfoPath, path), 152);
    assert_eq!(std::mem::size_of::<ProcVnodePathInfo>(), 2352);
}

#[test]
fn a_process_working_folder_comes_from_the_kernel() {
    let here = std::env::current_dir().unwrap();
    let found = process_cwd(std::process::id()).expect("our own folder");
    assert_eq!(found.canonicalize().unwrap(), here.canonicalize().unwrap());
    // A process that isn't there.
    assert_eq!(process_cwd(u32::MAX >> 1), None);
}

#[test]
fn a_slow_command_is_killed_at_its_cap() {
    let started = Instant::now();
    let mut sleep = Command::new("/bin/sleep");
    sleep.arg("5");
    assert_eq!(run_capped(sleep, Duration::from_millis(100)), None);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "killed, not waited for"
    );
    let mut echo = Command::new("/bin/echo");
    echo.arg("hi");
    assert_eq!(run_capped(echo, GIT_CAP), Some("hi\n".into()));
    // A failure says nothing.
    assert_eq!(run_capped(Command::new("/usr/bin/false"), GIT_CAP), None);
    assert_eq!(run_capped(Command::new("/no/such/program"), GIT_CAP), None);
}

#[test]
fn the_capped_runner_tells_an_answer_from_a_failure() {
    let mut said_no = Command::new("/bin/sh");
    said_no.args(["-c", "echo out; exit 1"]);
    assert_eq!(
        run_capped_outcome(said_no, None, GIT_CAP),
        Ran::Exited(Some(1), "out\n".into())
    );
    let mut echo = Command::new("/bin/echo");
    echo.arg("hi");
    assert_eq!(
        run_capped_outcome(echo, None, GIT_CAP),
        Ran::Exited(Some(0), "hi\n".into())
    );
    let mut sleep = Command::new("/bin/sleep");
    sleep.arg("5");
    assert_eq!(
        run_capped_outcome(sleep, None, Duration::from_millis(100)),
        Ran::TimedOut
    );
    assert_eq!(
        run_capped_outcome(Command::new("/no/such/program"), None, GIT_CAP),
        Ran::Failed
    );
    assert_eq!(
        Ran::Exited(Some(0), String::from("x")).success(),
        Some("x".into())
    );
    assert_eq!(Ran::Exited(Some(1), String::from("x")).success(), None);
    assert_eq!(Ran::Exited(None, String::from("x")).success(), None);
    assert_eq!(Ran::<String>::TimedOut.success(), None);
}

#[test]
fn the_cap_ends_the_whole_process_group() {
    // A child (as a hook or fsmonitor would be) that keeps stdout open past the cap.
    let pidfile = fuxx_base::test_temp::dir("fuxx-capped");
    let _ = std::fs::remove_file(&pidfile);
    let mut sh = Command::new("/bin/sh");
    sh.arg("-c")
        .arg("sleep 30 & echo $! > \"$0\"; wait")
        .arg(&pidfile);
    assert_eq!(
        run_capped_outcome(sh, None, Duration::from_millis(300)),
        Ran::TimedOut
    );
    let pid: c_int = std::fs::read_to_string(&pidfile)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let _ = std::fs::remove_file(&pidfile);
    let gone = (0..100).any(|_| {
        // SAFETY: signal 0 only asks whether the process is there.
        let alive = unsafe { kill(pid, 0) } == 0;
        if alive {
            std::thread::sleep(Duration::from_millis(20));
        }
        !alive
    });
    assert!(gone, "the grandchild {pid} was left running");
}

/// A repo in a fresh folder with one commit, its branch `trunk`; none without git.
fn repo(name: &str) -> Option<(PathBuf, PathBuf)> {
    let git = find_git()?;
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-git-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&str]| {
        let ok = Command::new(&git)
            .arg("-C")
            .arg(&dir)
            .args(["-c", "user.name=fuxx", "-c", "user.email=fuxx@example.com"])
            .args(args)
            .output()
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    };
    run(&["init", "-q", "-b", "trunk"]);
    run(&["commit", "-q", "--allow-empty", "-m", "one"]);
    Some((git, dir))
}

#[test]
fn the_branch_is_read_and_a_detached_head_gives_its_short_sha() {
    let Some((git, dir)) = repo("branch") else {
        eprintln!("no git here: skipped");
        return;
    };
    assert_eq!(branch_at(&git, &dir), Some("trunk".into()));
    let sha = run_git(&git, &dir, &["rev-parse", "--short", "HEAD"]).unwrap();
    run_git(&git, &dir, &["checkout", "-q", "--detach"]).unwrap();
    assert_eq!(branch_at(&git, &dir), short_sha(&sha));
    // Not a repo: nothing.
    let outside = fuxx_base::test_temp::dir("fuxx-nogit");
    std::fs::create_dir_all(&outside).unwrap();
    assert_eq!(branch_at(&git, &outside), None);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outside);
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
    p.retain(|id| id == 1);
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
