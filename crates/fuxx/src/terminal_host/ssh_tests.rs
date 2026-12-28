use super::{check_restored, checked_launches, idle_on_reconnect};
use crate::activity::{ActivityLog, Kind};
use crate::restore::{Launch, SavedSession};
use fuxx_term::ssh_target::SshTarget;
use fuxx_term::status::Status;
use std::time::Duration;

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
