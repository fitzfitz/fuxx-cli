use alacritty_terminal::term::TermMode;
use std::time::{Duration, Instant};

use super::*;
use crate::term_colors::TermColors;
use crate::term_dims::TermDims;
use crate::terminal::TerminalCore;

fn tmux(host: &str, name: Option<&str>) -> SshTarget {
    SshTarget {
        host: host.into(),
        tmux: true,
        tmux_name: name.map(String::from),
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
    let screen = |core: &TerminalCore| core.text(crate::grid::TextScope::Screen);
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
