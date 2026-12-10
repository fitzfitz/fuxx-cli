use super::*;
use fuxx_base::proc::run_capped;
use std::ffi::c_int;
use std::time::Instant;

unsafe extern "C" {
    fn kill(pid: c_int, sig: c_int) -> c_int;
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

/// The runner stands alone (Arch 2a): it finds git and reads a fresh repo's branch with no
/// Workspace, no GPUI around it.
#[test]
fn run_needs_no_workspace() {
    let Some(git) = find_git() else {
        return; // no git on this Mac: nothing to run
    };
    let dir = fuxx_base::test_temp::dir("fuxx-git-run-alone");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(run_git(&git, &dir, &["init", "-q", "-b", "arch"]).is_some());
    let commit = [
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "first",
    ];
    assert!(run_git(&git, &dir, &commit).is_some());
    assert_eq!(branch_at(&git, &dir), Some("arch".to_string()));
    let _ = std::fs::remove_dir_all(&dir);
}
