use super::{
    Service, leftover_notice, listed_sessions, numbering_run, open_refusal, same_service,
    wait_ended,
};
use crate::restore::RestoreMode;

#[test]
fn the_same_service_is_known_by_its_instance_not_its_pid() {
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::daemon;
    let (_a, a_path) = daemon("ws-same-a");
    let (_b, b_path) = daemon("ws-same-b");
    let a = DaemonClient::connect(&a_path).unwrap();
    let b = DaemonClient::connect(&b_path).unwrap();
    let id = |c: &DaemonClient| (c.pid(), c.instance());
    // In-process daemons share the pid, as a reused pid would.
    assert!(!same_service(id(&a), id(&b)));
    assert!(same_service(
        id(&a),
        id(&DaemonClient::connect(&a_path).unwrap())
    ));
    // Older daemons (no instance): the pid.
    assert!(same_service((5, None), (5, None)));
    assert!(!same_service((5, None), (6, None)));
    // One side has an instance, the other not: different daemons.
    assert!(!same_service((5, Some(1)), (5, None)));
}

#[test]
fn quitting_waits_until_what_the_views_sent_has_reached_the_service() {
    use super::flush_pumps;
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::{daemon, sh_create};
    use fuxx_term::term_colors::TermColors;
    use fuxx_term::terminal::TerminalCore;
    use fuxx_wire::daemon::SetMeta;
    use std::time::Duration;
    let (_d, path) = daemon("ws-flush");
    let client = DaemonClient::connect(&path).unwrap();
    let (tx, _rx) = futures::channel::mpsc::unbounded();
    let core =
        TerminalCore::create_daemon(client.clone(), sh_create(40, 5), tx, TermColors::default())
            .unwrap();
    let id = core.daemon_id().unwrap();
    let queues = [core.pump_queue().unwrap()];
    for round in 0..10 {
        for n in 0..300 {
            core.set_meta(SetMeta {
                id,
                name: Some(Some(format!("r{round}-{n}"))),
                project: None,
                preset: None,
                note: None,
                progress: None,
            });
        }
        flush_pumps(&queues, Some(&client), Duration::from_secs(5));
        assert!(queues[0].is_empty());
        assert_eq!(client.list().unwrap()[0].name, format!("r{round}-299"));
    }
}

#[test]
fn a_failed_list_shows_nothing_restarts_nothing_and_holds_the_file() {
    let err = std::io::Error::new(std::io::ErrorKind::TimedOut, "no answer");
    let (live, mode, hold) = listed_sessions(Err(err), RestoreMode::Agents);
    assert!(live.is_empty());
    assert_eq!(mode, RestoreMode::Off);
    assert!(hold, "the sessions file is kept for the next launch");
    let (live, mode, hold) = listed_sessions(Ok(vec![]), RestoreMode::Agents);
    assert!(live.is_empty() && !hold);
    assert_eq!(mode, RestoreMode::Agents);
}

#[test]
fn sessions_are_numbered_by_the_service_that_runs_them_or_by_this_run() {
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::daemon;
    // Run by this fuxx itself: numbered by this run.
    assert_eq!(numbering_run(&Service::Off, 5), Some(5));
    // Not known while connecting.
    assert_eq!(numbering_run(&Service::Starting, 5), None);
    // The service's (also once lost: the sessions are still its).
    let lost = Service::Lost {
        pid: 9,
        instance: Some(7),
    };
    assert_eq!(numbering_run(&lost, 5), Some(7));
    let old = Service::Lost {
        pid: 9,
        instance: None,
    };
    assert_eq!(
        numbering_run(&old, 5),
        None,
        "an older service names no run"
    );
    let (_d, path) = daemon("ws-run");
    let client = DaemonClient::connect(&path).unwrap();
    let instance = client.instance();
    assert!(instance.is_some());
    assert_eq!(numbering_run(&Service::On(client), 5), instance);
}

#[test]
fn new_sessions_wait_for_the_service_and_its_restore() {
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::daemon;
    assert_eq!(open_refusal(&Service::Off, false), None);
    // A Local restore opens its sessions itself, synchronously.
    assert_eq!(open_refusal(&Service::Off, true), None);
    let starting = open_refusal(&Service::Starting, true).unwrap();
    assert!(starting.contains("starting"), "{starting}");
    let lost = open_refusal(
        &Service::Lost {
            pid: 9,
            instance: None,
        },
        false,
    )
    .unwrap();
    assert!(lost.contains("lost"), "{lost}");
    let (_d, path) = daemon("ws-refusal");
    let on = Service::On(DaemonClient::connect(&path).unwrap());
    assert_eq!(open_refusal(&on, false), None);
    let reopening = open_refusal(&on, true).unwrap();
    assert!(reopening.contains("reopening"), "{reopening}");
}

#[test]
fn waiting_for_a_closed_session_to_be_gone() {
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::{daemon, sh_create};
    use std::time::{Duration, Instant};
    let (_d, path) = daemon("ws-ended");
    let client = DaemonClient::connect(&path).unwrap();
    let kept = client.create(sh_create(40, 5)).unwrap();
    let closed = client.create(sh_create(40, 5)).unwrap();
    // Still running: false once the time is up.
    let start = Instant::now();
    assert!(!wait_ended(&client, kept, Duration::from_millis(300)));
    assert!(start.elapsed() >= Duration::from_millis(300));
    client.close(closed);
    assert!(wait_ended(&client, closed, Duration::from_secs(5)));
    assert!(client.list().unwrap().iter().any(|s| s.id == kept));
}

