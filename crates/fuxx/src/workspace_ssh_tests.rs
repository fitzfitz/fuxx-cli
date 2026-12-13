use super::{
    ExitAction, Held, RETRIES_FORGOTTEN, argv_for, capture_login_env, check_restored,
    checked_launches, disconnect_banner, drop_is_news, held_line, held_screen, idle_on_reconnect,
    on_exit, parse_env, reconnect_delay, session_target, was_up,
};
use crate::activity::{ActivityLog, Kind};
use crate::restore::{Launch, SavedSession};
use alacritty_terminal::term::TermMode;
use fuxx_term::ssh_target::{Effective, SshTarget};
use fuxx_term::status::Status;
use fuxx_term::term_colors::TermColors;
use fuxx_term::term_dims::TermDims;
use fuxx_term::terminal::TerminalCore;
use std::time::{Duration, Instant};

/// A reconnect rebuilds the session Idle: a log that last said otherwise records the real
/// change to Idle (with how long the old status lasted); one already Idle records nothing.
#[test]
fn a_reconnect_from_a_busy_status_logs_the_change_to_idle() {
    let at = std::time::UNIX_EPOCH + Duration::from_secs(100);
    let mut log = ActivityLog::default();
    log.status(Status::Working, Duration::ZERO, None, at);
    idle_on_reconnect(&mut log, Status::Working, Duration::from_secs(90), at);
    assert_eq!(log.len(), 2);
    assert_eq!(
        log.newest_first().next().unwrap().kind,
        Kind::Status {
            status: Status::Idle,
            lasted: Duration::from_secs(90),
            question: None
        }
    );
    idle_on_reconnect(&mut log, Status::Idle, Duration::from_secs(5), at);
    assert_eq!(log.len(), 2, "already Idle: no change");
}

fn tmux(host: &str, name: Option<&str>) -> SshTarget {
    SshTarget {
        host: host.into(),
        tmux: true,
        tmux_name: name.map(String::from),
    }
}

fn ssh_launch(host: &str) -> Launch {
    Launch {
        saved: SavedSession {
            ssh: Some(tmux(host, None)),
            ..Default::default()
        },
        run_preset: false,
    }
}

#[test]
fn on_exit_holds_drops_and_early_failures() {
    let ssh = SshTarget {
        host: "devbox".into(),
        tmux: false,
        tmux_name: None,
    };
    let (soon, later) = (Duration::from_secs(1), Duration::from_secs(30));
    // ssh's "connection failed" code: the pane stays, however long it ran.
    assert_eq!(
        on_exit(Some(&ssh), Some(255), later),
        ExitAction::Hold(Held::Dropped)
    );
    assert_eq!(
        on_exit(Some(&ssh), Some(255), soon),
        ExitAction::Hold(Held::Dropped)
    );
    // A failure soon after it opened (tmux missing on the host: 127): held, so the
    // remote error can be read.
    assert_eq!(
        on_exit(Some(&ssh), Some(127), soon),
        ExitAction::Hold(Held::Ended(127))
    );
    assert_eq!(
        on_exit(Some(&ssh), Some(1), soon),
        ExitAction::Hold(Held::Ended(1))
    );
    // A logout, a session that ran a while, or a code not known: closed as today.
    assert_eq!(on_exit(Some(&ssh), Some(0), soon), ExitAction::Close);
    assert_eq!(on_exit(Some(&ssh), Some(1), later), ExitAction::Close);
    assert_eq!(on_exit(Some(&ssh), Some(130), later), ExitAction::Close);
    assert_eq!(on_exit(Some(&ssh), None, soon), ExitAction::Close);
    // A local session closes as always.
    assert_eq!(on_exit(None, Some(255), soon), ExitAction::Close);
    assert_eq!(on_exit(None, Some(127), soon), ExitAction::Close);
}

#[test]
fn reconnect_delays() {
    let secs: Vec<u64> = (0..8).map(|n| reconnect_delay(n).as_secs()).collect();
    assert_eq!(secs, [3, 6, 12, 24, 48, 60, 60, 60]);
    assert_eq!(reconnect_delay(u32::MAX), Duration::from_secs(60));
}

