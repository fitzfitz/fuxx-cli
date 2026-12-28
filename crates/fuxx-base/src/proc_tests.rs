use super::*;

fn sh(script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command.args(["-c", script]);
    command
}

/// `ps -o pgid= -p <pid>`, trimmed (macOS's `ps` has no session column worth reading: it says 0).
fn group_of(pid: &str) -> String {
    let out = Command::new("/bin/ps")
        .args(["-o", "pgid=", "-p", pid])
        .output()
        .expect("ps runs");
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn exit_code_and_output_come_back() {
    let ran = run(
        sh("printf hi; exit 3"),
        None,
        &RunOptions::git(Duration::from_secs(5)),
    );
    assert_eq!(ran, Ran::Exited(Some(3), (b"hi".to_vec(), Vec::new())));
}

#[test]
fn input_reaches_stdin_and_stderr_is_kept_when_asked() {
    let opts = RunOptions {
        capture_stderr: true,
        ..RunOptions::git(Duration::from_secs(5))
    };
    let ran = run(sh("cat; printf oops >&2"), Some(b"in"), &opts);
    assert_eq!(
        ran,
        Ran::Exited(Some(0), (b"in".to_vec(), b"oops".to_vec()))
    );
}

#[test]
fn git_options_kill_the_whole_group_at_the_cap() {
    // A background child of the command holds nothing but the clock: at the cap the whole group goes.
    let marker = "31.4159";
    let ran = run(
        sh(&format!("sleep {marker} & sleep {marker}")),
        None,
        &RunOptions::git(Duration::from_millis(300)),
    );
    assert_eq!(ran, Ran::TimedOut);
    std::thread::sleep(Duration::from_millis(200));
    let left = Command::new("/usr/bin/pgrep")
        .args(["-f", &format!("sleep {marker}")])
        .output()
        .expect("pgrep runs");
    assert!(
        String::from_utf8_lossy(&left.stdout).trim().is_empty(),
        "a sleep of the group is still running"
    );
}

#[test]
fn ssh_options_keep_the_callers_session() {
    // With a session of its own (setsid) the child leads its process group: its group id is its pid.
    // Without, it stays in ours.
    let ours = group_of(&std::process::id().to_string());
    let pid_and_group =
        |opts: RunOptions| match run(sh("echo $$ $(ps -o pgid= -p $$)"), None, &opts) {
            Ran::Exited(Some(0), (out, _)) => {
                let text = String::from_utf8_lossy(&out).to_string();
                let mut words = text.split_whitespace().map(str::to_string);
                (words.next().unwrap(), words.next().unwrap())
            }
            other => panic!("{other:?}"),
        };
    let (_, plain_group) = pid_and_group(RunOptions::plain(Duration::from_secs(5)));
    assert_eq!(plain_group, ours, "plain: the caller's group");
    let (git_pid, git_group) = pid_and_group(RunOptions::git(Duration::from_secs(5)));
    assert_eq!(git_group, git_pid, "git: a group (and session) of its own");
}

#[test]
fn run_plain_says_success_and_text() {
    assert_eq!(
        run_plain(&mut sh("echo hi"), Duration::from_secs(5)),
        Some((true, "hi\n".to_string()))
    );
    assert_eq!(
        run_plain(&mut sh("echo no; exit 1"), Duration::from_secs(5)),
        Some((false, "no\n".to_string()))
    );
    assert_eq!(
        run_plain(&mut sh("sleep 5"), Duration::from_millis(200)),
        None
    );
}

#[test]
fn the_short_forms_keep_their_shapes() {
    let cap = Duration::from_secs(5);
    assert_eq!(run_capped(sh("echo ok"), cap), Some("ok\n".to_string()));
    assert_eq!(run_capped(sh("exit 2"), cap), None);
    assert_eq!(
        run_capped_outcome(sh("echo x; exit 4"), None, cap),
        Ran::Exited(Some(4), "x\n".to_string())
    );
    assert_eq!(
        run_capped_bytes(sh("printf '\\377'"), None, cap),
        Ran::Exited(Some(0), vec![0xff])
    );
    assert_eq!(
        run_capped_outcome(sh("printf '\\377'"), None, cap),
        Ran::Failed
    );
    assert_eq!(
        run_capped_outcome(Command::new("/nonexistent/x"), None, cap),
        Ran::Failed
    );
}

#[test]
fn run_ok_says_whether_it_exited_0_within_its_cap() {
    let cap = Duration::from_secs(5);
    assert!(run_ok(Command::new("/usr/bin/true"), cap));
    assert!(!run_ok(Command::new("/usr/bin/false"), cap));
    assert!(!run_ok(Command::new("/nonexistent/program"), cap));
    let started = std::time::Instant::now();
    let mut sleep = Command::new("/bin/sleep");
    sleep.arg("10");
    assert!(!run_ok(sleep, Duration::from_millis(200)), "past its cap");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn alive_tells_a_running_process_from_a_gone_one() {
    assert!(alive(std::process::id() as i32));
    let mut child = Command::new("/usr/bin/true").spawn().unwrap();
    child.wait().unwrap();
    assert!(!alive(child.id() as i32), "exited and reaped");
}

/// `open` runs under its cap and says whether it worked (a missing file: no; nothing is opened).
#[test]
fn open_says_whether_it_worked() {
    assert_eq!(OPEN_CAP, Duration::from_secs(10));
    assert!(!open(["-R", "/nonexistent/fuxx-open-test"]));
}

#[test]
fn spawn_held_runs_until_killed() {
    let mut sleep = Command::new("/bin/sleep");
    sleep.arg("30");
    let mut child = spawn_held(sleep).expect("started");
    let pid = i32::try_from(child.id()).expect("a pid");
    assert!(alive(pid));
    child.kill().expect("killed");
    child.wait().expect("reaped");
    assert!(!alive(pid));
}

#[test]
fn never_signals_the_whole_session_or_launchd() {
    assert!(!may_signal(0), "0: every process in the caller's group");
    assert!(!may_signal(1), "1: launchd");
    assert!(may_signal(2));
    assert!(may_signal(4242));
}

#[test]
fn signal_reaches_its_own_child() {
    use std::os::unix::process::ExitStatusExt;
    let mut child = Command::new("/bin/sleep").arg("30").spawn().expect("sleep");
    assert!(signal(child.id(), Signal::Terminate));
    let status = child.wait().expect("reaped");
    assert_eq!(status.signal(), Some(15));
}

#[test]
fn a_helper_left_running_holds_nothing_up() {
    // It keeps stdout and stderr open after its parent has exited.
    let opts = RunOptions {
        capture_stderr: true,
        output_grace: Some(Duration::from_millis(200)),
        ..RunOptions::git(Duration::from_secs(20))
    };
    let started = std::time::Instant::now();
    let ran = run(sh("printf hi; sleep 6 & exit 3"), None, &opts);
    assert_eq!(ran, Ran::Failed, "what it printed couldn't be read");
    // Where that will do: how it ended, and what it said by then.
    let opts = RunOptions {
        so_far: true,
        ..opts
    };
    let ran = run(sh("printf hi; echo no >&2; sleep 6 & exit 3"), None, &opts);
    assert_eq!(ran, Ran::Exited(Some(3), (b"hi".into(), b"no\n".into())));
    assert!(started.elapsed() < Duration::from_secs(5));
}