#[test]
fn the_leftover_notice_counts_sessions_and_names_both_ways_out() {
    let one = leftover_notice(1);
    assert!(one.starts_with("1 session still runs in the background service"));
    let many = leftover_notice(3);
    assert!(many.starts_with("3 sessions still run in the background service"));
    for n in [&one, &many] {
        assert!(n.contains("Preferences \u{2192} Sessions \u{2192} Keep running after quit"));
        assert!(n.contains("fuxx daemon stop --force"));
    }
}

#[test]
fn starting_without_the_service_leaves_its_live_sessions_to_it() {
    use super::probe_service;
    use crate::adopt::{Probe, without_service};
    use crate::restore::{SavedSession, SavedState, VERSION};
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::{daemon, sh_create, temp_sock};
    use fuxx_workspace::model::split_tree::Node;
    use std::time::{Duration, Instant};
    let (_d, path) = daemon("ws-probe");
    let client = DaemonClient::connect(&path).unwrap();
    let held = client.create(sh_create(40, 5)).unwrap();
    let s = |name: &str, daemon_id: Option<u64>| SavedSession {
        name: Some(name.into()),
        daemon_id,
        ..Default::default()
    };
    let saved = SavedState {
        version: VERSION,
        active: Some(0),
        collapsed: Vec::new(),
        collapsed_hosts: Vec::new(),
        sessions: vec![s("held", Some(held)), s("gone", Some(held + 1))],
        layouts: vec![Node::Leaf(0), Node::Leaf(1)],
        daemon_instance: client.instance(),
        ..SavedState::default()
    };
    let probe = probe_service(&path, Duration::from_secs(5));
    assert_eq!(
        probe,
        Probe::Found {
            instance: client.instance(),
            live: vec![held]
        }
    );
    let (state, hold) = without_service(saved.clone(), &probe);
    assert!(hold, "the sessions file is kept");
    let restarted: Vec<_> = state.sessions.iter().map(|s| s.name.clone()).collect();
    assert_eq!(
        restarted,
        [Some("gone".to_string())],
        "held is not restarted"
    );
    // Another service's file: today's behaviour.
    let other = SavedState {
        daemon_instance: client.instance().map(|i| i ^ 1),
        ..saved
    };
    assert_eq!(without_service(other.clone(), &probe), (other, false));
    // Nothing listening: found at once.
    let start = Instant::now();
    let none = temp_sock("ws-probe-none");
    assert_eq!(probe_service(&none, Duration::from_secs(5)), Probe::Absent);
    assert!(start.elapsed() < Duration::from_millis(500));
}

#[test]
fn a_service_that_does_not_answer_in_time_is_no_answer() {
    use super::probe_service;
    use crate::adopt::Probe;
    use fuxx_term::daemon_client::test_support::temp_sock;
    use std::time::{Duration, Instant};
    // Listening, but never says HelloOk.
    let path = temp_sock("ws-probe-mute");
    let _listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let start = Instant::now();
    assert_eq!(
        probe_service(&path, Duration::from_millis(200)),
        Probe::NoAnswer
    );
    assert!(start.elapsed() < Duration::from_secs(1), "bounded");
}

#[test]
fn a_fresh_service_knows_the_theme_before_the_first_session_is_created() {
    use super::service_ready;
    use fuxx_term::daemon_client::DaemonClient;
    use fuxx_term::daemon_client::test_support::{daemon, sh_create};
    use fuxx_ui::theme::{Theme, parse_color};
    let (running, path) = daemon("ws-theme");
    let client = DaemonClient::connect(&path).unwrap();
    let theme = Theme {
        background: parse_color("#123456").unwrap(),
        ..Theme::default()
    };
    service_ready(&client, &theme);
    // Same connection, so the daemon handled what came before this Create.
    client.create(sh_create(40, 5)).unwrap();
    // The wire carries no `selection_text`: the service draws no selection.
    let expected = fuxx_term::term_colors::TermColors {
        selection_text: fuxx_term::term_colors::TermColors::default().selection_text,
        ..theme.term_colors()
    };
    assert_eq!(running.theme(), Some(expected));
}

#[test]
fn the_notices_say_when_sessions_were_left_to_an_unreachable_service() {
    use super::{UNANSWERED_NOTICE, unavailable_notice};
    let plain = unavailable_notice("timed out", false);
    assert_eq!(
        plain,
        "Background service unavailable, so sessions end when fuxx quits this time (timed out)."
    );
    let held = unavailable_notice("timed out", true);
    assert!(held.starts_with(&plain), "{held}");
    assert!(held.contains("weren't started again"), "{held}");
    assert!(held.contains("fuxx daemon stop --force"), "{held}");
    assert!(UNANSWERED_NOTICE.contains("didn't answer"));
    assert!(UNANSWERED_NOTICE.contains("weren't started again"));
    assert!(UNANSWERED_NOTICE.contains("fuxx daemon stop --force"));
}