#[test]
fn banner_texts() {
    // Control characters never reach the screen, whatever the host.
    assert!(!disconnect_banner("dev\u{1b}[2Jbox", None)[2..].contains('\u{1b}'));
    assert_eq!(
        disconnect_banner("devbox", None),
        "\r\nDisconnected from devbox \u{2014} press Enter to reconnect\r\n"
    );
    assert_eq!(
        disconnect_banner("me@devbox", Some(12)),
        "\r\nDisconnected from me@devbox \u{2014} reconnecting in 12s, or press Enter\r\n"
    );
    // An early failure: never an automatic reconnect.
    assert_eq!(
        held_line("devbox", Held::Ended(127), None),
        "\r\nssh ended (exit 127) \u{2014} press Enter to reconnect\r\n"
    );
    assert_eq!(
        held_line("devbox", Held::Dropped, Some(3)),
        disconnect_banner("devbox", Some(3))
    );
}

#[test]
fn each_new_session_gets_its_own_tmux_name() {
    let a = session_target(tmux("devbox", None), true);
    let b = session_target(tmux("devbox", Some("devbox-000001")), true);
    let (a, b) = (a.tmux_name.unwrap(), b.tmux_name.unwrap());
    assert_ne!(a, b, "two panes to one host don't share a tmux session");
    let (host, hex) = a.rsplit_once('-').unwrap();
    assert_eq!(host, "devbox");
    assert!(
        hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()),
        "{a}"
    );
    // tmux-safe, and at most 32 after `fuxx-`: a long host is cut.
    let long = session_target(tmux(&format!("me@{}", "x".repeat(40)), None), true);
    let long = long.tmux_name.unwrap();
    assert!(long.len() <= 32, "{long}");
    assert!(long.starts_with("me_xxx"), "{long}");
    // Without tmux there's none.
    let plain = SshTarget {
        tmux: false,
        ..tmux("devbox", Some("devbox-000001"))
    };
    assert_eq!(session_target(plain, true).tmux_name, None);
}

#[test]
fn a_reconnect_or_restore_keeps_the_tmux_name() {
    let kept = session_target(tmux("devbox", Some("devbox-0a0b0c")), false);
    assert_eq!(kept.tmux_name.as_deref(), Some("devbox-0a0b0c"));
    // ssh attaches to that very tmux session.
    let argv = argv_for(&kept, &Effective::default(), None);
    assert_eq!(
        argv[argv.len() - 5..],
        ["tmux", "new", "-A", "-s", "fuxx-devbox-0a0b0c"]
    );
    // An entry saved before names existed gets one.
    assert!(
        session_target(tmux("devbox", None), false)
            .tmux_name
            .is_some()
    );
}

#[test]
fn a_saved_session_with_a_bad_host_is_not_launched() {
    let mut ok = ssh_launch(" devbox ");
    assert_eq!(check_restored(&mut ok), Ok(()));
    let target = ok.saved.ssh.unwrap();
    assert_eq!(target.host, "devbox", "trimmed");
    assert!(target.tmux_name.is_some(), "named");
    assert!(check_restored(&mut ssh_launch("-oProxyCommand=x")).is_err());
    let (kept, refused) = checked_launches(vec![
        (0, Launch::default()),
        (1, ssh_launch("-oProxyCommand=x")),
        (2, ssh_launch("devbox")),
        (3, ssh_launch("dev\nbox")),
    ]);
    assert_eq!(kept.len(), 2);
    assert_eq!(
        kept[0],
        (0, Launch::default()),
        "a local session is untouched"
    );
    // Each keeps its place in the sessions file.
    assert_eq!(kept[1].0, 2);
    assert_eq!(kept[1].1.saved.ssh.as_ref().unwrap().host, "devbox");
    assert_eq!(refused.len(), 2);
}

#[test]
fn only_the_first_drop_of_a_run_is_news() {
    // The connection drops: notified (per the M4 rules), whether or not it was up.
    assert!(drop_is_news(false, true));
    assert!(drop_is_news(false, false), "even one that never got far");
    // Each reconnect that drops again before it was up: the same drop, no notice.
    assert!(!drop_is_news(true, false));
    assert!(!drop_is_news(true, false), "a second failed try in a row");
    // A reconnect that was up, then dropped: a new drop.
    assert!(drop_is_news(true, true));
}

#[test]
fn a_connection_is_up_once_it_printed_for_a_while() {
    // No output at all: a try stuck 75 s in TCP connect was never up.
    assert!(!was_up(None));
    // ssh's own error, printed as it gives up: not up either.
    assert!(!was_up(Some(Duration::ZERO)));
    assert!(!was_up(Some(RETRIES_FORGOTTEN - Duration::from_secs(1))));
    // Output for a minute: it was really connected.
    assert!(was_up(Some(RETRIES_FORGOTTEN)));
    assert!(was_up(Some(Duration::from_secs(3600))));
}

