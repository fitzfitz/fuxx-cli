use super::*;
use std::os::unix::fs::PermissionsExt;
use std::time::Instant;

fn temp(tag: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-ssh-hosts-{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".ssh")).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn target(host: &str) -> SshTarget {
    SshTarget {
        host: host.to_string(),
        tmux: false,
        tmux_name: None,
    }
}

fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    write(&path, &format!("#!/bin/sh\n{body}\n"));
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn hosts_follow_includes_and_skip_patterns() {
    let home = temp("includes");
    let ssh = home.join(".ssh");
    write(
        &ssh.join("config"),
        "Include conf.d/*.conf\nInclude ~/extra/more\n\
             HOST devbox Build\n  HostName x\nhost * !bad wild?\nHost devbox\nhost=eq\n\
             Match all\nHost last\n",
    );
    write(&ssh.join("conf.d/a.conf"), "Host from-a\n");
    write(&ssh.join("conf.d/b.conf"), "Host from-b\n");
    write(&ssh.join("conf.d/skip.txt"), "Host skipped\n");
    write(&home.join("extra/more"), "Host from-tilde\n");

    assert_eq!(
        config_hosts(&ssh.join("config"), &home),
        [
            "from-a",
            "from-b",
            "from-tilde",
            "devbox",
            "Build",
            "eq",
            "last"
        ]
    );
    assert!(config_hosts(&ssh.join("missing"), &home).is_empty());
}

#[test]
fn a_trailing_comment_ends_a_host_line() {
    let home = temp("comment");
    let ssh = home.join(".ssh");
    write(
        &ssh.join("config"),
        "Host work # the office box\nHost a#b c #d\n# Host commented-out\n",
    );
    // As OpenSSH reads it: a `#` that starts a word starts a comment.
    assert_eq!(
        config_hosts(&ssh.join("config"), &home),
        ["work", "a#b", "c"]
    );
}

#[test]
fn include_cycles_and_depth_are_bounded() {
    let home = temp("cycles");
    let ssh = home.join(".ssh");
    write(&ssh.join("config"), "Host top\nInclude loop\n");
    write(
        &ssh.join("loop"),
        "Host in-loop\nInclude config\nInclude loop\n",
    );
    assert_eq!(config_hosts(&ssh.join("config"), &home), ["top", "in-loop"]);

    // A chain of 11 files: the config is level 0, includes are followed 8 levels deep.
    let home = temp("depth");
    let ssh = home.join(".ssh");
    for i in 0..=10 {
        write(
            &ssh.join(format!("f{i}")),
            &format!("Host h{i}\nInclude f{}\n", i + 1),
        );
    }
    let hosts = config_hosts(&ssh.join("f0"), &home);
    assert_eq!(hosts.len(), 9);
    assert_eq!(hosts.last().unwrap(), "h8");
}

#[test]
fn recent_is_newest_first_deduped_and_capped() {
    let dir = temp("recent");
    let file = dir.join("fuxx/ssh-recent.json");
    assert!(load_recent(&file).is_empty());

    record_recent(&file, &target("a"), 1).unwrap();
    record_recent(&file, &target("b"), 2).unwrap();
    let tmux_a = SshTarget {
        host: "a".into(),
        tmux: true,
        tmux_name: None,
    };
    // A session's own tmux name is not the host's: it isn't kept.
    let named = SshTarget {
        tmux_name: Some("a-1a2b3c".into()),
        ..tmux_a.clone()
    };
    record_recent(&file, &named, 3).unwrap();
    assert!(!std::fs::read_to_string(&file).unwrap().contains("1a2b3c"));
    assert_eq!(
        load_recent(&file),
        vec![
            Recent {
                target: tmux_a,
                used_at: 3
            },
            Recent {
                target: target("b"),
                used_at: 2
            },
        ]
    );

    for i in 0..15 {
        record_recent(&file, &target(&format!("h{i}")), 10 + i).unwrap();
    }
    let list = load_recent(&file);
    assert_eq!(list.len(), 10);
    assert_eq!(list[0].target.host, "h14");
    assert_eq!(list[9].target.host, "h5");
}

#[test]
fn broken_recent_file_reads_empty() {
    let dir = temp("broken");
    let file = dir.join("ssh-recent.json");
    write(&file, "{ not json");
    assert!(load_recent(&file).is_empty());
    // Recording over it starts a fresh list.
    record_recent(&file, &target("a"), 1).unwrap();
    assert_eq!(load_recent(&file).len(), 1);
}

#[test]
fn picker_rows_put_recent_first_and_hide_git_hosts() {
    let recent = vec![
        Recent {
            target: SshTarget {
                host: "b".into(),
                tmux: true,
                tmux_name: None,
            },
            used_at: 2,
        },
        Recent {
            target: target("github-recent"),
            used_at: 1,
        },
    ];
    let plain = Effective::default();
    let git = Effective {
        user: Some("git".into()),
        ..Effective::default()
    };
    let config = vec![
        ("a".to_string(), Some(plain.clone())),
        ("b".to_string(), Some(plain.clone())),
        ("gh".to_string(), Some(git)),
        ("unresolved".to_string(), None),
    ];
    let rows = picker_rows(&recent, &config);
    let names: Vec<&str> = rows.iter().map(|t| t.host.as_str()).collect();
    // Recent hosts stay even if they look like git hosts; config hosts add the rest.
    assert_eq!(names, ["b", "github-recent", "a", "unresolved"]);
    assert!(rows[0].tmux);
}

/// Time for a fake ssh that does finish (see `resolve_uses_a_fake_ssh`).
const ENOUGH: Duration = Duration::from_secs(10);

#[test]
fn resolve_uses_a_fake_ssh() {
    let dir = temp("fake");
    let fake = script(
        &dir,
        "ssh",
        // The host must arrive after `-G --`.
        "[ \"$1 $2 $3\" = \"-G -- devbox\" ] || exit 3\n\
             printf 'user alice\\nhostname example.com\\ncontrolmaster false\\nserveraliveinterval 0\\n'",
    );
    // Generous: under a full parallel test run, a freshly written script can take seconds
    // to start (seen at > 2 s). The cap itself is `resolve_times_out`'s.
    let e = resolve_with(fake.as_os_str(), "devbox", ENOUGH).unwrap();
    assert_eq!(e.user.as_deref(), Some("alice"));
    assert_eq!(e.hostname.as_deref(), Some("example.com"));
    assert!(!e.has_control_master && !e.has_keepalive);
    // A failing ssh, or one that doesn't exist, gives None.
    assert!(resolve_with(fake.as_os_str(), "other", ENOUGH).is_none());
    assert!(
        resolve_with(
            OsStr::new("/nonexistent/ssh"),
            "devbox",
            Duration::from_secs(1)
        )
        .is_none()
    );
}

#[test]
fn resolve_times_out() {
    let dir = temp("slow");
    let slow = script(&dir, "ssh", "sleep 5");
    let start = Instant::now();
    assert!(resolve_with(slow.as_os_str(), "devbox", Duration::from_millis(200)).is_none());
    assert!(start.elapsed() < Duration::from_secs(1));
}