#[test]
fn the_login_environment_is_parsed_from_env_0() {
    // An rc file that prints before env: its text is not part of the first name.
    let text = "Welcome!\nPATH=/opt/homebrew/bin:/usr/bin\0SSH_AUTH_SOCK=/a b/agent\0\
                    NOTE=two\nlines\0EMPTY=\0SHLVL=2\0PWD=/x\0OLDPWD=/y\0_=/usr/bin/env\0\
                    bad name=1\0=nameless\0no-equals\0trailing junk";
    assert_eq!(
        parse_env(text),
        [
            ("PATH", "/opt/homebrew/bin:/usr/bin"),
            ("SSH_AUTH_SOCK", "/a b/agent"),
            ("NOTE", "two\nlines"),
            ("EMPTY", ""),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string()))
    );
    assert!(parse_env("").is_empty());
}

#[test]
fn the_login_environment_comes_from_the_shell() {
    let dir = fuxx_base::test_temp::dir("fuxx-login-env");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let script = |name: &str, body: &str| {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    // Asked for exactly this: an interactive login shell running `command env -0`.
    let shell = script(
        "shell",
        "[ \"$1 $2\" = \"-ilc command env -0\" ] || exit 3\n\
             read line && exit 4\n\
             printf 'PATH=/opt/homebrew/bin:/usr/bin\\0SSH_AUTH_SOCK=/agent\\0'",
    );
    // Generous: a freshly written script can take seconds to start under a full run.
    let enough = Duration::from_secs(10);
    assert_eq!(
        capture_login_env(shell.as_os_str(), enough),
        Some(vec![
            ("PATH".to_string(), "/opt/homebrew/bin:/usr/bin".to_string()),
            ("SSH_AUTH_SOCK".to_string(), "/agent".to_string()),
        ])
    );
    // A shell that fails, prints nothing, or hangs: none (fuxx's own is used).
    let failing = script("failing", "printf 'A=1\\0'; exit 1");
    assert_eq!(capture_login_env(failing.as_os_str(), enough), None);
    let silent = script("silent", "exit 0");
    assert_eq!(capture_login_env(silent.as_os_str(), enough), None);
    let hung = script("hung", "sleep 30");
    let start = Instant::now();
    assert_eq!(
        capture_login_env(hung.as_os_str(), Duration::from_millis(300)),
        None
    );
    assert!(start.elapsed() < Duration::from_secs(3));
}

#[test]
fn the_reconnect_line_resets_the_screen_first() {
    let (tx, _rx) = futures::channel::mpsc::unbounded();
    let mut cmd = portable_pty::CommandBuilder::new("/bin/sh");
    // TOP on the main screen; then a full-screen program: alternate screen, a two-line
    // scroll region, red text.
    cmd.args([
        "-c",
        "printf 'TOP\\n\\033[?1049h\\033[2;3r\\033[31malt'; sleep 5",
    ]);
    let core = TerminalCore::spawn(
        cmd,
        TermDims { cols: 60, rows: 5 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    let screen = |core: &TerminalCore| core.text(fuxx_term::grid::TextScope::Screen);
    let start = Instant::now();
    while !screen(&core).contains("alt") && start.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(core.mode().contains(TermMode::ALT_SCREEN));
    core.show_local(&held_screen("devbox", Held::Dropped, None));
    assert!(
        !core.mode().contains(TermMode::ALT_SCREEN),
        "back on the main screen"
    );
    let text = screen(&core);
    assert!(text.contains("Disconnected from devbox"), "{text}");
    assert!(!text.contains("alt"), "{text}");
    // In the default colour.
    let snap = core.snapshot();
    let row = snap
        .lines
        .iter()
        .find(|l| {
            l.iter()
                .map(|c| c.ch)
                .collect::<String>()
                .contains("Disconnected")
        })
        .unwrap();
    assert_eq!(row[0].fg, TermColors::default().foreground);
    // The whole screen scrolls again: enough lines push TOP off.
    core.show_local("1\r\n2\r\n3\r\n4\r\n5\r\n6\r\n");
    assert!(!screen(&core).contains("TOP"), "{}", screen(&core));
}
